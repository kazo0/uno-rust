"""A window of 400 x 300 that prints what it sees, one line each, for probe.sh.

  window WxH scale S [dpi D]       after a frame, when one of them has changed; dpi on X11 only
  state focused=0|1 minimized=0|1 suspended=0|1
  motion X,Y / leave / button N down|up / wheel down|up NOTCHES / key NAME down|up
  touch-begin|touch-move|touch-end|touch-cancel X,Y
"""

import os

# The probe is about the display, not about GTK: no GL, no portal, no screen reader.
os.environ.update(GSK_RENDERER="cairo", GDK_DEBUG="no-portals", GTK_A11Y="none")

import gi

gi.require_version("Gdk", "4.0")
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk

TYPE = Gdk.EventType
TOUCH = {
    TYPE.TOUCH_BEGIN: "touch-begin",
    TYPE.TOUCH_UPDATE: "touch-move",
    TYPE.TOUCH_END: "touch-end",
    TYPE.TOUCH_CANCEL: "touch-cancel",
}
said = {}


def say(line):
    print(line, flush=True)


def say_new(kind, line):
    if said.get(kind) != line:
        said[kind] = line
        say(line)


def place(event):
    _, x, y = event.get_position()
    return f"{x:g},{y:g}"


def on_event(controller, _event):
    event = controller.get_current_event()  # the argument is None in PyGObject 3.56
    kind = event.get_event_type()
    if kind == TYPE.MOTION_NOTIFY:
        say(f"motion {place(event)}")
    elif kind in (TYPE.BUTTON_PRESS, TYPE.BUTTON_RELEASE):
        say(f"button {event.get_button()} {'down' if kind == TYPE.BUTTON_PRESS else 'up'}")
    elif kind == TYPE.SCROLL:
        # X11 gives a direction only, Wayland also the part of a notch.
        notches = event.get_deltas()[1]
        down = notches > 0 or event.get_direction() == Gdk.ScrollDirection.DOWN
        say(f"wheel {'down' if down else 'up'} {abs(notches) or 1:g}")
    elif kind in (TYPE.KEY_PRESS, TYPE.KEY_RELEASE):
        say(f"key {Gdk.keyval_name(event.get_keyval())} {'down' if kind == TYPE.KEY_PRESS else 'up'}")
    elif kind in TOUCH:
        say(f"{TOUCH[kind]} {place(event)}")
    return False


def on_frame(_clock):
    dpi = Gtk.Settings.get_default().props.gtk_xft_dpi / 1024
    dpi = f" dpi {dpi:g}" if dpi > 0 else ""
    size = f"{content.get_width()}x{content.get_height()}"
    say_new("window", f"window {size} scale {window.get_surface().get_scale():g}{dpi}")


def on_state(surface, _property):
    state = surface.get_state()
    flag = Gdk.ToplevelState
    names = {"focused": flag.FOCUSED, "minimized": flag.MINIMIZED, "suspended": flag.SUSPENDED}
    say_new("state", "state " + " ".join(f"{n}={int(bool(state & f))}" for n, f in names.items()))


GLib.set_prgname("uno-probe")  # the app_id, and the class on X11
Gtk.init()
window = Gtk.Window(title="uno-probe")
content = Gtk.Label(label="probe", width_request=400, height_request=300)
window.set_child(content)
events = Gtk.EventControllerLegacy(propagation_phase=Gtk.PropagationPhase.CAPTURE)
events.connect("event", on_event)
window.add_controller(events)
# GTK keeps an enter from `events`, and a pointer that jumps into the window may send nothing else.
hover = Gtk.EventControllerMotion()
hover.connect("enter", lambda _hover, x, y: say(f"motion {x:g},{y:g}"))
hover.connect("leave", lambda _hover: say("leave"))
window.add_controller(hover)
window.realize()
window.get_surface().connect("notify::state", on_state)
window.get_frame_clock().connect("after-paint", on_frame)
loop = GLib.MainLoop()
window.connect("close-request", lambda _window: loop.quit())
window.present()
loop.run()
