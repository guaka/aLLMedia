// Included in AMApp so completed transfers use the same import path as dropped files.
- (void)setupTorrents:(NSView *)view {
    NSStackView *open = stack(@[[self button:@"Open Torrent…" action:@selector(chooseTorrent:) data:nil],
        [self button:@"Paste Magnet…" action:@selector(pasteMagnet:) data:nil]],NO,8);
    _torrentState = [NSTextField wrappingLabelWithString:_torrentFolder ? @"Downloads available" : @"No active transfer"];
    _torrentBar = [NSProgressIndicator new];
    _torrentBar.indeterminate = NO;
    _torrentBar.maxValue = 1;
    _torrentBar.accessibilityLabel = @"Torrent download progress";
    _torrentStop = [self button:@"Cancel Download" action:@selector(stopTorrent:) data:nil];
    _torrentReveal = [self button:@"Show in Finder" action:@selector(revealTorrent:) data:nil];
    _torrentStop.enabled = NO;
    _torrentReveal.enabled = _torrentFolder != nil;
    NSStackView *controls = stack(@[_torrentStop,_torrentReveal],NO,8);
    NSTextField *notice = [NSTextField wrappingLabelWithString:
        @"Download only media you have permission to use. Peers and trackers can see your IP address. The built-in client downloads supported media from one torrent at a time (16 GiB maximum). Sharing is off by default. Keep aLLMedia open until the transfer finishes."];
    notice.textColor = NSColor.secondaryLabelColor;
    NSStackView *page = stack(@[label(@"Torrents",21,NSFontWeightSemibold),open,
                                _torrentState,_torrentBar,controls,notice],YES,14);
    [view addSubview:page];
    for (NSView *row in @[_torrentState,_torrentBar,notice])
        [row.widthAnchor constraintEqualToAnchor:page.widthAnchor].active = YES;
    [NSLayoutConstraint activateConstraints:@[
        [page.topAnchor constraintEqualToAnchor:view.topAnchor constant:24],
        [page.leadingAnchor constraintEqualToAnchor:view.leadingAnchor constant:24],
        [page.trailingAnchor constraintEqualToAnchor:view.trailingAnchor constant:-24]
    ]];
}

- (void)toggleArchive:(NSButton *)sender {
    [NSUserDefaults.standardUserDefaults setBool:sender.state!=NSControlStateValueOn forKey:@"SkipArchive"];
}

- (void)showTorrents:(id)sender {
    if (!_torrentPage) {
        _torrentPage = [NSView new];
        _torrentPage.translatesAutoresizingMaskIntoConstraints = NO;
        [_window.contentView addSubview:_torrentPage];
        [NSLayoutConstraint activateConstraints:@[
            [_torrentPage.topAnchor constraintEqualToAnchor:_chatPane.topAnchor],
            [_torrentPage.bottomAnchor constraintEqualToAnchor:_chatPane.bottomAnchor],
            [_torrentPage.leadingAnchor constraintEqualToAnchor:_chatPane.leadingAnchor],
            [_torrentPage.trailingAnchor constraintEqualToAnchor:_chatPane.trailingAnchor]
        ]];
        [self setupTorrents:_torrentPage];
    }
    [_window makeKeyAndOrderFront:nil];
    [_window makeFirstResponder:nil];
    _chatPane.hidden = YES;
    _torrentPage.hidden = NO;
    [self updateTabs];
}

- (void)chooseTorrent:(id)sender {
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.prompt = @"Review Torrent";
    if ([panel runModal] == NSModalResponseOK) [self prepareTorrent:@{@"path":panel.URL.path}];
}

- (void)pasteMagnet:(id)sender {
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Paste a magnet link";
    NSTextField *link = [[NSTextField alloc] initWithFrame:NSMakeRect(0,0,410,24)];
    link.placeholderString = @"magnet:?xt=urn:btih:…";
    alert.accessoryView = link;
    [alert addButtonWithTitle:@"Review"];
    [alert addButtonWithTitle:@"Cancel"];
    alert.window.initialFirstResponder = link;
    if ([alert runModal] == NSAlertFirstButtonReturn)
        [self prepareTorrent:@{@"magnet":[link.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]}];
}

- (void)archiveTorrent:(AMButton *)sender {
    [self prepareTorrent:@{@"archive":sender.payload}];
}

- (void)prepareTorrent:(NSDictionary *)input {
    [self showTorrents:nil];
    if (_torrentBusy) { NSBeep(); return; }
    _torrentBusy = YES;
    _torrentState.stringValue = @"Checking torrent…";
    _torrentBar.doubleValue = 0;
    NSMutableDictionary *data = [input mutableCopy];
    data[@"action"] = @"torrentPrepare";
    request(data, ^(NSDictionary *preview) {
        if (!preview) {
            self->_torrentBusy = NO;
            [self updateTabs];
            self->_torrentState.stringValue = input[@"archive"] ?
                @"Could not verify the license or torrent. Check the Internet Archive item page." :
                @"Choose a valid v1 torrent or magnet. Unsafe paths or oversized torrents are unsupported.";
            return;
        }
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"Review BitTorrent transfer";
        alert.informativeText = [preview[@"description"] stringByAppendingString:
            @"\n\nConfirm you have permission to download this media. Peers and trackers can see your IP address. An external app uses its own sharing settings."];
        alert.showsSuppressionButton = YES;
        alert.suppressionButton.title = @"Allow uploads and seed until stopped in aLLMedia";
        alert.suppressionButton.state = NSControlStateValueOff;
        [alert addButtonWithTitle:@"Cancel"];
        [alert addButtonWithTitle:@"Download in aLLMedia"];
        [alert addButtonWithTitle:@"Open in Default App"];
        NSModalResponse choice = [alert runModal];
        if (choice == NSAlertThirdButtonReturn) {
            request(@{@"action":@"torrentExternal"},^(NSDictionary *r){
                self->_torrentBusy = NO;
                [self updateTabs];
                NSURL *url = r[@"path"] ? [NSURL fileURLWithPath:r[@"path"]] :
                    (r[@"magnet"] ? [NSURL URLWithString:r[@"magnet"]] : nil);
                self->_torrentState.stringValue = url && [NSWorkspace.sharedWorkspace openURL:url] ?
                    @"Opened in the default app." : @"No default torrent app available.";
            });
        } else if (choice == NSAlertSecondButtonReturn) {
            [self downloadTorrent:alert.suppressionButton.state==NSControlStateValueOn];
        } else {
            self->_torrentBusy = NO;
            [self updateTabs];
            self->_torrentState.stringValue = @"Transfer cancelled.";
        }
    });
}

- (void)revealTorrent:(id)sender {
    if (_torrentFolder) [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:_torrentFolder]];
}

- (void)importTorrent:(NSString *)folder {
    if (!folder || [_torrentFolder isEqual:folder]) return;
    _torrentFolder = folder;
    _torrentReveal.enabled = YES;
    [self add:@[folder] kind:@"any"];
}

- (void)refreshTorrent:(NSTimer *)timer {
    NSDictionary *r = AMCall(@{@"action":@"torrentStatus"});
    if (!r[@"stage"]) return;
    double received = [r[@"received"] doubleValue], total = [r[@"total"] doubleValue];
    if (r[@"folder"]) {
        [self importTorrent:r[@"folder"]];
        _torrentStop.title = @"Stop Seeding";
        _torrentBar.doubleValue = 1;
    } else if (total > 0) _torrentBar.doubleValue = received/total;
    _torrentState.stringValue = total > 0 ? [NSString stringWithFormat:@"%@ · %.1f / %.1f MiB",
        r[@"stage"],received/1048576,total/1048576] : r[@"stage"];
    if (_torrentTimer && [self hasTorrentTab]) {
        NSString *title = r[@"folder"] ? @"Torrents · Seeding" : total > 0 ?
            [NSString stringWithFormat:@"Torrents · %.0f%%",100*_torrentBar.doubleValue] : @"Torrents";
        [_strip setLabel:title forSegment:_tabs.count];
    }
}

- (void)stopTorrent:(id)sender {
    _torrentStop.enabled = NO;
    AMCall(@{@"action":@"torrentStatus",@"stop":@YES});
}

- (void)downloadTorrent:(BOOL)seed {
    _torrentBusy = YES;
    _torrentStop.title = @"Cancel Download";
    _torrentStop.enabled = YES;
    _torrentState.stringValue = @"Starting…";
    _torrentTimer = [NSTimer scheduledTimerWithTimeInterval:0.5 target:self selector:@selector(refreshTorrent:) userInfo:nil repeats:YES];
    request(@{@"action":@"torrentRun",@"seed":@(seed)},^(NSDictionary *r){
        [self->_torrentTimer invalidate];
        self->_torrentTimer = nil;
        self->_torrentBusy = self->_torrentStop.enabled = NO;
        [self importTorrent:r[@"folder"]];
        [self updateTabs];
        self->_torrentBar.doubleValue = r[@"folder"] ? 1 : 0;
        self->_torrentState.stringValue = r[@"folder"] ? @"Download complete." :
            r[@"cancelled"] ? @"Download cancelled." : r[@"error"] ?: @"Could not start transfer.";
    });
}
