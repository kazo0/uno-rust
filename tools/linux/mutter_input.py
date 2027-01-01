"""Mouse, keys and fingers for mutter without a screen, through its remote desktop interface.

Started inside of mutter.sh. It prints "ready", then reads one action per line and answers each with
"ok" or "error REASON". Fingers that are still down are lifted at the end.

  move X Y             the mouse, in pixels of the screen of 1920 x 1200, whatever the scale is
  click                the left button, down and up
  wheel N              N notches down, or up when N is negative
  key CODE...          keys by their number in evdev, pressed in this order and released in the other
  touch down ID X Y    also `touch move ID X Y` and `touch up ID`

"ok" means that mutter has the action, not that the window has it. mutter moves the mouse with its
next frame, and a click before that is lost: wait until the program has heard the move.

`mutter_input.py serve` is the one session with mutter, and mutter.sh starts it before the program.
A session of each caller would bring a new mouse, and the first move of a new mouse makes the window
hear "enter", "leave" and "enter" within 20 ms; a click in between is lost.
"""

import os
import socket
import sys

from gi.repository import Gio, GLib

LEFT_BUTTON = 0x110
ADDRESS = os.path.join(os.environ["XDG_RUNTIME_DIR"], "mutter-input")


class Session:
    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        self.fingers = set()
        (self.path,) = self.service("RemoteDesktop", "CreateSession")
        (session_id,) = self.call(
            "RemoteDesktop", self.path, "org.freedesktop.DBus.Properties", "Get",
            "(ss)", "org.gnome.Mutter.RemoteDesktop.Session", "SessionId",
        )  # fmt: skip
        # The places of the mouse and of a finger count inside of a stream of the monitor.
        options = {"remote-desktop-session-id": GLib.Variant("s", session_id)}
        (cast,) = self.service("ScreenCast", "CreateSession", "(a{sv})", options)
        monitor = self.service("DisplayConfig", "GetCurrentState")[1][0][0][0]
        (self.stream,) = self.call(
            "ScreenCast", cast, "org.gnome.Mutter.ScreenCast.Session", "RecordMonitor",
            "(sa{sv})", monitor, {},
        )  # fmt: skip
        self.remote("Start")

    def call(self, service, path, interface, method, signature="()", *values):
        answer = self.bus.call_sync(
            f"org.gnome.Mutter.{service}", path, interface, method,
            GLib.Variant(signature, values), None, Gio.DBusCallFlags.NONE, 5000, None,
        )  # fmt: skip
        return answer.unpack()

    def service(self, name, method, signature="()", *values):
        path = f"/org/gnome/Mutter/{name}"
        return self.call(name, path, f"org.gnome.Mutter.{name}", method, signature, *values)

    def remote(self, method, signature="()", *values):
        interface = "org.gnome.Mutter.RemoteDesktop.Session"
        self.call("RemoteDesktop", self.path, interface, method, signature, *values)

    def act(self, word, *rest):
        if word == "move":
            place = float(rest[0]), float(rest[1])
            self.remote("NotifyPointerMotionAbsolute", "(sdd)", self.stream, *place)
        elif word == "click":
            for down in (True, False):
                self.remote("NotifyPointerButton", "(ib)", LEFT_BUTTON, down)
        elif word == "wheel":
            self.remote("NotifyPointerAxisDiscrete", "(ui)", 0, int(rest[0]))
        elif word == "key":
            keys = [int(code) for code in rest]
            for down, order in ((True, keys), (False, keys[::-1])):
                for code in order:
                    self.remote("NotifyKeyboardKeycode", "(ub)", code, down)
        elif word == "touch" and rest[0] in ("down", "move"):
            method = {"down": "NotifyTouchDown", "move": "NotifyTouchMotion"}[rest[0]]
            finger, place = int(rest[1]), (float(rest[2]), float(rest[3]))
            self.remote(method, "(sudd)", self.stream, finger, *place)
            self.fingers.add(finger)
        elif word == "touch" and rest[0] == "up":
            self.remote("NotifyTouchUp", "(u)", int(rest[1]))
            self.fingers.discard(int(rest[1]))
        else:
            raise ValueError("this word is not known")  # the interface has no cancel for a finger


def serve():
    session = Session()
    # mutter makes a device with its first event, and that event reaches no window.
    for first in ("touch down 0 5 5", "touch up 0", "key 42", "move 5 5"):
        session.act(*first.split())
    server = socket.socket(socket.AF_UNIX)
    server.bind(ADDRESS)
    server.listen()
    while True:
        caller = server.accept()[0].makefile("rw")
        for line in caller:
            try:
                session.act(*line.split())
                answer = "ok"
            except (GLib.Error, ValueError, IndexError, TypeError) as error:
                answer = f"error {error}"
            print(answer, file=caller, flush=True)
        # mutter 50.1 ends with a failed assertion when a session leaves a finger on the screen.
        for finger in sorted(session.fingers):
            session.act("touch", "up", finger)


def pass_on():
    wire = socket.socket(socket.AF_UNIX)
    wire.connect(ADDRESS)
    server = wire.makefile("rw")
    print("ready", flush=True)
    for line in sys.stdin:
        print(line.strip(), file=server, flush=True)
        print(server.readline().strip(), flush=True)


if not os.environ.get("GITHUB_ACTIONS"):
    sys.exit("mutter_input.py: for a machine of CI only")
serve() if sys.argv[1:] == ["serve"] else pass_on()
