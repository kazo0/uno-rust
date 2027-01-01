#!/usr/bin/env bash
# Runs one command in a display without a screen and ends with the exit code of the command.
#   display.sh x11|sway SCALE -- COMMAND [ARGUMENT...]
# The command finds DISPLAY, or WAYLAND_DISPLAY and SWAYSOCK. The log of the display goes to
# UNO_LINUX_LOG, else to target/linux/LANE.log.
set -euo pipefail

if [ $# -lt 4 ] || [ "$3" != -- ]; then
  echo "usage: display.sh x11|sway SCALE -- COMMAND [ARGUMENT...]" >&2
  exit 2
fi
lane=$1 scale=$2
shift 3

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
log=${UNO_LINUX_LOG:-$here/../../target/linux/$lane.log}
mkdir -p "$(dirname "$log")"
dir=$(mktemp -d "${RUNNER_TEMP:-/tmp}/uno-linux.XXXXXX") # mode 700
export XDG_RUNTIME_DIR=$dir LIBGL_ALWAYS_SOFTWARE=1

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
  rm -rf "$dir"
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
      echo "display.sh: $what did not come" >&2
      tail -n 40 "$log" >&2
      exit 1
    fi
    sleep 0.05
  done
}

case $lane in
  x11)
    unset WAYLAND_DISPLAY WAYLAND_SOCKET
    # Without -noreset the server forgets Xft.dpi when its last client leaves.
    Xvfb -displayfd 3 -screen 0 1920x1200x24 -nolisten tcp -noreset 3> "$dir/number" > "$log" 2>&1 &
    server=$!
    wait_for "the display number" test -s "$dir/number"
    DISPLAY=:$(cat "$dir/number")
    export DISPLAY
    awk -v s="$scale" 'BEGIN { printf "Xft.dpi: %g\n", 96 * s }' | xrdb -nocpp -merge
    openbox --sm-disable >> "$log" 2>&1 &
    window_manager() { [[ $(xprop -root _NET_SUPPORTING_WM_CHECK) == *"window id"* ]]; }
    wait_for "the window manager" window_manager
    ;;
  sway)
    unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
    # Floating and without a border, so that a window keeps the size it asks for.
    cat > "$dir/config" << END
xwayland disable
output HEADLESS-1 resolution 1920x1200 position 0 0 scale $scale
default_border none
default_floating_border none
for_window [app_id=".*"] floating enable
END
    export SWAYSOCK=$dir/sway.sock
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
      sway -c "$dir/config" > "$log" 2>&1 &
    server=$!
    wait_for "the output" swaymsg -t get_outputs
    wait_for "the socket" compgen -G "$dir/wayland-[0-9]"
    WAYLAND_DISPLAY=$(basename "$(compgen -G "$dir/wayland-[0-9]")")
    export WAYLAND_DISPLAY
    # A seat has a mouse and a keyboard only as long as such a device exists, and here is none.
    /usr/bin/python3 "$here/sway_pointer.py" hold >> "$log" 2>&1 &
    wtype -s 3600000 >> "$log" 2>&1 &
    seat_is_ready() { swaymsg -t get_seats | jq -e '.[0].capabilities == 3'; }
    wait_for "the mouse and the keyboard" seat_is_ready
    ;;
  *)
    echo "display.sh: x11 or sway, not '$lane'" >&2
    exit 2
    ;;
esac

code=0
"$@" || code=$?
exit "$code"
