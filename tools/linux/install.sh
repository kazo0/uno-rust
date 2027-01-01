#!/usr/bin/env bash
# Installs what a lane needs, on a machine of CI only.
#   install.sh x11|sway|mutter
set -euo pipefail

if [ -z "${GITHUB_ACTIONS:-}" ]; then
  echo "install.sh: for a machine of CI only" >&2
  exit 2
fi

# What winit, glutin and Skia load while they run, and the probe.
packages=(libwayland-client0 libwayland-egl1 libxkbcommon0 libxkbcommon-x11-0 libx11-xcb1
  libxcursor1 libxi6 libegl1 libgl1 libgl1-mesa-dri libfontconfig1
  mesa-utils python3-gi gir1.2-gtk-4.0 jq)
case "${1:-}" in
  x11) packages+=(xvfb openbox xdotool x11-xserver-utils x11-apps x11-utils x11-xkb-utils) ;;
  sway) packages+=(sway grim wtype wayland-utils) ;;
  mutter) packages+=(mutter mutter-common-bin pipewire dbus-daemon libglib2.0-bin wayland-utils) ;;
  *)
    echo "usage: install.sh x11|sway|mutter" >&2
    exit 2
    ;;
esac

# The downloads may hang or fail, so they have a limit and three tries. The installation has one.
apt() {
  sudo NEEDRESTART_SUSPEND=1 timeout -k 10 "$1" \
    apt-get -o DPkg::Lock::Timeout=60 -o Acquire::http::Timeout=20 "${@:2}"
}
for try in 1 2 3; do
  if apt 60 -qq update &&
    apt 120 -qq -y --no-install-recommends --download-only install "${packages[@]}"; then
    break
  fi
  echo "install.sh: try $try failed" >&2
  [ "$try" -lt 3 ] || exit 1
done
apt 300 -qq -y --no-install-recommends install "${packages[@]}" > /dev/null

dpkg-query -W "${packages[@]}"
