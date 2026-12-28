// Exercise the real table and asynchronous requests without showing a window,
// saving chats, or handing media to AVFoundation.
@interface FixtureApp : AMApp
@property(nonatomic, strong) NSMutableArray *selections;
@end
@implementation FixtureApp
- (void)scheduleSave {}
- (void)windowWillClose:(NSNotification *)note {}
- (void)play:(NSDictionary *)item {
    [self.selections addObject:item[@"media"] ?: item[@"track"]];
    [self setValue:item forKey:@"playing"];
}
@end

static NSArray *fixtureLibrary(void) {
    return @[
        @{@"title":@"Novel",@"kind":@"book",@"detail":@"PDF",@"media":@"pdf"},
        @{@"title":@"Blue",@"kind":@"music",@"media":@"song"},
        @{@"title":@"Unavailable",@"kind":@"music"},
        @{@"title":@"Film",@"kind":@"movie",@"media":@"video",@"uid":@"saved"}
    ];
}

static NSDictionary *transferProgress;
static BOOL stoppedTransfer;
static NSDictionary *fixtureResponse(NSDictionary *data) {
    NSString *action = data[@"action"];
    if ([action isEqual:@"torrentPrepare"]) {
        if (data[@"archive"] || [data[@"magnet"] isEqual:@"magnet:bad"]) return nil;
        return @{@"description":@"Fixture · 1 supported file"};
    }
    if ([action isEqual:@"torrentExternal"]) return @{@"magnet":@"magnet:?xt=fixture"};
    if ([action isEqual:@"torrentRun"]) {
        assert([data[@"seed"] isEqual:@NO]);
        return @{@"folder":@"/fixture/download"};
    }
    if ([action isEqual:@"torrentStatus"]) {
        if ([data[@"stop"] boolValue]) stoppedTransfer = YES;
        return transferProgress;
    }
    if ([action isEqual:@"model"] || [action isEqual:@"restoreModel"]) return @{@"active":@"off",@"models":@[]};
    if ([action isEqual:@"export"]) {
        assert([data[@"path"] isEqual:@"/fixture/audio.wav"]);
        return [data[@"media"] isEqual:@"song"] ? @{} : nil;
    }
    if ([action isEqual:@"providerConnect"]) {
        if (data[@"username"]) {
            assert([data[@"username"] isEqual:@"user"] && [data[@"password"] isEqual:@"pass"]);
            return @{@"error":@"Invalid fixture account"};
        }
        if (data[@"pin"]) return @{@"waiting":@YES};
        if ([data[@"client"] length] == 36)
            return @{@"login":@"https://app.plex.tv/auth#fixture",@"pin":@17};
        if (data[@"client"]) return @{@"servers":@[]};
        if ([data[@"url"] isEqual:@"offline"]) return @{@"error":@"Offline"};
        return @{@"url":data[@"url"],@"token":@"fixture"};
    }
    if ([action isEqual:@"providerSave"]) {
        if (data[@"disconnect"]) return nil;
        if ([data[@"provider"] isEqual:@"Music Assistant"]) return nil;
        assert([data[@"url"] isEqual:@"https://plex.example.org"]);
        assert([data[@"token"] isEqual:@"fixture"]);
        return @{};
    }
    if ([action isEqual:@"play"])
        return [data[@"media"] isEqual:@"song"] ? @{@"path":@"/fixture/song.wav"} : nil;
    if ([action isEqual:@"providerPlay"]) {
        if ([data[@"version"] isEqual:@0]) return @{@"stale":@YES};
        if ([data[@"target"] isEqual:@"speaker"]) return @{@"sent":@YES};
        if ([data[@"track"] isEqual:@"empty"]) return @{@"targets":@[]};
        if ([data[@"track"] isEqual:@"choose"])
            return @{@"targets":@[@{@"id":@"speaker",@"name":@"Kitchen"}]};
        if ([data[@"track"] isEqual:@"stream"]) return @{@"stream":@"https://fixture.invalid/audio"};
        return nil;
    }
    if ([action isEqual:@"start"] && data[@"restoreDownloads"])
        return @{@"items":fixtureLibrary(),@"torrentDownloads":@"/fixture/download"};
    if ([action isEqual:@"add"] || [action isEqual:@"start"])
        return @{@"items":fixtureLibrary(),@"added":@4};
    if ([action isEqual:@"route"]) {
        NSString *message = data[@"message"];
        if ([message isEqual:@"Missing plex"])
            return @{@"plan":@{@"term":@"Missing",@"kind":@"music",@"private":data[@"private"],@"plex_only":@YES}};
        if ([message isEqual:@"Blue plex"])
            return @{@"plan":@{@"term":@"Blue",@"kind":@"music",@"private":data[@"private"],@"plex_only":@YES}};
        if ([message isEqual:@"play the second one"]) return @{@"command":@"select",@"index":@2};
        if ([message isEqual:@"why"]) return @{@"chat":@YES};
        if ([message isEqual:@"pause"]) return @{@"command":message};
        if ([message isEqual:@"help"]) return @{@"answer":@"Help text"};
        if ([message isEqual:@"invalid"]) return nil;
        return @{@"plan":@{@"term":message,@"kind":@"any",@"private":data[@"private"]}};
    }
    if ([action isEqual:@"search"]) {
        if ([data[@"plan"][@"term"] isEqual:@"aphex twin"])
            return @{@"items":@[],@"providers":@[@"Plex"]};
        if ([data[@"plan"][@"term"] isEqual:@"Missing"]) return @{@"items":@[],@"providers":@[]};
        if ([data[@"plan"][@"plex_only"] boolValue])
            return @{@"items":@[],@"providers":[data[@"plan"][@"private"] boolValue] ? @[] : @[@"Plex"]};
        if ([data[@"plan"][@"private"] boolValue])
            return @{@"items":@[fixtureLibrary()[1]],@"play":fixtureLibrary()[1]};
        return @{@"items":fixtureLibrary(),@"fallback":@YES};
    }
    if ([action isEqual:@"providerSearch"]) {
        assert(![data[@"plan"][@"private"] boolValue] && [data[@"provider"] isEqual:@"Plex"]);
        if ([data[@"plan"][@"term"] isEqual:@"duplicates"])
            return @{@"source":@"Plex",@"items":@[
                @{@"source":@"Plex",@"title":@"First",@"detail":@"Aphex Twin",@"track":@"21"},
                @{@"source":@"Plex",@"title":@"First",@"detail":@"Aphex Twin",@"track":@"22"}]};
        if ([data[@"plan"][@"term"] isEqual:@"aphex twin"])
            return @{@"source":@"Plex",@"items":@[
                @{@"source":@"Plex",@"title":@"First",@"detail":@"Aphex Twin",@"track":@"11"},
                @{@"source":@"Plex",@"title":@"Second",@"detail":@"Aphex Twin",@"track":@"12"}]};
        if (![data[@"plan"][@"plex_only"] boolValue])
            return @{@"source":@"Plex",@"items":@[@{@"source":@"Plex",@"track":@"stream",
                @"version":@1,@"title":@"Blue"}]};
        return @{@"source":@"Plex",@"items":@[
            @{@"source":@"Plex",@"title":@"Blue",@"track":@"1"},
            @{@"source":@"Plex",@"title":@"Blue live",@"track":@"2"}]};
    }
    if ([action isEqual:@"archiveSearch"]) {
        assert(![data[@"plan"][@"plex_only"] boolValue]);
        assert(![data[@"plan"][@"private"] boolValue]);
        return @{@"source":@"Internet Archive",@"items":@[@{@"source":@"Internet Archive",
            @"title":@"Fixture",@"detail":@"CC0",@"archive":@"fixture",@"url":@"https://archive.org/details/fixture"}]};
    }
    if ([action isEqual:@"catalog"]) {
        assert(![data[@"plan"][@"plex_only"] boolValue]);
        assert(![data[@"plan"][@"private"] boolValue]);
        NSString *kind = data[@"kind"];
        if ([kind isEqual:@"series"]) return nil;
        NSDictionary *row = [kind isEqual:@"book"] ?
            @{@"source":@"Gutenberg",@"title":@"Text",@"pg":@"84"} :
            @{@"source":@"IMDb",@"title":kind,@"url":@"https://www.imdb.com/",
              @"watch":@"https://www.justwatch.com/"};
        return @{@"source":kind,@"items":@[row]};
    }
    if ([action isEqual:@"reply"]) {
        NSArray *results = data[@"context"][@"results"];
        assert(results.count == 6 && [data[@"context"][@"recent"] count] == 3);
        for (NSDictionary *row in results) assert(row.count == 2 && row[@"title"] && row[@"detail"]);
        return @{@"answer":@"Line one\nLine two",@"modelName":@"Fixture"};
    }
    if ([action isEqual:@"download"]) {
        assert([data[@"pg"] isEqual:@"84"]);
        return @{@"title":@"Text",@"kind":@"book",@"pg":@"84"};
    }
    if ([action isEqual:@"modelProgress"]) return @{@"received":@5,@"total":@10};
    if ([action isEqual:@"downloadModel"]) return @{@"active":@"test",@"name":@"Fixture"};
    abort();
}

static void awaitResult(BOOL (^ready)(void)) {
    NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:10];
    while (!ready()) {
        assert(deadline.timeIntervalSinceNow > 0);
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    }
}

static void checkSearchReplies(void) {
    NSMutableDictionary *turn = [@{@"plan":@{@"term":@"Blue"}, @"items":@[]} mutableCopy];
    assert([searchReply(turn,YES) containsString:@"on this Mac"]);
    assert([searchReply(turn,NO) containsString:@"other sources"]);
    turn[@"groups"] = @[@{@"items":@[]},@{}];
    assert([searchReply(turn,NO) containsString:@"other sources"]);
    turn[@"groups"] = @[@{@"items":@[]},@{@"items":@[@{@"title":@"Blue Moon",@"source":@"Archive"}]}];
    assert([searchReply(turn,NO) containsString:@"“Blue Moon” on Archive"]);
    turn[@"groups"] = @[@{@"items":@[]}];
    assert([searchReply(turn,NO) containsString:@"different spelling"]);
    turn[@"groups"] = @[@{@"items":@[],@"failed":@YES}];
    assert([searchReply(turn,NO) containsString:@"didn’t respond"]);
    turn[@"plan"] = @{@"term":@"Blue",@"plex_only":@YES};
    assert([searchReply(turn,NO) containsString:@"couldn’t reach Plex"]);
    turn[@"groups"] = @[@{@"items":@[]}];
    assert([searchReply(turn,NO) containsString:@"“Blue” on Plex"]);
}

static void checkDisabledLookups(void) {
    FixtureApp *app = [FixtureApp new];
    [app buildWindowWithChats:nil];
    AMSearchTab *tab = [app valueForKey:@"tab"];
    [moduleDefaults() setBool:YES forKey:moduleKey(@"Internet Archive")];
    for (NSString *source in @[@"YouTube", @"Plex", @"TVmaze"]) {
        BOOL plex = [source isEqual:@"Plex"];
        BOOL screen = [source isEqual:@"TVmaze"];
        NSDictionary *plan = @{@"term":@"Blue", @"kind":screen ? @"screen" : @"music", @"plex_only":@(plex)};
        NSMutableDictionary *turn = [@{@"plan":plan, @"items":@[], @"providers":plex ? @[@"Plex"] : @[]} mutableCopy];
        [tab beginSearch:plan];
        // Disable the source after scheduling but before the worker runs.
        tab.lookups.suspended = YES;
        [app fetchCatalogs:turn tab:tab];
        assert([turn[@"groups"] count] == (screen ? 2 : 1));
        [moduleDefaults() setBool:YES forKey:moduleKey(source)];
        tab.lookups.suspended = NO;
        awaitResult(^BOOL{
            return screen ? [turn[@"groups"] count] == 1 && tab.remote.count == 1 :
                [turn[@"groups"] count] == 0;
        });
        NSString *expected = screen ? @"IMDb" : plex ? @"Plex is off" : @"No more sources";
        assert([turn[@"answer"] containsString:expected]);
        if (!screen) assert(!tab.remote.count);
        if ([source isEqual:@"YouTube"]) {
            [app fetchCatalogs:turn tab:tab];
            assert(![turn[@"groups"] count] && [turn[@"answer"] containsString:@"enable more sources"]);
        }
        [moduleDefaults() setBool:NO forKey:moduleKey(source)];
    }
    [moduleDefaults() setBool:NO forKey:moduleKey(@"Internet Archive")];
    [[app valueForKey:@"window"] close];
}

static void checkTransfers(void) {
    FixtureApp *app = [FixtureApp new];
    [app buildWindowWithChats:nil];
    [app updateTabs];
    NSSegmentedControl *tabs = [app valueForKey:@"strip"];
    NSTextField *editor = [app valueForKey:@"editor"];
    editor.stringValue = @"Draft";
    assert(tabs.segmentCount == 1 && ![app valueForKey:@"torrentPage"]);
    [app showTorrents:nil];
    assert(tabs.segmentCount == 2 && tabs.selectedSegment == 1 && editor.hiddenOrHasHiddenAncestor);
    [app closeTab:nil];
    assert(tabs.segmentCount == 1 && !editor.hiddenOrHasHiddenAncestor && [editor.stringValue isEqual:@"Draft"]);
    [app showTorrents:nil];
    NSTextField *state = [app valueForKey:@"torrentState"];
    NSProgressIndicator *bar = [app valueForKey:@"torrentBar"];
    NSButton *stop = [app valueForKey:@"torrentStop"];
    assert(bar.window == [app valueForKey:@"window"] && !stop.enabled && ![app valueForKey:@"settings"]);
    [TestDefaults.standardUserDefaults setBool:YES forKey:@"SkipArchive"];
    assert(!moduleEnabled(@"Internet Archive"));
    [TestDefaults.standardUserDefaults setBool:NO forKey:@"SkipArchive"];
    [app chooseTorrent:nil];
    assert([lastPanel.prompt isEqual:@"Review Torrent"]);
    [app archiveTorrent:[app button:@"Preview" action:NULL data:@"unlicensed"]];
    awaitResult(^BOOL{ return [state.stringValue containsString:@"license"]; });
    dialog = ^NSModalResponse(NSAlert *alert) {
        [(NSTextField *)alert.accessoryView setStringValue:@" magnet:bad "];
        return NSAlertFirstButtonReturn;
    };
    [app pasteMagnet:nil];
    awaitResult(^BOOL{ return [state.stringValue containsString:@"valid v1"]; });
    __block NSModalResponse choice = NSAlertFirstButtonReturn;
    dialog = ^NSModalResponse(NSAlert *alert) {
        assert([alert.informativeText containsString:@"Fixture"]);
        assert(alert.showsSuppressionButton && alert.suppressionButton.state == NSControlStateValueOff);
        return choice;
    };
    [app add:@[@"/fixture/file.torrent"] kind:@"any"];
    awaitResult(^BOOL{ return [state.stringValue containsString:@"cancelled"]; });
    choice = NSAlertThirdButtonReturn;
    [app closeTab:nil];
    editor.stringValue = @"magnet:?xt=fixture";
    [app send:nil];
    awaitResult(^BOOL{ return [state.stringValue containsString:@"Opened"]; });
    assert(!editor.stringValue.length && [openedURL.scheme isEqual:@"magnet"]);
    choice = NSAlertSecondButtonReturn;
    [app prepareTorrent:@{@"path":@"/fixture/file.torrent"}];
    [app closeTab:nil];
    assert(tabs.segmentCount == 2 && tabs.selectedSegment == 0 && !stoppedTransfer);
    awaitResult(^BOOL{ return [state.stringValue isEqual:@"Download complete."]; });
    awaitResult(^BOOL{ return [[app valueForKey:@"library"] count] == 4; });
    assert(!stop.enabled && bar.doubleValue == 1 && ![app valueForKey:@"torrentTimer"]);
    assert(tabs.segmentCount == 2 && tabs.selectedSegment == 0);
    [app cycleTab:nil];
    assert(tabs.selectedSegment == 1 && !bar.hiddenOrHasHiddenAncestor);
    [app cycleTab:nil];
    assert(tabs.selectedSegment == 0 && tabs.segmentCount == 2);
    [app revealTorrent:nil];
    assert([openedURL.path isEqual:@"/fixture/download"]);
    // Tick the active timer before the simulated completion reaches the main queue.
    [app downloadTorrent:NO];
    NSTimer *timer = [app valueForKey:@"torrentTimer"];
    transferProgress = @{@"stage":@"Starting"};
    [timer fire];
    assert([[tabs labelForSegment:1] isEqual:@"Torrents"]);
    transferProgress = @{@"stage":@"Downloading",@"received":@2,@"total":@8};
    [timer fire];
    assert(bar.doubleValue == 0.25 && [[tabs labelForSegment:1] isEqual:@"Torrents · 25%"]);
    transferProgress = @{@"stage":@"Seeding",@"folder":@"/fixture/download"};
    [timer fire];
    assert([[tabs labelForSegment:1] isEqual:@"Torrents · Seeding"]);
    assert([stop.title isEqual:@"Stop Seeding"] && bar.doubleValue == 1);
    [app stopTorrent:nil];
    assert(stoppedTransfer);
    awaitResult(^BOOL{ return !timer.valid; });
    dialog = nil;
    [[app valueForKey:@"settings"] close];
    [[app valueForKey:@"window"] close];
    FixtureApp *reopened = [FixtureApp new];
    [reopened buildWindowWithChats:nil];
    [reopened loadLibrary:@{@"action":@"start",@"restoreDownloads":@YES}];
    NSSegmentedControl *strip = [reopened valueForKey:@"strip"];
    awaitResult(^BOOL{ return strip.segmentCount == 2; });
    assert(strip.selectedSegment == 0 && [[strip labelForSegment:1] isEqual:@"Torrents"]);
    [reopened cycleTab:nil];
    assert([[reopened valueForKey:@"torrentReveal"] isEnabled]);
    [[reopened valueForKey:@"window"] close];
    puts("PASS torrent review, cancellation, external open, import and seeding controls");
}

static void checkConnections(void) {
    AMConnection *plex = [[AMConnection alloc] initWithName:@"Plex"];
    NSTextField *status = [plex valueForKey:@"status"];
    NSButton *primary = [plex valueForKey:@"primary"];
    NSButton *remove = [plex valueForKey:@"remove"];
    assert([status.stringValue isEqual:@"Saved"]);
    [plex check:@{} urls:@[@"offline",@"https://plex.example.org"] index:0];
    assert(!primary.enabled && [remove.title isEqual:@"Cancel"]);
    awaitResult(^BOOL{ return primary.enabled; });
    assert([status.stringValue isEqual:@"Connected"]);
    [plex check:@{} urls:@[@"offline"] index:0];
    awaitResult(^BOOL{ return primary.enabled; });
    assert([status.stringValue isEqual:@"Offline"] && !remove.hidden);
    [plex remove:nil];
    assert([status.stringValue containsString:@"Could not remove"]);
    [plex check:@{} urls:@[@"offline"] index:0];
    [plex remove:nil];
    assert([status.stringValue isEqual:@"Saved"]);
    [plex pair:@{@"action":@"providerConnect",@"client":@"fixture"} remaining:1];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"No secure"]; });

    AMApp *app = [AMApp new];
    [app setValue:status forKey:@"status"];
    NSMutableDictionary *item = [@{@"title":@"Blue",@"track":@"empty",
        @"source":@"Music Assistant",@"version":@0} mutableCopy];
    [TestDefaults.standardUserDefaults setBool:YES forKey:moduleKey(@"Music Assistant")];
    [app play:item];
    assert([status.stringValue containsString:@"Music Assistant is off"]);
    [TestDefaults.standardUserDefaults setBool:NO forKey:moduleKey(@"Music Assistant")];
    [app play:item];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"Search again"]; });
    item[@"version"] = @1;
    [app play:item];
    awaitResult(^BOOL{ return [status.stringValue isEqual:@"No players available."]; });
    NSUInteger ticket = [[app valueForKey:@"selection"] unsignedIntegerValue];
    [app playConnected:item target:@{@"name":@"Kitchen",@"id":@"speaker"} ticket:ticket];
    awaitResult(^BOOL{ return [status.stringValue isEqual:@"Sent Blue to Kitchen"]; });
    item[@"track"] = @"missing";
    [app play:item];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"playback failed"]; });
    [app play:@{@"media":@"missing"}];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"local file is missing"]; });
    assert(![app valueForKey:@"playing"]);
    puts("PASS provider retry, cancellation, stale tracks and playback errors");
}

static void checkSearchPrivacy(void) {
    assert(!savedLocalOnly(@{@"tabs":@[@{@"localOnly":@NO}]}));
    // Never exercise persistence against a real chat file.
    NSString *home = NSProcessInfo.processInfo.environment[@"CFFIXED_USER_HOME"];
    supportFolder = [NSURL fileURLWithPath:home isDirectory:YES];
    assert(home.length && [chatFile().path hasPrefix:[home stringByAppendingString:@"/"]]);
    FixtureApp *app = [FixtureApp new];
    [app buildWindowWithChats:nil];
    [app updateTabs];
    [app render];
    NSButton *privacy = [app valueForKey:@"private"];
    assert(!privacy.superview);
    [[app settingsButton] performClick:nil];
    NSTabView *sections = [app valueForKey:@"settingsTabs"];
    [sections selectTabViewItemWithIdentifier:@"Search"];
    assert([privacy isDescendantOf:sections.selectedTabViewItem.view]);
    [privacy performClick:nil];
    [sections selectTabViewItemWithIdentifier:@"Models"];
    [app renderSettings];
    [sections selectTabViewItemWithIdentifier:@"Search"];
    assert(privacy.state == NSControlStateValueOn);
    [[app valueForKey:@"settings"] close];
    [app newTab:nil];
    assert(privacy.state == NSControlStateValueOn);
    [app saveChats];
    [[app valueForKey:@"window"] close];

    FixtureApp *restored = [FixtureApp new];
    [restored buildWindowWithChats:readChats()];
    [restored updateTabs];
    [restored render];
    NSButton *option = [restored valueForKey:@"private"];
    assert(option.state == NSControlStateValueOn && !option.superview);
    NSTextField *editor = [restored valueForKey:@"editor"];
    editor.stringValue = @"Blue plex";
    [editor sendAction:editor.action to:editor.target];
    AMSearchTab *tab = [restored valueForKey:@"tab"];
    awaitResult(^BOOL{ return [tab.turns.lastObject[@"answer"] containsString:@"Local only"]; });
    assert([tab.plan[@"private"] boolValue] && !tab.turns.lastObject[@"groups"]);
    [[restored settingsButton] performClick:nil];
    [[restored valueForKey:@"settingsTabs"] selectTabViewItemWithIdentifier:@"Search"];
    [option performClick:nil];
    [[restored valueForKey:@"settings"] close];
    [TestDefaults.standardUserDefaults setBool:YES forKey:moduleKey(@"Plex")];
    editor.stringValue = @"Blue plex";
    [editor sendAction:editor.action to:editor.target];
    awaitResult(^BOOL{ return [tab.turns.lastObject[@"answer"] containsString:@"Plex is off"]; });
    assert(!tab.remote.count && ![tab.turns.lastObject[@"groups"] count]);
    [TestDefaults.standardUserDefaults setBool:NO forKey:moduleKey(@"Plex")];
    editor.stringValue = @"Missing plex";
    [editor sendAction:editor.action to:editor.target];
    awaitResult(^BOOL{ return [tab.turns.lastObject[@"answer"] containsString:@"Connect your server"]; });
    editor.stringValue = @"Blue plex";
    [editor sendAction:editor.action to:editor.target];
    awaitResult(^BOOL{ return tab.remote.count == 2; });
    assert(![tab.plan[@"private"] boolValue]);
    NSURL *base = supportFolder;
    supportFolder = chatFile();
    [restored saveChats];
    assert([[[restored valueForKey:@"status"] stringValue] containsString:@"Could not save"]);
    supportFolder = base;
    [[restored valueForKey:@"window"] close];
    puts("PASS Settings → Search, Local only across tabs and disk restore, blocked and enabled Plex searches");
}

static void checkWorkflow(void) {
    FixtureApp *app = [FixtureApp new];
    app.selections = [NSMutableArray array];
    [app buildWindowWithChats:nil];
    [app updateTabs];
    [app render];
    NSWindow *window = [app valueForKey:@"window"];
    [window.contentView layoutSubtreeIfNeeded];
    assert(!window.visible);
    NSTableView *table = [app valueForKey:@"table"];
    NSTableView *chat = [app valueForKey:@"chat"];
    assert(NSMaxX(table.enclosingScrollView.frame) < NSMinX(chat.enclosingScrollView.frame));
    id (^messageView)(NSInteger) = ^id(NSInteger row) {
        return [app tableView:chat viewForTableColumn:nil row:row];
    };
    NSTextField *editor = [app valueForKey:@"editor"];
    NSTextField *status = [app valueForKey:@"status"];
    NSButton *privacy = [app valueForKey:@"private"];
    AMSearchTab *tab = [app valueForKey:@"tab"];
    assert(editor.action == @selector(send:) && editor.target == app);
    assert(table.numberOfRows == 0 && ![[app valueForKey:@"empty"] isHidden]);
    [app add:@[@"/fixture"] kind:@"any"];
    awaitResult(^BOOL{ return table.numberOfRows == 5; });
    assert([status.stringValue isEqual:@"4 new files added"]);
    assert([[app valueForKey:@"empty"] isHidden]);
    id (^view)(NSInteger) = ^id(NSInteger row) {
        return [app tableView:table viewForTableColumn:nil row:row];
    };
    assert([[view(0) stringValue] isEqual:@"Your library"]);
    assert([app tableView:table heightOfRow:0] < [app tableView:table heightOfRow:1]);
    NSStackView *pdf = view(1), *song = view(2), *video = view(4);
    assert([[pdf.arrangedSubviews.lastObject title] isEqual:@"Read PDF"]);
    assert(song.arrangedSubviews.count == 5 && video.arrangedSubviews.count == 3);
    assert([[video.arrangedSubviews.lastObject accessibilityLabel] isEqual:@"Watch “Film”"]);

    void (^send)(NSString *) = ^(NSString *text) {
        editor.stringValue = text;
        [app send:editor];
    };
    send(@"  ");
    send(@"invalid");
    assert(!tab.turns.count && [editor.stringValue isEqual:@"invalid"] && status.stringValue.length);
    send(@"pause");
    assert([tab.turns.lastObject[@"answer"] isEqual:@"Nothing is playing."]);
    send(@"help");
    assert([[messageView(2) stringValue] isEqual:@"help"]);
    assert([[messageView(3) stringValue] isEqual:@"Help text"]);
    assert(table.numberOfRows == 5);
    privacy.state = NSControlStateValueOn;
    send(@"  Blue  ");
    awaitResult(^BOOL{ return app.selections.count == 1; });
    NSDictionary *first = tab.turns.lastObject;
    assert([first[@"message"] isEqual:@"Blue"] && [first[@"note"] containsString:@"Private"]);
    assert(!first[@"groups"] && [app.selections.firstObject isEqual:@"song"]);
    privacy.state = NSControlStateValueOff;
    send(@"all");
    NSDictionary *search = tab.turns.lastObject;
    awaitResult(^BOOL{
        return tab.remote.count == [search[@"groups"] count]-1 && [search[@"groups"][1][@"text"] containsString:@"unavailable"];
    });
    assert([first[@"collapsed"] boolValue] && [search[@"note"] containsString:@"Keyword fallback"]);
    NSArray *rows = [app valueForKey:@"rows"];
    if ([search[@"groups"] count] == 5) {
        NSDictionary *archive = search[@"groups"][4];
        NSStackView *result = view([rows indexOfObjectIdenticalTo:archive]+1);
        AMButton *review = (AMButton *)result.arrangedSubviews[2];
        assert(review.action == @selector(archiveTorrent:) && [review.payload isEqual:@"fixture"]);
    }
    NSInteger index = [[app valueForKey:@"messages"] indexOfObjectIdenticalTo:search];
    NSStackView *question = messageView(index);
    AMButton *toggle = (AMButton *)question.arrangedSubviews.lastObject;
    assert(toggle.action == @selector(toggle:) && toggle.payload == search);
    NSInteger expanded = table.numberOfRows;
    [app toggle:toggle];
    assert(table.numberOfRows == 0);
    question = messageView(index);
    assert([[question.arrangedSubviews.lastObject title] isEqual:@"Show Results"]);
    [app toggle:toggle];
    assert(table.numberOfRows == expanded);
    send(@"why");
    assert([tab.turns.lastObject[@"answer"] isEqual:@"Thinking locally…"]);
    awaitResult(^BOOL{ return tab.turns.lastObject[@"note"] != nil; });
    NSTextField *answer = messageView(chat.numberOfRows-1);
    assert(answer.selectable && [answer.stringValue containsString:@"Line two"]);
    assert([app tableView:chat heightOfRow:chat.numberOfRows-1] > [app tableView:chat heightOfRow:chat.numberOfRows-2]);

    NSDictionary *group = search[@"groups"][2];
    NSInteger book = [rows indexOfObjectIdenticalTo:group]+1;
    NSStackView *bookRow = view(book);
    AMButton *download = (AMButton *)bookRow.arrangedSubviews.lastObject;
    assert(download.action == @selector(keep:));
    [app keep:download];
    assert(!download.enabled);
    awaitResult(^BOOL{ return download.enabled && [search[@"note"] containsString:@"fallback"]; });
    bookRow = view(book);
    assert([[bookRow.arrangedSubviews.lastObject title] isEqual:@"Read EPUB"]);
    assert([group[@"items"][0][@"local"][@"pg"] isEqual:@"84"]);

    [app control:@{@"command":@"next"}];
    assert([app.selections.lastObject isEqual:@"video"]);
    [app control:@{@"command":@"previous"}];
    assert([app.selections.lastObject isEqual:@"song"]);
    [app control:@{@"command":@"select",@"index":@(-1)}];
    assert([app.selections.lastObject isEqual:@"video"]);
    [app control:@{@"command":@"skip"}];
    [app control:@{@"command":@"select",@"index":@3}];
    assert(app.selections.count == 4);
    [app control:@{@"command":@"stop"}];
    assert(![app valueForKey:@"playing"]);
    tab.matches = @[];
    assert([[app control:@{@"command":@"play"}] hasPrefix:@"No playable"]);
    tab.plan = @{@"kind":@"movie"};
    [app control:@{@"command":@"music"}];
    assert([app.selections.lastObject isEqual:@"song"]);

    AMButton *model = [AMButton new];
    model.payload = @{@"action":@"downloadModel",@"id":@"test",@"name":@"Fixture"};
    [app modelAction:model];
    NSTimer *timer = [app valueForKey:@"progressTimer"];
    assert(timer.valid);
    [timer fire];
    assert([[[app valueForKey:@"model"] stringValue] containsString:@"50%"]);
    awaitResult(^BOOL{ return !timer.valid; });
    assert([[[app valueForKey:@"model"] stringValue] containsString:@"Fixture"]);
    send(@"Blue plex");
    awaitResult(^BOOL{ return tab.remote.count == 2; });
    assert([tab.turns.lastObject[@"answer"] containsString:@"2 tracks"]);
    assert(table.numberOfRows == 3);
    [TestDefaults.standardUserDefaults setBool:YES forKey:moduleKey(@"Plex")];
    send(@"play the second one");
    assert([tab.turns.lastObject[@"answer"] containsString:@"Plex is off"]);
    [TestDefaults.standardUserDefaults setBool:NO forKey:moduleKey(@"Plex")];
    send(@"play the second one");
    assert([app.selections.lastObject isEqual:@"2"]);
    send(@"aphex twin");
    awaitResult(^BOOL{ return [tab.turns.lastObject[@"answer"] containsString:@"2 tracks by Aphex Twin on Plex"]; });
    assert([tab.turns.lastObject[@"answer"] containsString:@"First"]);
    NSStackView *trackRow = view(2);
    NSStackView *labels = (NSStackView *)trackRow.arrangedSubviews[1];
    AMButton *title = (AMButton *)labels.arrangedSubviews.firstObject;
    AMButton *icon = (AMButton *)trackRow.arrangedSubviews.lastObject;
    assert([title.title isEqual:@"First"] && !title.bordered && icon.image && !icon.title.length);
    FixtureApp *reopenedPlex = [FixtureApp new];
    reopenedPlex.selections = [NSMutableArray array];
    [reopenedPlex buildWindowWithChats:chatSnapshot(@[tab],tab,NO)];
    [reopenedPlex render];
    NSTableView *savedTable = [reopenedPlex valueForKey:@"table"];
    NSStackView *savedRow = (NSStackView *)[reopenedPlex tableView:savedTable viewForTableColumn:nil row:1];
    AMButton *savedPlay = (AMButton *)savedRow.arrangedSubviews.lastObject;
    NSStackView *savedLabels = (NSStackView *)savedRow.arrangedSubviews[1];
    AMButton *savedTitle = (AMButton *)savedLabels.arrangedSubviews.firstObject;
    assert(savedPlay.image && !savedPlay.payload[@"track"] && savedTitle.action == savedPlay.action);
    NSButton *localOnly = [reopenedPlex valueForKey:@"private"];
    localOnly.state = NSControlStateValueOn;
    [savedPlay performClick:nil];
    assert([[[reopenedPlex valueForKey:@"status"] stringValue] containsString:@"Local only"]);
    localOnly.state = NSControlStateValueOff;
    [moduleDefaults() setBool:YES forKey:moduleKey(@"Plex")];
    [savedPlay performClick:nil];
    assert([[[reopenedPlex valueForKey:@"status"] stringValue] containsString:@"Plex is off"]);
    [moduleDefaults() setBool:NO forKey:moduleKey(@"Plex")];
    [savedPlay performClick:nil];
    awaitResult(^BOOL{ return [reopenedPlex.selections.lastObject isEqual:@"11"]; });
    [savedTitle performClick:nil];
    awaitResult(^BOOL{ return reopenedPlex.selections.count == 2; });
    NSMutableDictionary *ambiguous = [savedPlay.payload mutableCopy];
    ambiguous[@"plexPlan"] = @{@"term":@"duplicates",@"private":@NO};
    [reopenedPlex playRow:[reopenedPlex playButton:ambiguous]];
    awaitResult(^BOOL{ return [[[reopenedPlex valueForKey:@"status"] stringValue] containsString:@"Search Plex again"]; });
    assert(reopenedPlex.selections.count == 2);
    [[reopenedPlex valueForKey:@"window"] close];
    assert(title.payload == icon.payload && title.action == icon.action);
    [title performClick:nil];
    assert([app.selections.lastObject isEqual:@"11"]);
    send(@"play the second one");
    assert([app.selections.lastObject isEqual:@"12"]);
    window.delegate = nil;
    [window close];
    puts("PASS offline library, chat, catalog, save, playback selection and model lifecycle");
}
