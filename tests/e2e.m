// Linked only into the isolated e2e build. Drive AppKit controls on the main
// thread; all requests go through the application's normal Rust bridge.
#import <AppKit/AppKit.h>
#include <assert.h>

static NSButton *button(NSView *view, NSString *title) {
    if ([view isKindOfClass:NSButton.class] && ([[(NSButton *)view title] isEqual:title] ||
        ([title isEqual:@"Play"] && ![(NSButton *)view title].length && [(NSButton *)view action] == NSSelectorFromString(@"playRow:"))))
        return (NSButton *)view;
    for (NSView *child in view.subviews) {
        NSButton *match = button(child,title);
        if (match) return match;
    }
    return nil;
}

static void submit(NSTextField *editor, NSString *query) {
    editor.stringValue = query;
    assert([editor sendAction:editor.action to:editor.target]);
}

static void exercise(BOOL reopened) {
    id app = NSApp.delegate;
    NSWindow *window = [app valueForKey:@"window"];
    [window.contentView layoutSubtreeIfNeeded];
    NSStackView *footer = (NSStackView *)[[app valueForKey:@"status"] superview];
    NSTextField *stamp = nil;
    for (NSView *view in footer.arrangedSubviews)
        if ([view.identifier isEqual:@"BuildDate"]) stamp = (NSTextField *)view;
    assert(stamp.window == window && !stamp.hiddenOrHasHiddenAncestor);
    assert([stamp.stringValue isEqual:@"Built 2024-01-02 03:04 UTC"]);
    assert(NSWidth(stamp.visibleRect) >= stamp.intrinsicContentSize.width);
    NSTableView *table = [app valueForKey:@"table"];
    NSSegmentedControl *tabs = [app valueForKey:@"strip"];
    NSTextField *editor = [app valueForKey:@"editor"];
    assert([NSApp sendAction:NSSelectorFromString(@"settings:") to:app from:nil]);
    NSTabView *settings = [app valueForKey:@"settingsTabs"];
    [settings selectTabViewItemWithIdentifier:@"Modules"];
    NSStackView *page = (NSStackView *)settings.selectedTabViewItem.view.subviews.firstObject;
    NSSwitch *youtube = nil;
    for (NSView *row in page.arrangedSubviews) {
        for (NSView *view in row.subviews)
            if ([view.identifier isEqual:@"YouTube"]) youtube = (NSSwitch *)view;
    }
    assert(youtube && youtube.state == (reopened ? NSControlStateValueOff : NSControlStateValueOn));
    if (reopened) {
        NSString *home = NSProcessInfo.processInfo.environment[@"ALLMEDIA_E2E_HOME"];
        [NSUserDefaults.standardUserDefaults removePersistentDomainForName:
            [@"org.allmedia.e2e." stringByAppendingString:home.lastPathComponent]];
    } else {
        youtube.state = NSControlStateValueOff;
        assert([youtube sendAction:youtube.action to:youtube.target]);
    }
    [settings selectTabViewItemWithIdentifier:@"Search"];
    NSButton *privacy = button(settings.selectedTabViewItem.view,@"Local only");
    assert(window && settings.window && privacy && editor && table);
    assert(NSApp.activationPolicy == NSApplicationActivationPolicyProhibited);
    assert(!NSApp.active && !window.visible && !settings.window.visible);
    if (reopened) {
        assert((tabs.segmentCount == 2 || tabs.segmentCount == 3) && tabs.selectedSegment == 1);
        assert([editor.stringValue isEqual:@"Unsent 🎵"]);
        tabs.selectedSegment = 0;
        assert([tabs sendAction:tabs.action to:tabs.target]);
        assert(privacy.state == NSControlStateValueOn && table.numberOfRows >= 2);
        NSView *restored = [table viewAtColumn:0 row:1 makeIfNecessary:YES];
        assert(restored && !button(restored,@"Play"));
    } else {
        assert(tabs.segmentCount == 1 && privacy.state == NSControlStateValueOff);
        [privacy performClick:nil];
    }
    assert(privacy.state == NSControlStateValueOn);
    [settings.window close];
    if (!reopened) {
        assert([NSApp sendAction:NSSelectorFromString(@"showTorrents:") to:app from:nil]);
        assert(tabs.segmentCount == 2 && tabs.selectedSegment == 1 && editor.hiddenOrHasHiddenAncestor);
        assert(button(window.contentView,@"Open Torrent…"));
        tabs.selectedSegment = 0;
        assert([tabs sendAction:tabs.action to:tabs.target]);
        assert(tabs.segmentCount == 1 && !editor.hiddenOrHasHiddenAncestor);
    }
    submit(editor,@"Find music Aurora");
    assert(editor.stringValue.length == 0);

    __block NSInteger step = 0;
    NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:20];
    [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer *timer) {
        if (deadline.timeIntervalSinceNow <= 0) {
            fprintf(stderr,"AppKit E2E timed out: launch %d, step %ld\n",reopened+1,(long)step);
            exit(1);
        }
        NSDictionary *turn = [[[app valueForKey:@"tab"] valueForKey:@"turns"] lastObject];
        if (step == 0) {
            if (!turn[@"items"]) return;
            assert([turn[@"plan"][@"private"] boolValue] && ![turn[@"groups"] count]);
            assert([turn[@"items"] count] == 1);
            NSDictionary *track = turn[@"items"][0];
            assert([track[@"title"] containsString:@"Aurora"] && track[@"media"]);
            NSView *row = [table viewAtColumn:0 row:table.numberOfRows-1 makeIfNecessary:YES];
            NSButton *play = button(row,@"Play");
            assert(play.image && !play.title.length && [play.accessibilityLabel containsString:@"Aurora"]);
            NSButton *title = button(row,track[@"title"]);
            assert(title && title.action == play.action && title.target == play.target);
            NSButton *save = button(row,@"Save to aLLMedia");
            if (reopened) {
                if (tabs.segmentCount != 3) return;
                assert(tabs.selectedSegment == 0 && [[tabs labelForSegment:2] isEqual:@"Torrents"]);
                tabs.selectedSegment = 2;
                assert([tabs sendAction:tabs.action to:tabs.target]);
                assert(button(window.contentView,@"Show in Finder").enabled);
                tabs.selectedSegment = 0;
                assert([tabs sendAction:tabs.action to:tabs.target]);
                assert(tabs.segmentCount == 3 && !editor.hiddenOrHasHiddenAncestor);
                assert(!save && track[@"uid"]);
                submit(editor,@"What should I try?");
                step = 2;
            } else {
                assert(save.enabled && !track[@"uid"]);
                [save performClick:nil];
                step = 1;
            }
            return;
        }
        if (step == 1) {
            NSArray *items = turn[@"items"];
            if (![items.firstObject objectForKey:@"uid"]) return;
            NSButton *newChat = button(window.contentView,@"+ New Chat");
            assert(newChat.enabled);
            [newChat performClick:nil];
            assert(tabs.segmentCount == 2 && tabs.selectedSegment == 1);
            editor.stringValue = @"Unsent 🎵";
        } else {
            if ([turn[@"answer"] isEqual:@"Thinking locally…"]) return;
            assert([turn[@"answer"] containsString:@"Aurora"]);
        }
        [timer invalidate];
        assert(!NSApp.active && !window.visible);
        puts("PASS AppKit E2E");
        [NSApp terminate:nil];
    }];
}

extern NSURL *testApplicationSupport(void);

__attribute__((constructor)) static void registerScenario(void) {
    @autoreleasepool {
        // Fail before AppKit can read or write any chat history outside the fixture.
        NSDictionary *env = NSProcessInfo.processInfo.environment;
        NSString *home = env[@"ALLMEDIA_E2E_HOME"];
        if (!home.length || ![home isEqual:env[@"HOME"]] ||
            ![testApplicationSupport().path isEqual:[home stringByAppendingPathComponent:@"Library/Application Support"]]) {
            fprintf(stderr,"Missing isolated test home; refusing to start\n");
            exit(1);
        }
        for (NSString *name in @[NSApplicationDidBecomeActiveNotification, NSWindowDidBecomeKeyNotification,
                                  NSWindowDidBecomeMainNotification]) {
            [NSNotificationCenter.defaultCenter addObserverForName:name object:nil queue:nil
                usingBlock:^(NSNotification *note) {
                    fprintf(stderr,"Unexpected foreground event: %s\n",note.name.UTF8String);
                    exit(1);
                }];
        }
        [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidFinishLaunchingNotification
            object:nil queue:nil usingBlock:^(NSNotification *note) {
                dispatch_async(dispatch_get_main_queue(), ^{ exercise([env[@"ALLMEDIA_REOPEN"] boolValue]); });
            }];
    }
}
