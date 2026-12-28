static NSUserDefaults *moduleDefaults(void) {
#ifdef ALLMEDIA_E2E
    // macOS preferences can outlive the isolated HOME used by the test driver.
    NSString *home = NSProcessInfo.processInfo.environment[@"ALLMEDIA_E2E_HOME"];
    return [[NSUserDefaults alloc] initWithSuiteName:[@"org.allmedia.e2e." stringByAppendingString:home.lastPathComponent]];
#else
    return NSUserDefaults.standardUserDefaults;
#endif
}

// Negative preferences keep existing installations enabled by default.
static NSString *moduleKey(NSString *name) {
    if ([name isEqual:@"Internet Archive"]) return @"SkipArchive";
    return [@"SkipModule." stringByAppendingString:name];
}

static BOOL moduleEnabled(NSString *name) {
    return ![moduleDefaults() boolForKey:moduleKey(name)];
}

static BOOL lookupEnabled(NSString *kind) {
    if ([kind isEqual:@"movie"]) return moduleEnabled(@"IMDb") || moduleEnabled(@"Wikipedia");
    NSDictionary *names = @{@"series":@"TVmaze", @"music":@"YouTube", @"book":@"Open Library"};
    return moduleEnabled(names[kind] ?: kind);
}

static void setupModules(NSView *view, id target) {
    NSTextField *hint = [NSTextField wrappingLabelWithString:
        @"Choose where to search. Turning a service off keeps its saved connection. Local only pauses all online searches."];
    hint.textColor = NSColor.secondaryLabelColor;
    NSStackView *page = stack(@[hint],YES,10);
    [view addSubview:page];
    [NSLayoutConstraint activateConstraints:@[
        [page.topAnchor constraintEqualToAnchor:view.topAnchor constant:24],
        [page.leadingAnchor constraintEqualToAnchor:view.leadingAnchor constant:24],
        [page.trailingAnchor constraintEqualToAnchor:view.trailingAnchor constant:-24],
        [hint.widthAnchor constraintEqualToAnchor:page.widthAnchor]
    ]];
    for (NSString *name in @[@"Plex",@"Music Assistant",@"YouTube",@"Internet Archive",
                             @"Open Library",@"TVmaze",@"IMDb",@"Wikipedia"]) {
        NSSwitch *toggle = [NSSwitch new];
        toggle.identifier = name;
        [toggle setAccessibilityLabel:name];
        toggle.state = moduleEnabled(name) ? NSControlStateValueOn : NSControlStateValueOff;
        toggle.target = target;
        toggle.action = @selector(toggleModule:);
        NSStackView *row = stack(@[resultIcon(@{@"source":name}),label(name,14,NSFontWeightMedium),spacer(),toggle],NO,10);
        [page addArrangedSubview:row];
        [row.widthAnchor constraintEqualToAnchor:page.widthAnchor].active = YES;
    }
}
