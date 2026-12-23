// iOS spike host: UIKit window, CADisplayLink, touches, rotation and scene lifecycle around the
// Rust catalog (src/lib.rs). Launch arguments (NSUserDefaults style):
//   -raster 1   CPU drawing (the only mode without the Metal patch)
//   -page N     open page N (0..10)      -tour 1    show every page for 2 s
//   -bench 1    per page: 2 s of synthetic drag at display rate, then 60 uncapped GPU-synced draws
//   -land 1     landscape before the bench, where the pages overflow and really scroll
//   -rotate 1   ask UIKit for landscape at 3 s and portrait at 7 s
// Every line goes to stderr and Documents/spike.log.
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <UIKit/UIKit.h>
#import <mach/mach.h>
#import <os/lock.h>

int spike_start(const char *res, double w, double h, double scale, void *device, void *queue);
int spike_resize(double w, double h, double scale);
int spike_tick(double now);
int spike_draw_raster(const uint8_t **out, uint32_t *w, uint32_t *h);
int spike_touch(uint32_t kind, uint32_t id, double x, double y, double radius, int primary, double now);
void spike_active(int active);
void spike_gpu_finish(void);
uint32_t spike_page_count(void);
int spike_navigate(uint32_t index);
int spike_page(void);
double spike_scroll_offset(void);
uint32_t spike_take_reason(uint32_t i);
size_t spike_page_name(uint32_t index, uint8_t *out, size_t cap);
#ifdef SPIKE_METAL
double spike_split(uint32_t part);
int spike_draw_metal(const void *texture, uint32_t w, uint32_t h, int sync);
#endif

static FILE *gLog;
static double gLaunch;
static void slog(NSString *fmt, ...) {
    va_list args;
    va_start(args, fmt);
    NSString *s = [[NSString alloc] initWithFormat:fmt arguments:args];
    va_end(args);
    const char *line = [NSString stringWithFormat:@"SPIKE %8.3f %@\n", CACurrentMediaTime() - gLaunch, s].UTF8String;
    fputs(line, stderr);
    if (gLog) { fputs(line, gLog); fflush(gLog); }
}
static NSString *pageName(int i) {
    if (i < 0) return @"none";
    uint8_t b[64];
    size_t n = spike_page_name(i, b, sizeof b);
    return [[NSString alloc] initWithBytes:b length:n encoding:NSUTF8StringEncoding];
}
static double memMB(void) {
    task_vm_info_data_t i;
    mach_msg_type_number_t c = TASK_VM_INFO_COUNT;
    return task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&i, &c) == 0 ? i.phys_footprint / 1048576.0 : -1;
}
static int cmpd(const void *a, const void *b) {
    double x = *(double *)a, y = *(double *)b;
    return x < y ? -1 : x > y;
}
static NSString *stats(double *v, int n) {
    if (!n) return @"none";
    qsort(v, n, sizeof *v, cmpd);
    double sum = 0;
    for (int i = 0; i < n; i++) sum += v[i];
    return [NSString stringWithFormat:@"n=%d mean=%.2f p50=%.2f p95=%.2f max=%.2f", n, sum / n, v[n / 2], v[(int)(n * 0.95)], v[n - 1]];
}

@interface SpikeView : UIView
@end
@implementation SpikeView {
    id<MTLDevice> _device;
    id<MTLCommandQueue> _queue;
    CALayer *_raster;
    CADisplayLink *_link;
    NSMutableDictionary<NSValue *, NSNumber *> *_ids;
    uint32_t _nextId;
    BOOL _useRaster, _started;
    CGSize _size;
    uint32_t _frames;
    os_unfair_lock _lock;
    double _presented[4096], _cpu[4096], _wait[4096];
    int _nPresented, _nCpu;
    // bench / tour
    int _mode, _page, _step;
    double _nextTour, _nextBeat, _minOffset, _maxOffset;
    uint32_t _beatFrames;
}
+ (Class)layerClass { return CAMetalLayer.class; }

- (instancetype)initWithFrame:(CGRect)f {
    self = [super initWithFrame:f];
    self.multipleTouchEnabled = YES;
    _ids = [NSMutableDictionary new];
    _nextId = 1;
    _lock = OS_UNFAIR_LOCK_INIT;
    NSUserDefaults *d = NSUserDefaults.standardUserDefaults;
#ifdef SPIKE_METAL
    _useRaster = [d boolForKey:@"raster"];
#else
    _useRaster = YES;
#endif
    _mode = [d boolForKey:@"bench"] ? 2 : [d boolForKey:@"tour"] ? 1 : 0;
    CAMetalLayer *m = (CAMetalLayer *)self.layer;
    if (_useRaster) {
        _raster = [CALayer layer];
        [m addSublayer:_raster];
    } else {
        _device = MTLCreateSystemDefaultDevice();
        _queue = [_device newCommandQueue];
        m.device = _device;
        m.pixelFormat = MTLPixelFormatBGRA8Unorm;
        m.framebufferOnly = NO; // Skia reads the target back for some blends and layers.
    }
    _link = [CADisplayLink displayLinkWithTarget:self selector:@selector(tick:)];
    [_link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    return self;
}
- (void)layoutSubviews {
    [super layoutSubviews];
    CGSize s = self.bounds.size;
    double scale = self.window.screen.scale ?: self.traitCollection.displayScale;
    if (s.width < 1 || s.height < 1 || CGSizeEqualToSize(s, _size)) return;
    CGSize old = _size;
    _size = s;
    if (!_useRaster) {
        self.contentScaleFactor = scale;
        ((CAMetalLayer *)self.layer).drawableSize = CGSizeMake(round(s.width * scale), round(s.height * scale));
    }
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    _raster.frame = self.bounds;
    [CATransaction commit];
    if (!_started) {
        double t = CACurrentMediaTime();
        int r = spike_start(NSBundle.mainBundle.resourcePath.fileSystemRepresentation, s.width, s.height, scale,
                            (__bridge void *)_device, (__bridge void *)_queue);
        _started = r == 0;
        slog(@"start result=%d backend=%@ gpu=%@ size=%.0fx%.0f@%.0f took=%.0fms pages=%u mem=%.0fMB", r,
             _useRaster ? @"raster" : @"metal", _device.name, s.width, s.height, scale, (CACurrentMediaTime() - t) * 1e3,
             spike_page_count(), memMB());
        int page = (int)[NSUserDefaults.standardUserDefaults integerForKey:@"page"];
        if (_started && page) spike_navigate(page);
    } else {
        int r = spike_resize(s.width, s.height, scale);
        slog(@"resize %.0fx%.0f -> %.0fx%.0f result=%d page=%@", old.width, old.height, s.width, s.height, r, pageName(spike_page()));
        [self draw]; // one frame at the new size inside the rotation transaction
    }
}
- (void)setRunning:(BOOL)running {
    if (!running) spike_gpu_finish();
    _link.paused = !running;
}
- (int)draw {
    double t = CACurrentMediaTime(), waited = 0;
    int r = -1;
    if (_useRaster) {
        const uint8_t *px;
        uint32_t w, h;
        r = spike_draw_raster(&px, &w, &h);
        if (r) return r;
        NSData *data = [NSData dataWithBytes:px length:(size_t)w * h * 4];
        CGDataProviderRef p = CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
        CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGImageRef img = CGImageCreate(w, h, 8, 32, w * 4, cs, kCGImageAlphaLast | kCGBitmapByteOrder32Big, p, NULL, false, kCGRenderingIntentDefault);
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        _raster.contents = (__bridge id)img;
        [CATransaction commit];
        CGImageRelease(img);
        CGColorSpaceRelease(cs);
        CGDataProviderRelease(p);
    }
#ifdef SPIKE_METAL
    else {
        id<CAMetalDrawable> drawable = [(CAMetalLayer *)self.layer nextDrawable];
        waited = CACurrentMediaTime() - t;
        if (!drawable) { slog(@"no drawable"); return -1; }
        r = spike_draw_metal((__bridge void *)drawable.texture, (uint32_t)drawable.texture.width, (uint32_t)drawable.texture.height, 0);
        if (r) return r;
#if !TARGET_OS_SIMULATOR // the simulator SDK has no presentation times
        [drawable addPresentedHandler:^(id<MTLDrawable> d) {
            os_unfair_lock_lock(&self->_lock);
            if (d.presentedTime > 0 && self->_nPresented < 4096) self->_presented[self->_nPresented++] = d.presentedTime;
            os_unfair_lock_unlock(&self->_lock);
        }];
#endif
        id<MTLCommandBuffer> cb = [_queue commandBuffer]; // same queue, so it runs after Skia's work
        [cb presentDrawable:drawable];
        [cb commit];
    }
#endif
    if (_nCpu < 4096) { _wait[_nCpu] = waited * 1e3; _cpu[_nCpu++] = (CACurrentMediaTime() - t - waited) * 1e3; }
    if (++_frames == 1) slog(@"first frame drawn, page=%@ mem=%.0fMB", pageName(spike_page()), memMB());
    return r;
}
- (void)resetStats {
    os_unfair_lock_lock(&_lock);
    _nPresented = 0;
    os_unfair_lock_unlock(&_lock);
    _nCpu = 0;
}
/// CPU time per frame and the real on-screen intervals (presentedTime; the simulator has none).
- (void)report:(NSString *)what {
    static double iv[4096];
    int n = 0, late = 0;
    os_unfair_lock_lock(&_lock);
    qsort(_presented, _nPresented, sizeof(double), cmpd);
    for (int i = 1; i < _nPresented; i++) { iv[n] = (_presented[i] - _presented[i - 1]) * 1e3; if (iv[n] > 250) continue; if (iv[n] > 25) late++; n++; }
    os_unfair_lock_unlock(&_lock);
    double sum = 0;
    for (int i = 0; i < n; i++) sum += iv[i];
    slog(@"%@ cpu_ms[%@] onscreen_ms[%@] fps=%.1f over25ms=%d mem=%.0fMB", what, stats(_cpu, _nCpu), stats(iv, n),
         sum > 0 ? n * 1000 / sum : 0, late, memMB());
}
- (void)tick:(CADisplayLink *)link {
    if (!_started) return;
    double now = CACurrentMediaTime();
    BOOL force = NO;
    if (_mode == 1 && now > _nextTour) {
        if (_page < (int)spike_page_count()) {
            int r = spike_navigate(_page);
            slog(@"tour page=%@ result=%d shown=%@ mem=%.0fMB", pageName(_page), r, pageName(spike_page()), memMB());
            _page++;
            _nextTour = now + 2;
        } else { slog(@"tour done"); _mode = 0; }
    } else if (_mode == 2) force = [self bench:now];
    if (_mode != 2 && now > _nextBeat) { // heartbeat: what the last 5 s drew (0 frames = idle)
        if (_nextBeat > 0 && _frames != _beatFrames) [self report:[NSString stringWithFormat:@"last5s frames=%u page=%@ offset=%.0f", _frames - _beatFrames, pageName(spike_page()), spike_scroll_offset()]];
        else if (_nextBeat > 0) slog(@"last5s frames=0 page=%@", pageName(spike_page()));
        uint32_t w[6];
        for (int i = 0; i < 6; i++) w[i] = spike_take_reason(i);
        slog(@"why signal=%u dispatcher=%u layout=%u animation=%u brush=%u anytimeline=%u", w[0], w[1], w[2], w[3], w[4], w[5]);
        [self resetStats];
        _beatFrames = _frames;
        _nextBeat = now + 5;
    }
    if (spike_tick(now) || force) [self draw];
}
- (BOOL)bench:(double)now {
    int s = _step++;
    double x = _size.width * 0.5, y = _size.height * 0.6;
    if (s == 0) {
        if (_page >= (int)spike_page_count()) { slog(@"bench done"); _mode = 0; return NO; }
        spike_navigate(_page);
    } else if (s == 45) {
        [self resetStats];
        _minOffset = _maxOffset = spike_scroll_offset();
        spike_touch(4, 999, x, y, 10, 1, now);
    } else if (s > 45 && s < 165) {
        spike_touch(3, 999, x, y - 180 * sin((s - 45) / 120.0 * 2 * M_PI), 10, 1, now);
    } else if (s == 165) {
        spike_touch(5, 999, x, y, 10, 1, now);
    } else if (s == 200) {
        [self report:[NSString stringWithFormat:@"bench drag page=%@ scrolled=%.0f..%.0f", pageName(_page), _minOffset, _maxOffset]];
#ifdef SPIKE_METAL
        if (!_useRaster) {
            CGSize d = ((CAMetalLayer *)self.layer).drawableSize;
            MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:d.width height:d.height mipmapped:NO];
            td.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
            td.storageMode = MTLStorageModePrivate;
            id<MTLTexture> t = [_device newTextureWithDescriptor:td];
            static double v[60];
            double sum[3] = {0};
            for (int i = 0; i < 60; i++) {
                double a = CACurrentMediaTime();
                spike_draw_metal((__bridge void *)t, d.width, d.height, 1);
                v[i] = (CACurrentMediaTime() - a) * 1e3;
                for (int k = 0; k < 3; k++) sum[k] += spike_split(k);
            }
            slog(@"bench uncapped page=%@ cpu_plus_gpu_ms[%@] split layout+snapshot=%.2f replay=%.2f flush+gpu=%.2f", pageName(_page), stats(v, 60), sum[0] / 60, sum[1] / 60, sum[2] / 60);
        }
#endif
        _page++;
        _step = 0;
    }
    double off = spike_scroll_offset();
    _minOffset = MIN(_minOffset, off);
    _maxOffset = MAX(_maxOffset, off);
    return s >= 45 && s <= 165;
}
- (void)send:(NSSet<UITouch *> *)touches event:(UIEvent *)event kind:(uint32_t)kind {
    for (UITouch *t in touches) {
        NSValue *key = [NSValue valueWithNonretainedObject:t];
        if (kind == 4) _ids[key] = @(_nextId++);
        uint32_t pid = _ids[key].unsignedIntValue;
        CGPoint p = [t locationInView:self];
        int before = spike_page();
        int r = spike_touch(kind, pid, p.x, p.y, t.majorRadius, _ids.count == 1, CACurrentMediaTime());
        if (kind != 3)
            slog(@"touch %s id=%u at=%.0f,%.0f fingers=%lu handled=%d page %@ -> %@", kind == 4 ? "down" : kind == 5 ? "up" : "cancel", pid, p.x, p.y,
                 (unsigned long)event.allTouches.count, r, pageName(before), pageName(spike_page()));
        if (kind == 5 || kind == 8) [_ids removeObjectForKey:key];
    }
}
- (void)touchesBegan:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { [self send:t event:e kind:4]; }
- (void)touchesMoved:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { [self send:t event:e kind:3]; }
- (void)touchesEnded:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { [self send:t event:e kind:5]; }
- (void)touchesCancelled:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { [self send:t event:e kind:8]; }
@end

@interface SpikeController : UIViewController
@property SpikeView *spike;
@end
@implementation SpikeController
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = UIColor.whiteColor;
    _spike = [[SpikeView alloc] initWithFrame:CGRectZero];
    _spike.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:_spike];
    // The core knows nothing about notches, so the canvas is kept inside the safe area.
    UILayoutGuide *g = self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [_spike.leadingAnchor constraintEqualToAnchor:g.leadingAnchor], [_spike.trailingAnchor constraintEqualToAnchor:g.trailingAnchor],
        [_spike.topAnchor constraintEqualToAnchor:g.topAnchor], [_spike.bottomAnchor constraintEqualToAnchor:g.bottomAnchor]
    ]];
}
- (UIInterfaceOrientationMask)supportedInterfaceOrientations { return UIInterfaceOrientationMaskAllButUpsideDown; }
- (void)viewDidAppear:(BOOL)a {
    [super viewDidAppear:a];
    if ([NSUserDefaults.standardUserDefaults boolForKey:@"land"]) [self ask:UIInterfaceOrientationMaskLandscapeRight after:0];
    if (![NSUserDefaults.standardUserDefaults boolForKey:@"rotate"]) return;
    [self ask:UIInterfaceOrientationMaskLandscapeRight after:3];
    [self ask:UIInterfaceOrientationMaskPortrait after:7];
}
- (void)ask:(UIInterfaceOrientationMask)mask after:(double)s {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, s * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        slog(@"asking for orientation %lu", (unsigned long)mask);
        [self.view.window.windowScene requestGeometryUpdateWithPreferences:[[UIWindowSceneGeometryPreferencesIOS alloc] initWithInterfaceOrientations:mask]
                                                              errorHandler:^(NSError *e) { slog(@"orientation refused %@", e); }];
    });
}
@end

@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic) UIWindow *window;
@end
@implementation SceneDelegate
- (SpikeView *)spike { return ((SpikeController *)_window.rootViewController).spike; }
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)s options:(UISceneConnectionOptions *)o {
    _window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    _window.rootViewController = [SpikeController new];
    [_window makeKeyAndVisible];
}
- (void)sceneDidBecomeActive:(UIScene *)s { slog(@"active page=%@", pageName(spike_page())); spike_active(1); }
- (void)sceneWillResignActive:(UIScene *)s { slog(@"inactive"); spike_active(0); }
// GPU work after this point can get the app killed, so the display link stops here.
- (void)sceneDidEnterBackground:(UIScene *)s { [self.spike setRunning:NO]; slog(@"background page=%@ mem=%.0fMB", pageName(spike_page()), memMB()); }
- (void)sceneWillEnterForeground:(UIScene *)s { [self.spike setRunning:YES]; slog(@"foreground page=%@ mem=%.0fMB", pageName(spike_page()), memMB()); }
@end

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@end
@implementation AppDelegate
- (UISceneConfiguration *)application:(UIApplication *)a configurationForConnectingSceneSession:(UISceneSession *)s options:(UISceneConnectionOptions *)o {
    UISceneConfiguration *c = [[UISceneConfiguration alloc] initWithName:nil sessionRole:s.role];
    c.delegateClass = SceneDelegate.class;
    return c;
}
- (void)applicationDidReceiveMemoryWarning:(UIApplication *)a { slog(@"memory warning mem=%.0fMB", memMB()); }
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        gLaunch = CACurrentMediaTime();
        NSString *docs = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES)[0];
        gLog = fopen([docs stringByAppendingPathComponent:@"spike.log"].fileSystemRepresentation, "a");
        // Skia for iOS ships as a dynamic framework; the core's default loader reads this path.
        setenv("UNO_SKIA_LIB", [NSBundle.mainBundle.privateFrameworksPath stringByAppendingPathComponent:@"libSkiaSharp.framework/libSkiaSharp"].fileSystemRepresentation, 1);
        slog(@"launch os=%@ args=%@", UIDevice.currentDevice.systemVersion, [[NSProcessInfo.processInfo.arguments subarrayWithRange:NSMakeRange(1, argc - 1)] componentsJoinedByString:@" "]);
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(AppDelegate.class));
    }
}
