#!/usr/bin/env python3
"""licences.py OUT.txt: the open source packages inside the game and the server, with the texts of their licences.

Asks cargo which packages end up in `rug_burn` and `rug_burn_server` and collects the licence files that lie in them.
Nothing is built and nothing is downloaded that a build has not downloaded already. Called by tools/game release.
"""
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The two programs as tools/release/build.sh builds them.
PROGRAMS = (["-p", "game_client", "--no-default-features"], ["-p", "net_sync"])
NAMES = re.compile(r"^(licen[cs]es?|copying|copyright|notice|unlicense)([-_. ].*)?$", re.I)
# Files with such a name that are no text to read, and folders whose contents are not in the programs.
NOT_TEXT = {".rs", ".py", ".sh", ".toml", ".json", ".yml", ".yaml", ".c", ".h", ".cpp", ".hpp", ".png", ".svg", ".tmpl"}
NOT_INSIDE = {"tests", "test", "examples", "benches", "target", ".git", ".github"}
LINE = "=" * 100


def ask(*command):
    answer = subprocess.run(command, stdout=subprocess.PIPE, text=True, cwd=ROOT)
    if answer.returncode:
        sys.exit(f"licences.py: {' '.join(command[:2])} did not work, see above")
    return answer.stdout


def packages_inside():
    """What the programs are made of, without what only tests and build scripts need, and without our own crates."""
    inside = set()
    for program in PROGRAMS:
        tree = ask("cargo", "tree", "--locked", *program, "-e", "normal", "--prefix", "none", "--format", "{p}")
        inside |= {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    host = next(line.split()[1] for line in ask("rustc", "-vV").splitlines() if line.startswith("host:"))
    known = json.loads(ask("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", host))
    others = [p for p in known["packages"] if p["source"] and (p["name"], "v" + p["version"]) in inside]
    return sorted(others, key=lambda p: (p["name"].lower(), p["version"]))


def read(path):
    data = path.read_bytes()
    wide = data[:2] in (b"\xff\xfe", b"\xfe\xff")
    text = data.decode("utf-16" if wide else "utf-8-sig", errors="replace").replace("\0", "")
    lines = text.replace("\r\n", "\n").replace("\r", "\n").replace("\f", "\n").split("\n")
    return "\n".join(line.rstrip() for line in lines).strip("\n")


def texts_of(package):
    folder = Path(package["manifest_path"]).parent
    files = [
        p
        for p in folder.rglob("*")
        if NAMES.match(p.name)
        and p.is_file()
        and p.suffix.lower() not in NOT_TEXT
        and not NOT_INSIDE & set(p.relative_to(folder).parts[:-1])
    ]
    named = package.get("license_file")
    if named and (folder / named).is_file():
        files.append((folder / named).resolve())
    found = {}
    for path in sorted(set(files)):
        text = read(path)
        if text:
            # Two packages may indent or wrap the same words differently.
            found[" ".join(text.split()).lower()] = text
    return found


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    packages = packages_inside()
    users, words, silent, unnamed = defaultdict(list), {}, [], []
    for package in packages:
        title = f"{package['name']} {package['version']}"
        texts = texts_of(package)
        for key, text in texts.items():
            words.setdefault(key, text)
            users[key].append(title)
        if not texts:
            silent.append(title)
        if not package.get("license") and not package.get("license_file"):
            unnamed.append(title)

    out = [
        "Rug Burn is made with the open source packages below. They are inside the programs rug_burn",
        "and rug_burn_server, unchanged. The source code of every one of them, in exactly this version, is at",
        "https://crates.io/crates/NAME/VERSION. Where a line says OR, the game uses the package under any one of the",
        "licences named. After the list come the texts of the licences as the packages bring them.",
        "",
        "The programs also contain the standard library of Rust (MIT OR Apache-2.0, https://www.rust-lang.org).",
        "",
    ]
    for package in packages:
        licence = package.get("license") or f"see {package.get('license_file') or 'the package'}"
        home = package.get("repository") or package.get("homepage") or ""
        out.append(f"{package['name']} {package['version']}  |  {licence}  |  {home}".rstrip(" |"))
    if silent:
        out += ["", "These packages bring no text of their own. The texts of the licences named above are among those of the",
                "others: " + ", ".join(silent) + "."]
    for key in sorted(users, key=lambda k: (-len(users[k]), users[k][0].lower())):
        out += ["", LINE, "For " + ", ".join(users[key]), LINE, "", words[key]]
    Path(sys.argv[1]).write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{len(packages)} packages, {len(users)} different texts, {len(silent)} packages without a text")
    for title in unnamed:
        print(f"WARNING: {title} does not say what licence it has")


if __name__ == "__main__":
    main()
