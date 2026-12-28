// Only retain display metadata. Media tokens belong to one library session.
static NSArray *chatResults(id rows) {
    NSMutableArray *results = [NSMutableArray array];
    if (![rows isKindOfClass:NSArray.class]) return results;
    for (id row in rows) {
        if (![row isKindOfClass:NSDictionary.class] || ![row[@"title"] isKindOfClass:NSString.class]) continue;
        NSMutableDictionary *item = [NSMutableDictionary dictionary];
        for (NSString *key in @[@"title", @"detail", @"source"]) {
            if ([row[key] isKindOfClass:NSString.class]) item[key] = row[key];
        }
        [results addObject:item];
        if (results.count == 140) break;
    }
    return results;
}

static NSMutableDictionary *chatTurn(id row) {
    if (![row isKindOfClass:NSDictionary.class] || ![row[@"message"] isKindOfClass:NSString.class]) return nil;
    NSMutableDictionary *turn = [@{@"message":row[@"message"]} mutableCopy];
    if ([row[@"answer"] isKindOfClass:NSString.class]) {
        turn[@"answer"] = [row[@"answer"] isEqual:@"Thinking locally…"] ? @"Reply interrupted." : row[@"answer"];
    }
    id plan = row[@"plan"];
    if ([plan isKindOfClass:NSDictionary.class] && [plan[@"term"] isKindOfClass:NSString.class]
        && [plan[@"kind"] isKindOfClass:NSString.class]) {
        NSMutableDictionary *savedPlan = [@{@"term":plan[@"term"], @"kind":plan[@"kind"],
                          @"private":@(![plan[@"private"] isEqual:@NO]), @"play":@NO} mutableCopy];
        if ([plan[@"plex_only"] isEqual:@YES]) savedPlan[@"plex_only"] = @YES;
        turn[@"plan"] = savedPlan;
        turn[@"collapsed"] = @([row[@"collapsed"] isEqual:@YES]);
        NSMutableArray *items = [chatResults(row[@"items"]) mutableCopy];
        if ([row[@"groups"] isKindOfClass:NSArray.class]) {
            for (id group in row[@"groups"]) {
                if ([group isKindOfClass:NSDictionary.class]) [items addObjectsFromArray:chatResults(group[@"items"])];
            }
        }
        turn[@"items"] = items;
        turn[@"note"] = @"Previous results · Search again to refresh";
    }
    return turn;
}

static NSArray *chatHistory(id rows) {
    NSMutableArray *history = [NSMutableArray array];
    if (![rows isKindOfClass:NSArray.class]) return history;
    for (id row in [rows reverseObjectEnumerator]) {
        NSDictionary *turn = chatTurn(row);
        if (turn) [history insertObject:turn atIndex:0];
        if (history.count == 30) break;
    }
    return history;
}

static BOOL savedLocalOnly(id state) {
    if (![state isKindOfClass:NSDictionary.class]) return NO;
    if (state[@"localOnly"]) return [state[@"localOnly"] isEqual:@YES];
    // Older versions stored the preference separately in every chat.
    if ([state[@"tabs"] isKindOfClass:NSArray.class]) {
        for (id entry in state[@"tabs"])
            if ([entry isKindOfClass:NSDictionary.class] && [entry[@"localOnly"] isEqual:@YES]) return YES;
    }
    return NO;
}

static NSDictionary *chatSnapshot(NSArray<AMSearchTab *> *tabs, AMSearchTab *active, BOOL localOnly) {
    NSMutableArray *chats = [NSMutableArray array];
    for (AMSearchTab *tab in tabs) {
        NSString *draft = tab.draft ?: @"";
        if ([[draft stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet].lowercaseString
                hasPrefix:@"magnet:"]) draft = @"";
        [chats addObject:@{@"turns":chatHistory(tab.turns), @"draft":draft,
                           @"scroll":@(tab.origin.y)}];
    }
    return @{@"tabs":chats, @"selected":@([tabs indexOfObjectIdenticalTo:active]), @"localOnly":@(localOnly)};
}

#ifdef ALLMEDIA_E2E
// Foundation can ignore HOME on macOS. The driver requires this symbol at link time.
NSURL *testApplicationSupport(void) {
    NSString *home = NSProcessInfo.processInfo.environment[@"ALLMEDIA_E2E_HOME"];
    return [NSURL fileURLWithPath:[home stringByAppendingPathComponent:@"Library/Application Support"]];
}
#endif

static NSURL *chatFile(void) {
#ifdef ALLMEDIA_E2E
    NSURL *base = testApplicationSupport();
#else
    NSURL *base = [NSFileManager.defaultManager URLsForDirectory:NSApplicationSupportDirectory
                                                      inDomains:NSUserDomainMask].firstObject;
#endif
    return [base URLByAppendingPathComponent:@"aLLMedia/chats-v1.json"];
}

static NSDictionary *readChats(void) {
    NSData *data = [NSData dataWithContentsOfURL:chatFile()];
    return data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL] : nil;
}

static BOOL writeChats(NSDictionary *state) {
    NSURL *file = chatFile();
    if (![NSFileManager.defaultManager createDirectoryAtURL:file.URLByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:NULL]) return NO;
    NSData *data = [NSJSONSerialization dataWithJSONObject:state options:0 error:NULL];
    return [data writeToURL:file options:NSDataWritingAtomic error:NULL];
}

static AMSearchTab *restoreChats(id state, NSMutableArray<AMSearchTab *> *tabs) {
    if (![state isKindOfClass:NSDictionary.class] || ![state[@"tabs"] isKindOfClass:NSArray.class]) return nil;
    for (id entry in state[@"tabs"]) {
        if (![entry isKindOfClass:NSDictionary.class]) continue;
        AMSearchTab *tab = [AMSearchTab new];
        if ([entry[@"draft"] isKindOfClass:NSString.class]) tab.draft = entry[@"draft"];
        if ([entry[@"scroll"] isKindOfClass:NSNumber.class]) tab.origin = NSMakePoint(0,[entry[@"scroll"] doubleValue]);
        [tab.turns addObjectsFromArray:chatHistory(entry[@"turns"])];
        for (NSDictionary *turn in tab.turns.reverseObjectEnumerator) {
            if (!turn[@"plan"]) continue;
            tab.plan = turn[@"plan"];
            tab.matches = turn[@"items"];
            break;
        }
        [tabs addObject:tab];
    }
    NSUInteger index = [state[@"selected"] isKindOfClass:NSNumber.class] ? [state[@"selected"] unsignedIntegerValue] : 0;
    return index < tabs.count ? tabs[index] : tabs.firstObject;
}
