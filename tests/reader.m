#import "Native.h"
#include <assert.h>

// Reader extraction is independent of the window, Rust bridge and saved state.
char *am_call(const char *request) { abort(); }
void am_release(char *reply) { abort(); }
void am_read(const char *identifier, bool downloaded, bool pdf,
             void (*consume)(const uint8_t *, size_t, const char *, void *), void *context) { abort(); }

int main(int argc, char **argv) {
    @autoreleasepool {
        assert(argc == 4);
        NSArray *chapters = AMChapters([NSData dataWithContentsOfFile:@(argv[1])]);
        assert(chapters.count == 2);
        NSArray *lines = [chapters[0][@"blocks"] valueForKey:@"text"];
        NSArray *expected = @[@"Introduction",@"Before the paragraph.",@"Hello!",@"After it.",@"One\nTwo"];
        assert([lines isEqual:expected]);
        assert([chapters[1][@"label"] isEqual:@"Chapter Two"]);
        for (int i=2; i<argc; i++) {
            NSData *invalid = [NSData dataWithContentsOfFile:@(argv[i])];
            assert(invalid && !AMChapters(invalid));
        }
        puts("PASS native EPUB spine, text, skipped content, entities and expansion limit");
    }
}
