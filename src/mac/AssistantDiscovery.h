#include <arpa/inet.h>

// Browse only while the user is choosing a Music Assistant server.
// Bonjour supplies suggestions; selecting one never submits credentials.
static NSString *assistantLocalHost(NSString *host) {
    host = host.lowercaseString;
    if ([host hasSuffix:@"."]) host = [host substringToIndex:host.length-1];
    if ([host hasPrefix:@"["] && [host hasSuffix:@"]"]) host = [host substringWithRange:NSMakeRange(1,host.length-2)];
    if (!host.length) return nil;
    struct in_addr v4;
    struct in6_addr v6;
    if (inet_pton(AF_INET,host.UTF8String,&v4) == 1) {
        uint32_t ip = ntohl(v4.s_addr);
        if ((ip>>24)==10 || (ip>>16)==0xc0a8 || (ip>>20)==0xac1) return host;
    } else if (inet_pton(AF_INET6,host.UTF8String,&v6) == 1) {
        if ((v6.s6_addr[0]&0xfe)==0xfc) return [NSString stringWithFormat:@"[%@]",host];
    } else if ([host hasSuffix:@".local"] && host.length>6) {
        NSCharacterSet *valid = [NSCharacterSet characterSetWithCharactersInString:@"abcdefghijklmnopqrstuvwxyz0123456789-."];
        if ([host rangeOfCharacterFromSet:valid.invertedSet].location == NSNotFound) return host;
    }
    return nil;
}

static NSString *assistantEndpoint(NSString *hostname, NSInteger port, NSArray<NSData *> *addresses, NSData *txt) {
    if (port < 1 || port > 65535) return nil;
    NSMutableOrderedSet *hosts = [NSMutableOrderedSet orderedSet];
    NSString *name = assistantLocalHost(hostname);
    if (name) [hosts addObject:name];
    for (NSData *data in addresses) {
        if (data.length < sizeof(struct sockaddr)) continue;
        const struct sockaddr *addr = data.bytes;
        char buffer[INET6_ADDRSTRLEN];
        const void *bytes = NULL;
        if (addr->sa_family == AF_INET && data.length >= sizeof(struct sockaddr_in))
            bytes = &((const struct sockaddr_in *)addr)->sin_addr;
        if (addr->sa_family == AF_INET6 && data.length >= sizeof(struct sockaddr_in6))
            bytes = &((const struct sockaddr_in6 *)addr)->sin6_addr;
        if (!bytes || !inet_ntop(addr->sa_family,bytes,buffer,sizeof(buffer))) continue;
        NSString *host = assistantLocalHost([NSString stringWithUTF8String:buffer]);
        if (host) [hosts addObject:host];
    }
    if (!hosts.count) return nil;
    NSString *scheme = @"http", *host = hosts.firstObject;
    // MA advertises base_url in TXT. Honor HTTPS, but don't let a TXT
    // record redirect the login to an unrelated address or another port.
    id base = txt ? [NSNetService dictionaryFromTXTRecordData:txt][@"base_url"] : nil;
    if ([base isKindOfClass:NSData.class]) {
        NSString *raw = [[NSString alloc] initWithData:base encoding:NSUTF8StringEncoding];
        NSURLComponents *url = raw ? [NSURLComponents componentsWithString:raw] : nil;
        if ([url.scheme.lowercaseString isEqual:@"https"]) scheme = @"https";
        NSString *preferred = assistantLocalHost(url.host);
        if (preferred && [hosts containsObject:preferred]) host = preferred;
    }
    return [NSString stringWithFormat:@"%@://%@:%ld",scheme,host,(long)port];
}

@interface AMAssistantDiscovery : NSView <NSNetServiceBrowserDelegate, NSNetServiceDelegate>
- (instancetype)initWithField:(NSTextField *)field y:(CGFloat)y;
- (void)stop;
@end

@implementation AMAssistantDiscovery {
    NSNetServiceBrowser *_browser;
    NSMutableArray<NSNetService *> *_services;
    NSMutableDictionary<NSString *,NSString *> *_results;
    NSPopUpButton *_picker;
    NSTextField *_field;
    NSTimer *_timeout;
}

- (instancetype)initWithField:(NSTextField *)field y:(CGFloat)y {
    if (!(self = [super initWithFrame:NSMakeRect(0,y,390,32)])) return nil;
    _field = field;
    _services = [NSMutableArray array];
    _results = [NSMutableDictionary dictionary];
    NSTextField *caption = label(@"Nearby",12,NSFontWeightRegular);
    caption.frame = NSMakeRect(0,5,90,20);
    [self addSubview:caption];
    _picker = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(90,3,259,26) pullsDown:NO];
    _picker.accessibilityLabel = @"Nearby Music Assistant servers";
    _picker.target = self;
    _picker.action = @selector(selectServer:);
    [self addSubview:_picker];
    NSButton *refresh = [NSButton buttonWithImage:[NSImage imageWithSystemSymbolName:@"arrow.clockwise"
        accessibilityDescription:@"Search again"] target:self action:@selector(browse:)];
    refresh.frame = NSMakeRect(350,2,40,28);
    refresh.toolTip = @"Search again for Music Assistant servers";
    [self addSubview:refresh];
    return self;
}

- (void)update:(NSString *)empty {
    [_picker removeAllItems];
    NSArray *urls = [[NSSet setWithArray:_results.allValues].allObjects sortedArrayUsingSelector:@selector(localizedStandardCompare:)];
    [_picker addItemWithTitle:urls.count ? @"Choose a server…" : empty];
    [_picker addItemsWithTitles:urls];
    _picker.enabled = urls.count > 0;
    [_picker selectItemAtIndex:0];
}

- (void)selectServer:(NSPopUpButton *)sender {
    if (sender.indexOfSelectedItem>0) _field.stringValue = sender.titleOfSelectedItem;
    [sender selectItemAtIndex:0];
}

- (void)stop {
    [_timeout invalidate];
    _timeout = nil;
    _browser.delegate = nil;
    [_browser stop];
    _browser = nil;
    for (NSNetService *service in _services) {
        service.delegate = nil;
        [service stop];
    }
    [_services removeAllObjects];
}

- (void)browse:(id)sender {
    [self stop];
    [_results removeAllObjects];
    [self update:@"Looking for servers…"];
    _browser = [NSNetServiceBrowser new];
    _browser.delegate = self;
    [_browser scheduleInRunLoop:NSRunLoop.mainRunLoop forMode:NSModalPanelRunLoopMode];
    [_browser searchForServicesOfType:@"_mass._tcp." inDomain:@"local."];
    _timeout = [NSTimer timerWithTimeInterval:8 target:self selector:@selector(finish:) userInfo:nil repeats:NO];
    [NSRunLoop.mainRunLoop addTimer:_timeout forMode:NSModalPanelRunLoopMode];
}

- (void)finish:(NSTimer *)timer {
    [self stop];
    [self update:@"None found · Enter address below"];
}

- (void)netServiceBrowser:(NSNetServiceBrowser *)browser didNotSearch:(NSDictionary *)error {
    if (browser != _browser) return;
    [self stop];
    [self update:@"Check Local Network access"];
}

- (void)netServiceBrowser:(NSNetServiceBrowser *)browser didFindService:(NSNetService *)service moreComing:(BOOL)more {
    if (browser != _browser || _services.count >= 32 || [_services containsObject:service]) return;
    [_services addObject:service];
    service.delegate = self;
    [service scheduleInRunLoop:NSRunLoop.mainRunLoop forMode:NSModalPanelRunLoopMode];
    [service resolveWithTimeout:5];
}

- (void)netServiceBrowser:(NSNetServiceBrowser *)browser didRemoveService:(NSNetService *)service moreComing:(BOOL)more {
    if (browser != _browser) return;
    NSUInteger i = [_services indexOfObject:service];
    if (i == NSNotFound) return;
    _services[i].delegate = nil;
    [_services[i] stop];
    [_services removeObjectAtIndex:i];
    [_results removeObjectForKey:service.name];
    [self update:@"Looking for servers…"];
}

- (void)netServiceDidResolveAddress:(NSNetService *)service {
    if ([_services indexOfObjectIdenticalTo:service] == NSNotFound) return;
    _results[service.name] = assistantEndpoint(service.hostName,service.port,service.addresses,service.TXTRecordData);
    [self update:@"Looking for servers…"];
}
@end
