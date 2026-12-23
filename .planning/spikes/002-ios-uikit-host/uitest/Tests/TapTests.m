// Simulator only: real touches, rotation and Home against the installed spike app.
#import <XCTest/XCTest.h>
@interface TapTests : XCTestCase
@end
@implementation TapTests {
    XCUIApplication *_app;
}
- (void)shot:(NSString *)name {
    XCTAttachment *a = [XCTAttachment attachmentWithScreenshot:XCUIScreen.mainScreen.screenshot];
    a.name = name;
    a.lifetime = XCTAttachmentLifetimeKeepAlways;
    [self addAttachment:a];
}
- (void)tapX:(double)x y:(double)y {
    [[[_app coordinateWithNormalizedOffset:CGVectorMake(0, 0)] coordinateWithOffset:CGVectorMake(x, y)] tap];
    [NSThread sleepForTimeInterval:1.0];
}
- (void)testWalk {
    self.continueAfterFailure = YES;
    _app = [[XCUIApplication alloc] initWithBundleIdentifier:@"dev.unorust.spike"];
    [_app launch];
    [NSThread sleepForTimeInterval:2];
    [self shot:@"01-start"];
    [self tapX:20 y:67];
    [self shot:@"02-menu"];
    [self tapX:80 y:207]; // third item
    [self shot:@"03-page"];
    [self tapX:20 y:67];
    [self tapX:80 y:287]; // fifth item
    [self shot:@"04-lists"];
    XCUICoordinate *from = [[_app coordinateWithNormalizedOffset:CGVectorMake(0, 0)] coordinateWithOffset:CGVectorMake(200, 650)];
    [from pressForDuration:0.05 thenDragToCoordinate:[from coordinateWithOffset:CGVectorMake(0, -350)]];
    [NSThread sleepForTimeInterval:1];
    [self shot:@"05-dragged"];
    XCUIDevice.sharedDevice.orientation = UIDeviceOrientationLandscapeLeft;
    [NSThread sleepForTimeInterval:2];
    [self shot:@"06-landscape"];
    // The page overflows here, so this drag must scroll.
    XCUICoordinate *low = [[_app coordinateWithNormalizedOffset:CGVectorMake(0, 0)] coordinateWithOffset:CGVectorMake(300, 320)];
    [low pressForDuration:0.05 thenDragToCoordinate:[low coordinateWithOffset:CGVectorMake(0, -200)]];
    [NSThread sleepForTimeInterval:1.5];
    [self shot:@"06b-landscape-scrolled"];
    XCUIDevice.sharedDevice.orientation = UIDeviceOrientationPortrait;
    [NSThread sleepForTimeInterval:2];
    [self shot:@"07-portrait"];
    [XCUIDevice.sharedDevice pressButton:XCUIDeviceButtonHome];
    [NSThread sleepForTimeInterval:3];
    [_app activate];
    [NSThread sleepForTimeInterval:2];
    [self shot:@"08-returned"];
    [self tapX:20 y:67];
    [self shot:@"09-menu-after-return"];
    XCTAssertEqual(_app.state, XCUIApplicationStateRunningForeground);
}
@end
