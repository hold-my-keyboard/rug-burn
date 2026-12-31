# How this repository compiles. Source it; it needs $root.
#
#   half COMMAND...   runs a command on half of the computer's cores, whatever computer it is
#   quick ARGUMENTS   cargo for builds that only this computer runs, as fast as it can be
#
# `half` holds for everything the command starts: compilers, linkers and tests see a computer of half the size. So the other
# half stays free for whoever sits in front of it.

cores=$(nproc --all 2> /dev/null || getconf _NPROCESSORS_ONLN)
cores=$(((cores + 1) / 2))
export CARGO_BUILD_JOBS=$cores

half() {
    if command -v taskset > /dev/null; then
        taskset --cpu-list "0-$((cores - 1))" nice -n 5 "$@"
    else
        nice -n 5 "$@"
    fi
}

# The compiler for quick builds. Its date is part of the name, so that every build of ours uses the same one.
preview=nightly-2026-12-31
if command -v clang > /dev/null && command -v mold > /dev/null &&
    rustup component list --toolchain "$preview" --installed 2> /dev/null | grep -q cranelift; then
    quick() {
        # Its settings come after the command, `run` of nextest included, because nextest hands them on from there.
        local command=("$1")
        shift
        if [ "${command[0]}" = nextest ]; then
            command+=("$1")
            shift
        fi
        half cargo "+$preview" "${command[@]}" --config "$root/tools/quick.toml" "$@"
    }
else
    quick() { half cargo "$@"; }
fi
