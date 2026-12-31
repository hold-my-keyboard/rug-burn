#!/usr/bin/env bash
# Makes a folder with the finished game that runs by itself on another computer with Linux.
#
#   tools/game release [--no-music] [--no-cache] [FOLDER]
#
#   --no-music   leaves the recorded music out; the game then plays tunes it makes by itself
#   --no-cache   leaves the finished textures out: needs no graphics card here, but the first start of every player
#                takes minutes
#   FOLDER       default target/dist/rug-burn-VERSION-linux-x86_64. A release that is there already is replaced.
#                A name without / in front counts from the folder of the workspace
#
# What comes in: the game, the server, the assets with all sounds in one file, the finished textures, the licences and a
# page that says how to start. The recorded sounds are those in assets/audio, or in the folder that GAME_AUDIO names. To
# finish the textures, the new game is run a few times without a window and without sound, on the graphics card named by
# GAME_GPU. That and two builds with every optimisation take their time.
set -Eeuo pipefail
trap 'echo "No release: line $LINENO of tools/release/build.sh did not work." >&2' ERR
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. tools/cores.sh

# Seconds after which a run of the game counts as hanging. The first one makes every texture.
readonly LONGEST=3600

music=()
cache=yes
out=
for word in "$@"; do
    case $word in
    --no-music) music=(--no-music) ;;
    --no-cache) cache=no ;;
    -*)
        sed -n '2,/^[^#]/s/^# \{0,1\}//p' "$0" >&2
        exit 2
        ;;
    *) out=$word ;;
    esac
done
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
out=${out:-$root/target/dist/rug-burn-$version-linux-$(uname -m)}
mkdir -p "$(dirname "$out")"
out=$(cd "$(dirname "$out")" && pwd)/$(basename "$out")
new=$out.new

step() { printf '\n== %s\n' "$*"; }
stop() {
    echo "No release: $*" >&2
    exit 1
}

for program in cargo python3 timeout; do
    command -v "$program" > /dev/null || stop "the program $program is not installed."
done
if [ -e "$out" ] && [ ! -f "$out/rug_burn" ] && [ -n "$(ls -A "$out")" ]; then
    stop "$out has something else in it. Name another folder."
fi
rm -rf "$new"
mkdir -p "$new/assets"
# Not in /tmp, which is small on many computers: textures may turn up here.
tmp=$(mktemp -d "$out.tmp.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/home"

step "Building the game and the server"
# The programs must not look for their files on this computer (asset_gen::assets_dir), and the names of its folders have
# no business in what others get; messages about a crash would show them.
export GAME_RELEASE=1
cargo_home=${CARGO_HOME:-$HOME/.cargo}
rustup_home=${RUSTUP_HOME:-$HOME/.rustup}
flags="--remap-path-prefix=$cargo_home=/cargo"
flags+=$'\x1f'"--remap-path-prefix=$rustup_home=/rustup"
flags+=$'\x1f'"--remap-path-prefix=$root=/rug-burn"
for flag in ${RUSTFLAGS:-}; do flags+=$'\x1f'$flag; done
export CARGO_ENCODED_RUSTFLAGS=$flags
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$cargo_home=/cargo"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$cargo_home=/cargo"
# Without the remote control for tests. One after the other: built together, the server would get the renderer as well.
half cargo build --locked --release -p game_client --bin rug_burn --no-default-features
half cargo build --locked --release -p net_sync --bin rug_burn_server
programs=${CARGO_TARGET_DIR:-$root/target}/release
install -m 755 "$programs/rug_burn" "$programs/rug_burn_server" "$new/"

step "Files"
# The recorded sounds go into one file: a set that GAME_AUDIO names may only be given away inside the game.
for thing in assets/*; do
    case ${thing#assets/} in audio | audio.pack) ;; *) cp -r "$thing" "$new/assets/" ;; esac
done
audio=${GAME_AUDIO:-assets/audio}
if [ -f "$audio/manifest.ron" ]; then
    half cargo run --locked --release -p sound_files --example pack -- "$audio" "$new/assets/audio.pack" "${music[@]}"
else
    echo "No recorded sounds in $audio: this release is silent."
fi
cp LICENSE LICENCES.md "$new/"
mkdir -p "$new/licences/room_solari"
cp vendor/room_solari/{LICENSE-MIT,LICENSE-APACHE,CHANGES.md} "$new/licences/room_solari/"
python3 tools/release/licences.py "$new/licences/crates.txt"
sed "s/@VERSION@/$version/g" tools/release/README.txt > "$new/README.txt"

# Runs a program of the release as on the computer of somebody who has just unpacked it: another folder, an empty home,
# none of our variables. The name is for its messages.
elsewhere() {
    local name=$1 code=0
    shift
    (cd "$tmp" && env -u BEVY_ASSET_ROOT -u GAME_CACHE_DIR -u GAME_DATA_DIR -u RUST_LOG HOME="$tmp/home" \
        XDG_CONFIG_HOME="$tmp/home/config" XDG_CACHE_HOME="$tmp/home/cache" XDG_DATA_HOME="$tmp/home/data" \
        XDG_STATE_HOME="$tmp/home/state" timeout "$LONGEST" nice -n 10 "$@" > "$tmp/$name.log" 2>&1) || code=$?
    if [ "$code" -ne 0 ]; then
        tail -n 40 "$tmp/$name.log" >&2
        stop "$name ended with $code (124: it hung). What is finished so far lies in $new"
    fi
    # A release only speaks about trouble.
    grep -aE 'WARN|ERROR|panicked' "$tmp/$name.log" | sort -u | head -n 5 || true
}

gpu=()
[ -n "${GAME_GPU:-}" ] && gpu=(--gpu "$GAME_GPU")
# A piece of the game without a window. The sound goes into a file, or the engines would not be tuned.
game() {
    local name=$1
    shift
    echo "$name"
    elsewhere "$name" "$@" --offscreen --fixed-step --mute --sound "$tmp/$name.wav" --size 1280x720 --frames 240 \
        --autoplay "${gpu[@]}"
}
# How many finished things lie in a folder that may not be there.
finished() { { find "$1" -name '*.bin' 2> /dev/null || true; } | wc -l; }

if [ "$cache" = yes ]; then
    step "Finishing the textures, the light of the room and the engines"
    mkdir "$new/cache"
    here=(env GAME_CACHE_DIR="$new/cache" "$new/rug_burn")
    # Every texture in its full size. The lower qualities use the same ones without their finest level.
    game textures "${here[@]}" --scene match --tier recommended
    # Baseline and raster light the room with a light that is worked out once. Full ray tracing does not make it.
    for mode in deathmatch teams king race; do
        game "light-$mode" "${here[@]}" --scene match --mode "$mode" --tier baseline
    done
    game garage "${here[@]}" --scene garage --tier baseline
    game menu "${here[@]}" --scene menu --tier baseline
    echo "$(finished "$new/cache") files, $(du -sh "$new/cache" | cut -f1)"

    step "Trying it out like somebody who has just unpacked it"
    game first-start "$new/rug_burn" --scene match --mode race --seed 99 --tier baseline
    game best-quality "$new/rug_burn" --scene match --seed 98 --tier recommended
    game without-ray-tracing "$new/rug_burn" --scene match --mode king --seed 97 --tier raster
    missing=$(finished "$tmp/home/cache/rug-burn")
    if [ "$missing" -gt 0 ]; then
        echo "WARNING: $missing things were not in the finished cache; every player's first start makes them again."
    fi
else
    step "Without the finished textures: the first start of every player will take minutes"
fi
elsewhere server "$new/rug_burn_server" --bind 127.0.0.1 --port 0 --seconds 3
echo "the server runs"

step "Looking for traces of this computer"
for program in rug_burn rug_burn_server; do
    traces=$(grep -aoE "($HOME|$root)[[:print:]]{0,80}" "$new/$program" | sort -u | head -n 3 || true)
    [ -z "$traces" ] || printf 'WARNING: %s knows folders of this computer:\n%s\n' "$program" "$traces"
done
if command -v objdump > /dev/null; then
    glibc=$(objdump -T "$new/rug_burn" "$new/rug_burn_server" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -n 1 || true)
    echo "needs ${glibc/_/ } or newer, so it does not start on a Linux that is much older than this one"
fi

rm -rf "$out"
mv "$new" "$out"
step "Done"
du -sh "$out" | cut -f1
echo "$out"
echo "Pack it with: tar -C '$(dirname "$out")' --zstd -cf '$out.tar.zst' '$(basename "$out")'"
