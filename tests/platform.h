// Stand-ins for external UI and system services. Only the controls test
// includes this header; the app build still compiles against the SDK directly.
#import <AppKit/AppKit.h>
#import <AVKit/AVKit.h>
#import <AVFoundation/AVFoundation.h>
#import "Native.h"
#include <assert.h>

static NSURL *supportFolder;
@interface TestFiles : NSFileManager @end
@implementation TestFiles
+ (instancetype)defaultManager { return [self new]; }
- (NSArray *)URLsForDirectory:(NSSearchPathDirectory)dir inDomains:(NSSearchPathDomainMask)domains {
    assert(dir == NSApplicationSupportDirectory && domains == NSUserDomainMask);
    return @[supportFolder];
}
@end

static NSURL *openedURL;
static BOOL refuseURL;
@interface TestWorkspace : NSObject
+ (instancetype)sharedWorkspace;
@end
@implementation TestWorkspace
+ (instancetype)sharedWorkspace { return [self new]; }
- (BOOL)openURL:(NSURL *)url { openedURL = url; return !refuseURL; }
- (void)activateFileViewerSelectingURLs:(NSArray *)urls { openedURL = urls.firstObject; }
@end

// Keep the event loop under the test's control.
static NSWindow *activeWindow;
static BOOL terminated;
static id launchedApp;
@interface TestApplication : NSApplication @end
@implementation TestApplication
- (void)activateIgnoringOtherApps:(BOOL)flag {}
- (BOOL)setActivationPolicy:(NSApplicationActivationPolicy)policy { return YES; }
- (void)run {
    launchedApp = self.delegate;
    [self.delegate applicationDidFinishLaunching:
        [NSNotification notificationWithName:NSApplicationDidFinishLaunchingNotification object:self]];
}
- (void)terminate:(id)sender { terminated = YES; }
- (NSWindow *)keyWindow { return activeWindow; }
@end
@interface TestWindow : NSWindow @end
@implementation TestWindow
- (void)makeKeyAndOrderFront:(id)sender { activeWindow = self; }
- (BOOL)setFrameAutosaveName:(NSString *)name { return YES; }
@end
@interface TestPanel : NSPanel @end
@implementation TestPanel
- (void)makeKeyAndOrderFront:(id)sender { activeWindow = self; }
- (void)performClose:(id)sender { activeWindow = nil; }
@end

@interface TestPDFReader : AMPDFReader @end
@implementation TestPDFReader
- (void)showWindow:(id)sender { activeWindow = self.window; }
@end

static NSModalResponse (^dialog)(NSAlert *);
@interface TestAlert : NSAlert @end
@implementation TestAlert
- (NSModalResponse)runModal { assert(dialog); return dialog(self); }
@end
@interface TestBrowser : NSNetServiceBrowser @end
@implementation TestBrowser
- (void)searchForServicesOfType:(NSString *)type inDomain:(NSString *)domain {
    assert([type isEqual:@"_mass._tcp."] && [domain isEqual:@"local."]);
}
@end

@interface TestDefaults : NSObject
+ (instancetype)standardUserDefaults;
@end
@implementation TestDefaults
static NSMutableDictionary *preferences;
- (BOOL)boolForKey:(NSString *)key { @synchronized(TestDefaults.class) { return [preferences[key] boolValue]; } }
- (void)setBool:(BOOL)value forKey:(NSString *)key {
    @synchronized(TestDefaults.class) {
        if (!preferences) preferences = [NSMutableDictionary dictionary];
        preferences[key] = @(value);
    }
}
+ (instancetype)standardUserDefaults { return [self new]; }
- (NSString *)stringForKey:(NSString *)key { return nil; }
- (void)setObject:(id)value forKey:(NSString *)key {
    assert([key isEqual:@"PlexClientID"] && [value length] == 36);
}
@end

@interface FileDialog : NSObject
@property BOOL canChooseDirectories, canChooseFiles, allowsMultipleSelection;
@property(copy) NSString *prompt, *message, *nameFieldStringValue;
@property(strong) NSURL *URL;
@property(strong) NSArray *URLs;
@end
static FileDialog *lastPanel;
@implementation FileDialog
- (NSModalResponse)runModal { return NSModalResponseCancel; }
+ (instancetype)openPanel { return lastPanel = [self new]; }
+ (instancetype)savePanel { return lastPanel = [self new]; }
- (void)beginSheetModalForWindow:(NSWindow *)window completionHandler:(void (^)(NSModalResponse))done {
    self.URL = [NSURL fileURLWithPath:@"/fixture/audio.wav"];
    self.URLs = @[self.URL];
    done(NSModalResponseOK);
}
@end

// Drive AVPlayer's observable state transitions without sound or network I/O.
@interface TestItem : NSObject
@property AVPlayerItemStatus status;
@property CMTime duration;
@end
@implementation TestItem @end
@interface TestPlayer : NSObject
@property(strong) TestItem *currentItem;
@property CMTime currentTime;
@property float rate;
@property(copy) void (^tick)(CMTime);
@end
@implementation TestPlayer
+ (instancetype)playerWithURL:(NSURL *)url {
    TestPlayer *player = [self new];
    player.currentItem = [TestItem new];
    player.currentItem.duration = CMTimeMake(60,1);
    player.currentTime = kCMTimeZero;
    return player;
}
- (void)play { self.rate = 1; }
- (void)pause { self.rate = 0; }
- (void)seekToTime:(CMTime)time toleranceBefore:(CMTime)before toleranceAfter:(CMTime)after {
    self.currentTime = time;
}
- (id)addPeriodicTimeObserverForInterval:(CMTime)interval queue:(dispatch_queue_t)queue
                              usingBlock:(void (^)(CMTime))block {
    self.tick = block;
    return self.tick;
}
- (void)removeTimeObserver:(id)observer { assert(observer == self.tick); self.tick = nil; }
@end
@interface TestPlayerView : NSView
@property(strong) TestPlayer *player;
@property AVPlayerViewControlsStyle controlsStyle;
@property BOOL showsFullScreenToggleButton;
@end
@implementation TestPlayerView @end

// Scope substitutions to the included app implementation.
#define NSFileManager TestFiles
#define AMPDFReader TestPDFReader
#define NSUserDefaults TestDefaults
#define NSWorkspace TestWorkspace
#define NSWindow TestWindow
#define NSPanel TestPanel
#define NSAlert TestAlert
#define NSOpenPanel FileDialog
#define NSSavePanel FileDialog
#define AVPlayer TestPlayer
#define AVPlayerView TestPlayerView
#define NSNetServiceBrowser TestBrowser
#import "App.m"
#undef NSFileManager
#undef AMPDFReader
#undef NSUserDefaults
#undef NSWorkspace
#undef NSWindow
#undef NSPanel
#undef NSAlert
#undef NSOpenPanel
#undef NSSavePanel
#undef AVPlayer
#undef AVPlayerView
#undef NSNetServiceBrowser
