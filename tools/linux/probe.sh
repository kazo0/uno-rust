#!/usr/bin/env bash
# Starts a display again and again, with a small window in it, and measures how often that works.
#   probe.sh x11|sway|mutter RUNS
# RUNS starts at each of 100 %, 125 % and 150 %, and RUNS that hide and show the window. There is no
# second try: one failed start makes the probe fail. Logs and pictures: target/linux/probe.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
logs=$here/../../target/linux/probe

# Milliseconds since the start of the machine. The time of day jumps on a new machine of CI.
now() { awk '{ printf "%d\n", $1 * 1000 }' /proc/uptime; }

# ---- Inside of a display ----

mark=0

# expect PATTERN: waits until the program has printed such a line since the last action, as $line.
expect() {
  local end=$((SECONDS + 20))
  while true; do
    line=$(tail -n "+$((mark + 1))" "$events" | grep -m1 -E "$1" || true)
    if [ -n "$line" ]; then
      echo "  $line"
      return
    fi
    if ((SECONDS >= end)) || ! kill -0 "$program" 2> /dev/null; then
      echo "probe: no line '$1' after: ${action:-the start}. The program said:"
      cat "$events"
      tail -n 60 "$events.err"
      exit 1
    fi
    sleep 0.05
  done
}

# act COMMAND...: one action; `expect` looks only at the lines after it.
act() {
  action=$*
  mark=$(wc -l < "$events")
  "$@"
}

# The size and the number of colours of a picture of xwd or grim.
picture() {
  /usr/bin/python3 - "$1" << 'END'
import struct, sys
data = open(sys.argv[1], "rb").read()
if data[:2] == b"P6":
    width, height = data.split(b"\n", 2)[1].decode().split()
    pixels, size = data.split(b"\n", 3)[3], 3
else:
    head = struct.unpack_from(">25I", data)
    width, height = head[4], head[5]
    pixels, size = data[head[0] + 12 * head[19]:], 4
colours = len({pixels[i:i + size] for i in range(0, len(pixels), size)})
print(f"  picture {width}x{height}, {colours} colours")
sys.exit(colours < 2)
END
}

# The window in sway, as sway sees it.
sway_window() { swaymsg -t get_tree | jq -r ".. | objects | select(.app_id? == \"uno-probe\") | $1"; }

in_x11() {
  # Asked once: a hidden window is not found.
  [ -n "${id:-}" ] || id=$(xdotool search --onlyvisible --name '^uno-probe$')
  case $1 in
    move) act xdotool mousemove 5 5 && act xdotool mousemove --window "$id" 200 150 ;;
    click) act xdotool click 1 ;;
    wheel) act xdotool click 5 ;;
    key) act xdotool key a ;;
    hide) act xdotool windowminimize "$id" && expect '^state .*minimized=1' ;;
    show) act xdotool windowactivate "$id" ;;
    picture) xwd -silent -id "$id" -out "$2" ;;
  esac
}

in_sway() {
  case $1 in
    move)
      act swaymsg -q 'seat - cursor set 5 5'
      act swaymsg -q "seat - cursor set $(sway_window '.rect | "\(.x + .width / 2 | floor) \(.y + .height / 2 | floor)"')"
      ;;
    click) act swaymsg -q 'seat - cursor press button1, seat - cursor release button1' ;;
    wheel) act /usr/bin/python3 "$here/sway_pointer.py" wheel 1 ;;
    key) act wtype a ;;
    hide)
      act swaymsg -q '[app_id="uno-probe"] move scratchpad'
      expect '^state focused=0'
      [ "$(sway_window .visible)" = false ] || { echo "probe: sway still shows the window" && exit 1; }
      ;;
    show) act swaymsg -q '[app_id="uno-probe"] scratchpad show' ;;
    picture) grim -t ppm -g "$(sway_window '.rect | "\(.x),\(.y) \(.width)x\(.height)"')" "$2" ;;
  esac
}

# send WORD...: one action of mutter_input.py.
send() {
  local answer
  echo "$*" >&"${INPUT[1]}"
  read -r -t 20 answer <&"${INPUT[0]}"
  [ "$answer" = ok ] || { echo "probe: $*: $answer" && exit 1; }
}

# mutter draws a new window for a quarter of a second smaller than it is, and a click may get lost
# then. It stands still when the mouse finds the same point of the window twice.
move_mutter() {
  local before= line=
  while [ -z "$line" ] || [ "$line" != "$before" ]; do
    before=$line
    act send move 5 5
    act send move 960 600
    expect '^motion'
  done
}

in_mutter() {
  if [ -z "${INPUT:-}" ]; then
    coproc INPUT { /usr/bin/python3 "$here/mutter_input.py" 2>&1; }
    read -r -t 20 ready <&"${INPUT[0]}"
    [ "$ready" = ready ] || { echo "probe: mutter_input.py: $ready" && cat <&"${INPUT[0]}" && exit 1; }
  fi
  case $1 in
    # mutter puts a new window in the middle of the screen.
    move) move_mutter ;;
    click) act send click ;;
    wheel) act send wheel 1 ;;
    key) act send key 30 ;;
    hide)
      # The effect of mutter for hiding leaves the picture of the window at 0,0 when it is shown
      # again. So the window fills the screen first: Super and Up, then Super and H.
      act send key 125 103
      expect '^window 1920x'
      act send key 125 35
      expect '^state .*suspended=1'
      ;;
    show) act send key 56 15 ;;                                   # Alt and Tab
    touch)
      act send touch down 0 960 600
      expect '^touch-begin'
      act send touch move 0 980 600
      expect '^touch-move'
      act send touch up 0
      expect '^touch-end'
      ;;
  esac
}

# What the display offers, once for each lane.
facts() {
  local name system=Wayland
  [ "$1" != x11 ] || system=X11
  echo "  EGL:"
  eglinfo -B > "$logs/$1.eglinfo" 2>&1 || true
  awk -v s="^$system platform" '/platform:$/ { on = $0 ~ s } on && /version|renderer/' "$logs/$1.eglinfo"
  if [ "$1" = x11 ]; then
    echo "  GLX:"
    glxinfo -B > "$logs/$1.glxinfo" 2>&1 || true
    grep '^OpenGL.*\(version\|renderer\) string' "$logs/$1.glxinfo" || true
    return
  fi
  wayland-info > "$logs/$1.wayland-info"
  for name in zxdg_decoration_manager_v1 wp_fractional_scale_manager_v1 wp_viewporter; do
    echo "  $1 offers $name: $(grep -q "'$name'" "$logs/$1.wayland-info" && echo yes || echo no)"
  done
}

# inside LANE SCALE KIND NAME: one start of the window.
inside() {
  local lane=$1 scale=$2 kind=$3 shown
  events=$logs/$4.events
  # The Wayland messages go beside the lines of the program, to tell a lost message from a lost event.
  WAYLAND_DEBUG=client /usr/bin/python3 "$here/probe_window.py" > "$events" 2> "$events.err" &
  program=$!
  trap 'code=$?; kill "$program" 2> /dev/null || true; [ $code -eq 0 ] || echo "probe: ended with $code after: ${action:-the start}"' EXIT

  # On X11 the scale is a number of dots per inch; on Wayland the window hears the exact scale.
  shown="scale $scale$"
  [ "$lane" != x11 ] || shown="dpi $(awk -v s="$scale" 'BEGIN { printf "%g", 96 * s }')$"
  expect "^window "
  now > "$logs/$4.first"
  expect "^window 400x300 .*$shown"
  expect '^state focused=1'
  if [ "$kind" = hide ]; then
    "in_$lane" hide
    "in_$lane" show
    expect '^state focused=1 minimized=0'
  fi
  "in_$lane" move
  expect '^motion'
  "in_$lane" click
  expect '^button 1 down'
  expect '^button 1 up'
  "in_$lane" wheel
  expect '^wheel down 1$'
  "in_$lane" key
  expect '^key a down'
  if [ "$lane" = mutter ]; then
    in_mutter touch # and no picture: only PipeWire would give one
  else
    "in_$lane" picture "$logs/$4.picture"
    picture "$logs/$4.picture"
  fi
}

if [ "${1:-}" = --facts ]; then
  facts "$2"
  exit
fi
if [ "${1:-}" = --inside ]; then
  shift
  inside "$@"
  exit
fi

# ---- The starts ----

lane=${1:-} runs=${2:-}
case $lane in
  x11 | sway) display=(bash "$here/display.sh" "$lane") ;;
  mutter) display=(bash "$here/mutter.sh") ;;
  *) runs= ;;
esac
if ! [[ $runs =~ ^[1-9][0-9]*$ ]]; then
  echo "usage: probe.sh x11|sway|mutter RUNS" >&2
  exit 2
fi

mkdir -p "$logs"
results=$logs/$lane.results
: > "$results"
failed=0

# start SCALE KIND LABEL N: one display with one window.
start() {
  local name=$lane-$2-$1-$4 began ended first=-
  began=$(now)
  echo "== $lane, $3, start $4"
  if UNO_LINUX_LOG=$logs/$name.display.log timeout -k 10 120 \
    "${display[@]}" "$1" -- bash "$here/probe.sh" --inside "$lane" "$1" "$2" "$name"; then
    ended=$(now)
    first=$(($(cat "$logs/$name.first") - began))
    echo "$3;yes;$first;$((ended - began))" >> "$results"
    echo "  worked: first line after $first ms, in all $((ended - began)) ms"
  else
    echo "$3;no;;" >> "$results"
    echo "  FAILED. The display said:"
    tail -n 40 "$logs/$name.display.log" || true
    failed=$((failed + 1))
  fi
}

echo "== $lane, what it offers"
UNO_LINUX_LOG=$logs/$lane-facts.display.log "${display[@]}" 1 -- bash "$here/probe.sh" --facts "$lane" ||
  failed=1

for ((n = 1; n <= runs; n++)); do
  start 1 show '100 %' "$n"
  start 1.25 show '125 %' "$n"
  start 1.5 show '150 %' "$n"
  start 1 hide 'hide and show' "$n"
done

# times LABEL COLUMN: the median and the longest.
times() {
  awk -F';' -v l="$1" -v c="$2" '$1 == l && $2 == "yes" { print $c }' "$results" | sort -n |
    awk '{ v[NR] = $1 } END { if (NR) printf "%.1f s (%.1f s)", v[int((NR + 1) / 2)] / 1000, v[NR] / 1000; else printf "-" }'
}
{
  echo "| $lane | worked | first line of the program, median (longest) | in all, median (longest) |"
  echo "|---|---|---|---|"
  for label in '100 %' '125 %' '150 %' 'hide and show'; do
    echo "| $label | $(grep -c "^$label;yes" "$results" || true) of $runs | $(times "$label" 3) | $(times "$label" 4) |"
  done
} | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
[ "$failed" -eq 0 ]
