#!/usr/bin/env bash
# Makes a folder with the game for this computer alone, in seconds: the same program as `tools/game play`, with its assets.
# It has the remote control for tests in it and is optimised less than a release. Nobody else should get it.
#
#   tools/release/quick.sh FOLDER
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
out=${1:?which folder?}
cd "$root"
. tools/cores.sh
# makepkg brings compiler flags of its own. With them everything would be compiled again, the engine too.
unset RUSTFLAGS CFLAGS CXXFLAGS CPPFLAGS LDFLAGS LTOFLAGS SOURCE_DATE_EPOCH
quick build -p game_client --bin rug_burn --profile play
quick build -p net_sync --bin rug_burn_server --profile play
programs=${CARGO_TARGET_DIR:-$root/target}/play
rm -rf "$out"
mkdir -p "$out/licences/room_solari"
# What a debugger needs is ten times as large as the program.
for program in rug_burn rug_burn_server; do strip --strip-debug -o "$out/$program" "$programs/$program"; done
cp -r --reflink=auto assets "$out/assets"
rm -f "$out/assets/audio.pack"
cp LICENSE LICENCES.md "$out/"
cp vendor/room_solari/{LICENSE-MIT,LICENSE-APACHE,CHANGES.md} "$out/licences/room_solari/"
