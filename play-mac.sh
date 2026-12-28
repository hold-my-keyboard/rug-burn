#!/usr/bin/env bash
# Builds (when something changed) and starts RUG BURN on an Apple Silicon Mac.
# The game picks what suits the chip, or takes what was saved in its settings. Raster makes the M4's GPU fault: do not use it.
# Arguments go to the game, for example: ./play-mac.sh --scene match --mode race
# For one run, TIER, SCALE and SIZE stand for --tier, --scale and --size: TIER=baseline SCALE=0.5 SIZE=1920x1080 ./play-mac.sh
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" BEVY_ASSET_ROOT="$PWD"
cargo build --locked --profile play -p game_client --bin rug_burn
# An argument wins over the environment: the game takes each of them only once.
extra=()
case " $* " in *" --tier "*) ;; *) [ -z "${TIER:-}" ] || extra+=(--tier "$TIER") ;; esac
case " $* " in *" --scale "*) ;; *) [ -z "${SCALE:-}" ] || extra+=(--scale "$SCALE") ;; esac
case " $* " in *" --size "*) ;; *) [ -z "${SIZE:-}" ] || extra+=(--size "$SIZE") ;; esac
# The bash of macOS (3.2) takes an empty list for an unset one, hence the `+`.
exec "${CARGO_TARGET_DIR:-target}/play/rug_burn" ${extra[@]+"${extra[@]}"} "$@"
