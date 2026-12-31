"""`assets/audio/manifest.ron`: read and written here, read by crates/sound_files."""

import json
import re

from catalog import SOUNDS
from fetch import ROOT

ASSETS = ROOT / "assets" / "audio"
MANIFEST = ASSETS / "manifest.ron"


def read_manifest(path=MANIFEST):
    """The manifest as {name: entry}. Understands only what write_manifest writes."""
    if not path.exists():
        return {}
    entries, entry = {}, None
    for line in path.read_text().splitlines():
        head = re.match(r'    \(name: "([^"]+)", group: (\w+), loop: (\w+), level: ([-\d.]+), takes: \[', line)
        if head:
            name, group, loop, level = head.groups()
            entry = {"name": name, "group": group, "loop": loop == "true", "level": float(level), "takes": []}
            entries[name] = entry
        elif line.startswith("        (file: "):
            fields = re.findall(r'(\w+): ("(?:[^"\\]|\\.)*"|\[[^\]]*\]|[-\d.]+)', line)
            entry["takes"].append({key: _python(value) for key, value in fields})
    return entries


def _python(value):
    """A value of the manifest. Lists hold pairs: `[(0.0, 56.2), (0.4, 80.0)]`."""
    if value.startswith("["):
        return [tuple(pair) for pair in json.loads(value.replace("(", "[").replace(")", "]"))]
    return json.loads(value)


def _ron(value):
    if isinstance(value, list):
        return "[" + ", ".join(f"({a}, {b})" for a, b in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def write_manifest(entries):
    lines = [
        "#![enable(implicit_some)]",
        "// Written by tools/audio/build.py from tools/audio/catalog. Read by crates/sound_files.",
        "[",
    ]
    order = {s.name: i for i, s in enumerate(SOUNDS)}
    for name in sorted(entries, key=lambda n: order.get(n, len(order))):
        e = entries[name]
        lines.append(
            f'    (name: "{name}", group: {e["group"]}, loop: {str(e["loop"]).lower()}, level: {e["level"]:.1f}, takes: ['
        )
        for take in e["takes"]:
            body = ", ".join(f"{k}: {_ron(v)}" for k, v in take.items() if v is not None)
            lines.append(f"        ({body}),")
        lines.append("    ]),")
    lines.append("]")
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST.write_text("\n".join(lines) + "\n")
