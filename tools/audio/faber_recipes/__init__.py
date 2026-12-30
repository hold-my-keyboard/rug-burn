"""Faber Studio SFX recipe registry and shared defaults for Rug Burn.

Category modules (all optional during parallel milestones, all required for
full-catalog `--all` / `--manifest-only` runs):
- `engines.py`: 110 `Engine` recipes (12 vehicle shells + 26 mechanics)
- `weapons.py`: 58 `Weapon` recipes
- `impacts.py`: 59 `Impact` recipes
- `ground.py`: 37 `Ground` recipes
- `world_ui.py`: 78 `Game` (38) + `Interface` (26) + `Place` (14) recipes
"""

from __future__ import annotations

import importlib
import sys
from pathlib import Path
from typing import Any

TOOLS_AUDIO_DIR = Path(__file__).resolve().parents[1]
ROOT = TOOLS_AUDIO_DIR.parent.parent
if str(TOOLS_AUDIO_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_AUDIO_DIR))

from catalog import SOUNDS  # noqa: E402
from catalog.model import ENDLESS, PLACE, TAPE  # noqa: E402

FABER_WORKSPACE = ROOT / "music" / "faber-workspace"
ASSETS_AUDIO = ROOT / "assets" / "audio"
EXPORTS_SFX_REL = "Exports/sfx"

MAKER = "Faber Studio"
MODEL = "Faber Procedural + Resound SFX Suite"
DATE = "2026-12-30"

CATEGORY_MODULES = ("engines", "weapons", "impacts", "ground", "world_ui")
VALID_GROUPS = ("Engine", "Ground", "Impact", "Weapon", "Game", "Interface", "Place")

# Default target LUFS per group matching SPEC.md / tools/audio/cut.py.
LUFS_TARGETS: dict[str, dict[str, float]] = {
    "Engine": {"oneshot": -17.0, "loop": -20.0},
    "Ground": {"oneshot": -18.0, "loop": -22.0},
    "Impact": {"oneshot": -16.0, "loop": -21.0},
    "Weapon": {"oneshot": -16.0, "loop": -20.0},
    "Game": {"oneshot": -18.0, "loop": -23.0},
    "Interface": {"oneshot": -20.0, "loop": -24.0},
    "Place": {"oneshot": -24.0, "loop": -24.5},
}

DEFAULT_PEAK_CEILING_DBTP = -1.6

# Non-voice, non-music catalog entries (342 total).
CATALOG_SFX = [s for s in SOUNDS if s.group not in ("Voice", "Music")]
CATALOG_BY_NAME = {s.name: s for s in CATALOG_SFX}

# Catalog entries whose runtime contract requires `loop: false` despite `catalog` `LOOP` kind.
NON_LOOPING_OVERRIDES = frozenset({"game/low_health"})

# Keys reserved for runner metadata rather than the `sound_design_sfx` JSON payload.
META_KEYS = frozenset({
    "faber",
    "takes",
    "loop",
    "prompt",
    "target_hz",
    "manifest_hz",
    "expect_pitch_curve",
    "pitch_span",
    "analytical_curve",
})


def is_sound_looped(sound, recipe_spec: dict[str, Any] | None = None) -> bool:
    """Return authoritative `loop` boolean for a sound, honoring `NON_LOOPING_OVERRIDES`."""
    if sound.name in NON_LOOPING_OVERRIDES:
        if recipe_spec is not None and "loop" in recipe_spec:
            return bool(recipe_spec["loop"])
        return False
    if recipe_spec is not None and "loop" in recipe_spec:
        return bool(recipe_spec["loop"])
    return sound.kind in ENDLESS


def default_target_lufs(group: str, looped: bool) -> float:
    targets = LUFS_TARGETS[group]
    return targets["loop" if looped else "oneshot"]


def default_variations(sound, *, looped: bool | None = None) -> int:
    if looped is None:
        looped = is_sound_looped(sound)
    if looped:
        return 1
    if sound.kind == TAPE:
        return 3
    if sound.want >= 3:
        return min(sound.want, 4)
    return max(1, sound.want)


def default_channels(sound) -> str:
    if sound.group == "Place" and sound.kind == PLACE:
        return "stereo"
    return "mono"


def recipe(
    preset: str | None = None,
    *,
    layers: list[dict[str, Any]] | None = None,
    fx: dict[str, Any] | None = None,
    channels: str | None = None,
    seamless_loop: bool | None = None,
    variations: int | None = None,
    seed: int = 101,
    target_lufs: float | None = None,
    peak_ceiling_dbtp: float = DEFAULT_PEAK_CEILING_DBTP,
    duration_secs: float | None = None,
    loop: bool | None = None,
    prompt: str | None = None,
    target_hz: float | None = None,
    manifest_hz: float | None = None,
    expect_pitch_curve: bool | None = None,
    pitch_span: tuple[float, float] | None = None,
    analytical_curve: list[tuple[float, float]] | None = None,
    **faber_kwargs: Any,
) -> dict[str, Any]:
    """Build a normalized single-call SFX recipe dict."""
    faber: dict[str, Any] = {
        "seed": seed,
        "peak_ceiling_dbtp": peak_ceiling_dbtp,
        **faber_kwargs,
    }
    if preset is not None:
        faber["preset"] = preset
    if layers is not None:
        faber["layers"] = layers
    if fx is not None:
        faber["fx"] = fx
    if channels is not None:
        faber["channels"] = channels
    if seamless_loop is not None:
        faber["seamless_loop"] = seamless_loop
    if variations is not None:
        faber["variations"] = variations
    if target_lufs is not None:
        faber["target_lufs"] = target_lufs
    if duration_secs is not None:
        faber["duration_secs"] = duration_secs

    out: dict[str, Any] = {"faber": faber}
    if loop is not None:
        out["loop"] = loop
    if prompt is not None:
        out["prompt"] = prompt
    if target_hz is not None:
        out["target_hz"] = target_hz
    if manifest_hz is not None:
        out["manifest_hz"] = manifest_hz
    if expect_pitch_curve is not None:
        out["expect_pitch_curve"] = expect_pitch_curve
    if pitch_span is not None:
        out["pitch_span"] = pitch_span
    if analytical_curve is not None:
        out["analytical_curve"] = analytical_curve
    return out


def loop_recipe(
    preset: str | None = None,
    *,
    channels: str = "mono",
    duration_secs: float = 2.0,
    seed: int = 101,
    **kwargs: Any,
) -> dict[str, Any]:
    """Convenience constructor for seamless loop recipes."""
    return recipe(
        preset,
        channels=channels,
        seamless_loop=True,
        variations=1,
        duration_secs=duration_secs,
        seed=seed,
        **kwargs,
    )


def engine_loop_recipe(
    preset: str | None = None,
    *,
    target_hz: float,
    manifest_hz: float | None = None,
    duration_secs: float = 2.2,
    seed: int = 101,
    **kwargs: Any,
) -> dict[str, Any]:
    """Convenience constructor for `engine/<shell>/{idle,low,mid,high}` loops."""
    return loop_recipe(
        preset,
        channels="mono",
        duration_secs=duration_secs,
        seed=seed,
        target_hz=target_hz,
        manifest_hz=manifest_hz,
        **kwargs,
    )


def tape_recipe(
    takes: list[dict[str, Any]],
    *,
    pitch_span: tuple[float, float] | None = None,
    prompt: str | None = None,
) -> dict[str, Any]:
    """Convenience constructor for multi-call `engine/<shell>/tape` recipes."""
    out: dict[str, Any] = {"takes": takes}
    if pitch_span is not None:
        out["pitch_span"] = pitch_span
    if prompt is not None:
        out["prompt"] = prompt
    return out


def load_recipes(*, reload_modules: bool = False) -> tuple[dict[str, dict[str, Any]], dict[str, str]]:
    """Dynamically load whichever category recipe modules exist and merge `RECIPES`.

    Missing optional category modules are skipped without raising `ImportError`.
    Duplicate recipe names across modules raise `ValueError`.
    """
    merged: dict[str, dict[str, Any]] = {}
    sources: dict[str, str] = {}
    for mod_name in CATEGORY_MODULES:
        full_name = f"{__package__}.{mod_name}"
        try:
            mod = importlib.import_module(full_name)
            if reload_modules:
                mod = importlib.reload(mod)
        except ModuleNotFoundError as exc:
            if exc.name == full_name:
                continue
            raise
        mod_recipes = getattr(mod, "RECIPES", None)
        if mod_recipes is None:
            raise AttributeError(f"Recipe module `{full_name}` must define `RECIPES` dict")
        if not isinstance(mod_recipes, dict):
            raise TypeError(f"`{full_name}.RECIPES` must be a dict, got {type(mod_recipes).__name__}")
        for name, spec in mod_recipes.items():
            if name in merged:
                raise ValueError(
                    f"Duplicate recipe `{name}` defined in both `{sources[name]}` and `{mod_name}`"
                )
            merged[name] = spec
            sources[name] = mod_name
    return merged, sources


RECIPES, RECIPE_SOURCES = load_recipes()


def validate_complete(recipes: dict[str, dict[str, Any]] | None = None) -> list[str]:
    """Verify `set(RECIPES.keys()) == set(non_voice_non_music_catalog_names)` (all 342 entries).

    Returns the sorted list of catalog names on success; raises `ValueError` on mismatch.
    """
    if recipes is None:
        recipes, _ = load_recipes(reload_modules=True)
    expected = set(CATALOG_BY_NAME.keys())
    actual = set(recipes.keys())
    missing = sorted(expected - actual)
    extra = sorted(actual - expected)
    if missing or extra:
        parts = []
        if missing:
            preview = ", ".join(missing[:10])
            suffix = f" (+{len(missing) - 10} more)" if len(missing) > 10 else ""
            parts.append(f"missing {len(missing)}/{len(expected)}: {preview}{suffix}")
        if extra:
            preview = ", ".join(extra[:10])
            suffix = f" (+{len(extra) - 10} more)" if len(extra) > 10 else ""
            parts.append(f"unknown {len(extra)}: {preview}{suffix}")
        raise ValueError("Recipe completeness check failed: " + "; ".join(parts))
    return [s.name for s in CATALOG_SFX]
