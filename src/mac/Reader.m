#import "Native.h"
#ifdef AM_KOKORO
#import "Narrator.h"
#endif

// The macOS SDK exports libarchive without its C header. Read only ZIP
// entries, directly from memory. Nothing is extracted to the filesystem.
struct archive;
struct archive_entry;
extern struct archive *archive_read_new(void);
extern int archive_read_support_format_zip(struct archive *);
extern int archive_read_open_memory(struct archive *, const void *, size_t);
extern int archive_read_next_header(struct archive *, struct archive_entry **);
extern const char *archive_entry_pathname(struct archive_entry *);
extern ssize_t archive_read_data(struct archive *, void *, size_t);
extern int archive_read_free(struct archive *);

static NSDictionary *unpack(struct archive *zip, NSData *bytes) {
    if (!zip || !bytes.length || bytes.length > 32*1024*1024 ||
        archive_read_support_format_zip(zip) ||
        archive_read_open_memory(zip, bytes.bytes, bytes.length)) return nil;
    NSMutableDictionary *files = [NSMutableDictionary dictionary];
    struct archive_entry *entry;
    NSUInteger total = 0, count = 0;
    int status;
    while ((status = archive_read_next_header(zip, &entry)) == 0) {
        if (++count > 5000) return nil;
        const char *raw = archive_entry_pathname(entry);
        if (!raw) return nil;
        NSString *name = [NSString stringWithUTF8String:raw];
        if (!name || [name hasPrefix:@"/"] || [name.pathComponents containsObject:@".."]) return nil;
        if (![@[@"opf",@"xml",@"html",@"xhtml",@"htm",@"xht"] containsObject:name.pathExtension.lowercaseString]) continue;
        if (files[name]) return nil;
        NSMutableData *data = [NSMutableData data];
        uint8_t block[16384];
        ssize_t n;
        while ((n = archive_read_data(zip, block, sizeof block)) > 0) {
            total += n;
            if (data.length + n > 4*1024*1024 || total > 24*1024*1024) return nil;
            [data appendBytes:block length:n];
        }
        if (n < 0) return nil;
        files[name] = data;
    }
    return status == 1 ? files : nil; // ARCHIVE_EOF
}

static NSXMLDocument *xml(NSData *bytes) {
    if (!bytes) return nil;
    NSString *s = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding];
    if (!s || [s rangeOfString:@"<!ENTITY" options:NSCaseInsensitiveSearch].location != NSNotFound)
        return nil;
    s = [s stringByReplacingOccurrencesOfString:@"&nbsp;" withString:@"&#160;"];
    return [[NSXMLDocument alloc] initWithXMLString:s options:NSXMLNodeLoadExternalEntitiesNever |
        NSXMLNodePreserveWhitespace error:NULL];
}

static void flush(NSMutableString *text, NSMutableArray *blocks, BOOL heading) {
    NSString *line = [text stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if (line.length) [blocks addObject:@{@"text":line,@"heading":@(heading)}];
    [text setString:@""];
}

static void collect(NSXMLNode *node, NSMutableString *text, NSMutableArray *blocks, BOOL heading) {
    if (node.kind == NSXMLTextKind) { [text appendString:node.stringValue ?: @""]; return; }
    if (node.kind != NSXMLElementKind) return;
    NSString *tag = node.localName.lowercaseString;
    if ([@[@"script",@"style",@"svg",@"iframe",@"object",@"form",@"nav"] containsObject:tag] ||
        [(NSXMLElement *)node attributeForName:@"hidden"]) return;
    if ([tag isEqual:@"br"]) { [text appendString:@"\n"]; return; }
    BOOL title = [@[@"h1",@"h2",@"h3",@"h4",@"h5",@"h6"] containsObject:tag];
    BOOL boundary = title || [@[@"body",@"section",@"article",@"aside",@"header",@"footer",@"main",
        @"div",@"p",@"pre",@"li",@"ul",@"ol",@"blockquote",@"dl",@"dt",@"dd",@"td",@"th",
        @"figure",@"figcaption",@"address",@"hr"] containsObject:tag];
    if (boundary) flush(text,blocks,heading);
    for (NSXMLNode *child in node.children) collect(child,text,blocks,heading || title);
    if (boundary) flush(text,blocks,heading || title);
}

NSArray *AMChapters(NSData *bytes) {
    struct archive *zip = archive_read_new();
    NSDictionary *files = unpack(zip,bytes);
    if (zip) archive_read_free(zip);
    NSXMLDocument *container = xml(files[@"META-INF/container.xml"]);
    NSXMLElement *root = [container nodesForXPath:@"//*[local-name()='rootfile']" error:NULL].firstObject;
    NSString *opf = [root attributeForName:@"full-path"].stringValue;
    if (!opf) return nil;
    NSXMLDocument *package = xml(files[opf]);
    NSMutableDictionary *manifest = [NSMutableDictionary dictionary];
    for (NSXMLElement *item in [package nodesForXPath:@"//*[local-name()='manifest']/*[local-name()='item']" error:NULL]) {
        NSString *key = [item attributeForName:@"id"].stringValue;
        NSString *href = [item attributeForName:@"href"].stringValue;
        if (key && href) manifest[key] = href;
    }
    NSMutableArray *chapters = [NSMutableArray array];
    NSMutableSet *seen = [NSMutableSet set];
    for (NSXMLElement *ref in [package nodesForXPath:@"//*[local-name()='spine']/*[local-name()='itemref']" error:NULL]) {
        @autoreleasepool {
            NSString *identifier = [ref attributeForName:@"idref"].stringValue;
            if (!identifier) continue;
            NSString *href = [manifest[identifier] componentsSeparatedByString:@"#"].firstObject;
            href = href.stringByRemovingPercentEncoding;
            if (!href.length || [href hasPrefix:@"/"] || [href containsString:@":"]) continue;
            // Resolve relative archive references without touching disk.
            NSMutableArray *path = [opf.pathComponents mutableCopy];
            [path removeLastObject];
            for (NSString *part in href.pathComponents) {
                if ([part isEqual:@".."]) {
                    if (!path.count) return nil;
                    [path removeLastObject];
                } else if (![part isEqual:@"."]) [path addObject:part];
            }
            NSString *name = [path componentsJoinedByString:@"/"];
            if (!files[name] || [seen containsObject:name]) continue;
            [seen addObject:name];
            NSXMLDocument *doc = xml(files[name]);
            if (!doc) return nil;
            NSXMLNode *body = [doc nodesForXPath:@"//*[local-name()='body']" error:NULL].firstObject;
            NSMutableArray *blocks = [NSMutableArray array];
            collect(body,[NSMutableString string],blocks,NO);
            if (!blocks.count) continue;
            NSString *label = blocks.firstObject[@"text"];
            for (NSDictionary *b in blocks) if ([b[@"heading"] boolValue]) { label=b[@"text"]; break; }
            label = [label substringToIndex:MIN(label.length,85)];
            [chapters addObject:@{@"label":label,@"blocks":blocks}];
        }
    }
    return chapters.count ? chapters : nil;
}

static void consume(const uint8_t *bytes, size_t length, const char *key, void *ctx) {
    NSMutableDictionary *book = (__bridge NSMutableDictionary *)ctx;
    NSData *data = [NSData dataWithBytesNoCopy:(void *)bytes length:length freeWhenDone:NO];
    book[@"chapters"] = AMChapters(data);
    book[@"key"] = [NSString stringWithUTF8String:key];
}

@implementation AMReader {
#ifdef AM_KOKORO
    AMNarrator *_narrator;
    NSPopUpButton *_voice;
    NSButton *_speak, *_pause;
#endif
    NSString *_key;
    NSArray *_chapters;
    NSTextView *_text;
    NSPopUpButton *_jump, *_theme;
    NSButton *_back, *_next;
    NSUInteger _index;
    NSInteger _font;
    BOOL _ready;
}

+ (NSDictionary *)loadBook:(NSDictionary *)book {
    NSMutableDictionary *data = [@{@"title":book[@"title"]} mutableCopy];
    NSString *identifier = book[@"pg"] ?: book[@"media"];
    if (!identifier.length) return nil;
    am_read(identifier.UTF8String,book[@"pg"] != nil,false,consume,(__bridge void *)data);
    return data[@"chapters"] ? data : nil;
}

- (instancetype)initWithBook:(NSDictionary *)book {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,760,740)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    if (!(self = [super initWithWindow:window])) return nil;
    _key = book[@"key"];
    _chapters = book[@"chapters"];
    window.title = book[@"title"];
    window.delegate = self;
    window.releasedWhenClosed = NO;
    window.contentMinSize = NSMakeSize(600,380);
    [window center];
    NSDictionary *saved = AMPosition(_key);
    _font = [saved[@"font"] integerValue] ?: 20;
    _index = MIN([saved[@"index"] unsignedIntegerValue],_chapters.count-1);
    _theme = [NSPopUpButton new];
    [_theme addItemsWithTitles:@[@"Paper",@"Sepia",@"Night"]];
    [_theme selectItemWithTitle:saved[@"theme"] ?: @"Paper"];
    _jump = [NSPopUpButton new];
    for (NSDictionary *ch in _chapters)
        [_jump addItemWithTitle:[NSString stringWithFormat:@"%ld. %@",(long)_jump.numberOfItems+1,ch[@"label"]]];
    for (NSPopUpButton *menu in @[_theme,_jump]) { menu.target = self; menu.action = @selector(change:); }
    [_jump setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [_jump setContentHuggingPriority:100 forOrientation:NSLayoutConstraintOrientationHorizontal];
    _back = [NSButton buttonWithTitle:@"← Prev" target:self action:@selector(change:)];
    _next = [NSButton buttonWithTitle:@"Next →" target:self action:@selector(change:)];
    NSButton *smaller = [NSButton buttonWithTitle:@"A−" target:self action:@selector(change:)];
    NSButton *larger = [NSButton buttonWithTitle:@"A+" target:self action:@selector(change:)];
    smaller.tag = -2; larger.tag = 2;
    NSStackView *bar = [NSStackView stackViewWithViews:@[_back,_jump,_next,smaller,larger,_theme]];
#ifdef AM_KOKORO
    _narrator = [AMNarrator new];
    _voice = [NSPopUpButton new];
    [_voice addItemsWithTitles:_narrator.voices];
    _speak = [NSButton buttonWithTitle:@"Read aloud" target:self action:@selector(narrate:)];
    _pause = [NSButton buttonWithTitle:@"Pause" target:self action:@selector(narrate:)];
    _pause.enabled = NO;
    NSStackView *speech = [NSStackView stackViewWithViews:@[_voice,_speak,_pause]];
    if (!_voice.numberOfItems) {
        [_voice addItemWithTitle:@"Kokoro · Install multi.amvoice first"];
        _speak.enabled = NO;
    }
    bar = [NSStackView stackViewWithViews:@[bar,speech]];
    bar.orientation = NSUserInterfaceLayoutOrientationVertical;
    __weak AMReader *weak = self;
    _narrator.changed = ^(NSInteger line, NSString *message) {
        AMReader *reader = weak;
        if (!reader) return;
        reader->_pause.enabled = line >= 0;
        reader->_voice.enabled = line < 0;
        reader->_speak.title = line < 0 ? @"Read aloud" : @"Stop";
        if (line < 0) reader->_pause.title = @"Pause";
        reader.window.subtitle = message;
        if (line >= 0) {
            NSArray *blocks = reader->_chapters[reader->_index][@"blocks"];
            NSUInteger start = 0;
            for (NSInteger i = 0; i < line; ++i) start += [blocks[i][@"text"] length] + 1;
            NSRange range = NSMakeRange(start, [blocks[line][@"text"] length]);
            [reader->_text setSelectedRange:range];
            [reader->_text scrollRangeToVisible:range];
        }
    };
#endif
    NSScrollView *scroll = [NSTextView scrollableTextView];
    _text = scroll.documentView;
    _text.editable = NO;
    _text.textContainerInset = NSMakeSize(40,32);
    _text.automaticLinkDetectionEnabled = NO;
    bar.translatesAutoresizingMaskIntoConstraints = scroll.translatesAutoresizingMaskIntoConstraints = NO;
    NSView *view = window.contentView;
    [view addSubview:bar]; [view addSubview:scroll];
    [NSLayoutConstraint activateConstraints:@[
        [bar.leadingAnchor constraintEqualToAnchor:view.leadingAnchor constant:12],
        [bar.trailingAnchor constraintEqualToAnchor:view.trailingAnchor constant:-12],
        [bar.topAnchor constraintEqualToAnchor:view.topAnchor constant:12],
        [scroll.topAnchor constraintEqualToAnchor:bar.bottomAnchor constant:12],
        [scroll.bottomAnchor constraintEqualToAnchor:view.bottomAnchor],
        [scroll.leadingAnchor constraintEqualToAnchor:view.leadingAnchor],
        [scroll.trailingAnchor constraintEqualToAnchor:view.trailingAnchor]
    ]];
    [view layoutSubtreeIfNeeded];
    [self render:[saved[@"fraction"] doubleValue]];
    scroll.contentView.postsBoundsChangedNotifications = YES;
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(scrolled:)
        name:NSViewBoundsDidChangeNotification object:scroll.contentView];
    return self;
}

- (double)fraction {
    NSRect visible = _text.visibleRect;
    return fmin(1,fmax(0,visible.origin.y/fmax(1,_text.bounds.size.height-visible.size.height)));
}
- (void)render:(double)fraction {
    _ready = NO;
    [_jump selectItemAtIndex:_index];
    _back.enabled = _index > 0;
    _next.enabled = _index+1 < _chapters.count;
    NSInteger theme = _theme.indexOfSelectedItem;
    NSColor *paper = theme == 2 ? [NSColor colorWithWhite:0.12 alpha:1] :
        theme == 1 ? [NSColor colorWithSRGBRed:0.96 green:0.92 blue:0.84 alpha:1] : NSColor.whiteColor;
    NSColor *ink = theme == 2 ? NSColor.whiteColor : [NSColor colorWithWhite:0.14 alpha:1];
    _text.backgroundColor = paper;
    _text.enclosingScrollView.backgroundColor = paper;
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.lineHeightMultiple = 1.32;
    style.paragraphSpacing = _font*0.75;
    NSMutableAttributedString *body = [NSMutableAttributedString new];
    for (NSDictionary *b in _chapters[_index][@"blocks"]) {
        NSFont *font = [b[@"heading"] boolValue] ? [NSFont boldSystemFontOfSize:_font*1.35] :
            [NSFont fontWithName:@"Georgia" size:_font] ?: [NSFont systemFontOfSize:_font];
        [body appendAttributedString:[[NSAttributedString alloc] initWithString:[b[@"text"] stringByAppendingString:@"\n"]
            attributes:@{NSFontAttributeName:font, NSForegroundColorAttributeName:ink, NSParagraphStyleAttributeName:style}]];
    }
    [_text.textStorage setAttributedString:body];
    [_text.layoutManager ensureLayoutForTextContainer:_text.textContainer];
    [_text scrollPoint:NSMakePoint(0,fraction*fmax(0,_text.bounds.size.height-_text.visibleRect.size.height))];
    _ready = YES;
}
#ifdef AM_KOKORO
- (void)narrate:(id)sender {
    if (sender == _pause) {
        if ([_pause.title isEqual:@"Pause"]) { [_narrator pause]; _pause.title = @"Resume"; }
        else { [_narrator resume]; _pause.title = @"Pause"; }
    } else if (_pause.enabled) [_narrator stop];
    else {
        NSArray *lines = [_chapters[_index][@"blocks"] valueForKey:@"text"];
        NSUInteger start = 0, index = 0;
        while (index+1 < lines.count && start+[lines[index] length] < _text.selectedRange.location)
            start += [lines[index++] length]+1;
        [_narrator start:lines index:index voice:_voice.indexOfSelectedItem speed:1];
    }
}
#endif
- (void)change:(id)sender {
#ifdef AM_KOKORO
    [_narrator stop];
#endif
    double offset = self.fraction;
    if (sender == _back) { _index--; offset=0; }
    else if (sender == _next) { _index++; offset=0; }
    else if (sender == _jump) { _index = _jump.indexOfSelectedItem; offset=0; }
    else if (sender != _theme) _font = MAX(16,MIN(30,_font+[sender tag]));
    [self render:offset];
    [self remember];
}
- (void)scrolled:(NSNotification *)note {
    if (!_ready) return;
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(remember) object:nil];
    [self performSelector:@selector(remember) withObject:nil afterDelay:0.35];
}
- (void)remember {
    if (!_ready) return;
    if (!AMCall(@{@"action":@"position",@"key":_key,@"position":@{
        @"index":@(_index),@"fraction":@(self.fraction),@"theme":_theme.titleOfSelectedItem,@"font":@(_font)}}))
        self.window.subtitle = @"Could not save reading progress";
}
- (void)windowWillClose:(NSNotification *)note {
#ifdef AM_KOKORO
    [_narrator stop];
#endif
    [self remember]; _ready = NO;
    [NSObject cancelPreviousPerformRequestsWithTarget:self];
}
@end
