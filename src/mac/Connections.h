#import "AssistantDiscovery.h"

// One independent Settings row per service. Only a successful probe can
// replace the saved connection. Cancelling invalidates pending callbacks.
@interface AMConnection : NSObject
@property(nonatomic,strong) NSStackView *view;
@end

@implementation AMConnection {
    NSString *_name, *_url;
    NSTextField *_status, *_address, *_hint;
    NSButton *_primary, *_manual, *_remove, *_disclosure;
    NSStackView *_details;
    BOOL _plex;
    NSUInteger _attempt, _probe;
}

- (instancetype)initWithName:(NSString *)name {
    if (!(self = [super init])) return nil;
    _name = name;
    _plex = [name isEqual:@"Plex"];
    _primary = [NSButton buttonWithTitle:_plex ? @"Sign in to Plex…" : @"Connect…" target:self action:@selector(begin:)];
    _manual = [NSButton buttonWithTitle:_plex ? @"Manual…" : @"Use Token…" target:self action:@selector(manual:)];
    _remove = [NSButton buttonWithTitle:@"Disconnect" target:self action:@selector(remove:)];
    _status = [NSTextField wrappingLabelWithString:@""];
    _status.font = [NSFont systemFontOfSize:13 weight:NSFontWeightMedium];
    NSStackView *heading = stack(@[resultIcon(@{@"source":name}),label(name,17,NSFontWeightSemibold),
                                   _status,spacer(),_remove],NO,10);
    _disclosure = [NSButton buttonWithTitle:@"Connection details" target:self action:@selector(toggleDetails:)];
    _disclosure.bordered = NO;
    _disclosure.imagePosition = NSImageLeading;
    _disclosure.contentTintColor = NSColor.controlAccentColor;
    _hint = [NSTextField wrappingLabelWithString:_plex ?
        @"Connect Plex to search your music and play tracks on this Mac." :
        @"Connect Music Assistant to search your music and choose a player."];
    _address = [NSTextField wrappingLabelWithString:@""];
    _address.selectable = YES;
    _address.lineBreakMode = NSLineBreakByCharWrapping;
    [_address setAccessibilityLabel:@"Server address"];
    NSTextField *notice = [NSTextField wrappingLabelWithString:
        @"Tokens are saved in plain text on this Mac, readable only by your account. Use HTTPS on untrusted networks."];
    notice.font = [NSFont systemFontOfSize:12];
    notice.textColor = NSColor.secondaryLabelColor;
    NSStackView *actions = stack(@[_primary,_manual],NO,8);
    _details = stack(@[_hint,_address,actions,notice],YES,12);
    _view = stack(@[heading,_disclosure,_details],YES,14);
    for (NSView *row in @[heading,_details,_hint,_address,notice])
        [row.widthAnchor constraintEqualToAnchor:_view.widthAnchor].active = YES;
    [self refresh];
    return self;
}

- (void)showDetails:(BOOL)show {
    _details.hidden = !show;
    _disclosure.image = [NSImage imageWithSystemSymbolName:show ? @"chevron.down" : @"chevron.right"
                                   accessibilityDescription:nil];
    [_disclosure setAccessibilityValue:show ? @"Expanded" : @"Collapsed"];
}

- (void)toggleDetails:(id)sender { [self showDetails:_details.hidden]; }

- (void)refresh {
    ++_attempt;
    ++_probe;
    NSDictionary *state = AMCall(@{@"action":@"providerSettings",@"provider":_name});
    _url = state[@"url"];
    BOOL managed = [state[@"environment"] boolValue];
    _primary.enabled = _manual.enabled = state && !managed;
    _remove.title = @"Disconnect";
    BOOL connected = _url.length && !managed;
    _remove.hidden = _disclosure.hidden = !connected;
    _address.stringValue = _url ?: @"";
    _address.hidden = !connected;
    _hint.hidden = connected;
    [self showDetails:!connected && _primary.enabled];
    _status.stringValue = !state ? @"Cannot read providers.json." : managed ? @"Configured by environment variables." :
        connected ? @"Saved" : @"Not connected";
    _status.textColor = NSColor.secondaryLabelColor;
    if (!moduleEnabled(_name)) {
        _status.stringValue = @"Off · Enable in Settings → Modules";
        _disclosure.hidden = YES;
        [self showDetails:NO];
    }
}

- (void)verifyPlex:(BOOL)localOnly {
    if (!_plex || !_url.length || !_primary.enabled || !moduleEnabled(_name)) return;
    NSUInteger probe = ++_probe;
    _status.textColor = NSColor.secondaryLabelColor;
    _status.stringValue = localOnly ? @"Saved · Local only is on" : @"Checking connection…";
    if (localOnly) return;
    request(@{@"action":@"plexStatus"}, ^(NSDictionary *result) {
        if (probe != self->_probe) return;
        BOOL music = [result[@"music"] boolValue];
        self->_status.stringValue = !result ? @"Can’t reach Plex. Check the server or sign in again." :
            music ? @"Connected" : @"No music library available";
        self->_status.textColor = music ? NSColor.systemGreenColor : NSColor.systemOrangeColor;
        if (!music) [self showDetails:YES];
    });
}

- (void)busy:(NSString *)message {
    ++_probe;
    _primary.enabled = _manual.enabled = NO;
    _disclosure.hidden = YES;
    [self showDetails:NO];
    _remove.hidden = NO;
    _remove.title = @"Cancel";
    _status.stringValue = message;
    _status.textColor = NSColor.secondaryLabelColor;
}

- (void)fail:(NSString *)message {
    [self refresh];
    _status.stringValue = message;
    _status.textColor = NSColor.systemRedColor;
}

- (void)remove:(id)sender {
    ++_attempt;
    if (_primary.enabled && !AMCall(@{@"action":@"providerSave",@"provider":_name,@"disconnect":@YES})) {
        [self fail:@"Could not remove the saved connection."];
        return;
    }
    [self refresh];
}

- (void)check:(NSDictionary *)fields urls:(NSArray *)urls index:(NSUInteger)i {
    NSUInteger attempt = _attempt;
    [self busy:@"Checking connection…"];
    NSMutableDictionary *body = [fields mutableCopy];
    [body addEntriesFromDictionary:@{@"action":@"providerConnect",@"provider":_name,@"url":urls[i]}];
    request(body, ^(NSDictionary *result){
        if (attempt != self->_attempt) return;
        if (!result[@"url"]) {
            if (i+1 < urls.count) [self check:fields urls:urls index:i+1];
            else [self fail:result[@"error"] ?: @"Connection failed. Check the server and permissions."];
            return;
        }
        NSDictionary *saved = AMCall(@{@"action":@"providerSave",@"provider":self->_name,
            @"url":result[@"url"],@"token":result[@"token"]});
        if (saved) {
            [self refresh];
            self->_status.stringValue = @"Connected";
            self->_status.textColor = NSColor.systemGreenColor;
        }
        else [self fail:@"Could not save this connection."];
    });
}

- (void)form:(BOOL)login {
    NSAlert *alert = [NSAlert new];
    alert.messageText = [@"Connect to " stringByAppendingString:_name];
    NSString *hint = _plex ? @"Enter your Plex server and X-Plex-Token." : login ?
        @"Use your Music Assistant username and password. For Home Assistant sign-in, choose Use Token instead." :
        @"Create a token in Music Assistant → Settings → Profile.";
    NSString *addressHint = _plex ? @"Enter your server address." :
        @"Choose a nearby server or enter its address. Confirm the address before connecting.";
    alert.informativeText = [NSString stringWithFormat:@"%@\n%@ Local HTTP is unencrypted. Only use trusted networks.",hint,addressHint];
    NSArray *names = login ? @[@"Server",@"Username",@"Password"] : @[@"Server",@"Access token"];
    NSView *form = [[NSView alloc] initWithFrame:NSMakeRect(0,0,390,32*(names.count+!_plex))];
    NSMutableArray<NSTextField *> *fields = [NSMutableArray array];
    for (NSUInteger i=0; i<names.count; i++) {
        CGFloat y = (names.count-1-i)*32+4;
        NSTextField *caption = label(names[i],12,NSFontWeightRegular);
        caption.frame = NSMakeRect(0,y,90,20);
        [form addSubview:caption];
        NSTextField *field = i+1 == names.count ? [NSSecureTextField new] : [NSTextField new];
        field.frame = NSMakeRect(92,y,298,24);
        field.accessibilityLabel = names[i];
        [fields addObject:field];
        [form addSubview:field];
    }
    fields[0].placeholderString = _plex ? @"plex.local or 192.168.1.10" : @"homeassistant.local or 192.168.1.10";
    fields[0].stringValue = _url ?: @"";
    AMAssistantDiscovery *discovery = nil;
    if (!_plex) {
        discovery = [[AMAssistantDiscovery alloc] initWithField:fields[0] y:32*names.count];
        [form addSubview:discovery];
        [discovery browse:nil];
    }
    alert.accessoryView = form;
    [alert addButtonWithTitle:@"Connect"];
    [alert addButtonWithTitle:@"Cancel"];
    while ([alert runModal] == NSAlertFirstButtonReturn) {
        NSString *host = [fields[0].stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        NSString *secret = fields.lastObject.stringValue;
        if (!host.length || (login && (!fields[1].stringValue.length || !secret.length)) || (_plex && !secret.length)) {
            alert.messageText = @"Fill in the missing fields.";
            continue;
        }
        NSDictionary *fieldsToCheck = login ? @{@"username":fields[1].stringValue,@"password":secret} :
            @{@"token":[secret stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]};
        ++_attempt;
        [self check:fieldsToCheck urls:@[host] index:0];
        break;
    }
    [discovery stop];
}

- (void)manual:(id)sender { [self form:NO]; }

- (void)choose:(NSArray *)servers {
    if (!servers.count) { [self fail:@"No secure Plex servers found. Try Manual."]; return; }
    [NSApp activateIgnoringOtherApps:YES];
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Choose a Plex server";
    NSPopUpButton *picker = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,0,300,26) pullsDown:NO];
    for (NSDictionary *server in servers) [picker.menu addItemWithTitle:server[@"name"] action:NULL keyEquivalent:@""];
    [picker selectItemAtIndex:0];
    alert.accessoryView = picker;
    [alert addButtonWithTitle:@"Connect"];
    [alert addButtonWithTitle:@"Cancel"];
    if ([alert runModal] != NSAlertFirstButtonReturn) { [self refresh]; return; }
    NSDictionary *server = servers[picker.indexOfSelectedItem];
    [self check:@{@"token":server[@"token"]} urls:server[@"urls"] index:0];
}

- (void)pair:(NSDictionary *)body remaining:(NSUInteger)remaining {
    NSUInteger attempt = _attempt;
    request(body, ^(NSDictionary *result){
        if (attempt != self->_attempt) return;
        if (result[@"servers"]) { [self choose:result[@"servers"]]; return; }
        if (!remaining || !result) { [self fail:@"Plex sign-in expired or failed. Try again."]; return; }
        NSMutableDictionary *next = [body mutableCopy];
        if (result[@"login"]) {
            if (![NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:result[@"login"]]]) {
                [self fail:@"Could not open Plex in your browser."];
                return;
            }
            next[@"pin"] = result[@"pin"];
            [self busy:@"Complete Plex sign-in in your browser…"];
        }
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,2*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            if (attempt == self->_attempt) [self pair:next remaining:remaining-1];
        });
    });
}

- (void)begin:(id)sender {
    if (!_plex) { [self form:YES]; return; }
    ++_attempt;
    [self busy:@"Opening Plex…"];
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    NSString *client = [defaults stringForKey:@"PlexClientID"] ?: NSUUID.UUID.UUIDString;
    [defaults setObject:client forKey:@"PlexClientID"];
    [self pair:@{@"action":@"providerConnect",@"provider":_name,@"client":client} remaining:120];
}
@end
