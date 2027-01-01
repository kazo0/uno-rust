# tools/macos

`probe.swift` asks a Mac what a window with Metal can do there. It has no bundle and needs no
crate. It was written for hosted Macs (plan 22-03): the answers are in `22-03-SUMMARY.md` of
phase 22. The workflow `macos-window` runs it.

By hand on a Mac, in this folder:

```sh
swiftc -O probe.swift -o probe
./probe
```

Each part prints one line, `probe: ` and then JSON. `./probe frames pin` runs only these parts.
The parts are `machine`, `frames`, `covered`, `queue`, `pin`, `transaction`, `picture` and
`fullscreen`. Times are in milliseconds, sizes of the screen in points, strips in pixels.

`./probe` leaves `picture` out. That part calls `screencapture`, which needs the right to record the
screen. **Do not give that right on a real Mac for this** (D-06). Only the workflow runs it, with
`./probe all`. On the owner's Mac only the other parts are run.

The program opens windows and takes the focus for a few seconds. It ends with 0 when it could
measure, whatever the numbers are, and with 1 when a part did not end within 20 s or when there is
no Metal device or no screen.
