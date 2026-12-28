// Included by the native control test after App.m. No window is shown.
static void checkResultRows(void) {
    AMApp *app = [AMApp new];
    NSTableView *table = [NSTableView new];
    NSDictionary *styles = @{
        @"YouTube": NSColor.systemRedColor, @"IMDb": NSColor.systemYellowColor,
        @"TVmaze": NSColor.systemPurpleColor, @"Wikipedia": NSColor.labelColor,
        @"Open Library": NSColor.systemTealColor, @"Plex": NSColor.systemOrangeColor,
        @"Music Assistant": NSColor.systemBlueColor
    };
    for (NSString *source in styles) {
        NSDictionary *data = @{@"source":source, @"title":@"A considerably longer title than its subtitle",
                               @"detail":@"2001", @"kind":@"music"};
        [app setValue:[@[data] mutableCopy] forKey:@"rows"];
        NSStackView *row = (NSStackView *)[app tableView:table viewForTableColumn:nil row:0];
        NSImageView *icon = (NSImageView *)row.arrangedSubviews.firstObject;
        assert(icon.image && [icon.contentTintColor isEqual:styles[source]]);
        assert([icon.accessibilityLabel isEqual:source] && [icon.toolTip isEqual:source]);
        assert(row.arrangedSubviews.count == 2);
        NSStackView *labels = (NSStackView *)row.arrangedSubviews[1];
        NSTextField *title = (NSTextField *)labels.arrangedSubviews.firstObject;
        NSTextField *detail = (NSTextField *)labels.arrangedSubviews.lastObject;
        [row setFrameSize:NSMakeSize(640,58)];
        [row layoutSubtreeIfNeeded];
        assert(title.frame.size.width >= title.intrinsicContentSize.width);
        assert(detail.frame.size.width >= 550);
        [row setFrameSize:NSMakeSize(220,58)];
        [row layoutSubtreeIfNeeded];
        assert(title.frame.size.width < title.intrinsicContentSize.width);
        assert([title.toolTip isEqual:data[@"title"]]);
    }
    NSImageView *local = resultIcon(@{@"kind":@"music"});
    assert([local.toolTip isEqual:@"Music"]);
    assert([resultIcon(@{@"source":@"Other"}).toolTip isEqual:@"Other"]);
    NSDictionary *track = @{@"kind":@"music",@"title":@"Blue",@"media":@"local-token"};
    NSDictionary *match = @{@"source":@"YouTube",@"title":@"Blue",@"local":track};
    [app setValue:[@[match] mutableCopy] forKey:@"rows"];
    NSStackView *matched = (NSStackView *)[app tableView:table viewForTableColumn:nil row:0];
    AMButton *play = (AMButton *)matched.arrangedSubviews.lastObject;
    assert([play.title isEqual:@"Play"] && play.action == @selector(playRow:));
    assert([play.payload isEqual:track]);
    [matched setFrameSize:NSMakeSize(640,58)];
    [matched layoutSubtreeIfNeeded];
    // Older AppKit versions extend button shadows beyond the layout bounds.
    NSRect button = [play alignmentRectForFrame:play.frame];
    NSRect bounds = [play.superview convertRect:matched.bounds fromView:matched];
    assert(NSMinX(button) >= NSMinX(bounds)-1 && NSMaxX(button) <= NSMaxX(bounds)+1);
    assert(NSWidth(button)+1 >= play.intrinsicContentSize.width);
    puts("PASS source icons, accessibility and wide/narrow result rows");
}

static void checkChatRecovery(void) {
    NSMutableArray *history = [NSMutableArray array];
    for (int i = 0; i < 35; i++) [history addObject:@{@"message":@(i).stringValue}];
    [history addObjectsFromArray:@[NSNull.null,@"bad",@{@"message":@42}]];
    NSArray *recent = chatHistory(history);
    assert(recent.count == 30);
    assert([recent.firstObject[@"message"] isEqual:@"5"]);
    assert([recent.lastObject[@"message"] isEqual:@"34"]);

    NSDictionary *search = @{@"message":@"本 📚", @"collapsed":@YES,
        @"plan":@{@"term":@"本",@"kind":@"book",@"play":@YES},
        @"groups":@[NSNull.null,@{@"items":@[@{@"title":@"本",@"source":@"Open Library",
            @"url":@"https://invalid.example",@"pg":@"123",@"local":@{@"media":@"old"}}]}]};
    NSDictionary *pending = @{@"message":@"Why?",@"answer":@"Thinking locally…"};
    NSDictionary *state = @{@"selected":@999,@"tabs":@[NSNull.null,
        @{@"draft":@"新規 🎵",@"turns":@[search,pending]},@{@"draft":@123,@"turns":NSNull.null}]};
    NSMutableArray *tabs = [NSMutableArray array];
    AMSearchTab *active = restoreChats(state,tabs);
    assert(tabs.count == 2 && active == tabs.firstObject);
    assert([active.draft isEqual:@"新規 🎵"] && ![tabs.lastObject draft]);
    assert([active.plan[@"private"] boolValue] && ![active.plan[@"play"] boolValue]);
    assert([active.turns.firstObject[@"collapsed"] boolValue]);
    assert([active.turns.lastObject[@"answer"] isEqual:@"Reply interrupted."]);
    assert(active.matches.count == 1 && [active.matches.firstObject count] == 2);
    assert([active.matches.firstObject[@"source"] isEqual:@"Open Library"]);
    NSDictionary *once = chatSnapshot(tabs,active);
    NSMutableArray *again = [NSMutableArray array];
    AMSearchTab *selected = restoreChats(once,again);
    assert([chatSnapshot(again,selected) isEqual:once]);
    puts("PASS history limit, interrupted replies, corrupt entries and repeat restoration");
}
