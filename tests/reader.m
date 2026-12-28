#import "Native.h"
#include <assert.h>

static NSData *epub;
static NSDictionary *position;
static BOOL failSave;
char *am_call(const char *request) {
    NSData *bytes = [NSData dataWithBytes:request length:strlen(request)];
    NSDictionary *data = [NSJSONSerialization JSONObjectWithData:bytes options:0 error:NULL];
    assert([data[@"action"] isEqual:@"position"] && [data[@"key"] isEqual:@"fixture"]);
    if (failSave && data[@"position"]) return NULL;
    if (data[@"position"]) position = data[@"position"];
    NSData *result = [NSJSONSerialization dataWithJSONObject:@{@"value":position} options:0 error:NULL];
    return strndup(result.bytes,result.length);
}
void am_release(char *reply) { free(reply); }
void am_read(const char *identifier, bool downloaded, bool pdf,
             void (*consume)(const uint8_t *, size_t, const char *, void *), void *context) {
    assert(downloaded && !pdf && !strcmp(identifier,"84"));
    consume(epub.bytes,epub.length,"fixture",context);
}

static void checkNavigation(void) {
    [NSApplication sharedApplication];
    assert(![AMReader loadBook:@{@"title":@"Missing"}]);
    NSDictionary *book = [AMReader loadBook:@{@"title":@"Book",@"pg":@"84"}];
    position = @{@"index":@99,@"theme":@"Sepia",@"font":@28};
    assert([AMPosition(@"fixture") isEqual:position]);
    AMReader *reader = [[AMReader alloc] initWithBook:book];
    NSButton *back = [reader valueForKey:@"back"], *next = [reader valueForKey:@"next"];
    NSPopUpButton *jump = [reader valueForKey:@"jump"], *theme = [reader valueForKey:@"theme"];
    NSTextView *text = [reader valueForKey:@"text"];
    assert(!text.editable && [text.string containsString:@"Chapter Two"]);
    assert(back.enabled && !next.enabled && jump.indexOfSelectedItem == 1);
    assert([theme.titleOfSelectedItem isEqual:@"Sepia"]);
    [back performClick:nil];
    assert(!back.enabled && next.enabled && [text.string hasPrefix:@"Introduction"]);
    assert([position[@"index"] isEqual:@0]);
    [next performClick:nil];
    assert([position[@"index"] isEqual:@1]);
    [jump selectItemAtIndex:0];
    [jump sendAction:jump.action to:jump.target];
    [theme selectItemWithTitle:@"Night"];
    [theme sendAction:theme.action to:theme.target];
    NSButton *larger = (NSButton *)[reader.window.contentView viewWithTag:2];
    [larger performClick:nil];
    [larger performClick:nil];
    [reader close];
    assert([position[@"font"] isEqual:@30] && [position[@"theme"] isEqual:@"Night"]);
    AMReader *reopened = [[AMReader alloc] initWithBook:book];
    assert([[[reopened valueForKey:@"text"] string] hasPrefix:@"Introduction"]);
    assert([[[reopened valueForKey:@"theme"] titleOfSelectedItem] isEqual:@"Night"]);
    NSTextView *body = [reopened valueForKey:@"text"];
    failSave = YES;
    [NSNotificationCenter.defaultCenter postNotificationName:NSViewBoundsDidChangeNotification
                                                     object:body.enclosingScrollView.contentView];
    NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:3];
    while (!reopened.window.subtitle.length && deadline.timeIntervalSinceNow > 0)
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    assert([reopened.window.subtitle containsString:@"Could not save"]);
    failSave = NO;
    [reopened close];
    puts("PASS EPUB chapter navigation, font cap, theme and position restoration");
}

int main(int argc, char **argv) {
    @autoreleasepool {
        assert(argc == 5);
        epub = [NSData dataWithContentsOfFile:@(argv[1])];
        NSArray *chapters = AMChapters(epub);
        assert(chapters.count == 2);
        NSArray *lines = [chapters[0][@"blocks"] valueForKey:@"text"];
        NSData *data = [NSData dataWithContentsOfFile:@(argv[4])];
        NSArray *expected = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
        assert([[lines arrayByAddingObject:chapters[1][@"label"]] isEqual:expected]);
        for (int i=2; i<4; i++) {
            NSData *invalid = [NSData dataWithContentsOfFile:@(argv[i])];
            assert(invalid && !AMChapters(invalid));
        }
        puts("PASS native EPUB spine, text, skipped content, entities and expansion limit");
        checkNavigation();
    }
}
