#!/usr/bin/env bash
# Runs one command in mutter, the compositor of GNOME, without a screen, and ends with the exit
# code of the command.
#   mutter.sh SCALE -- COMMAND [ARGUMENT...]
# The command finds WAYLAND_DISPLAY and, on a bus of its own, the interfaces of mutter for
# mutter_input.py. The log goes to UNO_LINUX_LOG, else to target/linux/mutter.log.
set -euo pipefail

# Whoever holds the remote desktop interface can type and click, so it never opens on a desktop
# that a person uses.
if [ -z "${GITHUB_ACTIONS:-}" ]; then
  echo "mutter.sh: for a machine of CI only" >&2
  exit 2
fi
if [ $# -lt 3 ] || [ "$2" != -- ]; then
  echo "usage: mutter.sh SCALE -- COMMAND [ARGUMENT...]" >&2
  exit 2
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
log=${UNO_LINUX_LOG:-$here/../../target/linux/mutter.log}

if [ -z "${UNO_MUTTER_DIR:-}" ]; then
  # First the private folder and the private bus, then this script again inside of them.
  mkdir -p "$(dirname "$log")"
  UNO_MUTTER_DIR=$(mktemp -d "${RUNNER_TEMP:-/tmp}/uno-linux.XXXXXX") # mode 700
  trap 'rm -rf "$UNO_MUTTER_DIR"' EXIT
  trap 'exit 143' INT TERM
  unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS
  export UNO_MUTTER_DIR XDG_RUNTIME_DIR=$UNO_MUTTER_DIR XDG_CONFIG_HOME=$UNO_MUTTER_DIR/config
  export LIBGL_ALWAYS_SOFTWARE=1
  code=0
  dbus-run-session -- bash "$here/mutter.sh" "$@" || code=$?
  exit "$code"
fi
unset UNO_MUTTER_DIR
scale=$1
shift 2

finish() {
  local code=$? all
  trap - EXIT
  all=$(jobs -p)
  if [ -n "$all" ]; then
    kill $all 2> /dev/null || true
    for _ in {1..100}; do
      kill -0 $all 2> /dev/null || break
      sleep 0.05
    done
    kill -9 $all 2> /dev/null || true
  fi
  exit "$code"
}
trap finish EXIT
trap 'exit 143' INT TERM

# wait_for WHAT COMMAND...: asks until the command works, for 20 s at most.
wait_for() {
  local what=$1 end=$((SECONDS + 20))
  shift
  until "$@" > /dev/null 2>&1; do
    if ((SECONDS >= end)) || ! kill -0 "$server" 2> /dev/null; then
      echo "mutter.sh: $what did not come" >&2
      tail -n 40 "$log" >&2
      exit 1
    fi
    sleep 0.05
  done
}

# A finger needs a place in a screen cast, and mutter starts a screen cast only with PipeWire.
pipewire > "$log" 2>&1 &
server=$!
wait_for "the socket of PipeWire" test -S "$XDG_RUNTIME_DIR/pipewire-0"

mutter --headless --wayland --no-x11 --wayland-display wayland-uno --virtual-monitor 1920x1200 \
  >> "$log" 2>&1 &
server=$!
wait_for "the socket" test -S "$XDG_RUNTIME_DIR/wayland-uno"
export WAYLAND_DISPLAY=wayland-uno
for name in RemoteDesktop ScreenCast; do
  wait_for "the interface $name" gdbus introspect --session --dest "org.gnome.Mutter.$name" \
    --object-path "/org/gnome/Mutter/$name"
done
wait_for "the monitor" gdctl show
monitor=$(gdctl show | grep -oE 'Meta-[0-9]+' | sort -u)
gdctl set --logical-monitor --primary --scale "$scale" --monitor "$monitor"

# The devices are there before the program, as on a desktop.
/usr/bin/python3 "$here/mutter_input.py" serve >> "$log" 2>&1 &
seat_is_ready() {
  [ -S "$XDG_RUNTIME_DIR/mutter-input" ] && [[ $(wayland-info -i wl_seat) == *pointer*keyboard*touch* ]]
}
wait_for "the mouse, the keyboard and the touch screen" seat_is_ready

code=0
"$@" || code=$?
exit "$code"
