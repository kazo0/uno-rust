// Asks a Mac what a window with Metal can do there. See README.md; plan 22-03.
//
// The frame is that of 22-RESEARCH section 3: a texture of our own is drawn first, then
// `nextDrawable`, a copy and the present, all on a second thread. The layer is a sublayer in a
// flipped view and hears of a new size through `frameDidChange`, as with winit.

import AppKit
import ImageIO
import Metal
import QuartzCore

func now() -> Double { CACurrentMediaTime() }

/// Seconds as milliseconds with one digit. JSONSerialization prints a Double with 17 digits.
func ms(_ seconds: Double) -> NSDecimalNumber {
    NSDecimalNumber(string: String(format: "%.1f", seconds * 1000))
}

/// The middle and the largest value.
func middleAndMost(_ seconds: [Double]) -> [NSDecimalNumber] {
    let sorted = seconds.sorted()
    return sorted.isEmpty ? [] : [ms(sorted[sorted.count / 2]), ms(sorted[sorted.count - 1])]
}

enum Out {
    static var round = 1
    private static let lock = NSLock()

    /// Writes past the buffer of stdout, so that a crash later loses no line.
    static func line(_ part: String, _ values: [String: Any]) {
        var all = values
        all["part"] = part
        all["round"] = round
        let json = try! JSONSerialization.data(withJSONObject: all, options: [.sortedKeys])
        lock.lock()
        defer { lock.unlock() }
        FileHandle.standardOutput.write(Data("probe: ".utf8) + json + Data("\n".utf8))
    }
}

/// Ends the program when a part takes more than 20 s.
final class Watchdog: @unchecked Sendable {
    private let lock = NSLock()
    private var part = ""
    private var end = Double.infinity

    func begin() {
        Thread.detachNewThread { [self] in
            while true {
                Thread.sleep(forTimeInterval: 0.2)
                lock.lock()
                let hung = now() > end ? part : nil
                lock.unlock()
                if let hung {
                    Out.line(hung, ["hung": true])
                    _exit(1)
                }
            }
        }
    }

    func watch(_ name: String) {
        lock.lock()
        part = name
        end = now() + 20
        lock.unlock()
    }
}

/// What the layer and the system said about the frames of one part.
final class Tally: @unchecked Sendable {
    private let lock = NSLock()
    private var asked = 0
    private var none = 0
    private var otherSize = 0
    private var gpuErrors = 0
    private var waits: [Double] = []
    private var draws: [Double] = []
    private var answers: [(step: Int, drawable: Double, shown: Double)] = []

    private func locked<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }

    func took(_ seconds: Double, none nothing: Bool, otherSize other: Bool) {
        locked {
            asked += 1
            none += nothing ? 1 : 0
            otherSize += other ? 1 : 0
            waits.append(seconds)
        }
    }

    func drew(_ seconds: Double) { locked { draws.append(seconds) } }

    func gpuError() { locked { gpuErrors += 1 } }

    func answer(_ step: Int, drawable: Double, shown: Double) {
        locked { answers.append((step, drawable, shown)) }
    }

    var complete: Bool { locked { answers.count >= asked - none } }

    /// `presentedTime` is 0 for a picture that was never shown.
    func report() -> [String: Any] {
        locked {
            let shown = answers.filter { $0.shown > 0 }.sorted { $0.shown < $1.shown }
            let gaps = zip(shown.dropFirst(), shown).map { $0.shown - $1.shown }
            return [
                "asked": asked,
                "none": none,
                "other_size": otherSize,
                "gpu_errors": gpuErrors,
                "next_drawable_ms": middleAndMost(waits),
                "draw_ms": middleAndMost(draws),
                "shown": Set(shown.map(\.step)).count,
                "time_0": answers.count - shown.count,
                "no_answer": asked - none - answers.count,
                "between_shown_ms": middleAndMost(gaps),
                "drawable_to_shown_ms": middleAndMost(shown.map { $0.shown - $0.drawable }),
            ]
        }
    }
}

/// Used on the second thread only.
final class Renderer: @unchecked Sendable {
    let layer: CAMetalLayer
    let queue: MTLCommandQueue
    private var texture: MTLTexture?
    private let lock = NSLock()
    private var last = [0, 0]

    init(layer: CAMetalLayer, queue: MTLCommandQueue) {
        self.layer = layer
        self.queue = queue
    }

    var lastDrawable: [Int] {
        lock.lock()
        defer { lock.unlock() }
        return last
    }

    /// In the transaction way the caller shows the drawable that comes back.
    func draw(_ step: Int, _ size: MTLSize, _ tally: Tally, transaction: Bool) -> CAMetalDrawable? {
        if texture?.width != size.width || texture?.height != size.height {
            let wanted = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: .bgra8Unorm, width: size.width, height: size.height, mipmapped: false)
            wanted.usage = [.renderTarget, .shaderRead]
            wanted.storageMode = .private
            texture = queue.device.makeTexture(descriptor: wanted)
        }
        guard let texture, let scene = queue.makeCommandBuffer(), let copy = queue.makeCommandBuffer()
        else {
            tally.gpuError()
            return nil
        }
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = texture
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].storeAction = .store
        pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0.8, blue: 0, alpha: 1)
        scene.makeRenderCommandEncoder(descriptor: pass)?.endEncoding()
        scene.addCompletedHandler { if $0.status == .error { tally.gpuError() } }
        scene.commit()

        let began = now()
        let next = layer.nextDrawable()
        let got = now()
        let target = next?.texture
        tally.took(
            got - began, none: next == nil,
            otherSize: target != nil && (target!.width != size.width || target!.height != size.height))
        guard let drawable = next, let target else { return nil }
        lock.lock()
        last = [target.width, target.height]
        lock.unlock()

        drawable.addPresentedHandler {
            tally.answer(step, drawable: got, shown: $0.presentedTime)
        }
        let blit = copy.makeBlitCommandEncoder()
        blit?.copy(
            from: texture, sourceSlice: 0, sourceLevel: 0,
            sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
            sourceSize: MTLSize(
                width: min(size.width, target.width), height: min(size.height, target.height),
                depth: 1),
            to: target, destinationSlice: 0, destinationLevel: 0,
            destinationOrigin: MTLOrigin(x: 0, y: 0, z: 0))
        blit?.endEncoding()
        copy.addCompletedHandler { if $0.status == .error { tally.gpuError() } }
        if transaction {
            copy.commit()
            copy.waitUntilScheduled()
            return drawable
        }
        copy.present(drawable)
        copy.commit()
        return nil
    }
}

/// One run of `screencapture`. Nothing of the picture leaves the program but sizes of strips.
@MainActor final class Shot {
    private let process = Process()
    private let file: URL
    var running: Bool { process.isRunning }

    init(_ options: [String]) {
        file = FileManager.default.temporaryDirectory
            .appendingPathComponent("probe-\(UUID().uuidString).png")
        process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
        process.arguments = ["-x"] + options + [file.path]
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        try? process.run()
    }

    /// Pixels that are not of the frame, in the middle row and in the middle column below `top`,
    /// counted from the right, the lower and the upper edge. Nil: no picture, or no frame in it.
    func strips(below top: Int) -> [Int]? {
        defer { try? FileManager.default.removeItem(at: file) }
        if process.isRunning { process.terminate() }
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
            let context = CGContext(
                data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: image.width * 4, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        let (width, height) = (image.width, image.height)
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        let bytes = context.data!.assumingMemoryBound(to: UInt8.self)
        func ofFrame(_ x: Int, _ y: Int) -> Bool {
            let pixel = bytes + y * context.bytesPerRow + x * 4
            return Int(pixel[1]) > Int(pixel[0]) + 40 && Int(pixel[1]) > Int(pixel[2]) + 40
        }
        let row = (top + height) / 2
        guard row < height,
            let right = (0..<width).first(where: { ofFrame(width - 1 - $0, row) }),
            let lower = (0..<height - top).first(where: { ofFrame(width / 2, height - 1 - $0) }),
            let upper = (0..<height - top).first(where: { ofFrame(width / 2, top + $0) })
        else { return nil }
        return [right, lower, upper]
    }
}

enum Way { case pin, transaction }

/// One frame that the main thread waits for.
final class Job: @unchecked Sendable {
    let done = DispatchSemaphore(value: 0)
    var drawable: CAMetalDrawable?
    var took = 0.0
    var late = false
    var starts: [Double] = []
}

@MainActor final class Surface: NSView {
    let metal = CAMetalLayer()
    var onSize: (() -> Void)?

    var keys = 0

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    override func keyDown(with event: NSEvent) { keys += event.characters == "a" ? 1 : 0 }

    @objc func frameChanged(_ note: Notification) { onSize?() }

    /// Gives the layer the size and the scale of the view. The result is in pixels.
    func fit() -> MTLSize {
        let scale = window?.backingScaleFactor ?? 1
        let size = CGSize(
            width: max(1, (bounds.width * scale).rounded()),
            height: max(1, (bounds.height * scale).rounded()))
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metal.frame = bounds
        metal.contentsScale = scale
        metal.drawableSize = size
        CATransaction.commit()
        return MTLSize(width: Int(size.width), height: Int(size.height), depth: 1)
    }
}

@MainActor final class Probe: NSObject, NSWindowDelegate {
    let app = NSApplication.shared
    let dog = Watchdog()
    let thread = DispatchQueue(label: "render", qos: .userInteractive)
    let view = Surface(frame: NSRect(x: 0, y: 0, width: 400, height: 300))
    let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 400, height: 300),
        styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered,
        defer: false)
    var renderer: Renderer!
    var screen: NSScreen!
    var menuHits = 0
    var keysTaken = 0
    var changes = 0

    @objc func menuHit(_ sender: Any?) { menuHits += 1 }
    func windowDidEnterFullScreen(_ note: Notification) { changes += 1 }
    func windowDidExitFullScreen(_ note: Notification) { changes += 1 }

    func run(_ parts: [String]) -> Int32 {
        dog.begin()
        dog.watch("start")
        app.setActivationPolicy(.regular)
        let menu = NSMenu()
        let item = NSMenuItem(title: "Probe", action: nil, keyEquivalent: "")
        item.submenu = NSMenu(title: "Probe")
        item.submenu!.addItem(
            withTitle: "Hit", action: #selector(menuHit), keyEquivalent: "j"
        ).target = self
        menu.addItem(item)
        app.mainMenu = menu
        app.finishLaunching()
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue(),
            let first = NSScreen.main
        else {
            Out.line("start", ["error": "no Metal device or no screen"])
            return 1
        }
        screen = first
        open(device, queue)
        for part in parts {
            dog.watch(part)
            autoreleasepool {
                switch part {
                case "machine": Out.line(part, machine(device))
                case "frames":
                    var report = stream(120, budget: 12)
                    report["held_shown"] = heldIsShown()
                    Out.line(part, report)
                case "covered": Out.line(part, covered())
                case "queue": Out.line(part, self.queue())
                case "pin": Out.line(part, resize(.pin))
                case "transaction": Out.line(part, resize(.transaction))
                case "picture": Out.line(part, picture())
                default: Out.line(part, fullscreen())
                }
            }
        }
        return 0
    }

    func open(_ device: MTLDevice, _ queue: MTLCommandQueue) {
        window.isReleasedWhenClosed = false
        window.backgroundColor = NSColor(red: 1, green: 0, blue: 1, alpha: 1)
        window.collectionBehavior = .fullScreenPrimary
        window.delegate = self
        window.contentView = view
        view.wantsLayer = true
        view.metal.device = device
        view.metal.pixelFormat = .bgra8Unorm
        view.metal.framebufferOnly = false
        // The upper left corner: "bottom" of a layer is its smallest y, which is up in a flipped
        // view. `corners` of the part `picture` shows it.
        view.metal.contentsGravity = .bottomLeft
        view.metal.isOpaque = false
        view.layer!.addSublayer(view.metal)
        view.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(
            view, selector: #selector(Surface.frameChanged), name: NSView.frameDidChangeNotification,
            object: view)
        renderer = Renderer(layer: view.metal, queue: queue)
        place(400, 300)
        window.makeFirstResponder(view)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
        pump(0.5)
    }

    /// The size of the content; the upper left corner of the window stays where it is.
    func place(_ width: CGFloat, _ height: CGFloat) {
        let size = window.frameRect(
            forContentRect: NSRect(x: 0, y: 0, width: width, height: height)
        ).size
        let free = screen.visibleFrame
        window.setFrame(
            NSRect(
                x: free.minX + 10, y: free.maxY - 10 - size.height, width: size.width,
                height: size.height), display: true)
    }

    /// Runs the loop of the app until `done`, or for `seconds`. Says whether it was done.
    @discardableResult
    func pump(_ seconds: Double, until done: () -> Bool = { false }) -> Bool {
        let end = now() + seconds
        while true {
            if done() { return true }
            if now() >= end { return false }
            autoreleasepool {
                let slice = Date(timeIntervalSinceNow: min(0.005, max(0, end - now())))
                if let event = app.nextEvent(
                    matching: .any, until: slice, inMode: .default, dequeue: true)
                {
                    keysTaken += event.type == .keyDown ? 1 : 0
                    app.sendEvent(event)
                }
            }
        }
    }

    func machine(_ device: MTLDevice) -> [String: Any] {
        let version = ProcessInfo.processInfo.operatingSystemVersion
        let wanted = NSRect(x: 0, y: 0, width: 1024, height: 720)
        let big = NSWindow(
            contentRect: wanted, styleMask: window.styleMask, backing: .buffered, defer: false)
        big.isReleasedWhenClosed = false
        big.orderFrontRegardless()
        pump(0.3)
        let got = big.contentRect(forFrameRect: big.frame).size
        let title = big.frameRect(forContentRect: wanted).height - wanted.height
        big.orderOut(nil)
        return [
            "device": device.name,
            "macos": "\(version.majorVersion).\(version.minorVersion).\(version.patchVersion)",
            "screens": NSScreen.screens.count,
            "scale": Int(screen.backingScaleFactor * 100),
            "screen": [Int(screen.frame.width), Int(screen.frame.height)],
            "visible": [Int(screen.visibleFrame.width), Int(screen.visibleFrame.height)],
            "hz": screen.maximumFramesPerSecond,
            "title_bar": Int(title),
            "got_for_1024x720": [Int(got.width), Int(got.height)],
            "largest_height": Int(screen.visibleFrame.height - title),
        ]
    }

    /// Frames on the second thread at the rate of the screen, paced by a timer (D-07).
    func stream(_ count: Int, budget: Double) -> [String: Any] {
        let size = view.fit()
        let tally = Tally()
        let job = Job()
        let interval = 1 / Double(max(screen.maximumFramesPerSecond, 1))
        let renderer = self.renderer!
        let began = now()
        thread.async {
            var due = now()
            for step in 0..<count where now() - began < budget {
                let start = now()
                job.starts.append(start)
                autoreleasepool { _ = renderer.draw(step, size, tally, transaction: false) }
                tally.drew(now() - start)
                due = max(due + interval, now())
                Thread.sleep(forTimeInterval: max(0, due - now()))
            }
            job.took = now() - began
            job.done.signal()
        }
        pump(budget + 3) { job.done.wait(timeout: .now()) == .success }
        pump(0.5) { tally.complete }
        var report = tally.report()
        report["frames"] = count
        report["took_ms"] = ms(job.took)
        report["between_starts_ms"] = middleAndMost(
            zip(job.starts.dropFirst(), job.starts).map { $0 - $1 })
        report["visible"] = window.occlusionState.contains(.visible)
        return report
    }

    /// Whether one drawable that is kept for half a second has a time in the end. So a 0 in the
    /// handler cannot mean that the handler only asked too early.
    func heldIsShown() -> Bool {
        let size = view.fit()
        let job = Job()
        let renderer = self.renderer!
        thread.async {
            job.drawable = renderer.draw(0, size, Tally(), transaction: true)
            job.done.signal()
        }
        pump(2) { job.done.wait(timeout: .now()) == .success }
        job.drawable?.present()
        pump(0.5)
        return (job.drawable?.presentedTime ?? 0) > 0
    }

    func covered() -> [String: Any] {
        let cover = NSWindow(
            contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
        cover.isReleasedWhenClosed = false
        cover.backgroundColor = .black
        cover.level = .floating
        cover.orderFrontRegardless()
        pump(1) { !window.occlusionState.contains(.visible) }
        let below = stream(120, budget: 5)
        cover.orderOut(nil)
        window.orderOut(nil)
        pump(1) { !window.occlusionState.contains(.visible) }
        let out = stream(120, budget: 5)
        window.orderFrontRegardless()
        pump(1) { window.occlusionState.contains(.visible) }
        return ["below_a_window": below, "ordered_out": out]
    }

    /// A key and the key of a menu item, put into our own queue; before and after activation.
    func queue() -> [String: Any] {
        func keys() -> [String: Any] {
            (view.keys, menuHits, keysTaken) = (0, 0, 0)
            for (letter, code, flags) in [
                ("a", UInt16(0), NSEvent.ModifierFlags()), ("j", UInt16(38), .command),
            ] {
                let event = NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: flags,
                    timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber, context: nil, characters: letter,
                    charactersIgnoringModifiers: letter, isARepeat: false, keyCode: code)!
                app.postEvent(event, atStart: false)
            }
            pump(1)
            return [
                "active": app.isActive, "key_window": window.isKeyWindow, "taken": keysTaken,
                "view": view.keys, "menu": menuHits,
            ]
        }
        let before = keys()
        app.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        pump(3) { app.isActive && window.isKeyWindow }
        return ["not_activated": before, "activated": keys()]
    }

    /// Draws a frame of the size that the view has now and waits at most 100 ms for it. In the
    /// transaction way the main thread shows it, here or, when it was late, by `show`.
    func frameInside(_ step: Int, _ tally: Tally, _ way: Way) -> Job {
        let size = view.fit()
        let job = Job()
        let renderer = self.renderer!
        let began = now()
        thread.async {
            autoreleasepool {
                job.drawable = renderer.draw(step, size, tally, transaction: way == .transaction)
            }
            job.took = now() - began
            job.done.signal()
        }
        job.late = job.done.wait(timeout: .now() + 0.1) == .timedOut
        if !job.late { show(job) }
        return job
    }

    func show(_ job: Job) {
        job.drawable?.present()
        job.drawable = nil
    }

    /// 50 steps of `setFrame`, 33 ms apart, each with a frame inside the callback of the size.
    func resize(_ way: Way, between: () -> Void = {}) -> [String: Any] {
        place(400, 300)
        pump(0.2)
        let tally = Tally()
        var step = 0
        var jobs: [Job] = []
        view.metal.presentsWithTransaction = way == .transaction
        view.onSize = { [unowned self] in jobs.append(frameInside(step, tally, way)) }
        let began = now()
        while step < 50 && now() - began < 8 {
            let start = now()
            let before = jobs.count
            autoreleasepool { place(CGFloat(406 + 6 * step), CGFloat(304 + 4 * step)) }
            // A late picture is shown when it is there, and does not make the next step late.
            for job in jobs[before...] where job.late {
                if pump(3, until: { job.done.wait(timeout: .now()) == .success }) { show(job) }
            }
            between()
            pump(max(0, start + 1.0 / 30 - now()))
            step += 1
        }
        view.onSize = nil
        pump(0.3)
        pump(0.5) { tally.complete }
        view.metal.presentsWithTransaction = false
        let waits = jobs.map(\.took)
        var report = tally.report()
        report["steps"] = step
        report["callbacks"] = jobs.count
        report["late"] = jobs.filter(\.late).count
        report["longest_wait_ms"] = ms(waits.max() ?? 0)
        report["waits_ms"] = waits.map(ms)
        return report
    }

    /// The steps again, with pictures of the window at any moment and one when it is at rest.
    func picture() -> [String: Any] {
        let title = Int(
            (window.frame.height - view.frame.height) * window.backingScaleFactor)
        let options = ["-o", "-l", "\(window.windowNumber)"]
        func pictures(_ way: Way) -> [String: Any] {
            dog.watch("picture")
            var shots: [Shot] = []
            _ = resize(way) {
                if shots.count < 8 && shots.last?.running != true { shots.append(Shot(options)) }
            }
            if let last = shots.last { pump(2) { !last.running } }
            let rest = Shot(options)
            let ended = pump(5) { !rest.running }
            let found = shots.compactMap { $0.strips(below: title) }
            return [
                "moving": found, "moving_failed": shots.count - found.count,
                "at_rest": rest.strips(below: title) as Any? ?? NSNull(), "at_rest_ended": ended,
            ]
        }
        /// A frame of 300 by 225 in the layer of 400 by 300: at which corner does it lie?
        func corner(_ gravity: CALayerContentsGravity) -> Any {
            dog.watch("picture")
            place(400, 300)
            pump(0.2)
            let usual = view.metal.contentsGravity
            defer { view.metal.contentsGravity = usual }
            _ = view.fit()
            let scale = Int(window.backingScaleFactor)
            let size = MTLSize(width: 300 * scale, height: 225 * scale, depth: 1)
            view.metal.contentsGravity = gravity
            view.metal.drawableSize = CGSize(width: size.width, height: size.height)
            let job = Job()
            let renderer = self.renderer!
            thread.async {
                autoreleasepool { _ = renderer.draw(0, size, Tally(), transaction: false) }
                job.done.signal()
            }
            pump(2) { job.done.wait(timeout: .now()) == .success }
            pump(0.3)
            let shot = Shot(options)
            pump(5) { !shot.running }
            return shot.strips(below: title) as Any? ?? NSNull()
        }
        let corners = ["topLeft": corner(.topLeft), "bottomLeft": corner(.bottomLeft)]
        let pin = pictures(.pin)
        let transaction = pictures(.transaction)
        dog.watch("picture")
        let whole = Shot([])
        pump(5) { !whole.running }
        return [
            "pin": pin, "transaction": transaction, "corners": corners,
            "whole_screen": whole.strips(below: 0) != nil,
        ]
    }

    func fullscreen() -> [String: Any] {
        place(400, 300)
        pump(0.2)
        let tally = Tally()
        var sizes: [[Int]] = []
        var late = 0
        view.onSize = { [unowned self] in
            late += frameInside(sizes.count, tally, .pin).late ? 1 : 0
            sizes.append([Int(view.frame.width), Int(view.frame.height)])
        }
        var report: [String: Any] = [:]
        for name in ["in", "out"] {
            (sizes, late, changes) = ([], 0, 0)
            let began = now()
            window.toggleFullScreen(nil)
            let arrived = pump(6) { changes > 0 }
            let took = now() - began
            pump(0.5)
            report[name] = [
                "arrived": arrived, "took_ms": ms(took), "late": late, "sizes": sizes,
                "view": [Int(view.frame.width), Int(view.frame.height)],
                "last_drawable": renderer.lastDrawable,
                "full": window.styleMask.contains(.fullScreen),
            ] as [String: Any]
        }
        view.onSize = nil
        return report
    }
}

// `queue` comes before the app is active; `picture` and `fullscreen` last, so that a part that
// hangs there takes no number of the two ways away.
let known = [
    "machine", "frames", "covered", "queue", "pin", "transaction", "picture", "fullscreen",
]
var parts: [String] = []
for word in CommandLine.arguments.dropFirst() {
    if let round = Int(word) {
        Out.round = round
    } else if word == "all" {
        parts = known
    } else if known.contains(word) {
        parts.append(word)
    } else {
        print("usage: probe [all | PART...] [ROUND]; the parts are \(known.joined(separator: ", "))")
        exit(2)
    }
}
if parts.isEmpty { parts = known.filter { $0 != "picture" } }
let chosen = parts
exit(MainActor.assumeIsolated { Probe().run(chosen) })
