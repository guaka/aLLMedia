#import "Narrator.h"
#import "provider.h"
#import <AVFoundation/AVFoundation.h>
#import <TargetConditionals.h>

static dispatch_queue_t worker(void) {
    static dispatch_queue_t queue;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ queue = dispatch_queue_create("org.allmedia.speech", DISPATCH_QUEUE_SERIAL); });
    return queue;
}

@interface AMNarrator () <AVAudioPlayerDelegate>
@end
@implementation AMNarrator {
    NSArray<NSString *> *_lines;
    NSInteger _index, _voice, _generation;
    int _offset;
    float _speed;
    BOOL _paused;
    AVAudioPlayer *_audio;
}
- (NSString *)directory {
    NSURL *base = [NSFileManager.defaultManager URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask].firstObject;
#if TARGET_OS_OSX
    base = [base URLByAppendingPathComponent:@"aLLMedia"];
#endif
    return [base URLByAppendingPathComponent:@"Kokoro"].path;
}
- (NSArray *)voices {
    NSMutableArray *names = [NSMutableArray array];
    NSString *dir = self.directory;
    const char *label;
    while ((label = AMKokoro.voice(dir.fileSystemRepresentation, (int)names.count))) {
        [names addObject:@(label)];
    }
    return names;
}
- (void)stop {
    ++_generation;
    [_audio stop];
    _audio = nil;
    _lines = nil;
    _paused = NO;
    dispatch_async(worker(), ^{ AMKokoro.release(); });
    if (self.changed) self.changed(-1, @"");
}
- (void)pause { _paused = YES; [_audio pause]; }
- (void)resume { _paused = NO; [_audio play]; }
- (void)nextPhrase {
    if (_index >= _lines.count) { [self stop]; return; }
    if (self.changed) self.changed(_index, @"");
    NSInteger generation = _generation;
    NSString *text = _lines[_index], *dir = self.directory;
    int offset = _offset, voice = (int)_voice;
    float speed = _speed;
    dispatch_async(worker(), ^{
        NSString *file = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
        int next = AMKokoro.render(dir.fileSystemRepresentation, voice, speed, text.UTF8String, offset, file.fileSystemRepresentation);
        NSData *bytes = next < 0 ? nil : [NSData dataWithContentsOfFile:file];
        [NSFileManager.defaultManager removeItemAtPath:file error:nil];
        dispatch_async(dispatch_get_main_queue(), ^{
            if (generation != self->_generation) return;
            self->_audio = bytes ? [[AVAudioPlayer alloc] initWithData:bytes error:nil] : nil;
            self->_audio.delegate = self;
            self->_offset = next;
            if (!self->_audio || (!self->_paused && ![self->_audio play])) {
                [self stop];
                if (self.changed) self.changed(-1, @"Could not play speech.");
            }
        });
    });
}
- (void)audioPlayerDidFinishPlaying:(AVAudioPlayer *)player successfully:(BOOL)ok {
    if (player != _audio) return;
    _audio = nil;
    if (!ok) { [self stop]; return; }
    if (!_offset) ++_index;
    [self nextPhrase];
}
- (void)start:(NSArray *)lines index:(NSInteger)index voice:(NSInteger)voice speed:(float)speed {
    [self stop];
    _index = MAX(0, index);
    _offset = 0;
    _lines = lines;
    _voice = voice;
    _speed = speed;
    [self nextPhrase];
}
@end
