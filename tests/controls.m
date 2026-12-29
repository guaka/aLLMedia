#import "platform.h"
#import <PDFKit/PDFKit.h>
#include <assert.h>
#include <unistd.h>
#include "chat-results.h"
#include "workflow.h"

// Keep the control tests offline and independent of user storage.
static NSDictionary *position;
static NSData *pdfBytes;
static BOOL rejectPosition;
static NSDictionary *plexStatus;
char *am_call(const char *input) {
    NSData *request = [NSData dataWithBytes:input length:strlen(input)];
    NSDictionary *data = [NSJSONSerialization JSONObjectWithData:request options:0 error:NULL];
    if ([data[@"action"] isEqual:@"plexStatus"]) {
        if (!plexStatus) return NULL;
        NSData *bytes = [NSJSONSerialization dataWithJSONObject:plexStatus options:0 error:NULL];
        return strndup(bytes.bytes,bytes.length);
    }
    if ([data[@"action"] isEqual:@"providerSettings"]) {
        return strdup([data[@"provider"] isEqual:@"Plex"] ? "{\"url\":\"https://plex.example.org\"}" : "{\"url\":\"\"}");
    }
    if (![data[@"action"] isEqual:@"position"]) {
        NSDictionary *response = fixtureResponse(data);
        if (!response) return NULL;
        NSData *bytes = [NSJSONSerialization dataWithJSONObject:response options:0 error:NULL];
        return strndup(bytes.bytes,bytes.length);
    }
    assert([data[@"action"] isEqual:@"position"] && [data[@"key"] isEqual:@"fixture"]);
    if (rejectPosition) return NULL;
    if (data[@"position"]) position = data[@"position"];
    NSData *result = [NSJSONSerialization dataWithJSONObject:@{@"value":position ?: @{}} options:0 error:NULL];
    return strndup(result.bytes,result.length);
}
void am_release(char *value) { free(value); }
void am_read(const char *identifier, bool downloaded, bool pdf,
             void (*consume)(const uint8_t *, size_t, const char *, void *), void *context) {
    assert(!downloaded && pdf && !strcmp(identifier,"local"));
    consume(pdfBytes.bytes,pdfBytes.length,"fixture",context);
}

static NSView *findView(NSView *view, Class type) {
    if ([view isKindOfClass:type]) return view;
    for (NSView *child in view.subviews) {
        NSView *match = findView(child,type);
        if (match) return match;
    }
    return nil;
}

// Simulate Bonjour delegate callbacks without starting discovery or DNS.
@interface FixtureService : NSNetService
@property(nonatomic) NSUInteger resolutions;
@end
@implementation FixtureService
- (void)scheduleInRunLoop:(NSRunLoop *)loop forMode:(NSString *)mode {}
- (void)resolveWithTimeout:(NSTimeInterval)timeout { self.resolutions++; }
- (NSString *)hostName { return @"Kitchen.local."; }
- (NSArray *)addresses { return @[]; }
- (NSData *)TXTRecordData { return nil; }
@end

static void checkDiscovery(void) {
    struct sockaddr_in ip = {.sin_family=AF_INET};
    inet_pton(AF_INET,"192.168.1.23",&ip.sin_addr);
    NSData *ipData = [NSData dataWithBytes:&ip length:sizeof(ip)];
    NSData *txt = [NSNetService dataFromTXTRecordDictionary:@{
        @"base_url":[@"https://192.168.1.23:9900" dataUsingEncoding:NSUTF8StringEncoding]}];
    assert([assistantEndpoint(@"Home.local.",9900,@[ipData],txt) isEqual:@"https://192.168.1.23:9900"]);
    assert([assistantEndpoint(@"Home.local.",8095,@[],txt) isEqual:@"https://home.local:8095"]);
    assert([assistantEndpoint(nil,8095,@[ipData],nil) isEqual:@"http://192.168.1.23:8095"]);
    assert(!assistantEndpoint(@"external.example",8095,@[],txt));
    assert(!assistantEndpoint(@"Home.local.",-1,@[],nil));
    struct sockaddr_in6 ip6 = {.sin6_family=AF_INET6};
    inet_pton(AF_INET6,"fd00::7",&ip6.sin6_addr);
    NSData *ip6Data = [NSData dataWithBytes:&ip6 length:sizeof(ip6)];
    assert([assistantEndpoint(nil,8095,@[ip6Data],nil) isEqual:@"http://[fd00::7]:8095"]);
    NSTextField *field = [NSTextField new];
    field.stringValue = @"manual.local";
    AMAssistantDiscovery *picker = [[AMAssistantDiscovery alloc] initWithField:field y:0];
    [picker setValue:[@{@"one":@"http://home.local:8095",@"two":@"http://home.local:8095"} mutableCopy] forKey:@"results"];
    [picker update:@"None"];
    NSPopUpButton *menu = [picker valueForKey:@"picker"];
    assert(menu.numberOfItems==2 && [field.stringValue isEqual:@"manual.local"]);
    [menu selectItemAtIndex:1];
    [picker selectServer:menu];
    assert([field.stringValue isEqual:@"http://home.local:8095"]);
    [picker stop];
    picker = [[AMAssistantDiscovery alloc] initWithField:field y:0];
    menu = [picker valueForKey:@"picker"];
    TestBrowser *browser = [TestBrowser new];
    [picker setValue:browser forKey:@"browser"];
    FixtureService *service = [[FixtureService alloc] initWithDomain:@"local." type:@"_mass._tcp."
                                                               name:@"Kitchen" port:8095];
    [picker netServiceBrowser:browser didFindService:service moreComing:YES];
    [picker netServiceBrowser:browser didFindService:service moreComing:NO];
    assert(service.resolutions == 1 && service.delegate == picker);
    [picker netServiceDidResolveAddress:service];
    assert(menu.enabled && [[menu itemTitleAtIndex:1] isEqual:@"http://kitchen.local:8095"]);
    [picker netServiceBrowser:browser didRemoveService:service moreComing:NO];
    [picker netServiceDidResolveAddress:service];
    assert(!service.delegate && !menu.enabled && menu.numberOfItems == 1);
    [picker netServiceBrowser:browser didFindService:service moreComing:NO];
    [picker netServiceBrowser:browser didNotSearch:@{}];
    assert(!service.delegate && [menu.titleOfSelectedItem containsString:@"Local Network"]);
    [picker netServiceBrowser:browser didFindService:service moreComing:NO];
    assert(service.resolutions == 2);
    [picker finish:nil];
    assert([menu.titleOfSelectedItem containsString:@"None found"]);
    puts("PASS Music Assistant discovery, address validation and explicit selection");
}

static void checkPDF(void) {
    NSDictionary *item = @{@"title":@"Sample",@"media":@"local"};
    pdfBytes = [@"%PDF-invalid" dataUsingEncoding:NSUTF8StringEncoding];
    assert(![AMPDFReader loadBook:item]);
    PDFDocument *document = [PDFDocument new];
    for (NSUInteger i=0; i<3; i++) [document insertPage:[PDFPage new] atIndex:i];
    pdfBytes = document.dataRepresentation;
    AMPDFReader *reader = [[AMPDFReader alloc] initWithBook:[AMPDFReader loadBook:item]];
    PDFView *view = (PDFView *)findView(reader.window.contentView,PDFView.class);
    assert(view && !view.acceptsDraggedFiles && view.document.pageCount == 3);
    [view goToNextPage:nil];
    [reader close];
    assert([position[@"page"] isEqual:@1]);
    reader = [[AMPDFReader alloc] initWithBook:[AMPDFReader loadBook:item]];
    view = (PDFView *)findView(reader.window.contentView,PDFView.class);
    assert(view.currentPage == [view.document pageAtIndex:1]);
    NSTextField *page = [reader valueForKey:@"page"];
    page.integerValue = 99;
    [page sendAction:page.action to:page.target];
    assert(page.integerValue == 2);
    page.integerValue = 3;
    [page sendAction:page.action to:page.target];
    assert(view.currentPage == [view.document pageAtIndex:2]);
    PDFDestination *destination = [[PDFDestination alloc] initWithPage:[view.document pageAtIndex:0]
                                                                  atPoint:NSZeroPoint];
    [view performAction:[[PDFActionGoTo alloc] initWithDestination:destination]];
    assert(view.currentPage == [view.document pageAtIndex:0]);
    view.autoScales = NO;
    [NSApp sendAction:NSSelectorFromString(@"fit:") to:reader from:nil];
    assert(view.autoScales);
    [reader close];
}

static void checkSettings(void) {
    AMApp *app = [AMApp new];
    NSButton *gear = [app settingsButton];
    assert(gear.image && !gear.title.length && gear.imagePosition == NSImageOnly);
    assert([gear.accessibilityLabel isEqual:@"Settings"] && gear.action == @selector(settings:));
    NSPanel *panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,600,450)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [app setValue:panel forKey:@"settings"];
    NSMutableArray *models = [NSMutableArray array];
    for (int i = 0; i < 16; i++) {
        [models addObject:@{@"id":@(i).stringValue,@"name":[NSString stringWithFormat:@"Model %02d",i],
            @"released":@"2026-01-02",@"mb":@100,@"detail":@"Offline fixture",
            @"installed":@(i < 2),@"removable":@(i < 2)}];
    }
    for (NSNumber *enabled in @[@YES,@NO]) {
        [app setValue:@{@"enabled":enabled,@"active":@"0",@"models":models} forKey:@"modelState"];
        [app renderSettings];
        [panel.contentView layoutSubtreeIfNeeded];
        NSScrollView *scroll = (NSScrollView *)findView(panel.contentView,NSScrollView.class);
        assert(scroll.hasVerticalScroller && scroll.contentSize.height > 0);
        NSView *document = scroll.documentView;
        assert(document.frame.size.height > scroll.contentSize.height);
        if (!enabled.boolValue) assert(scroll.contentView.bounds.origin.y > 0);
        [document scrollPoint:NSMakePoint(0,200)];
        NSStackView *list = (NSStackView *)findView(document,NSStackView.class);
        assert(list.orientation == NSUserInterfaceLayoutOrientationVertical);
        NSUInteger count = 0;
        for (NSStackView *row in list.arrangedSubviews) {
            if (![row isKindOfClass:NSStackView.class]) continue;
            assert(count <= models.count);
            NSDictionary *model = count ? models[count-1] : nil;
            count++;
            NSStackView *info = (NSStackView *)row.arrangedSubviews.firstObject;
            NSTextField *heading = (NSTextField *)info.arrangedSubviews.firstObject;
            assert(heading.frame.size.width >= heading.intrinsicContentSize.width);
            assert([heading.stringValue hasPrefix:model ? model[@"name"] : @"Keyword search"]);
            if (model) assert([heading.stringValue containsString:@"Released 2026-01-02"]);
            if ([model[@"id"] isEqual:@"0"]) {
                NSTextField *badge = (NSTextField *)row.arrangedSubviews.lastObject;
                assert(row.arrangedSubviews.count == 2 && [badge.stringValue containsString:@"Active"]);
                continue;
            }
            BOOL installed = !model || [model[@"installed"] boolValue];
            assert(row.arrangedSubviews.count == ([model[@"removable"] boolValue] ? 3 : 2));
            for (NSUInteger j = 1; j < row.arrangedSubviews.count; j++) {
                AMButton *button = (AMButton *)row.arrangedSubviews[j];
                BOOL remove = j != row.arrangedSubviews.count-1;
                assert(button.target == app && button.action == @selector(modelAction:));
                assert(button.enabled == enabled.boolValue);
                assert([button.payload[@"id"] isEqual:model ? model[@"id"] : @"off"]);
                assert([button.payload[@"action"] isEqual:remove ? @"removeModel" : installed ? @"useModel" : @"downloadModel"]);
                assert([button.title isEqual:remove ? @"Remove" : installed ? @"Use" : @"Download & Use"]);
            }
        }
        assert(count == 17);
        assert(NSMaxY(list.frame) <= NSHeight(document.frame));
    }
    [app setValue:@{@"name":@"LFM3 1.7B"} forKey:@"download"];
    [app setValue:@"Preparing…" forKey:@"modelTask"];
    [app renderSettings];
    NSProgressIndicator *bar = (NSProgressIndicator *)findView(panel.contentView,NSProgressIndicator.class);
    assert(bar && !bar.indeterminate && bar.doubleValue == 0);
    [app showProgress:@{@"received":@491000000,@"total":@982000000}];
    assert(bar.doubleValue == 0.5);
    assert([[app valueForKey:@"modelTask"] containsString:@"50%"]);
    assert([[app valueForKey:@"modelTask"] containsString:@"491.0 / 982.0 MB"]);
    for (NSInteger filter = 1; filter <= 2; filter++) {
        NSTabView *sections = [app valueForKey:@"settingsTabs"];
        NSSegmentedControl *tabs = (NSSegmentedControl *)findView(sections.selectedTabViewItem.view,NSSegmentedControl.class);
        assert(tabs.segmentCount == 3 && tabs.action == @selector(filterModels:));
        assert(!tabs.hiddenOrHasHiddenAncestor && tabs.frame.size.width >= 160 && tabs.frame.size.height >= 20);
        tabs.selectedSegment = filter;
        [app filterModels:tabs];
        NSScrollView *scroll = (NSScrollView *)findView(panel.contentView,NSScrollView.class);
        NSStackView *list = (NSStackView *)findView(scroll.documentView,NSStackView.class);
        NSUInteger count = 0;
        for (NSStackView *row in list.arrangedSubviews) {
            if (![row isKindOfClass:NSStackView.class]) continue;
            count++;
            AMButton *action = (AMButton *)row.arrangedSubviews.lastObject;
            if (filter == 2) assert([action.payload[@"action"] isEqual:@"downloadModel"]);
        }
        assert(count == (filter == 1 ? 3 : 14));
        assert(findView(panel.contentView,NSProgressIndicator.class) == bar && bar.doubleValue == 0.5);
    }
    [app showProgress:@{@"received":@982000000,@"total":@982000000}];
    [app showProgress:@{@"received":@0,@"total":@982000000}];
    assert(bar.doubleValue == 1 && [[app valueForKey:@"modelTask"] hasPrefix:@"Verifying"]);
    [app setValue:nil forKey:@"download"];
    [app setValue:nil forKey:@"modelTask"];
    [app renderSettings];
    assert(!findView(panel.contentView,NSProgressIndicator.class));
    AMConnection *plex = [app valueForKey:@"plexConnection"];
    AMConnection *assistant = [app valueForKey:@"assistantConnection"];
    NSTabView *sections = [app valueForKey:@"settingsTabs"];
    assert(sections.numberOfTabViewItems == 5 && [sections.selectedTabViewItem.label isEqual:@"Models"]);
    [sections selectTabViewItemWithIdentifier:@"Modules"];
    NSStackView *modules = (NSStackView *)findView(sections.selectedTabViewItem.view,NSStackView.class);
    assert(modules.arrangedSubviews.count == 9);
    for (NSStackView *row in [modules.arrangedSubviews subarrayWithRange:NSMakeRange(1,8)]) {
        NSSwitch *toggle = (NSSwitch *)row.arrangedSubviews.lastObject;
        assert(toggle.state == NSControlStateValueOn && [toggle.accessibilityLabel isEqual:toggle.identifier]);
        toggle.state = NSControlStateValueOff;
        [toggle sendAction:toggle.action to:toggle.target];
        assert(!moduleEnabled(toggle.identifier));
        if ([toggle.identifier isEqual:@"YouTube"]) assert(!lookupEnabled(@"music") && lookupEnabled(@"book"));
        toggle.state = NSControlStateValueOn;
        [toggle sendAction:toggle.action to:toggle.target];
        assert(moduleEnabled(toggle.identifier));
    }
    assert(![app valueForKey:@"torrentPage"]);
    plexStatus = @{@"music":@YES};
    [sections selectTabViewItemWithIdentifier:@"Plex"];
    NSTextField *status = [plex valueForKey:@"status"];
    awaitResult(^BOOL{ return [status.stringValue isEqual:@"Connected"]; });
    NSButton *details = [plex valueForKey:@"disclosure"];
    NSTextField *address = [plex valueForKey:@"address"];
    assert(!details.hidden && address.hiddenOrHasHiddenAncestor && [[plex valueForKey:@"primary"] isHiddenOrHasHiddenAncestor]);
    [details performClick:nil];
    assert(address.selectable && [address.stringValue isEqual:@"https://plex.example.org"]);
    assert(!address.hiddenOrHasHiddenAncestor && ![[plex valueForKey:@"manual"] isHiddenOrHasHiddenAncestor]);
    [details performClick:nil];
    [plex verifyPlex:YES];
    assert([status.stringValue containsString:@"Local only"]);
    plexStatus = @{@"music":@NO};
    [panel close];
    [app settings:nil];
    assert([sections.selectedTabViewItem.identifier isEqual:@"Plex"]);
    awaitResult(^BOOL{ return [status.stringValue containsString:@"No music"]; });
    assert(!address.hiddenOrHasHiddenAncestor);
    plexStatus = nil;
    [plex verifyPlex:NO];
    awaitResult(^BOOL{ return [status.stringValue containsString:@"Can’t reach"]; });
    assert(plex.view.window == panel && assistant.view.window == nil);
    assert(![[plex valueForKey:@"remove"] isHidden] && [[assistant valueForKey:@"remove"] isHidden]);
    [plex busy:@"Checking…"];
    [sections selectTabViewItemWithIdentifier:@"Music Assistant"];
    [app renderSettings];
    assert([sections.selectedTabViewItem.label isEqual:@"Music Assistant"]);
    assert(assistant.view.window == panel && plex.view.window == nil);
    [sections selectTabViewItemWithIdentifier:@"Plex"];
    assert(![[plex valueForKey:@"primary"] isEnabled]);
    [plex remove:nil];
    assert([[plex valueForKey:@"primary"] isEnabled]);
    assert([status.stringValue isEqual:@"Saved"]);
    [sections selectTabViewItemWithIdentifier:@"Models"];
    NSSegmentedControl *filters = (NSSegmentedControl *)findView(sections.selectedTabViewItem.view,NSSegmentedControl.class);
    assert(filters.selectedSegment == 2);
    puts("PASS model download progress, verification, cleanup and music service settings");
}

#include "interactions.h"

// A modal AppKit call can block the main run loop, including its timers.
static void runCheck(const char *name, void (*check)(void)) {
    fprintf(stderr, "RUN %s (60s timeout)\n", name);
    alarm(60);
    check();
    alarm(0);
}
#define RUN_CHECK(check) runCheck(#check, check)

int main(void) {
    @autoreleasepool {
        fprintf(stderr, "RUN AppKit setup (60s timeout)\n");
        alarm(60);
        [TestApplication sharedApplication];
        assert([NSApp isKindOfClass:TestApplication.class]);
        AMSearchTab *privateDraft = [AMSearchTab new];
        privateDraft.draft = @" magnet:?xt=urn:btih:example";
        assert([chatSnapshot(@[privateDraft],privateDraft,NO)[@"tabs"][0][@"draft"] isEqual:@""]);
        RUN_CHECK(checkDiscovery);
        RUN_CHECK(checkPDF);
        RUN_CHECK(checkSettings);
        RUN_CHECK(checkResultRows);
        RUN_CHECK(checkSavedResults);
        RUN_CHECK(checkRestoredSearch);
        RUN_CHECK(checkChatRecovery);
        RUN_CHECK(checkWorkflow);
        RUN_CHECK(checkSearchReplies);
        RUN_CHECK(checkDisabledLookups);
        RUN_CHECK(checkSearchPrivacy);
        RUN_CHECK(checkTransfers);
        RUN_CHECK(checkConnections);
        RUN_CHECK(checkDialogs);
        RUN_CHECK(checkLifecycle);
        fprintf(stderr, "RUN tab controls (60s timeout)\n");
        alarm(60);
        AMApp *app = [AMApp new];
        [app menus];
        NSMenu *library = [NSApp.mainMenu itemAtIndex:1].submenu;
        assert([library itemWithTitle:@"New Chat"].action == @selector(newTab:));
        NSButton *send = [app sendButton];
        assert(send.image && send.imagePosition == NSImageOnly && !send.title.length);
        assert([send.accessibilityLabel isEqual:@"Send"]);
        assert(send.target == app && send.action == @selector(send:));

        AMSearchTab *first = [AMSearchTab new];
        first.plan = @{@"term":@"Blue"};
        first.matches = @[@"track"];
        [first.turns addObject:@{@"message":@"Blue"}];
        [first.remote addObject:@{@"title":@"Blue"}];
        NSTextField *editor = [NSTextField new];
        editor.stringValue = @"first draft";
        NSSegmentedControl *strip = [NSSegmentedControl new];
        [app setValue:editor forKey:@"editor"];
        [app setValue:strip forKey:@"strip"];
        [app setValue:first forKey:@"tab"];
        [app setValue:[NSMutableArray arrayWithObject:first] forKey:@"tabs"];
        [app setValue:@{@"title":@"Playing"} forKey:@"playing"];
        [app newTab:nil];
        AMSearchTab *second = [app valueForKey:@"tab"];
        assert(second != first && second.lookups != first.lookups);
        assert(!second.plan && !second.matches && !second.turns.count && !second.remote.count);
        assert(!editor.stringValue.length && strip.selectedSegment == 1);
        assert(strip.frame.size.width >= 304 && strip.frame.size.height > 0);
        assert([[strip labelForSegment:1] isEqual:@"Chat 2"]);
        assert([[strip labelForSegment:0] isEqual:@"Blue"]);
        editor.stringValue = @"second draft";
        strip.selectedSegment = 0;
        [app selectTab:strip];
        assert([editor.stringValue isEqual:@"first draft"]);
        assert([second.draft isEqual:@"second draft"]);
        [app reset:nil];
        assert(!first.plan && !first.matches && !first.turns.count && !first.remote.count);
        [app closeTab:nil];
        assert(strip.segmentCount == 1 && [app valueForKey:@"tab"] == second);
        assert([editor.stringValue isEqual:@"second draft"]);
        assert([app valueForKey:@"playing"]);
        [NSObject cancelPreviousPerformRequestsWithTarget:app];
        NSArray *remaining = [app valueForKey:@"tabs"];
        NSMutableArray *restored = [NSMutableArray array];
        AMSearchTab *only = restoreChats(chatSnapshot(remaining,second,NO),restored);
        assert(restored.count == 1 && [only.draft isEqual:@"second draft"]);
        assert((savedLocalOnly(@{@"tabs":@[@{@"localOnly":@NO},@{@"localOnly":@YES}]})));
        only.origin = NSMakePoint(0,123);
        [only.turns addObject:@{@"message":@"play Blue",
            @"plan":@{@"term":@"Blue",@"kind":@"music",@"private":@YES,@"play":@YES},
            @"items":@[@{@"title":@"Blue",@"media":@"old-token"}],
            @"groups":@[@{@"items":@[@{@"title":@"Result",@"url":@"https://example.org"}]}]}];
        NSData *bytes = [NSJSONSerialization dataWithJSONObject:chatSnapshot(@[first,only],only,YES) options:0 error:NULL];
        NSMutableArray *reopened = [NSMutableArray array];
        AMSearchTab *active = restoreChats([NSJSONSerialization JSONObjectWithData:bytes options:0 error:NULL],reopened);
        assert(reopened.count == 2 && active == reopened[1]);
        assert(savedLocalOnly([NSJSONSerialization JSONObjectWithData:bytes options:0 error:NULL]));
        assert(active.origin.y == 123 && active.matches.count == 2);
        assert([active.plan[@"term"] isEqual:@"Blue"] && ![active.plan[@"play"] boolValue]);
        assert(!active.matches[0][@"media"] && !active.matches[1][@"url"]);
        assert(!restoreChats(@{@"tabs":@[@"bad"]},[NSMutableArray array]));
        puts("PASS Send icon, tabs, playback state, chat restoration and stale action removal");
    }
}
