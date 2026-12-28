#!/bin/sh
# install.sh PORT CAR RIG DISPLAY NODE
#
# Flashes the gauge firmware, then the car's scenes for this display. What
# the firmware does with the scenes is its own business; this one keeps them
# in a data partition at 0x200000.
set -eu
here="$(dirname "$0")"
port="$1" car="$2" rig="$3" display="$4" node="$5"

espflash flash --port "$port" "$here/gauge.bin"
"$here/pack.sh" "$car" "$rig" "$display" "$node" > "$car/scenes.bin"
espflash write-bin --port "$port" 0x200000 "$car/scenes.bin"
echo "gauge at address $node is ready"
