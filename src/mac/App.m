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

static void presentWindow(id window) {
#ifdef ALLMEDIA_E2E
    // Exercise real layouts without ordering a window onto the desktop.
    [[window contentView] layoutSubtreeIfNeeded];
#else
    [window makeKeyAndOrderFront:nil];
#endif
}

@interface AMButton : NSButton
@property(nonatomic,strong) id payload;
@end
@implementation AMButton
@end

@interface AMModelList : NSView
@end
@implementation AMModelList
- (BOOL)isFlipped { return YES; }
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

@interface AMSearchTab : NSObject
@property(nonatomic,strong) NSMutableArray *turns, *remote;
@property(nonatomic,strong) NSArray *matches;
@property(nonatomic,strong) NSDictionary *plan;
@property(nonatomic,strong) NSOperationQueue *lookups;
@property(nonatomic,copy) NSString *draft;
@property(nonatomic) NSPoint origin;
- (void)beginSearch:(NSDictionary *)plan;
- (void)restoreTurns:(NSArray *)turns;
- (NSDictionary *)replyContextWithLibrary:(NSArray *)library;
@end
@implementation AMSearchTab
- (instancetype)init {
    if ((self = [super init])) {
        _turns = [NSMutableArray array];
        _remote = [NSMutableArray array];
        _lookups = [NSOperationQueue new];
        _lookups.maxConcurrentOperationCount = 4;
    }
    return self;
}
- (void)beginSearch:(NSDictionary *)plan {
    self.plan = plan;
    self.matches = @[];
    [_remote removeAllObjects];
    [_lookups cancelAllOperations];
    for (NSMutableDictionary *past in _turns) {
        if (past[@"plan"]) past[@"collapsed"] = @YES;
    }
}
- (void)restoreTurns:(NSArray *)turns {
    [_turns addObjectsFromArray:turns];
    for (NSDictionary *turn in turns.reverseObjectEnumerator) {
        if (!turn[@"plan"]) continue;
        self.plan = turn[@"plan"];
        self.matches = turn[@"items"];
        break;
    }
}
- (NSDictionary *)replyContextWithLibrary:(NSArray *)library {
    NSMutableArray *results = [NSMutableArray array], *recent = [NSMutableArray array];
    for (NSDictionary *row in [(_matches ?: library) arrayByAddingObjectsFromArray:_remote]) {
        if (results.count == 6) break;
        [results addObject:@{@"title":row[@"title"],@"detail":row[@"detail"] ?: @""}];
    }
    // The last turn is the question being answered.
    NSUInteger end = _turns.count ? _turns.count - 1 : 0;
    for (NSUInteger i = end - MIN(end, 3); i < end; i++) {
        NSDictionary *row = _turns[i];
        [recent addObject:@[row[@"message"],row[@"answer"] ?: @""]];
    }
    return @{@"results":results,@"recent":recent};
}
@end

#import "Chats.h"
#import "ResultRow.h"
#import "SearchReply.h"
#import "Modules.h"
#import "Connections.h"
@interface AMApp : NSObject <NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate, NSTabViewDelegate, NSWindowDelegate, NSTextFieldDelegate>
@end

@implementation AMApp {
    AMWindow *_window;
    NSPanel *_settings;
    NSButton *_torrentStop, *_torrentReveal;
    NSProgressIndicator *_torrentBar;
    NSTextField *_torrentState;
    NSTimer *_torrentTimer;
    NSString *_torrentFolder;
    BOOL _torrentBusy;
    NSView *_chatPane, *_torrentPage;
    NSTabView *_settingsTabs;
    AMConnection *_plexConnection, *_assistantConnection;
    NSScrollView *_modelList;
    NSInteger _modelFilter;
    NSDictionary *_modelState;
    NSString *_modelTask;
    NSDictionary *_download;
    NSTimer *_progressTimer;
    NSProgressIndicator *_progressBar;
    NSTextField *_progressText;
    NSTableView *_table, *_chat;
    NSMutableArray *_messages;
    NSStackView *_empty, *_now;
    NSTextField *_editor, *_status, *_model, *_playingTitle;
    NSButton *_private;
    AVPlayerView *_playerView;
    NSLayoutConstraint *_playerHeight;
    id _observer;
    NSDictionary *_playing;
    NSArray *_library;
    NSMutableArray *_rows;
    NSMutableArray<AMSearchTab *> *_tabs;
    AMSearchTab *_tab;
    NSSegmentedControl *_strip;
    NSWindowController<AMBookReader> *_reader;
    NSUInteger _selection, _load;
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

- (AMButton *)playButton:(NSDictionary *)item {
    NSString *action = item[@"track"] || item[@"plexPlan"] || [item[@"kind"] isEqual:@"music"] ? @"Play" : @"Watch";
    AMButton *button = [self button:@"" action:@selector(playRow:) data:item];
    button.image = [NSImage imageWithSystemSymbolName:@"play.circle.fill" accessibilityDescription:action];
    button.imagePosition = NSImageOnly;
    button.bordered = NO;
    button.imageScaling = NSImageScaleProportionallyUpOrDown;
    button.contentTintColor = NSColor.controlAccentColor;
    button.toolTip = [NSString stringWithFormat:@"%@ “%@”",action,item[@"title"]];
    [button setAccessibilityLabel:button.toolTip];
    [button.widthAnchor constraintEqualToConstant:32].active = YES;
    [button.heightAnchor constraintEqualToConstant:32].active = YES;
    return button;
}

- (NSButton *)sendButton {
    NSButton *send = [self button:@"" action:@selector(send:) data:nil];
    send.image = [NSImage imageWithSystemSymbolName:@"arrow.up" accessibilityDescription:@"Send"];
    send.imagePosition = NSImageOnly;
    send.controlSize = NSControlSizeLarge;
    send.bezelColor = NSColor.controlAccentColor;
    send.contentTintColor = NSColor.whiteColor;
    send.toolTip = @"Send (Return)";
    [send setAccessibilityLabel:@"Send"];
    [send.widthAnchor constraintEqualToConstant:40].active = YES;
    return send;
}

- (NSButton *)settingsButton {
    NSButton *gear = [self button:@"" action:@selector(settings:) data:nil];
    gear.image = [NSImage imageWithSystemSymbolName:@"gearshape" accessibilityDescription:@"Settings"];
    gear.imagePosition = NSImageOnly;
    gear.bordered = NO;
    gear.toolTip = @"Settings (⌘,)";
    [gear setAccessibilityLabel:@"Settings"];
    [gear.widthAnchor constraintEqualToConstant:28].active = YES;
    [gear.heightAnchor constraintEqualToConstant:24].active = YES;
    return gear;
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
    [library addItemWithTitle:@"New Tab" action:@selector(newTab:) keyEquivalent:@"t"].target = self;
    [library addItemWithTitle:@"Next Tab" action:@selector(cycleTab:) keyEquivalent:@"]"].target = self;
    [library addItemWithTitle:@"Previous Tab" action:@selector(cycleTab:) keyEquivalent:@"["].target = self;
    [library addItemWithTitle:@"New Chat" action:@selector(newTab:) keyEquivalent:@"n"].target = self;
    [library addItemWithTitle:@"Clear Current Chat" action:@selector(reset:) keyEquivalent:@""].target = self;
    [library addItemWithTitle:@"Add Files or Folders…" action:@selector(choose:) keyEquivalent:@"o"].target = self;
    [library addItemWithTitle:@"Torrents" action:@selector(showTorrents:) keyEquivalent:@""].target = self;
    for (NSString *kind in @[@"book",@"movie",@"music",@"series"]) {
        NSMenuItem *item = [library addItemWithTitle:[NSString stringWithFormat:@"Add %@ Folder…",kind.capitalizedString]
            action:@selector(choose:) keyEquivalent:@""];
        item.representedObject = kind;
        item.target = self;
    }
    [library addItemWithTitle:@"Close Tab or Window" action:@selector(closeTab:) keyEquivalent:@"w"].target = self;
    [edit addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    [edit addItemWithTitle:@"Search" action:@selector(focus:) keyEquivalent:@"f"].target = self;
    NSApp.mainMenu = bar;
}

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    [self buildWindowWithChats:readChats()];
    [_window center];
    presentWindow(_window);
    [self updateTabs];
    [self render];
    [_table scrollPoint:_tab.origin];
#ifndef ALLMEDIA_E2E
    [NSApp activateIgnoringOtherApps:YES];
#endif
    [self focus:nil];
    [self loadLibrary:@{@"action":@"start"}];
    [self updateModels:@{@"action":@"restoreModel"} message:@"Keyword search ready · Checking local model…"];
}

- (void)buildWindowWithChats:(NSDictionary *)state {
    _tabs = [NSMutableArray array];
    _tab = restoreChats(state,_tabs);
    if (!_tab) { _tab = [AMSearchTab new]; [_tabs addObject:_tab]; }
    _rows = [NSMutableArray array];
    _messages = [NSMutableArray array];
    _library = @[];
    [self menus];
    _window = [[AMWindow alloc] initWithContentRect:NSMakeRect(0,0,940,690)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    _window.title = @"aLLMedia";
    _window.delegate = self;
    _window.releasedWhenClosed = NO;
    _window.contentMinSize = NSMakeSize(860,520);
    [_window setFrameAutosaveName:@"aLLMedia.Main"];
    [_window registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
    __weak AMApp *weakSelf = self;
    _window.addFiles = ^(NSArray *paths) { [weakSelf add:paths kind:@"any"]; };
    NSView *root = _window.contentView;

    _model = label(@"Checking local model…",12,NSFontWeightMedium);
    _model.textColor = NSColor.secondaryLabelColor;
    [_model setContentCompressionResistancePriority:750 forOrientation:NSLayoutConstraintOrientationHorizontal];

    NSScrollView *tabs = [NSScrollView new];
    tabs.drawsBackground = NO;
    tabs.translatesAutoresizingMaskIntoConstraints = NO;
    _strip = [NSSegmentedControl new];
    _strip.target = self;
    _strip.action = @selector(selectTab:);
    _strip.segmentStyle = NSSegmentStyleRounded;
    _strip.controlSize = NSControlSizeLarge;
    [_strip setAccessibilityLabel:@"Tabs"];
    tabs.documentView = _strip;
    NSButton *plus = [self button:@"+ New Chat" action:@selector(newTab:) data:nil];
    NSButton *close = [self button:@"×" action:@selector(closeTab:) data:nil];
    plus.toolTip = @"New Chat (⌘T)";
    close.toolTip = @"Close Current Tab (⌘W)";
    [plus setAccessibilityLabel:@"New Chat"];
    [close setAccessibilityLabel:@"Close Current Tab"];
    NSStackView *tabBar = stack(@[tabs,close,plus,
        [self button:@"Add Files…" action:@selector(choose:) data:nil]],NO,8);
    [tabs.heightAnchor constraintEqualToConstant:36].active = YES;
    [tabs.widthAnchor constraintGreaterThanOrEqualToConstant:160].active = YES;
    [tabs setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];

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
    [_table setAccessibilityLabel:@"Results"];
    NSScrollView *conversation = [NSScrollView new];
    conversation.translatesAutoresizingMaskIntoConstraints = NO;
    conversation.hasVerticalScroller = YES;
    _chat = [NSTableView new];
    _chat.headerView = nil;
    _chat.style = NSTableViewStyleInset;
    _chat.selectionHighlightStyle = NSTableViewSelectionHighlightStyleNone;
    [_chat setAccessibilityLabel:@"Conversation"];
    [_chat addTableColumn:[[NSTableColumn alloc] initWithIdentifier:@"chat"]];
    _chat.columnAutoresizingStyle = NSTableViewUniformColumnAutoresizingStyle;
    _chat.dataSource = self;
    _chat.delegate = self;
    conversation.documentView = _chat;

    NSImageView *icon = [NSImageView imageViewWithImage:NSApp.applicationIconImage];
    [icon.widthAnchor constraintEqualToConstant:78].active = YES;
    [icon.heightAnchor constraintEqualToConstant:78].active = YES;
    NSTextField *hint = label(@"Drop files here or search in the chat.",14,NSFontWeightRegular);
    NSTextField *heading = label(@"Your results will appear here",21,NSFontWeightSemibold);
    hint.textColor = NSColor.secondaryLabelColor;
    _empty = stack(@[icon,heading,hint],YES,12);
    _empty.alignment = NSLayoutAttributeCenterX;
    for (NSTextField *field in @[heading,hint]) {
        field.alignment = NSTextAlignmentCenter;
        [field.widthAnchor constraintEqualToAnchor:_empty.widthAnchor].active = YES;
    }
    [_empty.widthAnchor constraintEqualToConstant:360].active = YES;

    _editor = [NSTextField new];
    _editor.placeholderString = @"Search or ask a question";
    _editor.bezelStyle = NSTextFieldRoundedBezel;
    _editor.controlSize = NSControlSizeLarge;
    _editor.font = [NSFont systemFontOfSize:16];
    _editor.usesSingleLineMode = YES;
    _editor.target = self;
    _editor.delegate = self;
    _editor.stringValue = _tab.draft ?: @"";
    _editor.action = @selector(send:);
    _editor.cell.sendsActionOnEndEditing = NO;
    [_editor setAccessibilityLabel:@"Search library"];
    [_editor setContentHuggingPriority:100 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [_editor setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    NSStackView *composer = stack(@[_editor,[self sendButton]],NO,10);
    [self localOnlyButton].state = savedLocalOnly(state) ? NSControlStateValueOn : NSControlStateValueOff;
    _status = label(@"",12,NSFontWeightRegular);
    _status.textColor = NSColor.secondaryLabelColor;
    NSDateFormatter *formatter = [NSDateFormatter new];
    formatter.locale = [NSLocale localeWithLocaleIdentifier:@"en_US_POSIX"];
    formatter.timeZone = [NSTimeZone timeZoneForSecondsFromGMT:0];
    formatter.dateFormat = @"'Built' yyyy-MM-dd HH:mm 'UTC'";
    NSDate *built = [NSDate dateWithTimeIntervalSince1970:AM_BUILD_EPOCH];
    NSTextField *build = label([formatter stringFromDate:built],11,NSFontWeightRegular);
    build.identifier = @"BuildDate";
    build.textColor = NSColor.secondaryLabelColor;
    [build setContentCompressionResistancePriority:NSLayoutPriorityDefaultHigh
                                    forOrientation:NSLayoutConstraintOrientationHorizontal];
    NSStackView *footer = stack(@[_status,spacer(),build,_model,[self settingsButton]],NO,10);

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
    NSStackView *bottom = stack(@[_now,footer],YES,8);
    [footer.widthAnchor constraintEqualToAnchor:bottom.widthAnchor].active = YES;
    NSBox *divider = [NSBox new];
    divider.boxType = NSBoxSeparator;
    divider.translatesAutoresizingMaskIntoConstraints = NO;
    _chatPane = [NSView new];
    _chatPane.translatesAutoresizingMaskIntoConstraints = NO;
    for (NSView *v in @[tabBar,_chatPane,bottom]) [root addSubview:v];
    for (NSView *v in @[scroll,_empty,divider,conversation,composer]) [_chatPane addSubview:v];
    [NSLayoutConstraint activateConstraints:@[
        [tabBar.topAnchor constraintEqualToAnchor:root.topAnchor constant:10],
        [tabBar.leadingAnchor constraintEqualToAnchor:root.leadingAnchor constant:20],
        [tabBar.trailingAnchor constraintEqualToAnchor:root.trailingAnchor constant:-20],
        [_chatPane.topAnchor constraintEqualToAnchor:tabBar.bottomAnchor constant:6],
        [_chatPane.bottomAnchor constraintEqualToAnchor:bottom.topAnchor constant:-14],
        [_chatPane.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [_chatPane.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [scroll.topAnchor constraintEqualToAnchor:_chatPane.topAnchor],
        [scroll.bottomAnchor constraintEqualToAnchor:_chatPane.bottomAnchor],
        [scroll.leadingAnchor constraintEqualToAnchor:_chatPane.leadingAnchor],
        [divider.leadingAnchor constraintEqualToAnchor:scroll.trailingAnchor],
        [divider.widthAnchor constraintEqualToConstant:1],
        [divider.topAnchor constraintEqualToAnchor:scroll.topAnchor],
        [divider.bottomAnchor constraintEqualToAnchor:scroll.bottomAnchor],
        [conversation.leadingAnchor constraintEqualToAnchor:divider.trailingAnchor],
        [conversation.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [conversation.widthAnchor constraintEqualToAnchor:root.widthAnchor multiplier:0.4],
        [conversation.topAnchor constraintEqualToAnchor:scroll.topAnchor],
        [conversation.bottomAnchor constraintEqualToAnchor:composer.topAnchor constant:-10],
        [composer.leadingAnchor constraintEqualToAnchor:conversation.leadingAnchor constant:12],
        [composer.trailingAnchor constraintEqualToAnchor:tabBar.trailingAnchor],
        [composer.bottomAnchor constraintEqualToAnchor:scroll.bottomAnchor],
        [_empty.centerXAnchor constraintEqualToAnchor:scroll.centerXAnchor],
        [_empty.centerYAnchor constraintEqualToAnchor:scroll.centerYAnchor],
        [bottom.leadingAnchor constraintEqualToAnchor:tabBar.leadingAnchor],
        [bottom.trailingAnchor constraintEqualToAnchor:tabBar.trailingAnchor],
        [bottom.bottomAnchor constraintEqualToAnchor:root.bottomAnchor constant:-12]
    ]];
}

- (void)settings:(id)sender {
    if (!_settings) {
        _settings = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,660,540)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
        _settings.title = @"Settings";
        _settings.releasedWhenClosed = NO;
        [_settings center];
    }
    [self renderSettings];
    if ([_settingsTabs.selectedTabViewItem.identifier isEqual:@"Plex"])
        [_plexConnection verifyPlex:_private.state == NSControlStateValueOn];
    presentWindow(_settings);
}

- (void)updateModels:(NSDictionary *)data message:(NSString *)message {
    if (_modelTask) return;
    _modelTask = message;
    if ([data[@"action"] isEqual:@"downloadModel"]) {
        _download = data;
        _progressTimer = [NSTimer timerWithTimeInterval:0.4 target:self selector:@selector(refreshProgress:)
            userInfo:nil repeats:YES];
        [NSRunLoop.mainRunLoop addTimer:_progressTimer forMode:NSRunLoopCommonModes];
    }
    [self renderSettings];
    request(data, ^(NSDictionary *state) {
        [self->_progressTimer invalidate];
        self->_progressTimer = nil;
        self->_download = nil;
        self->_modelTask = nil;
        self->_modelState = state ?: @{@"error":@"Unable to read model settings. Close and reopen the app."};
        self->_model.stringValue = [state[@"active"] isEqual:@"off"] ? @"Keyword search" :
            state[@"name"] ? [@"Local model · " stringByAppendingString:state[@"name"]] : @"Model unavailable";
        [self renderSettings];
    });
}

- (void)showProgress:(NSDictionary *)progress {
    double total = [progress[@"total"] doubleValue];
    if (!_download || total <= 0) return;
    double received = MIN(total, MAX(0, [progress[@"received"] doubleValue]));
    // The part file disappears after verification and before activation.
    double fraction = MAX(_progressBar.doubleValue, received / total);
    _progressBar.doubleValue = fraction;
    NSString *name = _download[@"name"];
    if (fraction >= 1) {
        _modelTask = [NSString stringWithFormat:@"Verifying %@…", name];
    } else {
        _modelTask = [NSString stringWithFormat:@"Downloading %@  ·  %d%%  ·  %.1f / %.1f MB",
            name, (int)(fraction * 100), fraction * total / 1e6, total / 1e6];
    }
    _progressText.stringValue = _modelTask;
    _model.stringValue = fraction >= 1 ? _modelTask :
        [NSString stringWithFormat:@"%@ · %d%%",name,(int)(fraction * 100)];
}

- (void)refreshProgress:(NSTimer *)timer {
    if (timer != _progressTimer || !_download) return;
    [self showProgress:AMCall(@{@"action":@"modelProgress",@"id":_download[@"id"]})];
}

- (void)modelAction:(AMButton *)sender {
    NSDictionary *data = sender.payload;
    NSString *message = @"Updating local model…";
    if ([data[@"action"] isEqual:@"downloadModel"])
        message = [NSString stringWithFormat:@"Preparing download for %@…",data[@"name"]];
    [self updateModels:data message:message];
}

- (void)filterModels:(NSSegmentedControl *)sender {
    _modelFilter = sender.selectedSegment;
    _modelList = nil;
    [self renderSettings];
}

- (NSButton *)localOnlyButton {
    if (!_private) _private = [NSButton checkboxWithTitle:@"Local only" target:self action:@selector(changePrivacy:)];
    return _private;
}

- (void)changePrivacy:(NSButton *)sender {
    if (sender.state == NSControlStateValueOn)
        for (AMSearchTab *tab in _tabs) [tab.lookups cancelAllOperations];
    [self saveChats];
}

#include "Torrents.h"

- (void)toggleModule:(NSSwitch *)sender {
    NSString *name = sender.identifier;
    [moduleDefaults() setBool:sender.state != NSControlStateValueOn forKey:moduleKey(name)];
    if ([name isEqual:@"Plex"]) [_plexConnection refresh];
    if ([name isEqual:@"Music Assistant"]) [_assistantConnection refresh];
}

- (void)setupSettingsTabs {
    _settingsTabs = [[NSTabView alloc] initWithFrame:_settings.contentView.bounds];
    _settingsTabs.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [_settings.contentView addSubview:_settingsTabs];
    _plexConnection = [[AMConnection alloc] initWithName:@"Plex"];
    _assistantConnection = [[AMConnection alloc] initWithName:@"Music Assistant"];
    [self populateSettingsTabs];
    [_settingsTabs selectTabViewItemAtIndex:0];
    _settingsTabs.delegate = self;
}

- (void)populateSettingsTabs {
    for (NSString *name in @[@"Models", @"Search", @"Modules", @"Plex", @"Music Assistant"]) {
        NSTabViewItem *item = [[NSTabViewItem alloc] initWithIdentifier:name];
        item.label = name;
        item.view = [[NSView alloc] initWithFrame:_settingsTabs.contentRect];
        [_settingsTabs addTabViewItem:item];
        if ([name isEqual:@"Models"]) continue;
        if ([name isEqual:@"Modules"]) {
            setupModules(item.view,self);
            continue;
        }
        if ([name isEqual:@"Search"]) {
            NSTextField *detail = [NSTextField wrappingLabelWithString:
                @"Search only files on this Mac in every chat. New searches skip online catalogs, Plex and Music Assistant."];
            NSStackView *page = stack(@[[self localOnlyButton],detail],YES,8);
            [item.view addSubview:page];
            [NSLayoutConstraint activateConstraints:@[
                [page.topAnchor constraintEqualToAnchor:item.view.topAnchor constant:24],
                [page.leadingAnchor constraintEqualToAnchor:item.view.leadingAnchor constant:24],
                [page.trailingAnchor constraintEqualToAnchor:item.view.trailingAnchor constant:-24],
                [detail.widthAnchor constraintEqualToAnchor:page.widthAnchor]
            ]];
            continue;
        }
        NSStackView *page = [name isEqual:@"Plex"] ? _plexConnection.view : _assistantConnection.view;
        [item.view addSubview:page];
        [NSLayoutConstraint activateConstraints:@[
            [page.topAnchor constraintEqualToAnchor:item.view.topAnchor constant:24],
            [page.leadingAnchor constraintEqualToAnchor:item.view.leadingAnchor constant:24],
            [page.trailingAnchor constraintEqualToAnchor:item.view.trailingAnchor constant:-24]
        ]];
    }
}

- (void)tabView:(NSTabView *)tabs didSelectTabViewItem:(NSTabViewItem *)item {
    if ([item.identifier isEqual:@"Plex"])
        [_plexConnection verifyPlex:_private.state == NSControlStateValueOn];
}

- (void)renderSettings {
    if (!_settings) return;
    if (!_settingsTabs) [self setupSettingsTabs];
    NSPoint offset = _modelList ? _modelList.contentView.bounds.origin : NSZeroPoint;
    NSView *body = [[NSView alloc] initWithFrame:_settingsTabs.contentRect];
    [_settingsTabs tabViewItemAtIndex:0].view = body;
    BOOL enabled = [_modelState[@"enabled"] boolValue];
    NSString *current = _modelState[@"active"];
    NSTextField *subtitle = label(@"Text only  ·  8,192-token context  ·  Runs on this Mac",13,NSFontWeightRegular);
    subtitle.textColor = NSColor.secondaryLabelColor;
    NSSegmentedControl *filters = [NSSegmentedControl segmentedControlWithLabels:@[@"All",@"Installed",@"Available"]
        trackingMode:NSSegmentSwitchTrackingSelectOne target:self action:@selector(filterModels:)];
    filters.selectedSegment = _modelFilter;
    [filters setAccessibilityLabel:@"Filter local models"];
    NSStackView *top = stack(@[label(@"Local models",21,NSFontWeightSemibold),spacer(),filters],NO,12);
    NSStackView *headingStack = stack(@[top,subtitle],YES,8);
    [top.widthAnchor constraintEqualToAnchor:headingStack.widthAnchor].active = YES;
    [body addSubview:headingStack];
    NSScrollView *list = [NSScrollView new];
    _modelList = list;
    list.translatesAutoresizingMaskIntoConstraints = NO;
    list.drawsBackground = NO;
    list.hasVerticalScroller = YES;
    [body addSubview:list];
    AMModelList *document = [AMModelList new];
    list.documentView = document;
    NSStackView *column = stack(@[],YES,10);
    [document addSubview:column];
    [NSLayoutConstraint activateConstraints:@[
        [headingStack.topAnchor constraintEqualToAnchor:body.topAnchor constant:20],
        [headingStack.leadingAnchor constraintEqualToAnchor:body.leadingAnchor constant:24],
        [headingStack.trailingAnchor constraintEqualToAnchor:body.trailingAnchor constant:-24],
        [list.topAnchor constraintEqualToAnchor:headingStack.bottomAnchor constant:12],
        [list.leadingAnchor constraintEqualToAnchor:headingStack.leadingAnchor],
        [list.trailingAnchor constraintEqualToAnchor:headingStack.trailingAnchor],
        [column.topAnchor constraintEqualToAnchor:document.topAnchor],
        [column.leadingAnchor constraintEqualToAnchor:document.leadingAnchor],
        [column.trailingAnchor constraintEqualToAnchor:document.trailingAnchor constant:-14]
    ]];
    NSArray *options = [@[@{@"id":@"off",@"name":@"Keyword search",@"installed":@YES,
        @"detail":@"Search by title or artist without a language model."}]
        arrayByAddingObjectsFromArray:_modelState[@"models"] ?: @[]];
    for (NSDictionary *option in options) {
        NSString *key = option[@"id"], *name = option[@"name"];
        BOOL active = [key isEqual:current], installed = [option[@"installed"] boolValue];
        if ((_modelFilter == 1 && !installed) || (_modelFilter == 2 && installed)) continue;
        NSBox *line = [NSBox new];
        line.boxType = NSBoxSeparator;
        [column addArrangedSubview:line];
        [line.widthAnchor constraintEqualToAnchor:column.widthAnchor].active = YES;
        NSInteger mb = [option[@"mb"] integerValue];
        NSString *size = mb >= 1000 ? [NSString stringWithFormat:@"%.2f GB",mb / 1000.0] :
            [NSString stringWithFormat:@"%ld MB",(long)mb];
        NSString *title = option[@"released"] ? [NSString stringWithFormat:@"%@  ·  %@  ·  Released %@",
            name,size,option[@"released"]] : name;
        NSTextField *heading = label(title,13,NSFontWeightSemibold);
        NSTextField *detail = label(option[@"detail"],12,NSFontWeightRegular);
        detail.textColor = NSColor.secondaryLabelColor;
        NSStackView *info = resultLabels(heading,detail);
        NSStackView *row = stack(@[info],NO,6);
        if (active) {
            NSTextField *badge = label(@"✓ Active",13,NSFontWeightMedium);
            badge.textColor = NSColor.controlAccentColor;
            [badge setContentHuggingPriority:800 forOrientation:NSLayoutConstraintOrientationHorizontal];
            [badge setContentCompressionResistancePriority:800 forOrientation:NSLayoutConstraintOrientationHorizontal];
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
    if (!column.arrangedSubviews.count) {
        [column addArrangedSubview:label(_modelTask ?: (_modelState[@"error"] ?: @"All models are installed."),13,NSFontWeightRegular)];
    }
    NSString *note = _modelTask ?: _modelState[@"error"] ?: (enabled ?
        @"Models download from Hugging Face. First use may also fetch llama.cpp from GitHub." :
        @"Local models require Apple silicon and keyword-only mode turned off.");
    NSTextField *footer = [NSTextField wrappingLabelWithString:note];
    _progressText = footer;
    footer.font = [NSFont systemFontOfSize:12];
    footer.textColor = _modelState[@"error"] && !_modelTask ? NSColor.systemRedColor : NSColor.secondaryLabelColor;
    footer.translatesAutoresizingMaskIntoConstraints = NO;
    [body addSubview:footer];
    NSView *belowList = footer;
    if (_download) {
        if (!_progressBar) {
            _progressBar = [NSProgressIndicator new];
            _progressBar.indeterminate = NO;
            _progressBar.minValue = 0;
            _progressBar.maxValue = 1;
            _progressBar.translatesAutoresizingMaskIntoConstraints = NO;
            [_progressBar setAccessibilityLabel:@"Model download progress"];
        }
        [body addSubview:_progressBar];
        [NSLayoutConstraint activateConstraints:@[
            [_progressBar.leadingAnchor constraintEqualToAnchor:list.leadingAnchor],
            [_progressBar.trailingAnchor constraintEqualToAnchor:list.trailingAnchor],
            [_progressBar.bottomAnchor constraintEqualToAnchor:footer.topAnchor constant:-6]
        ]];
        belowList = _progressBar;
    } else {
        _progressBar = nil;
    }
    [NSLayoutConstraint activateConstraints:@[
        [footer.leadingAnchor constraintEqualToAnchor:list.leadingAnchor],
        [footer.trailingAnchor constraintEqualToAnchor:list.trailingAnchor],
        [footer.bottomAnchor constraintEqualToAnchor:body.bottomAnchor constant:-16],
        [list.bottomAnchor constraintEqualToAnchor:belowList.topAnchor constant:-12]
    ]];
    [body layoutSubtreeIfNeeded];
    [document setFrameSize:NSMakeSize(list.contentSize.width,column.fittingSize.height+12)];
    [document layoutSubtreeIfNeeded];
    [document scrollPoint:offset];
}

- (void)focus:(id)sender {
    if (_chatPane.hidden) [self activateTab:_tab];
    else [_window makeFirstResponder:_editor];
}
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
    if (paths.count == 1 && [[paths.firstObject pathExtension].lowercaseString isEqual:@"torrent"]) {
        [self prepareTorrent:@{@"path":paths.firstObject}];
        return;
    }
    _status.stringValue = @"Reading files…";
    [self loadLibrary:@{@"action":@"add",@"paths":paths,@"kind":kind}];
}
- (void)loadLibrary:(NSDictionary *)data {
    NSUInteger ticket = ++_load;
    request(data, ^(NSDictionary *result){
        if (result[@"torrentDownloads"] && !self->_torrentFolder) {
            self->_torrentFolder = result[@"torrentDownloads"];
            self->_torrentReveal.enabled = YES;
            [self updateTabs];
        }
        if (ticket != self->_load) return;
        if (!result) { self->_status.stringValue = @"Unable to read the selected files or library."; return; }
        self->_library = result[@"items"];
        if ([data[@"action"] isEqual:@"add"]) {
            self->_status.stringValue = [NSString stringWithFormat:@"%@ new files added",result[@"added"]];
            if (self->_tab.plan) [self refreshMatches];
        }
        [self render];
    });
}

- (void)saveChats {
    _tab.draft = _editor.stringValue;
    _tab.origin = _table.visibleRect.origin;
    if (!writeChats(chatSnapshot(_tabs,_tab,_private.state == NSControlStateValueOn)))
        _status.stringValue = @"Could not save chats or search settings.";
}
- (void)scheduleSave {
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(saveChats) object:nil];
    [self performSelector:@selector(saveChats) withObject:nil afterDelay:0.6];
}
- (void)controlTextDidChange:(NSNotification *)note { [self scheduleSave]; }

- (BOOL)hasTorrentTab { return _chatPane.hidden || _torrentBusy || _torrentFolder.length; }

- (void)updateTabs {
    NSUInteger count = _tabs.count + [self hasTorrentTab];
    _strip.segmentCount = count;
    for (NSUInteger i = 0; i < _tabs.count; i++) {
        AMSearchTab *tab = _tabs[i];
        NSString *title = tab.plan[@"term"] ?: tab.turns.firstObject[@"message"] ?:
            [NSString stringWithFormat:@"Chat %lu",(unsigned long)i+1];
        [_strip setLabel:title forSegment:i];
        [_strip setToolTip:title forSegment:i];
        [_strip setWidth:152 forSegment:i];
    }
    if ([self hasTorrentTab]) {
        [_strip setLabel:@"Torrents" forSegment:_tabs.count];
        [_strip setToolTip:@"Transfers and downloads" forSegment:_tabs.count];
        [_strip setWidth:152 forSegment:_tabs.count];
    }
    _strip.selectedSegment = _chatPane.hidden ? _tabs.count : [_tabs indexOfObjectIdenticalTo:_tab];
    [_strip setFrameSize:NSMakeSize(160 * count,36)];
    CGFloat width = _strip.frame.size.width / count;
    [_strip scrollRectToVisible:NSMakeRect(width * _strip.selectedSegment,0,width,_strip.frame.size.height)];
}

- (void)activateTab:(AMSearchTab *)tab {
    if (tab == _tab && !_chatPane.hidden) return;
    _torrentPage.hidden = YES;
    _chatPane.hidden = NO;
    _tab.draft = _editor.stringValue;
    _tab.origin = _table.visibleRect.origin;
    [_window makeFirstResponder:nil];
    _tab = tab;
    _editor.stringValue = tab.draft ?: @"";
    _status.stringValue = @"";
    [self updateTabs];
    [self render];
    [_table scrollPoint:tab.origin];
    [self focus:nil];
}

- (void)newTab:(id)sender {
    AMSearchTab *tab = [AMSearchTab new];
    [_tabs addObject:tab];
    [self activateTab:tab];
}

- (void)selectTab:(NSSegmentedControl *)sender {
    if (sender.selectedSegment < 0) return;
    if (sender.selectedSegment == (NSInteger)_tabs.count) [self showTorrents:nil];
    else [self activateTab:_tabs[sender.selectedSegment]];
}

- (void)cycleTab:(NSMenuItem *)sender {
    NSUInteger count = _tabs.count + [self hasTorrentTab];
    NSUInteger step = [sender.keyEquivalent isEqual:@"["] ? count - 1 : 1;
    NSUInteger current = _chatPane.hidden ? _tabs.count : [_tabs indexOfObjectIdenticalTo:_tab];
    NSUInteger index = (current + step) % count;
    if (index == _tabs.count) [self showTorrents:nil];
    else [self activateTab:_tabs[index]];
}

- (void)closeTab:(id)sender {
    if (NSApp.keyWindow == _window && _chatPane.hidden) {
        [self activateTab:_tab];
        return;
    }
    if (NSApp.keyWindow == _window && _tabs.count == 1) [self reset:nil];
    if (NSApp.keyWindow != _window || _tabs.count == 1) {
        [NSApp.keyWindow performClose:sender];
        return;
    }
    NSUInteger index = [_tabs indexOfObjectIdenticalTo:_tab];
    [_tab.lookups cancelAllOperations];
    [_tabs removeObjectAtIndex:index];
    [self activateTab:_tabs[MIN(index,_tabs.count-1)]];
}

- (void)reset:(id)sender {
    if (_chatPane.hidden) return;
    [_tab.lookups cancelAllOperations];
    [_tab.turns removeAllObjects];
    [_tab.remote removeAllObjects];
    _tab.plan = nil; _tab.matches = nil;
    _editor.stringValue = _status.stringValue = @"";
    [self updateTabs];
    [self render];
    [self focus:nil];
}

- (void)send:(id)sender {
    NSString *message = [_editor.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if (!message.length) return;
    if ([message.lowercaseString hasPrefix:@"magnet:"]) {
        _editor.stringValue = @"";
        _tab.draft = @"";
        [self prepareTorrent:@{@"magnet":message}];
        return;
    }
    AMSearchTab *tab = _tab;
    NSDictionary *route = AMCall(@{@"action":@"route",@"message":message,@"plan":tab.plan ?: NSNull.null,
                                    @"private":_private.state == NSControlStateValueOn ? @YES : @NO});
    if (!route) { _status.stringValue = @"Try a shorter, single-line request."; return; }
    _editor.stringValue = _status.stringValue = @"";
    [self focus:nil];
    NSMutableDictionary *turn = [@{@"message":message} mutableCopy];
    [tab.turns addObject:turn];
    if (tab.turns.count > 30) [tab.turns removeObjectAtIndex:0];
    if (route[@"command"]) {
        turn[@"answer"] = [self control:route];
    } else if (route[@"answer"]) {
        turn[@"answer"] = route[@"answer"];
    } else if (route[@"chat"]) {
        turn[@"answer"] = @"Thinking locally…";
        request(@{@"action":@"reply",@"message":message,@"context":[tab replyContextWithLibrary:_library]},
            ^(NSDictionary *response) {
                turn[@"answer"] = response[@"answer"] ?: @"Local reply unavailable.";
                if (response[@"modelName"]) turn[@"note"] = [response[@"modelName"] stringByAppendingString:@" · Local reply"];
                if (self->_tab == tab) [self render];
            });
    } else {
        [tab beginSearch:route[@"plan"]];
        turn[@"plan"] = tab.plan;
        NSUInteger selection = _selection;
        [self find:turn completion:^{
            if (turn[@"plan"] != tab.plan || ![self->_tabs containsObject:tab]) return;
            if (self->_tab == tab && turn[@"play"] && selection == self->_selection && tab.turns.lastObject == turn)
                [self play:turn[@"play"]];
            if (![turn[@"plan"][@"private"] boolValue] && self->_private.state != NSControlStateValueOn)
                [self fetchCatalogs:turn tab:tab];
        }];
    }
    [self updateTabs];
    [self render];
    if (turn[@"plan"]) [_table scrollPoint:NSZeroPoint];
    if (_messages.count) [_chat scrollRowToVisible:_messages.count-1];
}

- (void)find:(NSMutableDictionary *)turn completion:(dispatch_block_t)complete {
    AMSearchTab *tab = _tab;
    NSDictionary *plan = turn[@"plan"];
    BOOL plex = [plan[@"plex_only"] boolValue];
    turn[@"note"] = plex ? @"Plex" : @"Checking your library…";
    if (plex) turn[@"answer"] = [NSString stringWithFormat:@"I’ll look for “%@” on Plex.",plan[@"term"]];
    request(@{@"action":@"search",@"plan":plan}, ^(NSDictionary *r){
        NSArray *items = r[@"items"] ?: @[];
        if (tab.plan == plan) tab.matches = items;
        turn[@"items"] = items;
        turn[@"providers"] = r[@"providers"];
        turn[@"play"] = r[@"play"];
        NSString *method = [r[@"used"] boolValue] ? (r[@"modelName"] ?: @"Local model") :
            [r[@"fallback"] boolValue] ? @"Keyword fallback" : @"Keyword search";
        turn[@"note"] = r ? [NSString stringWithFormat:@"%lu local %@ · %@%@", (unsigned long)items.count,
            items.count == 1 ? @"match" : @"matches", method, [plan[@"private"] boolValue] ? @" · Private" : @""]
            : @"Local search failed.";
        if (plex) {
            turn[@"note"] = @"Plex";
            if ([plan[@"private"] boolValue] || self->_private.state == NSControlStateValueOn)
                turn[@"answer"] = @"I didn’t contact Plex. To search there, turn off Local only in Settings → Search and ask again without “local:”.";
            else if (!moduleEnabled(@"Plex")) turn[@"answer"] = @"Plex is off. Turn it on in Settings → Modules to search there.";
            else if (!r) turn[@"answer"] = @"I couldn’t check your Plex connection.";
            else if (![r[@"providers"] containsObject:@"Plex"])
                turn[@"answer"] = @"Connect your server in Settings → Plex, then ask me again.";
        } else if (complete) {
            BOOL private = [plan[@"private"] boolValue] || self->_private.state == NSControlStateValueOn;
            turn[@"answer"] = !r ? @"I couldn’t check your library. Could you try again?" :
                searchReply(turn,private);
        }
        if (self->_tab == tab) [self render];
        if (complete) complete();
    });
}

- (void)refreshMatches {
    if ([_tab.plan[@"plex_only"] boolValue]) return;
    for (NSMutableDictionary *turn in _tab.turns.reverseObjectEnumerator) {
        if (turn[@"plan"] == _tab.plan) { [self find:turn completion:nil]; break; }
    }
}

- (void)fetchCatalogs:(NSMutableDictionary *)turn tab:(AMSearchTab *)tab {
    NSDictionary *plan = turn[@"plan"];
    NSString *kind = plan[@"kind"];
    NSArray *kinds = [kind isEqual:@"any"] ? @[@"movie",@"series",@"book",@"music"] :
        [kind isEqual:@"screen"] ? @[@"movie",@"series"] : @[kind];
    NSMutableArray *groups = [NSMutableArray array];
    turn[@"groups"] = groups;
    NSArray *providers = turn[@"providers"] ?: @[];
    BOOL plex = [plan[@"plex_only"] boolValue];
    if (plex) {
        if (!moduleEnabled(@"Plex") || ![providers containsObject:@"Plex"]) return;
        providers = @[@"Plex"];
        kinds = @[];
        [turn removeObjectForKey:@"note"];
    } else if (moduleEnabled(@"Internet Archive"))
        kinds = [kinds arrayByAddingObject:@"Internet Archive"];
    for (NSString *k in [providers arrayByAddingObjectsFromArray:kinds]) {
        if (!lookupEnabled(k)) continue;
        NSMutableDictionary *group = [@{@"text":[NSString stringWithFormat:@"Searching %@…",k]} mutableCopy];
        [groups addObject:group];
        NSDictionary *data = [k isEqual:@"Internet Archive"] ? @{@"action":@"archiveSearch",@"plan":plan} :
            [providers containsObject:k] ?
            @{@"action":@"providerSearch", @"provider":k, @"plan":plan} :
            @{@"action":@"catalog", @"kind":k, @"plan":plan, @"local":tab.matches ?: @[]};
        [tab.lookups addOperationWithBlock:^{
            NSMutableDictionary *query = [data mutableCopy];
            if ([k isEqual:@"movie"]) {
                query[@"skipIMDb"] = @(!moduleEnabled(@"IMDb"));
                query[@"skipWikipedia"] = @(!moduleEnabled(@"Wikipedia"));
            }
            NSDictionary *r = lookupEnabled(k) ? AMCall(query) : nil;
            [NSOperationQueue.mainQueue addOperationWithBlock:^{
                if (!lookupEnabled(k) || (r[@"source"] && !moduleEnabled(r[@"source"]))) {
                    [groups removeObjectIdenticalTo:group];
                    if (plex) turn[@"answer"] = @"Plex is off. Turn it on in Settings → Modules to search there.";
                    else if (groups.count) turn[@"answer"] = searchReply(turn,NO);
                    else if (![turn[@"items"] count]) turn[@"answer"] = @"No more sources are enabled for this search.";
                    if (self->_tab == tab) [self render];
                    return;
                }
                NSArray *items = r[@"items"] ?: @[];
                group[@"text"] = r ? [NSString stringWithFormat:@"%@ · %lu results",r[@"source"],(unsigned long)items.count]
                    : [NSString stringWithFormat:@"%@ lookup unavailable",k.capitalizedString];
                group[@"items"] = items;
                group[@"source"] = r[@"source"] ?: k;
                group[@"failed"] = @(!r);
                turn[@"answer"] = searchReply(turn,NO);
                if (tab.plan == plan) [tab.remote addObjectsFromArray:items];
                if (self->_tab == tab) [self render];
            }];
        }];
    }
    if (!groups.count && ![turn[@"items"] count])
        turn[@"answer"] = @"I didn’t find a match on this Mac. You can enable more sources in Settings → Modules.";
    if (_tab == tab) [self render];
}

- (void)rebuildRows {
    [_rows removeAllObjects];
    [_messages removeAllObjects];
    if (!_tab.turns.count) [_messages addObject:@{@"answer":@"What would you like to find? Try a title or artist, or ask me what to play."}];
    if (!_tab.plan && _library.count) {
        [_rows addObject:@{@"text":@"Your library"}];
        [_rows addObjectsFromArray:_library];
    }
    for (NSDictionary *turn in _tab.turns) {
        [_messages addObject:turn];
        if (turn[@"answer"]) [_messages addObject:@{@"answer":turn[@"answer"]}];
        if (!turn[@"plan"]) continue;
        if ([turn[@"collapsed"] boolValue]) continue;
        if (turn[@"note"]) [_rows addObject:@{@"text":turn[@"note"]}];
        for (NSDictionary *item in turn[@"items"]) {
            // Restored results have display metadata only. Keep the original
            // query in the view so an explicit click can refresh the track.
            if ([item[@"source"] isEqual:@"Plex"] && !item[@"track"] && ![turn[@"plan"][@"private"] boolValue]) {
                NSMutableDictionary *row = [item mutableCopy];
                row[@"plexPlan"] = turn[@"plan"];
                [_rows addObject:row];
            } else [_rows addObject:item];
        }
        for (NSDictionary *group in turn[@"groups"]) {
            [_rows addObject:group];
            if (group[@"items"]) [_rows addObjectsFromArray:group[@"items"]];
        }
    }
}

- (void)render {
    [self scheduleSave];
    BOOL follow = !_messages.count || NSMaxY(_chat.visibleRect) >= NSHeight(_chat.bounds)-4;
    [self rebuildRows];
    _empty.hidden = _rows.count != 0;
    [_table reloadData];
    [_chat reloadData];
    if (follow && _messages.count) [_chat scrollRowToVisible:_messages.count-1];
}

- (NSArray *)rowsForTable:(NSTableView *)table { return table == _chat ? _messages : _rows; }
- (NSInteger)numberOfRowsInTableView:(NSTableView *)table { return [self rowsForTable:table].count; }
- (CGFloat)tableView:(NSTableView *)table heightOfRow:(NSInteger)row {
    NSDictionary *data = [self rowsForTable:table][row];
    if (data[@"text"]) return 30;
    if (data[@"answer"] || data[@"message"]) {
        NSFont *font = data[@"message"] ? [NSFont systemFontOfSize:15 weight:NSFontWeightSemibold] : [NSFont systemFontOfSize:15];
        CGFloat width = table.bounds.size.width - (data[@"plan"] ? 166 : 60);
        NSRect bounds = [(data[@"message"] ?: data[@"answer"]) boundingRectWithSize:NSMakeSize(MAX(140,width),CGFLOAT_MAX)
            options:NSStringDrawingUsesLineFragmentOrigin attributes:@{NSFontAttributeName:font}];
        return ceil(bounds.size.height)+24;
    }
    return 58;
}
- (void)windowDidResize:(NSNotification *)note {
    [_chat noteHeightOfRowsWithIndexesChanged:[NSIndexSet indexSetWithIndexesInRange:NSMakeRange(0,_messages.count)]];
    [_table noteHeightOfRowsWithIndexesChanged:[NSIndexSet indexSetWithIndexesInRange:NSMakeRange(0,_rows.count)]];
}

- (NSView *)tableView:(NSTableView *)table viewForTableColumn:(NSTableColumn *)col row:(NSInteger)row {
    NSDictionary *data = [self rowsForTable:table][row];
    if (data[@"message"]) {
        NSTextField *question = [NSTextField wrappingLabelWithString:data[@"message"]];
        question.font = [NSFont systemFontOfSize:15 weight:NSFontWeightSemibold];
        question.textColor = NSColor.controlAccentColor;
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
    NSImageView *image = resultIcon(data);
    NSString *detail = data[@"detail"] ?: @"";
    if (data[@"uid"]) detail = [detail stringByAppendingString:@" · Saved"];
    if ([data[@"source"] isEqual:@"YouTube"] && local) detail = [detail stringByAppendingString:@" · In your library"];
    NSControl *title;
    NSDictionary *song = (data[@"track"] || data[@"plexPlan"]) ? data :
        ([local[@"kind"] isEqual:@"music"] && local[@"media"] ? local : nil);
    if (song) {
        AMButton *link = [self button:data[@"title"] action:@selector(playRow:) data:song];
        link.bordered = NO;
        link.alignment = NSTextAlignmentLeft;
        link.font = [NSFont systemFontOfSize:15 weight:NSFontWeightMedium];
        link.cell.lineBreakMode = NSLineBreakByTruncatingTail;
        [link setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
        link.toolTip = [NSString stringWithFormat:@"Play “%@”",data[@"title"]];
        [link setAccessibilityLabel:link.toolTip];
        title = link;
    } else {
        title = label(data[@"title"],15,NSFontWeightMedium);
        title.toolTip = data[@"title"];
    }
    NSTextField *sub = label(detail,12,NSFontWeightRegular);
    sub.textColor = NSColor.secondaryLabelColor;
    NSStackView *line = stack(@[image,resultLabels(title,sub)],NO,9);
    if (data[@"archive"]) {
        [line addArrangedSubview:[self button:@"Torrent…" action:@selector(archiveTorrent:) data:data[@"archive"]]];
    } else if (data[@"track"] || data[@"plexPlan"]) {
        [line addArrangedSubview:[self playButton:data]];
    } else if ([local[@"kind"] isEqual:@"book"]) {
        if (local[@"pg"] || [local[@"detail"] isEqual:@"EPUB"])
            [line addArrangedSubview:[self button:@"Read EPUB" action:@selector(read:) data:local]];
        else if ([local[@"detail"] isEqual:@"PDF"] && local[@"media"])
            [line addArrangedSubview:[self button:@"Read PDF" action:@selector(read:) data:local]];
    } else if (local[@"media"]) {
        if (!local[@"uid"]) [line addArrangedSubview:[self button:@"Save to aLLMedia" action:@selector(keep:) data:local]];
        BOOL music = [local[@"kind"] isEqual:@"music"];
        if (music) [line addArrangedSubview:[self button:@"Save a Copy…" action:@selector(exportAudio:) data:local]];
        [line addArrangedSubview:[self playButton:local]];
    } else if (data[@"pg"]) {
        [line addArrangedSubview:[self button:@"Download EPUB" action:@selector(keep:) data:data]];
    }
    if (data[@"watch"]) [line addArrangedSubview:[self button:@"Where to Watch" action:@selector(external:) data:data[@"watch"]]];
    if (data[@"url"] && ![data[@"source"] isEqual:@"YouTube"]) [line addArrangedSubview:[self button:[data[@"source"] stringByAppendingString:@" ↗"]
        action:@selector(external:) data:data[@"url"]]];
    return line;
}

- (void)external:(AMButton *)sender {
    NSURL *url = [NSURL URLWithString:sender.payload];
    if ([url.scheme isEqual:@"https"] && [@[@"www.imdb.com",@"openlibrary.org",@"www.tvmaze.com",
         @"en.wikipedia.org",@"www.justwatch.com",@"archive.org"] containsObject:url.host])
        [NSWorkspace.sharedWorkspace openURL:url];
}
- (void)toggle:(AMButton *)sender {
    NSMutableDictionary *turn = sender.payload;
    turn[@"collapsed"] = @(![turn[@"collapsed"] boolValue]);
    [self render];
}

- (void)read:(AMButton *)sender {
    NSDictionary *item = sender.payload;
    BOOL pdf = [item[@"detail"] isEqual:@"PDF"];
    Class<AMBookReader> reader = pdf ? AMPDFReader.class : AMReader.class;
    _status.stringValue = pdf ? @"Opening PDF…" : @"Opening EPUB…";
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSDictionary *book = [reader loadBook:item];
        dispatch_async(dispatch_get_main_queue(), ^{
            if (!book) {
                self->_status.stringValue = pdf ? @"Choose an unlocked PDF up to 32 MiB."
                    : @"Choose an unencrypted text EPUB up to 32 MiB.";
                return;
            }
            self->_status.stringValue = @"";
            [self->_reader close];
            self->_reader = [[(Class)reader alloc] initWithBook:book];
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
        for (AMSearchTab *tab in self->_tabs) for (NSMutableDictionary *turn in tab.turns) {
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
        if (self->_tab.plan) [self refreshMatches];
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

- (void)playRow:(AMButton *)sender {
    NSDictionary *item = sender.payload;
    if (!item[@"plexPlan"]) { [self play:item]; return; }
    if (_private.state == NSControlStateValueOn) {
        _status.stringValue = @"Local only is on. I didn’t contact Plex.";
        return;
    }
    if (!moduleEnabled(@"Plex")) {
        _status.stringValue = @"Plex is off. Enable it in Settings → Modules.";
        return;
    }
    NSUInteger ticket = ++_selection;
    _status.stringValue = @"Finding this track on Plex…";
    request(@{@"action":@"providerSearch",@"provider":@"Plex",@"plan":item[@"plexPlan"]}, ^(NSDictionary *result){
        if (ticket != self->_selection) return;
        self->_status.stringValue = @"";
        if (self->_private.state == NSControlStateValueOn || !moduleEnabled(@"Plex")) return;
        NSDictionary *match = nil;
        for (NSDictionary *row in result[@"items"]) {
            if (!row[@"track"] || ![row[@"source"] isEqual:@"Plex"] ||
                ![row[@"title"] isEqual:item[@"title"]] ||
                ![(row[@"detail"] ?: @"") isEqual:(item[@"detail"] ?: @"")]) continue;
            if (match) { match = nil; break; }
            match = row;
        }
        if (match) [self play:match];
        else self->_status.stringValue = @"I couldn’t identify this track. Search Plex again to choose a current result.";
    });
}

- (void)playConnected:(NSDictionary *)item target:(NSDictionary *)target ticket:(NSUInteger)ticket {
    if (!moduleEnabled(item[@"source"])) {
        _status.stringValue = [NSString stringWithFormat:@"%@ is off. Enable it in Settings → Modules.",item[@"source"]];
        return;
    }
    _status.stringValue = [NSString stringWithFormat:@"Connecting to %@…",item[@"source"]];
    NSMutableDictionary *data = [@{@"action":@"providerPlay", @"provider":item[@"source"],
                                   @"track":item[@"track"],@"version":item[@"version"]} mutableCopy];
    data[@"target"] = target[@"id"];
    request(data, ^(NSDictionary *r){
        if (ticket != self->_selection) return;
        if (!moduleEnabled(item[@"source"])) { self->_status.stringValue = @""; return; }
        self->_status.stringValue = @"";
        if (r[@"stale"]) {
            self->_status.stringValue = @"Music services changed. Search again to refresh these tracks.";
        } else if (r[@"stream"]) {
            [self startPlayer:item url:[NSURL URLWithString:r[@"stream"]]];
        } else if (r[@"targets"]) {
            NSArray *targets = r[@"targets"];
            if (!targets.count) { self->_status.stringValue = @"No players available."; return; }
            NSAlert *alert = [NSAlert new];
            alert.messageText = [NSString stringWithFormat:@"Play “%@” on…",item[@"title"]];
            NSPopUpButton *picker = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,0,290,26) pullsDown:NO];
            for (NSDictionary *choice in targets) {
                [picker.menu addItemWithTitle:choice[@"name"] action:NULL keyEquivalent:@""];
            }
            [picker selectItemAtIndex:0];
            alert.accessoryView = picker;
            [alert addButtonWithTitle:@"Play"];
            [alert addButtonWithTitle:@"Cancel"];
            if ([alert runModal] == NSAlertFirstButtonReturn && ticket == self->_selection)
                [self playConnected:item target:targets[picker.indexOfSelectedItem] ticket:ticket];
        } else if ([r[@"sent"] boolValue]) {
            self->_status.stringValue = [NSString stringWithFormat:@"Sent %@ to %@",item[@"title"],target[@"name"]];
        } else {
            self->_status.stringValue = [NSString stringWithFormat:@"%@ playback failed. Check your connection and permissions.",item[@"source"]];
        }
    });
}

- (void)play:(NSDictionary *)item {
    if (item[@"track"]) {
        [self playConnected:item target:nil ticket:++_selection];
        return;
    }
    [self stop:nil];
    NSUInteger ticket = _selection;
    request(@{@"action":@"play",@"media":item[@"media"]}, ^(NSDictionary *r){
        if (ticket != self->_selection) return;
        if (!r[@"path"]) { self->_status.stringValue = @"The local file is missing, changed or unsupported."; return; }
        [self startPlayer:item url:[NSURL fileURLWithPath:r[@"path"]]];
    });
}

- (void)startPlayer:(NSDictionary *)item url:(NSURL *)url {
        [self stop:nil];
        if (!url) { _status.stringValue = @"Invalid playback address."; return; }
        AVPlayer *player = [AVPlayer playerWithURL:url];
        self->_playing = item;
        self->_playingTitle.stringValue = item[@"title"];
        BOOL music = [item[@"kind"] isEqual:@"music"];
        self->_playerHeight.constant = music ? 48 : 240;
        self->_playerView.controlsStyle = music ? AVPlayerViewControlsStyleInline : AVPlayerViewControlsStyleFloating;
        self->_playerView.player = player;
        self->_now.hidden = NO;
        [player.currentItem addObserver:self forKeyPath:@"status" options:NSKeyValueObservingOptionInitial|NSKeyValueObservingOptionNew context:NULL];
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
            usingBlock:^(CMTime __unused time){ [weakSelf record]; }];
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
    NSInteger current = -1, index = 0;
    NSArray *source = _tab.matches ?: _library;
    NSArray *tracks = nil;
    if (!source.count && [command isEqual:@"select"]) {
        for (NSDictionary *turn in _tab.turns.reverseObjectEnumerator) {
            if (turn[@"plan"] == _tab.plan && _tab.plan) { tracks = suggestedTracks(turn); break; }
        }
    }
    if ([_tab.plan[@"plex_only"] boolValue] || tracks.count) {
        if (_private.state == NSControlStateValueOn) return @"Local only is on. I didn’t contact the server.";
        if (!tracks.count) return @"Choose a Plex track from the results, or search Plex again.";
        NSInteger index = [route[@"index"] integerValue];
        if (index == -1) index = tracks.count;
        if (index < 1 || index > (NSInteger)tracks.count) return @"Choose a track number from the results.";
        NSDictionary *item = tracks[index-1];
        if (!moduleEnabled(item[@"source"]))
            return [NSString stringWithFormat:@"%@ is off. Enable it in Settings → Modules.",item[@"source"]];
        [self play:item];
        return [NSString stringWithFormat:@"I’ll play “%@” from %@.",item[@"title"],item[@"source"]];
    }
    if (music && ![@[@"music",@"any"] containsObject:_tab.plan[@"kind"] ?: @""]) source = _library;
    for (NSDictionary *item in source) {
        if ([item[@"kind"] isEqual:@"book"] || !item[@"media"] || (music && ![item[@"kind"] isEqual:@"music"])) continue;
        if ([item[@"media"] isEqual:_playing[@"media"]]) current = choices.count;
        [choices addObject:item];
    }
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
    if (_torrentTimer) [self stopTorrent:nil];
    [self saveChats];
    [self stop:nil];
    [_reader remember];
    for (AMSearchTab *tab in _tabs) [tab.lookups cancelAllOperations];
}
@end

void am_run(const uint8_t *icon, size_t size) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
#ifdef ALLMEDIA_E2E
        [app setActivationPolicy:NSApplicationActivationPolicyProhibited];
        if (app.activationPolicy != NSApplicationActivationPolicyProhibited) {
            fprintf(stderr,"Cannot run AppKit tests in the background\n");
            exit(1);
        }
#else
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSImage *image = [[NSImage alloc] initWithData:[NSData dataWithBytes:icon length:size]];
        if (image) app.applicationIconImage = image;
#endif
        __attribute__((objc_precise_lifetime)) AMApp *delegate = [AMApp new];
        app.delegate = delegate;
        [app run];
    }
}
