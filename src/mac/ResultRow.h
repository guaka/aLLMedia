static NSImageView *resultIcon(NSDictionary *data) {
    NSString *source = data[@"source"] ?: @"";
    NSString *kind = data[@"kind"] ?: @"";
    NSDictionary *sources = @{
        @"Internet Archive": @[@"building.columns.fill", NSColor.secondaryLabelColor],
        @"YouTube": @[@"play.rectangle.fill", NSColor.systemRedColor],
        @"IMDb": @[@"film.fill", NSColor.systemYellowColor],
        @"Wikipedia": @[@"w.square", NSColor.labelColor],
        @"Open Library": @[@"books.vertical.fill", NSColor.systemTealColor],
        @"TVmaze": @[@"tv.fill", NSColor.systemPurpleColor],
        @"Plex": @[@"chevron.right.circle.fill", NSColor.systemOrangeColor],
        @"Music Assistant": @[@"waveform.circle.fill", NSColor.systemBlueColor]
    };
    NSDictionary *local = @{@"book":@"book", @"music":@"music.note", @"series":@"tv", @"movie":@"film"};
    NSArray *style = sources[source];
    NSString *symbol = style.firstObject ?: local[kind] ?: @"globe";
    NSString *name = source.length ? source : (kind.length ? kind.capitalizedString : @"Library");
    NSImage *icon = [NSImage imageWithSystemSymbolName:symbol accessibilityDescription:name];
    if (!icon) icon = [NSImage imageWithSystemSymbolName:@"globe" accessibilityDescription:name];
    NSImageView *view = [NSImageView imageViewWithImage:icon];
    view.symbolConfiguration = [NSImageSymbolConfiguration configurationWithPointSize:18 weight:NSFontWeightMedium];
    view.contentTintColor = style.lastObject ?: NSColor.controlAccentColor;
    view.toolTip = name;
    [view setAccessibilityLabel:name];
    [view.widthAnchor constraintEqualToConstant:28].active = YES;
    return view;
}

// Let the text column fill the row before truncating either label.
static NSStackView *resultLabels(NSTextField *title, NSTextField *detail) {
    NSStackView *labels = stack(@[title,detail],YES,3);
    for (NSTextField *field in @[title,detail]) {
        [field.widthAnchor constraintEqualToAnchor:labels.widthAnchor].active = YES;
        [field setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];
        field.toolTip = field.stringValue;
    }
    [labels setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [labels setContentCompressionResistancePriority:200 forOrientation:NSLayoutConstraintOrientationHorizontal];
    return labels;
}
