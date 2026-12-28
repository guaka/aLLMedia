// Use the same result group for the reply and a numbered playback follow-up.
static NSArray *suggestedTracks(NSDictionary *turn) {
    for (NSDictionary *group in turn[@"groups"]) {
        NSArray *items = group[@"items"];
        if (items.firstObject[@"track"]) return items;
    }
    return nil;
}

static NSString *searchReply(NSDictionary *turn, BOOL localOnly) {
    NSString *term = turn[@"plan"][@"term"];
    NSArray *local = turn[@"items"];
    if (local.count == 1)
        return [NSString stringWithFormat:@"I found “%@” on this Mac.",local.firstObject[@"title"]];
    if (local.count)
        return [NSString stringWithFormat:@"I found %lu matches on this Mac, including “%@”.",
            (unsigned long)local.count,local.firstObject[@"title"]];
    if (localOnly)
        return [NSString stringWithFormat:@"I don’t see “%@” on this Mac. Try a shorter title, or check Settings → Search if you’d like to look elsewhere.",term];

    NSArray *tracks = suggestedTracks(turn);
    if (tracks.count) {
        NSDictionary *first = tracks.firstObject;
        NSString *artist = first[@"detail"];
        BOOL exact = artist.length && [artist caseInsensitiveCompare:term] == NSOrderedSame;
        for (NSDictionary *track in tracks) if (![track[@"detail"] isEqual:artist]) exact = NO;
        NSString *match = exact ? [@"by " stringByAppendingString:artist] :
            [NSString stringWithFormat:@"matching “%@”",term];
        if (tracks.count == 1)
            return [NSString stringWithFormat:@"I found “%@” on %@. Click the title to listen.",first[@"title"],first[@"source"]];
        return [NSString stringWithFormat:@"I found %lu tracks %@ on %@. How about “%@” to start? Click the title or say “play the first one”.",
            (unsigned long)tracks.count,match,first[@"source"],first[@"title"]];
    }

    BOOL pending = ![turn[@"groups"] count], failed = NO;
    NSDictionary *sample = nil;
    for (NSDictionary *group in turn[@"groups"]) {
        if (!group[@"items"]) pending = YES;
        if ([group[@"failed"] boolValue]) failed = YES;
        if (!sample) sample = [group[@"items"] firstObject];
    }
    if (pending) return [NSString stringWithFormat:@"Let me look for “%@” in your other sources.",term];
    if (sample) return [NSString stringWithFormat:@"I found “%@” on %@. Is that what you had in mind?",sample[@"title"],sample[@"source"]];
    if ([turn[@"plan"][@"plex_only"] boolValue])
        return failed ? @"I couldn’t reach Plex. Check your server in Settings → Plex and try again." :
            [NSString stringWithFormat:@"I couldn’t find “%@” on Plex. Do you know another title or artist?",term];
    if (failed) return @"I didn’t find a match, but some sources didn’t respond. Try again in a moment.";
    return [NSString stringWithFormat:@"I couldn’t find “%@”. Try a shorter title or a different spelling.",term];
}
