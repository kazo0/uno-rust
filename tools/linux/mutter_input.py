"""Mouse, keys and fingers for mutter without a screen, through its remote desktop interface.

Started inside of mutter.sh. It prints "ready", then reads one action per line and answers each with
"ok" or "error REASON". It ends with its standard input, and mutter takes its devices away then.

  move X Y             the mouse, in pixels of the screen of 1920 x 1200, whatever the scale is
  click                the left button, down and up
  wheel N              N notches down, or up when N is negative
  key CODE...          keys by their number in evdev, pressed in this order and released in the other
  touch down ID X Y    also `touch move ID X Y` and `touch up ID`

`mutter_input.py hold` reads nothing and only keeps a mouse, a keyboard and a touch screen until it
is ended; mutter.sh starts it. mutter makes a device with its first event. A window that learns of
the device by that event is too late for it: the first move or finger is lost.
"""

import os
import signal
import sys

from gi.repository import Gio, GLib

if not os.environ.get("GITHUB_ACTIONS"):
    sys.exit("mutter_input.py: for a machine of CI only")

LEFT_BUTTON = 0x110
bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(service, path, interface, method, signature="()", *values):
    answer = bus.call_sync(
        f"org.gnome.Mutter.{service}", path, interface, method,
        GLib.Variant(signature, values), None, Gio.DBusCallFlags.NONE, 5000, None,
    )  # fmt: skip
    return answer.unpack()


def service_call(service, method, signature="()", *values):
    path = f"/org/gnome/Mutter/{service}"
    return call(service, path, f"org.gnome.Mutter.{service}", method, signature, *values)


(session,) = service_call("RemoteDesktop", "CreateSession")


def remote(method, signature="()", *values):
    call("RemoteDesktop", session, "org.gnome.Mutter.RemoteDesktop.Session", method, signature, *values)


(session_id,) = call(
    "RemoteDesktop", session, "org.freedesktop.DBus.Properties", "Get",
    "(ss)", "org.gnome.Mutter.RemoteDesktop.Session", "SessionId",
)  # fmt: skip
# The places of the mouse and of a finger count inside of a stream of the monitor.
options = {"remote-desktop-session-id": GLib.Variant("s", session_id)}
(cast,) = service_call("ScreenCast", "CreateSession", "(a{sv})", options)
monitor = service_call("DisplayConfig", "GetCurrentState")[1][0][0][0]
(stream,) = call(
    "ScreenCast", cast, "org.gnome.Mutter.ScreenCast.Session", "RecordMonitor",
    "(sa{sv})", monitor, {},
)  # fmt: skip
remote("Start")
fingers = set()


def act(word, *rest):
    if word == "move":
        remote("NotifyPointerMotionAbsolute", "(sdd)", stream, float(rest[0]), float(rest[1]))
    elif word == "click":
        for down in (True, False):
            remote("NotifyPointerButton", "(ib)", LEFT_BUTTON, down)
    elif word == "wheel":
        remote("NotifyPointerAxisDiscrete", "(ui)", 0, int(rest[0]))
    elif word == "key":
        keys = [int(code) for code in rest]
        for down, order in ((True, keys), (False, keys[::-1])):
            for code in order:
                remote("NotifyKeyboardKeycode", "(ub)", code, down)
    elif word == "touch" and rest[0] in ("down", "move"):
        method = {"down": "NotifyTouchDown", "move": "NotifyTouchMotion"}[rest[0]]
        remote(method, "(sudd)", stream, int(rest[1]), float(rest[2]), float(rest[3]))
        fingers.add(int(rest[1]))
    elif word == "touch" and rest[0] == "up":
        remote("NotifyTouchUp", "(u)", int(rest[1]))
        fingers.discard(int(rest[1]))
    else:
        raise ValueError("this word is not known")  # the interface has no cancel for a finger


if sys.argv[1:] == ["hold"]:
    act("touch", "down", 0, 5, 5)
    act("touch", "up", 0)
    act("key", 42)  # Shift
    act("move", 5, 5)
    signal.pause()

print("ready", flush=True)
for line in sys.stdin:
    try:
        act(*line.split())
        print("ok", flush=True)
    except (GLib.Error, ValueError, IndexError, TypeError) as error:
        print(f"error {error}", flush=True)
# mutter 50.1 ends with a failed assertion when a session leaves a finger on the screen.
for finger in sorted(fingers):
    act("touch", "up", finger)
