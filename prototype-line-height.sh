#!/usr/bin/env bash
# PROTOTYPE for #49: draws the same pages with five line heights. Throw away.
set -euo pipefail
out=$1; mkdir -p "$out"
shot() {
  for page in c-chat-art:25788 gossiping-art:15336 article:21369 board-list:14493; do
    PROTOTYPE_ASCENT=$2 PROTOTYPE_DESCENT=$3 target/debug/ptt-screenshot --scale 2 --size 2035x1280 \
      --replay recordings/ptt-login.masked.rec --at "${page#*:}" "$out/$1-${page%:*}.png"
  done
}
cargo build -p bbs-app --features screenshot --bin ptt-screenshot
PROTOTYPE_OLD_TRIANGLES=1 shot A 0.965 0.285
shot B 0.85 0.16
shot C 0.862 0.223
shot D 0.89 0.25
shot E 0.92 0.28
