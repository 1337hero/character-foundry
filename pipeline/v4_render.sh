#!/usr/bin/env bash
# ./pipeline/v4_render.sh [samples] [resolution] [angles] [output prefix]
set -euo pipefail
cd "$(dirname "$0")/.."
export H1_OUTPUT="$PWD/out/work" ALSOFT_DRIVERS=null PULSE_SERVER=unix:/dev/null
export VERA_SKIN_GAIN="$(cat "$H1_OUTPUT/skin_gain.txt")"
IFS=, read -ra angles <<< "${3:-0,35}"
for angle in "${angles[@]}"; do
    blender --factory-startup -b -noaudio --python-exit-code 1 -P pipeline/render.py -- \
        neutral "$H1_OUTPUT/${4:-raw}" "${1:-256}" "${2:-2048}" "$angle" h1 v3 studio
done
