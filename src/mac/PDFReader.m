#import "Native.h"
#import <PDFKit/PDFKit.h>

// Keep document actions inside the open book.
@interface AMPDFView : PDFView
@end
@implementation AMPDFView
- (void)performAction:(PDFAction *)action {
    if ([action isKindOfClass:PDFActionGoTo.class]) {
        PDFDestination *destination = ((PDFActionGoTo *)action).destination;
        if (destination.page.document == self.document) [self goToDestination:destination];
    }
}
@end

static void consumePDF(const uint8_t *bytes, size_t length, const char *key, void *ctx) {
    NSMutableDictionary *book = (__bridge NSMutableDictionary *)ctx;
    NSData *data = [NSData dataWithBytes:bytes length:length];
    PDFDocument *document = [[PDFDocument alloc] initWithData:data];
    if (document.isLocked || !document.pageCount || ![document pageAtIndex:0]) return;
    book[@"document"] = document;
    book[@"key"] = [NSString stringWithUTF8String:key];
}

@implementation AMPDFReader {
    PDFView *_view;
    NSString *_key;
    NSTextField *_page;
    NSButton *_previous, *_next;
}

+ (NSDictionary *)loadBook:(NSDictionary *)item {
    NSString *identifier = item[@"media"];
    if (!identifier.length) return nil;
    NSMutableDictionary *book = [@{@"title":item[@"title"]} mutableCopy];
    am_read(identifier.UTF8String,false,true,consumePDF,(__bridge void *)book);
    return book[@"document"] ? book : nil;
}

- (instancetype)initWithBook:(NSDictionary *)book {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,760,740)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    if (!(self = [super initWithWindow:window])) return nil;
    window.title = book[@"title"];
    window.delegate = self;
    window.releasedWhenClosed = NO;
    window.contentMinSize = NSMakeSize(520,360);
    [window center];
    _key = book[@"key"];
    _view = [[AMPDFView alloc] initWithFrame:window.contentView.bounds];
    _view.acceptsDraggedFiles = NO;
    _view.displayMode = kPDFDisplaySinglePage;
    _view.document = book[@"document"];
    _view.autoScales = YES;
    _previous = [NSButton buttonWithTitle:@"← Prev" target:_view action:@selector(goToPreviousPage:)];
    _next = [NSButton buttonWithTitle:@"Next →" target:_view action:@selector(goToNextPage:)];
    _page = [NSTextField textFieldWithString:@"1"];
    _page.accessibilityLabel = @"Page number";
    _page.target = self;
    _page.action = @selector(jump:);
    NSUInteger count = _view.document.pageCount;
    NSTextField *total = [NSTextField labelWithString:[NSString stringWithFormat:@"of %lu",(unsigned long)count]];
    NSStackView *bar = [NSStackView stackViewWithViews:@[_previous,_page,total,_next,
        [NSButton buttonWithTitle:@"−" target:_view action:@selector(zoomOut:)],
        [NSButton buttonWithTitle:@"+" target:_view action:@selector(zoomIn:)],
        [NSButton buttonWithTitle:@"Fit" target:self action:@selector(fit:)]]];
    NSView *content = window.contentView;
    bar.translatesAutoresizingMaskIntoConstraints = _view.translatesAutoresizingMaskIntoConstraints = NO;
    [content addSubview:bar];
    [content addSubview:_view];
    [NSLayoutConstraint activateConstraints:@[
        [_page.widthAnchor constraintEqualToConstant:68],
        [bar.centerXAnchor constraintEqualToAnchor:content.centerXAnchor],
        [bar.topAnchor constraintEqualToAnchor:content.topAnchor constant:10],
        [_view.topAnchor constraintEqualToAnchor:bar.bottomAnchor constant:10],
        [_view.leadingAnchor constraintEqualToAnchor:content.leadingAnchor],
        [_view.trailingAnchor constraintEqualToAnchor:content.trailingAnchor],
        [_view.bottomAnchor constraintEqualToAnchor:content.bottomAnchor]
    ]];
    [content layoutSubtreeIfNeeded];
    NSUInteger index = [AMPosition(_key)[@"page"] unsignedIntegerValue];
    if (index && index < count) [self goToIndex:index];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(updatePage:)
        name:PDFViewPageChangedNotification object:_view];
    [self updatePage:nil];
    return self;
}

- (void)fit:(id)sender { _view.autoScales = YES; }
- (void)goToIndex:(NSUInteger)index {
    PDFPage *page = [_view.document pageAtIndex:index];
    if (page) [_view goToPage:page];
}
- (void)jump:(id)sender {
    NSInteger number = _page.integerValue;
    if (number > 0 && (NSUInteger)number <= _view.document.pageCount)
        [self goToIndex:number-1];
    [self updatePage:nil];
    [self.window makeFirstResponder:_view];
}
- (void)updatePage:(NSNotification *)note {
    if (!_view.currentPage) return;
    _page.integerValue = [_view.document indexForPage:_view.currentPage]+1;
    _previous.enabled = _view.canGoToPreviousPage;
    _next.enabled = _view.canGoToNextPage;
}
- (void)remember {
    if (!_view.currentPage) return;
    NSUInteger index = [_view.document indexForPage:_view.currentPage];
    if (index < _view.document.pageCount)
        AMCall(@{@"action":@"position",@"key":_key,@"position":@{@"page":@(index)}});
}
- (void)windowWillClose:(NSNotification *)note { [self remember]; }
@end
