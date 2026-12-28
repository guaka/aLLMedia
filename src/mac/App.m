#import "Native.h"
#import <AVKit/AVKit.h>
#import <AVFoundation/AVFoundation.h>

typedef void (^Reply)(NSDictionary *);
static void request(NSDictionary *data, Reply reply) {
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        @autoreleasepool {
            NSDictionary *result = AMCall(data);
            dispatch_async(dispatch_get_main_queue(), ^{ reply(result); });
        }
    });
}

static NSTextField *label(NSString *text, CGFloat size, NSFontWeight weight) {
    NSTextField *field = [NSTextField labelWithString:text];
    field.font = [NSFont systemFontOfSize:size weight:weight];
    field.lineBreakMode = NSLineBreakByTruncatingTail;
    [field setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    return field;
}

static NSStackView *stack(NSArray *views, BOOL vertical, CGFloat spacing) {
    NSStackView *group = [NSStackView stackViewWithViews:views];
    group.orientation = vertical ? NSUserInterfaceLayoutOrientationVertical : NSUserInterfaceLayoutOrientationHorizontal;
    group.alignment = vertical ? NSLayoutAttributeLeading : NSLayoutAttributeCenterY;
    group.spacing = spacing;
    group.detachesHiddenViews = YES;
    group.translatesAutoresizingMaskIntoConstraints = NO;
    return group;
}

static NSView *spacer(void) {
    NSView *view = [NSView new];
    [view setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [view.widthAnchor constraintGreaterThanOrEqualToConstant:1].active = YES;
    return view;
}

@interface AMButton : NSButton
@property(nonatomic,strong) id payload;
@end
@implementation AMButton
@end

@interface AMWindow : NSWindow <NSDraggingDestination>
@property(nonatomic,copy) void (^addFiles)(NSArray *);
@end
@implementation AMWindow
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    return NSDragOperationCopy;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSArray *urls = [sender.draggingPasteboard readObjectsForClasses:@[NSURL.class]
        options:@{NSPasteboardURLReadingFileURLsOnlyKey:@YES}];
    if (!urls.count) return NO;
    self.addFiles([urls valueForKey:@"path"]);
    return YES;
}
@end

@interface AMApp : NSObject <NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate, NSWindowDelegate>
@end

@implementation AMApp {
    AMWindow *_window;
    NSPanel *_settings;
    NSDictionary *_modelState;
    NSString *_modelTask;
    NSTableView *_table;
    NSStackView *_empty, *_now;
    NSTextField *_editor, *_status, *_model, *_playingTitle;
    NSButton *_private;
    AVPlayerView *_playerView;
    NSLayoutConstraint *_playerHeight;
    id _observer;
    NSDictionary *_playing, *_plan;
    NSArray *_library, *_matches;
    NSMutableArray *_turns, *_rows, *_remote;
    NSOperationQueue *_lookups;
    AMReader *_reader;
    NSUInteger _generation, _selection, _load;
}

- (AMButton *)button:(NSString *)name action:(SEL)action data:(id)data {
    AMButton *b = [AMButton new];
    b.title = name;
    b.bezelStyle = NSBezelStyleRounded;
    b.target = self;
    b.action = action;
    b.payload = data;
    [b setContentHuggingPriority:800 forOrientation:NSLayoutConstraintOrientationHorizontal];
    return b;
}

- (void)menus {
    NSMenu *bar = [NSMenu new];
    NSMenu *app = [NSMenu new], *library = [[NSMenu alloc] initWithTitle:@"Library"];
    NSMenu *edit = [[NSMenu alloc] initWithTitle:@"Edit"];
    for (NSMenu *menu in @[app,library,edit]) {
        NSMenuItem *item = [NSMenuItem new];
        [bar addItem:item];
        item.submenu = menu;
    }
    [app addItemWithTitle:@"About aLLMedia" action:@selector(orderFrontStandardAboutPanel:) keyEquivalent:@""];
    [app addItemWithTitle:@"Settings…" action:@selector(settings:) keyEquivalent:@","].target = self;
    [app addItem:NSMenuItem.separatorItem];
    [app addItemWithTitle:@"Hide aLLMedia" action:@selector(hide:) keyEquivalent:@"h"];
    [app addItemWithTitle:@"Quit aLLMedia" action:@selector(terminate:) keyEquivalent:@"q"];
    [library addItemWithTitle:@"New Chat" action:@selector(reset:) keyEquivalent:@"n"].target = self;
    [library addItemWithTitle:@"Add Files or Folders…" action:@selector(choose:) keyEquivalent:@"o"].target = self;
    for (NSString *kind in @[@"book",@"movie",@"music",@"series"]) {
        NSMenuItem *item = [library addItemWithTitle:[NSString stringWithFormat:@"Add %@ Folder…",kind.capitalizedString]
            action:@selector(choose:) keyEquivalent:@""];
        item.representedObject = kind;
        item.target = self;
    }
    [library addItemWithTitle:@"Close" action:@selector(performClose:) keyEquivalent:@"w"];
    [edit addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    [edit addItemWithTitle:@"Search" action:@selector(focus:) keyEquivalent:@"f"].target = self;
    NSApp.mainMenu = bar;
}

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    _turns = [NSMutableArray array];
    _rows = [NSMutableArray array];
    _remote = [NSMutableArray array];
    _lookups = [NSOperationQueue new];
    _lookups.maxConcurrentOperationCount = 4;
    _library = @[];
    [self menus];
    _window = [[AMWindow alloc] initWithContentRect:NSMakeRect(0,0,940,690)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    _window.title = @"aLLMedia";
    _window.delegate = self;
    _window.releasedWhenClosed = NO;
    _window.contentMinSize = NSMakeSize(680,520);
    [_window setFrameAutosaveName:@"aLLMedia.Main"];
    [_window registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
    __weak AMApp *weakSelf = self;
    _window.addFiles = ^(NSArray *paths) { [weakSelf add:paths kind:@"any"]; };
    NSView *root = _window.contentView;

    _model = label(@"Checking local model…",12,NSFontWeightMedium);
    _model.textColor = NSColor.secondaryLabelColor;
    NSStackView *header = stack(@[_model,spacer(),
        [self button:@"Settings…" action:@selector(settings:) data:nil],
        [self button:@"Add Files…" action:@selector(choose:) data:nil],
        [self button:@"New Chat" action:@selector(reset:) data:nil]],NO,10);

    NSScrollView *scroll = [NSScrollView new];
    scroll.translatesAutoresizingMaskIntoConstraints = NO;
    scroll.hasVerticalScroller = YES;
    scroll.drawsBackground = YES;
    scroll.backgroundColor = NSColor.textBackgroundColor;
    _table = [NSTableView new];
    _table.headerView = nil;
    _table.selectionHighlightStyle = NSTableViewSelectionHighlightStyleNone;
    _table.intercellSpacing = NSMakeSize(0,2);
    _table.style = NSTableViewStyleInset;
    _table.allowsEmptySelection = YES;
    NSTableColumn *column = [[NSTableColumn alloc] initWithIdentifier:@"result"];
    column.resizingMask = NSTableColumnAutoresizingMask;
    [_table addTableColumn:column];
    _table.columnAutoresizingStyle = NSTableViewUniformColumnAutoresizingStyle;
    _table.dataSource = self;
    _table.delegate = self;
    scroll.documentView = _table;

    NSImageView *icon = [NSImageView imageViewWithImage:NSApp.applicationIconImage];
    [icon.widthAnchor constraintEqualToConstant:78].active = YES;
    [icon.heightAnchor constraintEqualToConstant:78].active = YES;
    NSTextField *hint = label(@"Search by title or artist, ask a question, or drop files here.",15,NSFontWeightRegular);
    hint.textColor = NSColor.secondaryLabelColor;
    _empty = stack(@[icon,label(@"What would you like to find?",25,NSFontWeightSemibold),hint],YES,12);
    _empty.alignment = NSLayoutAttributeCenterX;

    _editor = [NSTextField new];
    _editor.placeholderString = @"Search, ask a question, or control playback";
    _editor.bezelStyle = NSTextFieldRoundedBezel;
    _editor.controlSize = NSControlSizeLarge;
    _editor.font = [NSFont systemFontOfSize:16];
    _editor.usesSingleLineMode = YES;
    _editor.target = self;
    _editor.action = @selector(send:);
    _editor.cell.sendsActionOnEndEditing = NO;
    [_editor setAccessibilityLabel:@"Search library"];
    [_editor setContentHuggingPriority:100 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [_editor setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    NSButton *send = [self button:@"Send" action:@selector(send:) data:nil];
    send.controlSize = NSControlSizeLarge;
    send.bezelColor = NSColor.controlAccentColor;
    NSStackView *composer = stack(@[_editor,send],NO,10);
    _private = [NSButton checkboxWithTitle:@"Local only" target:nil action:NULL];
    _private.toolTip = @"Skip online catalogs for new searches";
    _status = label(@"",12,NSFontWeightRegular);
    _status.textColor = NSColor.secondaryLabelColor;
    NSStackView *footer = stack(@[_private,_status,spacer()],NO,16);

    _playerView = [AVPlayerView new];
    _playerView.showsFullScreenToggleButton = YES;
    _playerHeight = [_playerView.heightAnchor constraintEqualToConstant:42];
    _playerHeight.active = YES;
    _playingTitle = label(@"",13,NSFontWeightMedium);
    NSStackView *nowTitle = stack(@[_playingTitle,spacer(),[self button:@"Close Player" action:@selector(stop:) data:nil]],NO,8);
    _now = stack(@[nowTitle,_playerView],YES,5);
    [nowTitle.widthAnchor constraintEqualToAnchor:_now.widthAnchor].active = YES;
    [_playerView.widthAnchor constraintEqualToAnchor:_now.widthAnchor].active = YES;
    _now.hidden = YES;
    NSStackView *bottom = stack(@[_now,composer,footer],YES,8);
    for (NSView *view in @[composer,footer]) [view.widthAnchor constraintEqualToAnchor:bottom.widthAnchor].active = YES;
    for (NSView *v in @[header,scroll,_empty,bottom]) [root addSubview:v];
    [NSLayoutConstraint activateConstraints:@[
        [header.topAnchor constraintEqualToAnchor:root.topAnchor constant:10],
        [header.leadingAnchor constraintEqualToAnchor:root.leadingAnchor constant:20],
        [header.trailingAnchor constraintEqualToAnchor:root.trailingAnchor constant:-20],
        [scroll.topAnchor constraintEqualToAnchor:header.bottomAnchor constant:10],
        [scroll.bottomAnchor constraintEqualToAnchor:bottom.topAnchor constant:-14],
        [scroll.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [scroll.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [_empty.centerXAnchor constraintEqualToAnchor:scroll.centerXAnchor],
        [_empty.centerYAnchor constraintEqualToAnchor:scroll.centerYAnchor],
        [bottom.leadingAnchor constraintEqualToAnchor:header.leadingAnchor],
        [bottom.trailingAnchor constraintEqualToAnchor:header.trailingAnchor],
        [bottom.bottomAnchor constraintEqualToAnchor:root.bottomAnchor constant:-12]
    ]];
    [_window center];
    [_window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    [self focus:nil];
    [self loadLibrary:@{@"action":@"start"}];
    [self updateModels:@{@"action":@"model"} message:@"Checking local models…"];
}

- (void)settings:(id)sender {
    if (!_settings) {
        _settings = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,600,450)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
        _settings.title = @"Settings";
        _settings.releasedWhenClosed = NO;
        [_settings center];
    }
    [self renderSettings];
    [_settings makeKeyAndOrderFront:nil];
}

- (void)updateModels:(NSDictionary *)data message:(NSString *)message {
    if (_modelTask) return;
    _modelTask = message;
    [self renderSettings];
    request(data, ^(NSDictionary *state) {
        self->_modelTask = nil;
        self->_modelState = state ?: @{@"error":@"Unable to read model settings. Close and reopen the app."};
        self->_model.stringValue = state[@"name"] ?: @"Model unavailable";
        [self renderSettings];
    });
}

- (void)modelAction:(AMButton *)sender {
    NSDictionary *data = sender.payload;
    NSString *message = @"Updating local model…";
    if ([data[@"action"] isEqual:@"downloadModel"])
        message = [NSString stringWithFormat:@"Downloading and verifying %@…",data[@"name"]];
    [self updateModels:data message:message];
}

- (void)renderSettings {
    if (!_settings) return;
    NSView *body = [NSView new];
    _settings.contentView = body;
    BOOL enabled = [_modelState[@"enabled"] boolValue];
    NSString *current = _modelState[@"active"];
    NSTextField *subtitle = label(@"Text only  ·  8,192-token context  ·  Runs on this Mac",13,NSFontWeightRegular);
    subtitle.textColor = NSColor.secondaryLabelColor;
    NSStackView *column = stack(@[label(@"Local models",21,NSFontWeightSemibold),subtitle],YES,10);
    [body addSubview:column];
    [NSLayoutConstraint activateConstraints:@[
        [column.topAnchor constraintEqualToAnchor:body.topAnchor constant:20],
        [column.leadingAnchor constraintEqualToAnchor:body.leadingAnchor constant:24],
        [column.trailingAnchor constraintEqualToAnchor:body.trailingAnchor constant:-24]
    ]];
    NSArray *options = [@[@{@"id":@"off",@"name":@"Keyword search",@"installed":@YES,
        @"detail":@"Search by title or artist without a language model."}]
        arrayByAddingObjectsFromArray:_modelState[@"models"] ?: @[]];
    for (NSDictionary *option in options) {
        NSString *key = option[@"id"], *name = option[@"name"];
        BOOL active = [key isEqual:current], installed = [option[@"installed"] boolValue];
        NSBox *line = [NSBox new];
        line.boxType = NSBoxSeparator;
        [column addArrangedSubview:line];
        [line.widthAnchor constraintEqualToAnchor:column.widthAnchor].active = YES;
        NSString *title = option[@"mb"] ? [NSString stringWithFormat:@"%@  ·  %@ MB",name,option[@"mb"]] : name;
        NSTextField *detail = label(option[@"detail"],12,NSFontWeightRegular);
        detail.textColor = NSColor.secondaryLabelColor;
        NSStackView *row = stack(@[stack(@[label(title,13,NSFontWeightSemibold),detail],YES,3),spacer()],NO,6);
        if (active) {
            NSTextField *badge = label(@"✓ Active",13,NSFontWeightMedium);
            badge.textColor = NSColor.controlAccentColor;
            [row addArrangedSubview:badge];
        } else {
            if ([option[@"removable"] boolValue]) {
                NSButton *remove = [self button:@"Remove" action:@selector(modelAction:)
                    data:@{@"action":@"removeModel",@"id":key}];
                remove.enabled = enabled && !_modelTask;
                [row addArrangedSubview:remove];
            }
            NSButton *select = [self button:installed ? @"Use" : @"Download & Use" action:@selector(modelAction:)
                data:@{@"action":installed ? @"useModel" : @"downloadModel",@"id":key,@"name":name}];
            select.enabled = enabled && !_modelTask;
            [row addArrangedSubview:select];
        }
        [column addArrangedSubview:row];
        [row.widthAnchor constraintEqualToAnchor:column.widthAnchor].active = YES;
    }
    NSString *note = _modelTask ?: _modelState[@"error"] ?: (enabled ?
        @"Models download from Hugging Face. First use may also fetch llama.cpp from GitHub." :
        @"Local models require Apple silicon and keyword-only mode turned off.");
    NSTextField *footer = [NSTextField wrappingLabelWithString:note];
    footer.font = [NSFont systemFontOfSize:12];
    footer.textColor = _modelState[@"error"] && !_modelTask ? NSColor.systemRedColor : NSColor.secondaryLabelColor;
    [column addArrangedSubview:footer];
    [footer.widthAnchor constraintEqualToAnchor:column.widthAnchor].active = YES;
}

- (void)focus:(id)sender { [_window makeFirstResponder:_editor]; }
- (void)choose:(id)sender {
    NSString *kind = [sender isKindOfClass:NSMenuItem.class] ? [sender representedObject] : nil;
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.canChooseDirectories = YES;
    panel.canChooseFiles = !kind;
    panel.allowsMultipleSelection = YES;
    panel.prompt = @"Add";
    [panel beginSheetModalForWindow:_window completionHandler:^(NSModalResponse result) {
        if (result == NSModalResponseOK) [self add:[panel.URLs valueForKey:@"path"] kind:kind ?: @"any"];
    }];
}
- (void)add:(NSArray *)paths kind:(NSString *)kind {
    _status.stringValue = @"Reading files…";
    [self loadLibrary:@{@"action":@"add",@"paths":paths,@"kind":kind}];
}
- (void)loadLibrary:(NSDictionary *)data {
    NSUInteger ticket = ++_load;
    request(data, ^(NSDictionary *result){
        if (ticket != self->_load) return;
        if (!result) { self->_status.stringValue = @"Unable to read the selected files or library."; return; }
        self->_library = result[@"items"];
        if ([data[@"action"] isEqual:@"add"]) {
            self->_status.stringValue = [NSString stringWithFormat:@"%@ new files added",result[@"added"]];
            if (self->_plan) [self refreshMatches];
        }
        [self render];
    });
}

- (void)reset:(id)sender {
    ++_generation;
    [_lookups cancelAllOperations];
    [self stop:nil];
    [_turns removeAllObjects];
    [_remote removeAllObjects];
    _plan = nil; _matches = nil;
    _editor.stringValue = _status.stringValue = @"";
    [self render];
    [self focus:nil];
}

- (void)send:(id)sender {
    NSString *message = [_editor.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if (!message.length) return;
    NSDictionary *route = AMCall(@{@"action":@"route",@"message":message,@"plan":_plan ?: NSNull.null,
                                    @"private":@(_private.state == NSControlStateValueOn)});
    if (!route) { _status.stringValue = @"Try a shorter, single-line request."; return; }
    _editor.stringValue = _status.stringValue = @"";
    [self focus:nil];
    NSMutableDictionary *turn = [@{@"message":message} mutableCopy];
    [_turns addObject:turn];
    if (_turns.count > 30) [_turns removeObjectAtIndex:0];
    if (route[@"command"]) {
        turn[@"answer"] = [self control:route];
    } else if (route[@"answer"]) {
        turn[@"answer"] = route[@"answer"];
    } else if (route[@"chat"]) {
        turn[@"answer"] = @"Thinking locally…";
        NSMutableArray *results = [NSMutableArray array], *recent = [NSMutableArray array];
        for (NSDictionary *row in [(_matches ?: _library) arrayByAddingObjectsFromArray:_remote]) {
            if (results.count == 6) break;
            [results addObject:@{@"title":row[@"title"],@"detail":row[@"detail"] ?: @""}];
        }
        for (NSDictionary *row in _turns.reverseObjectEnumerator) {
            if (row == turn) continue;
            [recent insertObject:@[row[@"message"],row[@"answer"] ?: @""] atIndex:0];
            if (recent.count == 3) break;
        }
        request(@{@"action":@"reply",@"message":message,@"context":@{@"results":results,@"recent":recent}},
            ^(NSDictionary *response) {
                turn[@"answer"] = response[@"answer"] ?: @"Local reply unavailable.";
                if (response[@"modelName"]) turn[@"note"] = [response[@"modelName"] stringByAppendingString:@" · Local reply"];
                [self render];
            });
    } else {
        for (NSMutableDictionary *past in _turns) if (past[@"plan"]) past[@"collapsed"] = @YES;
        _plan = route[@"plan"];
        turn[@"plan"] = _plan;
        _matches = @[];
        [_remote removeAllObjects];
        [_lookups cancelAllOperations];
        NSUInteger generation = ++_generation;
        NSUInteger selection = _selection;
        [self find:turn completion:^{
            if (generation != self->_generation) return;
            if (turn[@"play"] && selection == self->_selection && self->_turns.lastObject == turn)
                [self play:turn[@"play"]];
            if (![turn[@"plan"][@"private"] boolValue]) [self fetchCatalogs:turn];
        }];
    }
    [self render];
    if (_rows.count) [_table scrollRowToVisible:_rows.count-1];
}

- (void)find:(NSMutableDictionary *)turn completion:(dispatch_block_t)complete {
    NSDictionary *plan = turn[@"plan"];
    turn[@"note"] = @"Checking your library…";
    request(@{@"action":@"search",@"plan":plan}, ^(NSDictionary *r){
        NSArray *items = r[@"items"] ?: @[];
        if (self->_plan == plan) self->_matches = items;
        turn[@"items"] = items;
        turn[@"play"] = r[@"play"];
        NSString *method = [r[@"used"] boolValue] ? (r[@"modelName"] ?: @"Local model") :
            [r[@"fallback"] boolValue] ? @"Keyword fallback" : @"Keyword search";
        turn[@"note"] = r ? [NSString stringWithFormat:@"%lu local %@ · %@%@", (unsigned long)items.count,
            items.count == 1 ? @"match" : @"matches", method, [plan[@"private"] boolValue] ? @" · Private" : @""]
            : @"Local search failed.";
        [self render];
        if (complete) complete();
    });
}

- (void)refreshMatches {
    for (NSMutableDictionary *turn in _turns.reverseObjectEnumerator) {
        if (turn[@"plan"] == _plan) { [self find:turn completion:nil]; break; }
    }
}

- (void)fetchCatalogs:(NSMutableDictionary *)turn {
    NSDictionary *plan = turn[@"plan"];
    NSString *kind = plan[@"kind"];
    NSArray *kinds = [kind isEqual:@"any"] ? @[@"movie",@"series",@"book",@"music"] :
        [kind isEqual:@"screen"] ? @[@"movie",@"series"] : @[kind];
    NSMutableArray *groups = [NSMutableArray array];
    turn[@"groups"] = groups;
    for (NSString *k in kinds) {
        NSMutableDictionary *group = [@{@"text":[NSString stringWithFormat:@"Searching %@…",k]} mutableCopy];
        [groups addObject:group];
        NSDictionary *data = @{@"action":@"catalog", @"kind":k, @"plan":plan, @"local":_matches ?: @[]};
        [_lookups addOperationWithBlock:^{
            NSDictionary *r = AMCall(data);
            [NSOperationQueue.mainQueue addOperationWithBlock:^{
                NSArray *items = r[@"items"] ?: @[];
                group[@"text"] = r ? [NSString stringWithFormat:@"%@ · %lu results",r[@"source"],(unsigned long)items.count]
                    : [NSString stringWithFormat:@"%@ lookup unavailable",k.capitalizedString];
                group[@"items"] = items;
                if (self->_plan == plan) [self->_remote addObjectsFromArray:items];
                [self render];
            }];
        }];
    }
    [self render];
}

- (void)render {
    [_rows removeAllObjects];
    if (!_turns.count && _library.count) {
        [_rows addObject:@{@"text":@"Your library"}];
        [_rows addObjectsFromArray:_library];
    }
    for (NSDictionary *turn in _turns) {
        [_rows addObject:turn];
        if (turn[@"answer"]) [_rows addObject:@{@"answer":turn[@"answer"]}];
        if ([turn[@"collapsed"] boolValue]) continue;
        if (turn[@"note"]) [_rows addObject:@{@"text":turn[@"note"]}];
        if (turn[@"items"]) [_rows addObjectsFromArray:turn[@"items"]];
        for (NSDictionary *group in turn[@"groups"]) {
            [_rows addObject:group];
            if (group[@"items"]) [_rows addObjectsFromArray:group[@"items"]];
        }
    }
    _empty.hidden = _rows.count != 0;
    [_table reloadData];
}

- (NSInteger)numberOfRowsInTableView:(NSTableView *)table { return _rows.count; }
- (CGFloat)tableView:(NSTableView *)table heightOfRow:(NSInteger)row {
    NSDictionary *data = _rows[row];
    if (data[@"message"]) return 46;
    if (data[@"text"]) return 30;
    if (data[@"answer"]) {
        NSRect bounds = [data[@"answer"] boundingRectWithSize:NSMakeSize(MAX(520,table.bounds.size.width-100),CGFLOAT_MAX)
            options:NSStringDrawingUsesLineFragmentOrigin attributes:@{NSFontAttributeName:[NSFont systemFontOfSize:15]}];
        return ceil(bounds.size.height)+24;
    }
    return 58;
}
- (void)windowDidResize:(NSNotification *)note {
    [_table noteHeightOfRowsWithIndexesChanged:[NSIndexSet indexSetWithIndexesInRange:NSMakeRange(0,_rows.count)]];
}

- (NSView *)tableView:(NSTableView *)table viewForTableColumn:(NSTableColumn *)col row:(NSInteger)row {
    NSDictionary *data = _rows[row];
    if (data[@"message"]) {
        NSTextField *question = label(data[@"message"],17,NSFontWeightSemibold);
        question.toolTip = data[@"message"];
        if (!data[@"plan"]) return question;
        return stack(@[question,spacer(),[self button:[data[@"collapsed"] boolValue] ? @"Show Results" : @"Collapse"
            action:@selector(toggle:) data:data]],NO,10);
    }
    if (data[@"answer"]) {
        NSTextField *answer = [NSTextField wrappingLabelWithString:data[@"answer"]];
        answer.font = [NSFont systemFontOfSize:15];
        answer.selectable = YES;
        return answer;
    }
    if (data[@"text"]) {
        NSTextField *info = label(data[@"text"],12,NSFontWeightMedium);
        info.textColor = NSColor.secondaryLabelColor;
        return info;
    }
    NSDictionary *local = data[@"source"] ? data[@"local"] : data;
    NSString *kind = data[@"kind"];
    NSString *symbol = [kind isEqual:@"book"] ? @"book" : [kind isEqual:@"music"] ? @"music.note" :
        [kind isEqual:@"series"] ? @"tv" : kind ? @"film" : @"globe";
    NSImageView *image = [NSImageView imageViewWithImage:[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:kind]];
    image.contentTintColor = NSColor.controlAccentColor;
    [image.widthAnchor constraintEqualToConstant:28].active = YES;
    NSString *detail = data[@"detail"] ?: @"";
    if (data[@"uid"]) detail = [detail stringByAppendingString:@" · Saved"];
    if ([data[@"source"] isEqual:@"YouTube"]) detail = [detail stringByAppendingString:local ? @" · In your library" : @" · Title only"];
    NSTextField *title = label(data[@"title"],15,NSFontWeightMedium);
    title.toolTip = data[@"title"];
    NSTextField *sub = label(detail,12,NSFontWeightRegular);
    sub.textColor = NSColor.secondaryLabelColor;
    NSStackView *labels = stack(@[title,sub],YES,3);
    [labels setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    NSStackView *line = stack(@[image,labels,spacer()],NO,9);
    if ([local[@"kind"] isEqual:@"book"]) {
        if (local[@"pg"] || [local[@"detail"] isEqual:@"EPUB"])
            [line addArrangedSubview:[self button:@"Read EPUB" action:@selector(read:) data:local]];
    } else if (local[@"media"]) {
        if (!local[@"uid"]) [line addArrangedSubview:[self button:@"Save to aLLMedia" action:@selector(keep:) data:local]];
        BOOL music = [local[@"kind"] isEqual:@"music"];
        if (music) [line addArrangedSubview:[self button:@"Save a Copy…" action:@selector(exportAudio:) data:local]];
        [line addArrangedSubview:[self button:music ? @"Play" : @"Watch" action:@selector(playRow:) data:local]];
    } else if (data[@"pg"]) {
        [line addArrangedSubview:[self button:@"Download EPUB" action:@selector(keep:) data:data]];
    }
    if (data[@"watch"]) [line addArrangedSubview:[self button:@"Where to Watch" action:@selector(external:) data:data[@"watch"]]];
    if (data[@"url"]) [line addArrangedSubview:[self button:[data[@"source"] stringByAppendingString:@" ↗"]
        action:@selector(external:) data:data[@"url"]]];
    return line;
}

- (void)external:(AMButton *)sender {
    NSURL *url = [NSURL URLWithString:sender.payload];
    if ([url.scheme isEqual:@"https"] && [@[@"www.imdb.com",@"openlibrary.org",@"www.tvmaze.com",
         @"en.wikipedia.org",@"www.justwatch.com"] containsObject:url.host])
        [NSWorkspace.sharedWorkspace openURL:url];
}
- (void)toggle:(AMButton *)sender {
    NSMutableDictionary *turn = sender.payload;
    turn[@"collapsed"] = @(![turn[@"collapsed"] boolValue]);
    [self render];
}

- (void)read:(AMButton *)sender {
    NSDictionary *item = sender.payload;
    _status.stringValue = @"Opening EPUB…";
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSDictionary *book = [AMReader loadBook:item];
        dispatch_async(dispatch_get_main_queue(), ^{
            if (!book) { self->_status.stringValue = @"Choose an unencrypted text EPUB up to 32 MiB."; return; }
            self->_status.stringValue = @"";
            [self->_reader close];
            self->_reader = [[AMReader alloc] initWithBook:book];
            [self->_reader showWindow:nil];
        });
    });
}

- (void)keep:(AMButton *)sender {
    NSDictionary *item = sender.payload;
    BOOL book = item[@"pg"] != nil;
    _status.stringValue = book ? @"Downloading EPUB…" : @"Saving media…";
    sender.enabled = NO;
    NSDictionary *data = book ? @{@"action":@"download",@"pg":item[@"pg"],@"title":item[@"title"]} :
        @{@"action":@"save",@"media":item[@"media"]};
    request(data, ^(NSDictionary *saved){
        sender.enabled = YES;
        if (!saved) { self->_status.stringValue = @"Could not save this item."; return; }
        if (!book && [self->_playing[@"media"] isEqual:item[@"media"]]) self->_playing = saved;
        for (NSMutableDictionary *turn in self->_turns) {
            for (NSMutableDictionary *group in turn[@"groups"]) {
                NSMutableArray *updated = [NSMutableArray array];
                for (NSDictionary *row in group[@"items"]) {
                    if ((book && [row[@"pg"] isEqual:saved[@"pg"]]) || [row[@"local"][@"media"] isEqual:item[@"media"]]) {
                        NSMutableDictionary *replacement = [row mutableCopy];
                        replacement[@"local"] = saved;
                        [updated addObject:replacement];
                    } else [updated addObject:row];
                }
                group[@"items"] = updated;
            }
        }
        self->_status.stringValue = [saved[@"title"] stringByAppendingString:@" saved to aLLMedia."];
        [self loadLibrary:@{@"action":@"start"}];
        if (self->_plan) [self refreshMatches];
    });
}

- (void)exportAudio:(AMButton *)sender {
    NSDictionary *item = sender.payload;
    NSSavePanel *panel = [NSSavePanel savePanel];
    panel.message = @"Choose a new name. Existing files will not be overwritten.";
    NSString *name = [item[@"title"] componentsSeparatedByString:@" · "].lastObject;
    if (!item[@"uid"]) name = [name stringByAppendingPathExtension:[item[@"detail"] lowercaseString]];
    panel.nameFieldStringValue = name;
    [panel beginSheetModalForWindow:_window completionHandler:^(NSModalResponse result){
        if (result != NSModalResponseOK) return;
        request(@{@"action":@"export",@"media":item[@"media"],@"path":panel.URL.path}, ^(NSDictionary *r){
            self->_status.stringValue = r ? @"Copy saved." : @"Choose a new filename with the original extension.";
        });
    }];
}

- (void)record {
    AVPlayer *player = _playerView.player;
    if (!_playing[@"uid"] || player.currentItem.status != AVPlayerItemStatusReadyToPlay) return;
    double seconds = CMTimeGetSeconds(player.currentTime);
    if (!isfinite(seconds) || seconds < 0) return;
    if (seconds >= CMTimeGetSeconds(player.currentItem.duration)-0.1) seconds = 0;
    if (!AMCall(@{@"action":@"position",@"key":_playing[@"uid"],@"position":@{@"seconds":@(seconds)}}))
        _status.stringValue = @"Could not save playback position.";
}

- (void)stop:(id)sender {
    ++_selection;
    AVPlayer *player = _playerView.player;
    if (player) {
        [self record];
        [player pause];
        if (_observer) [player removeTimeObserver:_observer];
        [player.currentItem removeObserver:self forKeyPath:@"status"];
    }
    _observer = nil;
    _playerView.player = nil;
    _playing = nil;
    _now.hidden = YES;
}

- (void)playRow:(AMButton *)sender { [self play:sender.payload]; }

- (void)play:(NSDictionary *)item {
    [self stop:nil];
    NSUInteger ticket = _selection;
    request(@{@"action":@"play",@"media":item[@"media"]}, ^(NSDictionary *r){
        if (ticket != self->_selection) return;
        if (!r[@"path"]) { self->_status.stringValue = @"The local file is missing, changed or unsupported."; return; }
        NSURL *url = [NSURL fileURLWithPath:r[@"path"]];
        AVPlayer *player = [AVPlayer playerWithURL:url];
        self->_playing = item;
        self->_playingTitle.stringValue = item[@"title"];
        BOOL music = [item[@"kind"] isEqual:@"music"];
        self->_playerHeight.constant = music ? 48 : 240;
        self->_playerView.controlsStyle = music ? AVPlayerViewControlsStyleInline : AVPlayerViewControlsStyleFloating;
        self->_playerView.player = player;
        self->_now.hidden = NO;
        [player.currentItem addObserver:self forKeyPath:@"status" options:NSKeyValueObservingOptionInitial|NSKeyValueObservingOptionNew context:NULL];
    });
}

- (void)observeValueForKeyPath:(NSString *)path ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    dispatch_async(dispatch_get_main_queue(), ^{
        AVPlayer *player = self->_playerView.player;
        if (player.currentItem != object) return;
        if (player.currentItem.status == AVPlayerItemStatusFailed) {
            self->_status.stringValue = @"This file could not be played by macOS.";
            [self stop:nil];
            return;
        }
        if (player.currentItem.status != AVPlayerItemStatusReadyToPlay || self->_observer) return;
        NSString *uid = self->_playing[@"uid"];
        double pos = uid ? [AMPosition(uid)[@"seconds"] doubleValue] : 0;
        if (pos > 0 && pos < CMTimeGetSeconds(player.currentItem.duration))
            [player seekToTime:CMTimeMakeWithSeconds(pos,600) toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
        __weak AMApp *weakSelf = self;
        self->_observer = [player addPeriodicTimeObserverForInterval:CMTimeMake(5,1) queue:dispatch_get_main_queue()
            usingBlock:^(CMTime time){ [weakSelf record]; }];
        [player play];
    });
}

- (NSString *)control:(NSDictionary *)route {
    NSString *command = route[@"command"];
    BOOL music = [command isEqual:@"music"];
    AVPlayer *player = _playerView.player;
    if ([command isEqual:@"stop"]) { [self stop:nil]; return @"Playback stopped."; }
    if ([command isEqual:@"playing"] || [command isEqual:@"pause"]) {
        if (!player) return @"Nothing is playing.";
        if ([command isEqual:@"pause"]) { [player pause]; [self record]; }
        return [NSString stringWithFormat:@"%@ — %@",player.rate ? @"Playing" : @"Paused",_playing[@"title"]];
    }
    if (player && ([@[@"resume",@"continue",@"play"] containsObject:command] || (music && [_playing[@"kind"] isEqual:@"music"]))) {
        [player play];
        return [@"Resumed " stringByAppendingString:_playing[@"title"]];
    }
    NSMutableArray *choices = [NSMutableArray array];
    NSInteger current = -1;
    NSArray *source = _matches ?: _library;
    if (music && ![@[@"music",@"any"] containsObject:_plan[@"kind"] ?: @""]) source = _library;
    for (NSDictionary *item in source) {
        if ([item[@"kind"] isEqual:@"book"] || !item[@"media"] || (music && ![item[@"kind"] isEqual:@"music"])) continue;
        if ([item[@"media"] isEqual:_playing[@"media"]]) current = choices.count;
        [choices addObject:item];
    }
    NSInteger index = 0;
    if ([command isEqual:@"select"]) {
        index = [route[@"index"] integerValue];
        index = index < 0 ? (NSInteger)choices.count-1 : index-1;
    } else if ([command isEqual:@"next"] || [command isEqual:@"skip"]) index = current+1;
    else if ([command isEqual:@"previous"]) index = current-1;
    if (!choices.count) return @"No playable matches. Add a local audio or video file.";
    if (index < 0 || index >= (NSInteger)choices.count) return @"Choose a number among the playable local results.";
    [self play:choices[index]];
    return [@"Selected " stringByAppendingString:choices[index][@"title"]];
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app { return YES; }
- (void)windowWillClose:(NSNotification *)note { [self stop:nil]; [NSApp terminate:nil]; }
- (void)applicationWillTerminate:(NSNotification *)note {
    [self stop:nil];
    [_reader remember];
    [_lookups cancelAllOperations];
}
@end

void am_run(const uint8_t *icon, size_t size) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSImage *image = [[NSImage alloc] initWithData:[NSData dataWithBytes:icon length:size]];
        if (image) app.applicationIconImage = image;
        __attribute__((objc_precise_lifetime)) AMApp *delegate = [AMApp new];
        app.delegate = delegate;
        [app run];
    }
}
