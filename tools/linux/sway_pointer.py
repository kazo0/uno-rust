"""A mouse for sway without a screen, in the Wayland protocol, with the standard library only.

  sway_pointer.py hold      a mouse that stays until this program ends; prints "ready"
  sway_pointer.py wheel N   N notches down, or up when N is negative

sway offers a pointer to its windows only while a pointer device exists, and the headless backend
has none. Moves and clicks then come from `swaymsg seat - cursor`. Its wheel (`press button5`) does
not fit: sway 1.11 passes 1 where the protocol wants 120 for a notch (sway/commands/seat/cursor.c).
"""

import os
import socket
import struct
import sys
import time

REGISTRY, FIRST_SYNC, MANAGER, POINTER, SECOND_SYNC = 2, 3, 4, 5, 6
wire = socket.socket(socket.AF_UNIX)
wire.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))


def text(value):
    raw = value + b"\0"
    return struct.pack("=I", len(raw)) + raw + b"\0" * (-len(raw) % 4)


def send(target, opcode, *values):
    body = b"".join(text(v) if isinstance(v, bytes) else struct.pack("=i", v) for v in values)
    wire.sendall(struct.pack("=II", target, (8 + len(body)) << 16 | opcode) + body)


def read(size):
    data = b""
    while len(data) < size:
        part = wire.recv(size - len(data))
        if not part:
            sys.exit("sway_pointer: the compositor has gone")
        data += part
    return data


def sync(callback):
    """Waits until sway has done all that was sent, and returns the globals it told meanwhile."""
    send(1, 0, callback)
    found = {}
    while True:
        target, head = struct.unpack("=II", read(8))
        body = read((head >> 16) - 8)
        if target == callback:
            return found
        if target == 1 and head & 0xFFFF == 0:
            sys.exit(f"sway_pointer: {body!r}")
        if target == REGISTRY and head & 0xFFFF == 0:
            name, length = struct.unpack_from("=II", body)
            found[body[8 : 8 + length - 1]] = name


send(1, 1, REGISTRY)
interface = b"zwlr_virtual_pointer_manager_v1"
send(REGISTRY, 0, sync(FIRST_SYNC)[interface], interface, 1, MANAGER)
send(MANAGER, 0, 0, POINTER)
if sys.argv[1] == "hold":
    sync(SECOND_SYNC)
    print("ready", flush=True)
    while True:
        read(8)
notches = int(sys.argv[2])
step = 1 if notches > 0 else -1
for _ in range(abs(notches)):
    send(POINTER, 5, 0)  # the source is a wheel
    send(POINTER, 7, int(time.monotonic() * 1000) & 0x7FFFFFFF, 0, step * 15 * 256, step)
    send(POINTER, 4)  # end of the frame
sync(SECOND_SYNC)
