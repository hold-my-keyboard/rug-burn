#!/usr/bin/env bash
# Builds (when something changed) and starts RUG BURN on an Apple Silicon Mac.
# Ray-traced Baseline at half render scale. Raster makes the M4's GPU fault: do not use it.
# Further arguments go to the game, for example: ./play-mac.sh --scene match --mode race
# Resolution and window size come from the environment: SCALE=0.6 SIZE=2560x1440 ./play-mac.sh
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" BEVY_ASSET_ROOT="$PWD"
cargo build --locked --profile play -p game_client --bin rug_burn
exec target/play/rug_burn --tier baseline --scale "${SCALE:-0.5}" --size "${SIZE:-1920x1080}" "$@"
