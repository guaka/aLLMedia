#import <AppKit/AppKit.h>

// Rust owns all returned strings until am_release. Book bytes are borrowed
// only for the duration of the callback.
extern char *am_call(const char *input);
extern void am_release(char *value);
extern void am_read(const char *identifier, bool downloaded, bool pdf,
                    void (*consume)(const uint8_t *, size_t, const char *, void *), void *context);
void am_run(const uint8_t *icon, size_t size);

static inline NSDictionary *AMCall(NSDictionary *input) {
    NSData *request = [NSJSONSerialization dataWithJSONObject:input options:0 error:NULL];
    if (!request) return nil;
    NSString *json = [[NSString alloc] initWithData:request encoding:NSUTF8StringEncoding];
    char *result = am_call(json.UTF8String);
    if (!result) return nil;
    NSData *data = [NSData dataWithBytesNoCopy:result length:strlen(result) freeWhenDone:NO];
    NSDictionary *response = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    am_release(result);
    return response;
}

static inline NSDictionary *AMPosition(NSString *key) {
    id pos = AMCall(@{@"action":@"position", @"key":key})[@"value"];
    return [pos isKindOfClass:NSDictionary.class] ? pos : @{};
}

NSArray *AMChapters(NSData *bytes);
@protocol AMBookReader <NSWindowDelegate>
+ (NSDictionary *)loadBook:(NSDictionary *)book;
- (instancetype)initWithBook:(NSDictionary *)book;
- (void)remember;
@end

@interface AMReader : NSWindowController <AMBookReader>
@end
@interface AMPDFReader : NSWindowController <AMBookReader>
@end
