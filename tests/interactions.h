static void checkDialogs(void) {
    AMConnection *plex = [[AMConnection alloc] initWithName:@"Plex"];
    NSTextField *status = [plex valueForKey:@"status"];
    NSButton *primary = [plex valueForKey:@"primary"];
    refuseURL = YES;
    [plex begin:nil];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"Could not open"]; });
    refuseURL = NO;
    openedURL = nil;
    [plex begin:nil];
    awaitResult(^BOOL{ return openedURL != nil; });
    assert([openedURL.host isEqual:@"app.plex.tv"] && !primary.enabled);
    [plex remove:nil]; // cancel the scheduled poll
    [plex pair:@{@"action":@"providerConnect",@"pin":@17} remaining:1];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"expired"]; });
    dialog = ^NSModalResponse(NSAlert *alert) {
        NSPopUpButton *picker = (NSPopUpButton *)alert.accessoryView;
        assert([picker.titleOfSelectedItem isEqual:@"Home"]);
        return NSAlertFirstButtonReturn;
    };
    [plex choose:@[@{@"name":@"Home",@"token":@"fixture",@"urls":@[@"https://plex.example.org"]}]];
    awaitResult(^BOOL{ return primary.enabled; });
    assert([status.stringValue containsString:@"Connected"]);

    __block NSUInteger attempts = 0;
    dialog = ^NSModalResponse(NSAlert *alert) {
        if (attempts++ == 0) return NSAlertFirstButtonReturn;
        if (attempts == 2) assert([alert.messageText containsString:@"missing"]);
        BOOL secure = NO;
        for (NSView *view in alert.accessoryView.subviews) {
            if (![view isKindOfClass:NSTextField.class]) continue;
            NSTextField *field = (NSTextField *)view;
            if (!field.editable) continue;
            if ([field.accessibilityLabel isEqual:@"Server"]) field.stringValue = @"https://plex.example.org";
            if ([field.accessibilityLabel isEqual:@"Username"]) field.stringValue = @"user";
            if ([field isKindOfClass:NSSecureTextField.class]) {
                secure = YES;
                field.stringValue = [field.accessibilityLabel isEqual:@"Password"] ? @"pass" : @" fixture ";
            }
        }
        assert(secure && attempts <= 4);
        return NSAlertFirstButtonReturn;
    };
    [plex manual:nil];
    awaitResult(^BOOL{ return primary.enabled; });
    AMConnection *assistant = [[AMConnection alloc] initWithName:@"Music Assistant"];
    NSTextField *message = [assistant valueForKey:@"status"];
    [assistant begin:nil];
    awaitResult(^BOOL{ return [message.stringValue isEqual:@"Invalid fixture account"]; });
    [assistant manual:nil];
    awaitResult(^BOOL{ return [message.stringValue containsString:@"Could not save"]; });
    assert(attempts == 4);
    dialog = nil;
    puts("PASS connection forms, secure fields, pairing cancellation and failed saves");
}

static void checkPlayer(AMApp *app) {
    TestPlayerView *view = [app valueForKey:@"playerView"];
    NSTextField *status = [app valueForKey:@"status"];
    AMButton *button = [AMButton new];
    button.payload = @{@"title":@"Blue",@"media":@"song",@"uid":@"fixture",@"kind":@"music"};
    position = @{@"seconds":@12};
    [app playRow:button];
    awaitResult(^BOOL{ return view.player != nil; });
    TestPlayer *player = view.player;
    assert(view.controlsStyle == AVPlayerViewControlsStyleInline && !player.rate);
    player.currentItem.status = AVPlayerItemStatusReadyToPlay;
    awaitResult(^BOOL{ return player.rate > 0; });
    assert(CMTimeGetSeconds(player.currentTime) == 12);
    player.currentTime = CMTimeMake(20,1);
    assert([[app control:@{@"command":@"pause"}] isEqual:@"Paused — Blue"]);
    assert([position[@"seconds"] intValue] == 20);
    assert([[app control:@{@"command":@"resume"}] isEqual:@"Resumed Blue"]);
    assert(player.rate > 0);
    player.currentTime = player.currentItem.duration;
    player.tick(player.currentTime);
    assert([position[@"seconds"] isEqual:@0]);
    rejectPosition = YES;
    [app record];
    assert([status.stringValue containsString:@"Could not save"]);
    rejectPosition = NO;
    [app stop:nil];
    assert(!player.tick && !player.rate && !view.player);

    dialog = ^NSModalResponse(NSAlert *alert) {
        assert([[(NSPopUpButton *)alert.accessoryView titleOfSelectedItem] isEqual:@"Kitchen"]);
        return NSAlertFirstButtonReturn;
    };
    [app play:@{@"title":@"Blue",@"track":@"choose",@"version":@1,@"source":@"Music Assistant"}];
    awaitResult(^BOOL{ return [status.stringValue isEqual:@"Sent Blue to Kitchen"]; });
    dialog = nil;
    [app play:@{@"title":@"Blue",@"track":@"stream",@"version":@1,@"source":@"Plex"}];
    awaitResult(^BOOL{ return view.player != nil; });
    view.player.currentItem.status = AVPlayerItemStatusFailed;
    awaitResult(^BOOL{ return !view.player; });
    assert([status.stringValue containsString:@"could not be played"]);
    puts("PASS player position, pause, resume, observer cleanup, target selection and failure");
}

@interface FixtureDrop : NSObject
@property(copy) NSArray<NSURL *> *files;
@end
@implementation FixtureDrop
// Avoid the shared pasteboard daemon when multiple suites run concurrently.
- (id)draggingPasteboard { return self; }
- (NSArray *)readObjectsForClasses:(NSArray *)classes options:(NSDictionary *)options {
    assert([classes isEqual:@[NSURL.class]]);
    assert([options[NSPasteboardURLReadingFileURLsOnlyKey] boolValue]);
    return self.files;
}
@end

static void checkLifecycle(void) {
    supportFolder = [[NSURL fileURLWithPath:NSTemporaryDirectory()] URLByAppendingPathComponent:NSUUID.UUID.UUIDString];
    assert(!readChats());
    assert(writeChats(@{@"tabs":@[@{@"draft":@"Restored",@"localOnly":@YES}]}));
    am_run(NULL,0);
    AMApp *app = launchedApp;
    AMWindow *window = [app valueForKey:@"window"];
    NSTextField *editor = [app valueForKey:@"editor"];
    NSTextField *status = [app valueForKey:@"status"];
    assert(window == activeWindow && [editor.stringValue isEqual:@"Restored"]);
    awaitResult(^BOOL{ return [[app valueForKey:@"library"] count] && ![app valueForKey:@"modelTask"]; });
    [app choose:nil];
    assert(lastPanel.canChooseFiles && lastPanel.allowsMultipleSelection);
    awaitResult(^BOOL{ return [status.stringValue containsString:@"added"]; });
    FixtureDrop *drop = [FixtureDrop new];
    assert([window draggingEntered:(id)drop] == NSDragOperationCopy);
    assert(![window performDragOperation:(id)drop]);
    drop.files = @[[NSURL fileURLWithPath:@"/fixture"]];
    assert([window performDragOperation:(id)drop]);
    awaitResult(^BOOL{ return [status.stringValue containsString:@"added"]; });
    AMButton *button = [AMButton new];
    button.payload = @{@"media":@"song",@"title":@"Artist · Blue",@"detail":@"WAV"};
    [app exportAudio:button];
    assert([lastPanel.nameFieldStringValue isEqual:@"Blue.wav"]);
    awaitResult(^BOOL{ return [status.stringValue isEqual:@"Copy saved."]; });
    openedURL = nil;
    button.payload = @"https://example.invalid/";
    [app external:button];
    assert(!openedURL);
    button.payload = @"https://openlibrary.org/works/OL1W";
    [app external:button];
    assert([openedURL.absoluteString isEqual:button.payload]);
    button.payload = @{@"title":@"Missing",@"detail":@"EPUB"};
    [app read:button];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"unencrypted"]; });
    button.payload = @{@"title":@"Sample",@"detail":@"PDF",@"media":@"local"};
    [app read:button];
    awaitResult(^BOOL{ return [activeWindow.title isEqual:@"Sample"]; });
    assert(!status.stringValue.length);
    [[app valueForKey:@"reader"] close];
    activeWindow = window;
    checkPlayer(app);
    AMSearchTab *tab = [app valueForKey:@"tab"];
    tab.plan = @{@"kind":@"music",@"term":@"Blue"};
    NSMutableDictionary *turn = [@{@"plan":tab.plan,@"message":@"Blue",@"providers":@[@"Plex"]} mutableCopy];
    [tab.turns addObject:turn];
    [app fetchCatalogs:turn tab:tab];
    awaitResult(^BOOL{ return tab.remote.count == 3; });
    NSStackView *track = (NSStackView *)[app tableView:[app valueForKey:@"table"] viewForTableColumn:nil row:1];
    AMButton *play = (AMButton *)track.arrangedSubviews.lastObject;
    assert(play.action == @selector(playRow:) && [play.payload[@"track"] isEqual:@"stream"]);
    [app newTab:nil];
    [app cycleTab:nil];
    assert([editor.stringValue isEqual:@"Restored"]);
    [app closeTab:nil];
    editor.stringValue = @"New draft";
    [app controlTextDidChange:[NSNotification notificationWithName:NSControlTextDidChangeNotification object:editor]];
    [app settings:nil];
    assert([activeWindow.title isEqual:@"Settings"]);
    [app setValue:@2 forKey:@"modelFilter"];
    [app renderSettings];
    NSScrollView *list = [app valueForKey:@"modelList"];
    NSTextField *empty = (NSTextField *)findView(list.documentView,NSTextField.class);
    assert([empty.stringValue isEqual:@"All models are installed."]);
    [app closeTab:nil];
    assert(!activeWindow && [editor.stringValue isEqual:@"New draft"]);
    [app windowDidResize:[NSNotification notificationWithName:NSWindowDidResizeNotification object:window]];
    assert([app applicationShouldTerminateAfterLastWindowClosed:NSApp]);
    [app windowWillClose:[NSNotification notificationWithName:NSWindowWillCloseNotification object:window]];
    assert(terminated);
    [app applicationWillTerminate:[NSNotification notificationWithName:NSApplicationWillTerminateNotification object:NSApp]];
    [NSObject cancelPreviousPerformRequestsWithTarget:app];
    assert([readChats()[@"tabs"][0][@"draft"] isEqual:@"New draft"]);
    assert([NSFileManager.defaultManager removeItemAtURL:supportFolder error:NULL]);
    window.delegate = nil;
    activeWindow = nil;
    NSApp.delegate = nil;
    launchedApp = nil;
    puts("PASS launch, drag and drop, file panels, external links and saved chat shutdown");
}
