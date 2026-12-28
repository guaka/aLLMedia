#import <Foundation/Foundation.h>
NS_ASSUME_NONNULL_BEGIN
@interface AMNarrator : NSObject
@property(nonatomic,readonly) NSArray<NSString *> *voices;
@property(nonatomic,readonly) NSString *directory;
@property(nonatomic,copy,nullable) void (^changed)(NSInteger paragraph, NSString *message);
- (void)start:(NSArray<NSString *> *)lines index:(NSInteger)index voice:(NSInteger)voice speed:(float)speed;
- (void)pause;
- (void)resume;
- (void)stop;
@end
NS_ASSUME_NONNULL_END
