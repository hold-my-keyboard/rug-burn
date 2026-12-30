#!/usr/bin/env python3
"""Faber Studio SFX pipeline for Rug Burn (`assets/audio/` + `assets/audio/manifest.ron`).

Examples:
    tools/audio/faber_sfx.py --group Engine --session rb_m2
    tools/audio/faber_sfx.py --only weapon/cannon --dry-run
    tools/audio/faber_sfx.py --audit-only --group Weapon
    tools/audio/faber_sfx.py --manifest-only
    tools/audio/faber_sfx.py --all --session rb_full
"""

from __future__ import annotations

import argparse
import ctypes as c
import json
import math
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from typing import Any

import numpy as np

TOOLS_AUDIO_DIR = Path(__file__).resolve().parent
if str(TOOLS_AUDIO_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_AUDIO_DIR))

import dsp  # noqa: E402
import vorbis  # noqa: E402
from catalog.model import TAPE  # noqa: E402
from faber_recipes import (  # noqa: E402
    ASSETS_AUDIO,
    CATALOG_BY_NAME,
    CATALOG_SFX,
    DATE,
    DEFAULT_PEAK_CEILING_DBTP,
    EXPORTS_SFX_REL,
    FABER_WORKSPACE,
    MAKER,
    META_KEYS,
    MODEL,
    RECIPES,
    ROOT,
    VALID_GROUPS,
    default_channels,
    default_target_lufs,
    default_variations,
    is_sound_looped,
    load_recipes,
    validate_complete,
)

SAMPLE_RATE = 48_000
PEAK_LINEAR_MIN = 0.02
PEAK_LINEAR_MAX = 0.92
DC_OFFSET_MAX = 0.004
END_RMS_MAX = 0.01
MIN_LOOP_FRAMES = SAMPLE_RATE // 2  # 24_000 frames = 0.5 s
DEFAULT_SESSION = "rb_sfx_default"

ENGINE_LOOP_RE = re.compile(r"^engine/([a-z0-9_]+)/(idle|low|mid|high)$")
ENGINE_TAPE_RE = re.compile(r"^engine/([a-z0-9_]+)/tape$")

# Isolated libvorbisfile handle so we can query ov_info().rate without mutating vorbis.py's globals.
_libvorbisfile = c.CDLL("libvorbisfile.so.3")


class _VorbisInfo(c.Structure):
    _fields_ = [
        ("version", c.c_int),
        ("channels", c.c_int),
        ("rate", c.c_long),
    ]


_libvorbisfile.ov_info.restype = c.POINTER(_VorbisInfo)


def read_ogg_info(path: Path) -> tuple[int, int]:
    """Return `(channels, sample_rate)` directly from the Ogg Vorbis stream header."""
    buf = c.create_string_buffer(4096)
    rc = _libvorbisfile.ov_fopen(str(path).encode("utf-8"), buf)
    if rc != 0:
        raise OSError(f"{path}: ov_fopen failed with error {rc}")
    try:
        info_ptr = _libvorbisfile.ov_info(buf, -1)
        if not info_ptr:
            raise OSError(f"{path}: ov_info returned NULL")
        info = info_ptr.contents
        return int(info.channels), int(info.rate)
    finally:
        _libvorbisfile.ov_clear(buf)


def ensure_safe_workspace(workspace: Path = FABER_WORKSPACE) -> Path:
    resolved = workspace.resolve()
    if not resolved.is_relative_to(ROOT.resolve()):
        raise RuntimeError(f"Refusing a Faber workspace outside of this repository: {resolved}")
    if not resolved.exists():
        raise RuntimeError(f"No Faber workspace yet, make one with `faber workspace init {resolved}`")
    return resolved


def resolve_faber_bin(explicit: str | None = None) -> str:
    candidates = [
        explicit,
        os.environ.get("FABER_BIN"),
        os.path.expanduser("~/.local/bin/faber"),
        shutil.which("faber"),
    ]
    for cand in candidates:
        if cand and Path(cand).exists():
            return str(cand)
    raise FileNotFoundError("Could not find `faber` executable (checked --faber-bin, $FABER_BIN, ~/.local/bin/faber, PATH)")


def call_faber(
    tool_name: str,
    payload: dict[str, Any],
    *,
    session_id: str,
    faber_bin: str,
    workspace: Path = FABER_WORKSPACE,
) -> dict[str, Any]:
    ensure_safe_workspace(workspace)
    cmd = [
        faber_bin,
        "tool",
        "call",
        tool_name,
        json.dumps(payload, ensure_ascii=False),
        "-w",
        str(workspace),
        "--session",
        session_id,
        "--json",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(
            f"`faber tool call {tool_name}` failed (exit {proc.returncode}):\n"
            f"stdout: {proc.stdout.strip()}\nstderr: {proc.stderr.strip()}"
        )
    try:
        parsed = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"Invalid JSON from `faber tool call {tool_name}`: {exc}\n{proc.stdout}") from exc
    if parsed.get("isError"):
        text = "\n".join(item.get("text", "") for item in parsed.get("content", []) if isinstance(item, dict))
        raise RuntimeError(f"`faber tool call {tool_name}` returned error: {text or parsed}")
    details = parsed.get("details", {})
    if details.get("ok") is False:
        raise RuntimeError(f"`faber tool call {tool_name}` ok=false: {details}")
    return parsed


def export_stem_rel(sound) -> str:
    """Return workspace-relative stem under `Exports/sfx/<group_lower>/...` without `.ogg`.

    Strips a redundant leading `<group_lower>/` from `sound.name` so `engine/dustmite/tape`
    exports to `Exports/sfx/engine/dustmite/tape_{1..3}.ogg` and `weapon/cannon_shot`
    exports to `Exports/sfx/weapon/cannon_shot.ogg`.
    """
    group_lower = sound.group.lower()
    prefix = f"{group_lower}/"
    sub = sound.name[len(prefix):] if sound.name.startswith(prefix) else sound.name
    return f"{EXPORTS_SFX_REL}/{group_lower}/{sub}"


def _split_faber_and_meta(raw_spec: dict[str, Any]) -> tuple[dict[str, Any], dict[str, Any]]:
    if "faber" in raw_spec:
        faber = dict(raw_spec["faber"])
        meta = {k: v for k, v in raw_spec.items() if k != "faber"}
        return faber, meta
    faber = {k: v for k, v in raw_spec.items() if k not in META_KEYS}
    meta = {k: v for k, v in raw_spec.items() if k in META_KEYS}
    return faber, meta


def _validate_faber_params(sound, faber: dict[str, Any], meta: dict[str, Any], *, looped: bool) -> None:
    channels = faber["channels"]
    if sound.group != "Place" and channels != "mono":
        raise ValueError(f"{sound.name}: non-Place group `{sound.group}` must use channels='mono', got {channels!r}")
    if channels not in ("mono", "stereo"):
        raise ValueError(f"{sound.name}: invalid channels={channels!r}")

    if bool(faber.get("seamless_loop", False)) != looped:
        raise ValueError(
            f"{sound.name}: seamless_loop={faber.get('seamless_loop')} mismatches resolved looped={looped} (catalog kind={sound.kind!r})"
        )

    variations = int(faber.get("variations", 1))
    if not (1 <= variations <= 12):
        raise ValueError(f"{sound.name}: variations must be 1..=12, got {variations}")
    if looped and variations != 1:
        raise ValueError(f"{sound.name}: looping sound must have variations=1, got {variations}")

    if "hz" in faber and faber["hz"] is not None and float(faber["hz"]) < 18.0:
        raise ValueError(f"{sound.name}: top-level Faber hz={faber['hz']} < 18.0 (use granular/lfo + manifest_hz)")
    if "rpm" in faber and faber["rpm"] is not None and float(faber["rpm"]) < 400.0:
        raise ValueError(f"{sound.name}: top-level Faber rpm={faber['rpm']} < 400.0")
    if "end_rpm" in faber and faber["end_rpm"] is not None and float(faber["end_rpm"]) < 100.0:
        raise ValueError(f"{sound.name}: top-level Faber end_rpm={faber['end_rpm']} < 100.0")

    if "preset" not in faber and not faber.get("layers"):
        raise ValueError(f"{sound.name}: recipe must specify `preset` and/or `layers`")


def build_sound_calls(sound, recipe_spec: dict[str, Any]) -> list[dict[str, Any]]:
    """Normalize a recipe into 1 (standard) or N (`engine/*/tape`) Faber design calls."""
    looped = is_sound_looped(sound, recipe_spec)
    is_tape = sound.kind == TAPE
    stem_rel = export_stem_rel(sound)
    default_prompt = sound.prompts[0] if sound.prompts else sound.name

    if "takes" in recipe_spec:
        raw_takes = recipe_spec["takes"]
        if not isinstance(raw_takes, list) or not raw_takes:
            raise ValueError(f"{sound.name}: `takes` must be a non-empty list")
        if looped:
            raise ValueError(f"{sound.name}: looping sounds must use a single recipe, not `takes`")
        parent_meta = {k: v for k, v in recipe_spec.items() if k in META_KEYS and k != "takes"}
        calls = []
        for idx, sub_spec in enumerate(raw_takes, 1):
            faber, sub_meta = _split_faber_and_meta(sub_spec)
            merged_meta = {**parent_meta, **sub_meta}
            faber.setdefault("channels", default_channels(sound))
            faber.setdefault("seamless_loop", False)
            faber["variations"] = 1
            faber.setdefault("seed", 100 + idx)
            faber.setdefault("target_lufs", default_target_lufs(sound.group, looped))
            faber.setdefault("peak_ceiling_dbtp", DEFAULT_PEAK_CEILING_DBTP)
            faber.setdefault("name", f"{sound.name.replace('/', '_')}_{idx}")
            faber["format"] = "ogg"
            faber["condition"] = True
            faber["sidecar"] = True
            faber["place_on_timeline"] = False
            out_rel = f"{stem_rel}_{idx}.ogg"
            faber["output_path"] = out_rel
            _validate_faber_params(sound, faber, merged_meta, looped=looped)
            merged_meta.setdefault("prompt", default_prompt)
            if is_tape:
                merged_meta.setdefault("expect_pitch_curve", True)
            calls.append({
                "payload": faber,
                "meta": merged_meta,
                "output_rel": out_rel,
                "sidecar_rel": f"{stem_rel}_{idx}.sfx.json",
            })
        return calls

    faber, meta = _split_faber_and_meta(recipe_spec)
    faber.setdefault("channels", default_channels(sound))
    faber.setdefault("seamless_loop", looped)
    faber.setdefault("variations", default_variations(sound, looped=looped))
    faber.setdefault("seed", 101)
    faber.setdefault("target_lufs", default_target_lufs(sound.group, looped))
    faber.setdefault("peak_ceiling_dbtp", DEFAULT_PEAK_CEILING_DBTP)
    faber.setdefault("name", sound.name.replace("/", "_"))
    faber["format"] = "ogg"
    faber["condition"] = True
    faber["sidecar"] = True
    faber["place_on_timeline"] = False
    out_rel = f"{stem_rel}.ogg"
    faber["output_path"] = out_rel
    _validate_faber_params(sound, faber, meta, looped=looped)
    meta.setdefault("prompt", default_prompt)
    if is_tape:
        meta.setdefault("expect_pitch_curve", True)
    return [{
        "payload": faber,
        "meta": meta,
        "output_rel": out_rel,
        "sidecar_rel": f"{stem_rel}.sfx.json",
    }]


def expected_export_oggs(call: dict[str, Any]) -> list[Path]:
    """Return workspace-relative exported `.ogg` paths produced by a `build_sound_calls` item."""
    variations = int(call["payload"]["variations"])
    out_rel = Path(call["output_rel"])
    if variations == 1:
        return [out_rel]
    stem = out_rel.with_suffix("")
    return [Path(f"{stem}_{i:02d}.ogg") for i in range(1, variations + 1)]


def check_loop_seam(mono: np.ndarray) -> dict[str, Any]:
    """Exact Python mirror of `crates/sound_files/src/check.rs::seam()` (non-music)."""
    n = len(mono)
    if n < MIN_LOOP_FRAMES:
        return {
            "ok": False,
            "problems": [f"a loop of only {n} frames (< {MIN_LOOP_FRAMES})"],
            "across": None,
            "usual": None,
            "rms_jump_db": None,
            "largest_internal_db": None,
        }
    f32 = mono.astype(np.float32)
    across = float(
        max(
            abs(float(f32[0]) - 2.0 * float(f32[-1]) + float(f32[-2])),
            abs(float(f32[1]) - 2.0 * float(f32[0]) + float(f32[-1])),
        )
    )
    inside = np.abs(f32[2:] - 2.0 * f32[1:-1] + f32[:-2])
    rank = (len(inside) * 999) // 1000
    usual = float(np.partition(inside, rank)[rank])
    problems: list[str] = []
    if across > usual * 1.5 + 1e-4:
        problems.append(f"clicks at the seam: {across:.4f}, usual {usual:.4f}")

    n_chunks = n // 2400
    parts = f32[: n_chunks * 2400].reshape(n_chunks, 2400)
    rms_vals = np.sqrt(np.mean(parts.astype(np.float64) ** 2, axis=1))
    levels = 20.0 * np.log10(np.maximum(rms_vals, 1e-5))
    rms_jump = float(abs(levels[0] - levels[-1]))
    largest = float(np.max(np.abs(np.diff(levels)))) if len(levels) > 1 else 0.0
    if rms_jump > max(largest, 3.0):
        problems.append(f"jumps by {rms_jump:.1f} dB at the seam, inside at most {largest:.1f}")

    return {
        "ok": len(problems) == 0,
        "problems": problems,
        "across": across,
        "usual": usual,
        "rms_jump_db": rms_jump,
        "largest_internal_db": largest,
    }


def measure_ogg(path: Path, sound, *, looped: bool | None = None) -> dict[str, Any]:
    """Decode `.ogg` with libvorbisfile and validate all `crates/sound_files/src/check.rs` rules."""
    channels_hdr, rate = read_ogg_info(path)
    wave = vorbis.read(path)
    channels, frames = int(wave.shape[0]), int(wave.shape[1])
    if channels != channels_hdr:
        raise RuntimeError(f"{path}: header channels {channels_hdr} != array channels {channels}")

    if looped is None:
        looped = is_sound_looped(sound)
    is_tape = sound.kind == TAPE
    seconds = round(frames / float(SAMPLE_RATE), 6)

    # Mirror `Wave::mono()` (`samples.chunks(channels).sum() / channels`) in float32 precision.
    mono = wave.astype(np.float32).mean(axis=0, dtype=np.float32).astype(np.float64)
    linear_peak = float(np.max(np.abs(wave.astype(np.float32))))
    dc_offset = float(np.mean(mono))
    peak_dbtp = round(float(dsp.true_peak(wave)), 2)

    steady = looped or is_tape or sound.group == "Place"
    loud_input = wave if channels == 2 else mono
    loudness = round(
        float(dsp.loudness_steady(loud_input) if steady else dsp.loudness_burst(loud_input)),
        1,
    )

    problems: list[str] = []
    if rate != SAMPLE_RATE:
        problems.append(f"{rate} Hz != {SAMPLE_RATE}")
    wide = sound.group == "Place"
    if not (channels == 1 or (wide and channels == 2)):
        problems.append(f"{channels} channels invalid for group {sound.group}")
    if abs(frames / float(SAMPLE_RATE) - seconds) > 0.01:
        problems.append(f"seconds {seconds} mismatches {frames} frames")
    if linear_peak > PEAK_LINEAR_MAX:
        problems.append(f"peak {linear_peak:.4f} > {PEAK_LINEAR_MAX}")
    if linear_peak < PEAK_LINEAR_MIN:
        problems.append(f"almost silent, peak {linear_peak:.4f} < {PEAK_LINEAR_MIN}")
    if abs(dc_offset) > DC_OFFSET_MAX:
        problems.append(f"dc_offset {dc_offset:.5f} exceeds {DC_OFFSET_MAX}")

    end_rms: float | None = None
    seam_info: dict[str, Any] | None = None
    if looped:
        seam_info = check_loop_seam(mono)
        problems.extend(seam_info["problems"])
    else:
        tail = mono[max(0, len(mono) - 48) :]
        end_rms = float(np.sqrt(np.mean(tail ** 2)))
        if end_rms > END_RMS_MAX:
            problems.append(f"cut off at the end, end_rms={end_rms:.5f} > {END_RMS_MAX}")

    return {
        "ok": len(problems) == 0,
        "problems": problems,
        "rate": rate,
        "channels": channels,
        "frames": frames,
        "seconds": seconds,
        "linear_peak": linear_peak,
        "peak_dbtp": peak_dbtp,
        "loudness": loudness,
        "dc_offset": dc_offset,
        "end_rms": end_rms,
        "seam": seam_info,
        "wave": wave,
    }


def _quiet_zero_crossing_index(wave: np.ndarray) -> int:
    """Find a quiet sample near a zero-crossing to roll a loop seam safely."""
    n = wave.shape[1]
    mono = wave.mean(axis=0)
    env = dsp.moving_mean(np.abs(wave).max(axis=0), 48)
    # Avoid rolling onto the extreme edge if interior has a quiet spot, though wrapping works anywhere.
    quiet = int(np.argmin(env))
    radius = min(96, max(1, n // 16))
    best_idx = quiet
    best_score = float("inf")
    for offset in range(-radius, radius + 1):
        idx = (quiet + offset) % n
        prev_v = float(mono[(idx - 1) % n])
        curr_v = float(mono[idx])
        next_v = float(mono[(idx + 1) % n])
        zero_cross_bonus = 0.0 if (prev_v <= 0.0 <= curr_v or prev_v >= 0.0 >= curr_v) else 0.02
        slope = abs(next_v - prev_v)
        score = abs(curr_v) + 0.25 * slope + zero_cross_bonus + 0.5 * float(env[idx])
        if score < best_score:
            best_score = score
            best_idx = idx
    return best_idx


def copy_and_remediate_ogg(
    src_ogg: Path, dest_ogg: Path, sound, *, looped: bool | None = None
) -> dict[str, Any]:
    """Copy `src_ogg` -> `dest_ogg` and run post-decode checks with automatic remediation."""
    if looped is None:
        looped = is_sound_looped(sound)
    dest_ogg.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src_ogg, dest_ogg)
    meas = measure_ogg(dest_ogg, sound, looped=looped)
    if meas["ok"]:
        meas.pop("wave", None)
        return meas

    wave = meas.pop("wave")
    cur = wave.copy()
    if meas["linear_peak"] > PEAK_LINEAR_MAX:
        cur = cur * (0.89 / meas["linear_peak"])

    # Only re-encode if the failure is peak overshoot or loop seam bend/RMS jump.
    remediable = looped or meas["linear_peak"] > PEAK_LINEAR_MAX
    if remediable:
        attempts: list[tuple[np.ndarray, int, str]] = []
        for q in (7, 8, 9, 10):
            attempts.append((cur, q, f"re-encode q={q}"))
        if looped:
            roll_idx = _quiet_zero_crossing_index(cur)
            rolled = np.roll(cur, -roll_idx, axis=1)
            for q in (7, 8, 9, 10):
                attempts.append((rolled, q, f"roll@{roll_idx} q={q}"))

        for candidate, q, desc in attempts:
            vorbis.write(dest_ogg, candidate, SAMPLE_RATE, q)
            retry = measure_ogg(dest_ogg, sound, looped=looped)
            if retry["ok"]:
                retry.pop("wave", None)
                retry["remediated"] = desc
                return retry
            if retry["linear_peak"] > PEAK_LINEAR_MAX:
                candidate = candidate * (0.89 / retry["linear_peak"])
            retry.pop("wave", None)
            meas = retry

    dest_ogg.unlink(missing_ok=True)
    raise RuntimeError(
        f"{sound.name} ({dest_ogg.name}) failed post-decode check.rs invariants after remediation: "
        + "; ".join(meas["problems"])
    )


def _analytical_curve_fn(call: dict[str, Any]):
    """Build an analytical frequency function `t -> hz` from recipe metadata or layers, if available."""
    meta = call["meta"]
    faber = call["payload"]

    if meta.get("analytical_curve"):
        pts = sorted((float(t), float(hz)) for t, hz in meta["analytical_curve"])
        ts = np.array([p[0] for p in pts], dtype=np.float64)
        log_hzs = np.log2(np.array([p[1] for p in pts], dtype=np.float64))
        return lambda t: float(2.0 ** np.interp(t, ts, log_hzs))

    layers = faber.get("layers") or []
    for layer in layers:
        if layer.get("kind") == "oscillator":
            if layer.get("pitch_curve"):
                pts = sorted((float(t), float(hz)) for t, hz in layer["pitch_curve"])
                ts = np.array([p[0] for p in pts], dtype=np.float64)
                log_hzs = np.log2(np.array([p[1] for p in pts], dtype=np.float64))
                return lambda t: float(2.0 ** np.interp(t, ts, log_hzs))
            if layer.get("hz") and layer.get("end_hz"):
                hz0 = float(layer["hz"])
                hz1 = float(layer["end_hz"])
                dur = float(layer.get("duration_secs") or faber.get("duration_secs") or 2.0)
                return lambda t, h0=hz0, h1=hz1, d=dur: float(
                    h0 * ((h1 / h0) ** min(1.0, max(0.0, t / max(d, 1e-6))))
                )

    for layer in layers:
        if layer.get("kind") == "engine" and layer.get("rpm") and layer.get("end_rpm"):
            cyl = float(layer.get("cylinders", 4))
            hz0 = float(layer["rpm"]) * cyl / 120.0
            hz1 = float(layer["end_rpm"]) * cyl / 120.0
            dur = float(layer.get("duration_secs") or faber.get("duration_secs") or 2.0)
            return lambda t, h0=hz0, h1=hz1, d=dur: float(
                h0 * ((h1 / h0) ** min(1.0, max(0.0, t / max(d, 1e-6))))
            )

    if faber.get("rpm") and faber.get("end_rpm"):
        # Default 4-cyl firing rate = rpm * 4 / 120 = rpm / 30.
        hz0 = float(faber["rpm"]) / 30.0
        hz1 = float(faber["end_rpm"]) / 30.0
        dur = float(faber.get("duration_secs") or 2.5)
        return lambda t, h0=hz0, h1=hz1, d=dur: float(
            h0 * ((h1 / h0) ** min(1.0, max(0.0, t / max(d, 1e-6))))
        )

    return None


def sanitize_and_repair_notes(
    raw_notes: list[Any],
    seconds: float,
    call: dict[str, Any],
    sound_name: str,
) -> list[tuple[float, float]]:
    """Validate and optionally repair `notes` pitch curve for `engine/*/tape`."""
    analytical = _analytical_curve_fn(call)
    cleaned: list[tuple[float, float]] = []
    for item in raw_notes or []:
        if not isinstance(item, (list, tuple)) or len(item) != 2:
            continue
        t_raw, f_raw = float(item[0]), float(item[1])
        if not (math.isfinite(t_raw) and math.isfinite(f_raw)):
            continue
        if not (-0.01 <= t_raw <= seconds + 0.01):
            continue
        if not (10.0 <= f_raw < 2000.0):
            continue
        t = round(min(seconds, max(0.0, t_raw)), 3)
        f = round(f_raw, 2)
        if cleaned and t <= cleaned[-1][0]:
            continue
        cleaned.append((t, f))

    if analytical is not None:
        repaired: list[tuple[float, float]] = []
        for t, f in cleaned:
            expected = analytical(t)
            if 10.0 <= expected < 2000.0 and abs(math.log2(max(f, 1e-3) / expected)) > 0.35:
                f = round(expected, 2)
            repaired.append((t, f))
        cleaned = repaired

        # Ensure interior [0.25, seconds - 0.25] coverage if YIN dropped out at low frequencies or ends.
        interior_lo = min(0.25, seconds * 0.2)
        interior_hi = max(interior_lo + 0.1, seconds - 0.25)
        needs_anchor = (
            len(cleaned) < 3
            or cleaned[0][0] > interior_lo + 0.05
            or cleaned[-1][0] < interior_hi - 0.05
        )
        if needs_anchor:
            by_t = {t: f for t, f in cleaned}
            grid_count = max(7, int(round(seconds / 0.15)) + 1)
            for t_val in np.linspace(0.0, seconds, grid_count):
                t_r = round(float(t_val), 3)
                if not any(abs(t_r - existing_t) < 0.03 for existing_t in by_t):
                    f_val = analytical(t_r)
                    if 10.0 <= f_val < 2000.0:
                        by_t[t_r] = round(f_val, 2)
            cleaned = sorted(by_t.items())

    if len(cleaned) < 3:
        raise RuntimeError(f"{sound_name}: tape pitch curve has only {len(cleaned)} valid keyframes (< 3): {cleaned}")
    for (t0, _), (t1, _) in zip(cleaned, cleaned[1:]):
        if not (t0 < t1):
            raise RuntimeError(f"{sound_name}: tape pitch curve timestamps not strictly increasing: {cleaned}")
    for t, f in cleaned:
        if not (-0.01 <= t <= seconds + 0.01) or not (10.0 <= f < 2000.0):
            raise RuntimeError(f"{sound_name}: tape pitch curve out of bounds: {(t, f)}")
    return cleaned


def extract_engine_hz(
    sound_name: str,
    call: dict[str, Any],
    sfx_json: dict[str, Any],
    take_meta: dict[str, Any],
) -> float:
    """Resolve and validate `hz` for `engine/<shell>/{idle,low,mid,high}`."""
    meta = call["meta"]
    if meta.get("manifest_hz") is not None:
        hz = round(float(meta["manifest_hz"]), 2)
        if hz <= 4.0:
            raise ValueError(f"{sound_name}: manifest_hz={hz} must be > 4.0")
        return hz

    raw_hz = take_meta.get("hz")
    if raw_hz is None:
        raw_hz = sfx_json.get("hz")
    if raw_hz is None or not math.isfinite(float(raw_hz)) or float(raw_hz) <= 4.0:
        raise RuntimeError(f"{sound_name}: missing or invalid detected hz in sidecar ({raw_hz!r})")
    hz = round(float(raw_hz), 2)
    target_hz = meta.get("target_hz")
    if target_hz is not None:
        rel_err = abs(hz - float(target_hz)) / max(float(target_hz), 1e-6)
        if rel_err > 0.05:
            raise RuntimeError(
                f"{sound_name}: detected hz={hz} differs from target_hz={target_hz} by {rel_err * 100:.1f}% (> 5%)"
            )
    return hz


def build_generation_label(call: dict[str, Any], sfx_json: dict[str, Any], take_meta: dict[str, Any], sound_name: str) -> str:
    payload = call["payload"]
    preset = payload.get("preset")
    has_layers = bool(payload.get("layers"))
    seed = take_meta.get("seed", sfx_json.get("seed", payload.get("seed", 1)))
    if preset and has_layers:
        return f"preset:{preset}+layers seed={seed}"
    if preset:
        return f"preset:{preset} seed={seed}"
    return f"custom:{sound_name} seed={seed}"


def clean_stale_dest_oggs(sound_name: str) -> None:
    """Remove existing `{name}.ogg` and `{name}_<N>.ogg` in `assets/audio/` before copying."""
    single = ASSETS_AUDIO / f"{sound_name}.ogg"
    if single.exists():
        single.unlink()
    parent = single.parent
    if parent.exists():
        stem = single.name[:-4]
        pattern = re.compile(rf"^{re.escape(stem)}_\d+\.ogg$")
        for candidate in parent.iterdir():
            if candidate.is_file() and pattern.match(candidate.name):
                candidate.unlink()


def process_sound(
    sound,
    recipe_spec: dict[str, Any],
    *,
    session_id: str,
    faber_bin: str,
    generate: bool,
    copy_assets: bool,
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """Generate (if `generate`), validate, remediate, and copy one catalog sound."""
    calls = build_sound_calls(sound, recipe_spec)
    is_engine_loop = bool(ENGINE_LOOP_RE.match(sound.name))
    is_tape = sound.kind == TAPE
    looped = is_sound_looped(sound, recipe_spec)

    collected_takes: list[tuple[dict[str, Any], dict[str, Any], dict[str, Any], Path]] = []
    audit_jobs: list[dict[str, Any]] = []

    for call in calls:
        if generate:
            call_faber("sound_design_sfx", call["payload"], session_id=session_id, faber_bin=faber_bin)

        sidecar_path = FABER_WORKSPACE / call["sidecar_rel"]
        if not sidecar_path.exists():
            raise FileNotFoundError(f"{sound.name}: missing Faber sidecar {sidecar_path}")
        sfx_json = json.loads(sidecar_path.read_text(encoding="utf-8"))
        sidecar_takes = sfx_json.get("takes") or []
        expected_rel_paths = expected_export_oggs(call)
        if len(sidecar_takes) != len(expected_rel_paths):
            raise RuntimeError(
                f"{sound.name}: sidecar {sidecar_path.name} has {len(sidecar_takes)} takes, "
                f"expected {len(expected_rel_paths)}"
            )

        expected_ch = 1 if call["payload"]["channels"] == "mono" else 2
        audit_jobs.append({
            "paths": [str(p) for p in expected_rel_paths],
            "expected_channels": expected_ch,
            "expect_loop": looped,
            "expect_pitch_curve": bool(call["meta"].get("expect_pitch_curve", False)),
            "sound_name": sound.name,
        })

        for take_meta, rel_path in zip(sidecar_takes, expected_rel_paths):
            src_ogg = FABER_WORKSPACE / rel_path
            if not src_ogg.exists():
                raise FileNotFoundError(f"{sound.name}: missing exported audio {src_ogg}")
            collected_takes.append((call, sfx_json, take_meta, src_ogg))

    total_takes = len(collected_takes)
    if total_takes == 0:
        raise RuntimeError(f"{sound.name}: produced 0 takes")

    if copy_assets:
        clean_stale_dest_oggs(sound.name)

    manifest_takes: list[dict[str, Any]] = []
    for idx, (call, sfx_json, take_meta, src_ogg) in enumerate(collected_takes, 1):
        rel_file = f"{sound.name}.ogg" if total_takes == 1 else f"{sound.name}_{idx}.ogg"
        dest_ogg = ASSETS_AUDIO / rel_file

        if copy_assets:
            meas = copy_and_remediate_ogg(src_ogg, dest_ogg, sound, looped=looped)
        else:
            target = dest_ogg if dest_ogg.exists() else src_ogg
            meas = measure_ogg(target, sound, looped=looped)
            meas.pop("wave", None)
            if not meas["ok"]:
                raise RuntimeError(f"{sound.name} ({target}): " + "; ".join(meas["problems"]))

        take_entry: dict[str, Any] = {
            "file": rel_file,
            "seconds": meas["seconds"],
            "frames": meas["frames"],
            "channels": meas["channels"],
            "loudness": meas["loudness"],
            "peak": meas["peak_dbtp"],
            "hz": extract_engine_hz(sound.name, call, sfx_json, take_meta) if is_engine_loop else None,
            "notes": sanitize_and_repair_notes(
                take_meta.get("notes") if take_meta.get("notes") is not None else sfx_json.get("notes", []),
                meas["seconds"],
                call,
                sound.name,
            )
            if is_tape
            else None,
            "maker": MAKER,
            "model": MODEL,
            "date": DATE,
            "generation": build_generation_label(call, sfx_json, take_meta, sound.name),
            "prompt": call["meta"]["prompt"],
        }
        manifest_takes.append(take_entry)

    if is_tape:
        pitch_span = recipe_spec.get("pitch_span")
        if pitch_span:
            lo_req, hi_req = float(pitch_span[0]), float(pitch_span[1])
            interior_hzs: list[float] = []
            for t_entry in manifest_takes:
                sec = t_entry["seconds"]
                pts = t_entry["notes"] or []
                interior = [hz for t, hz in pts if 0.25 - 1e-4 <= t <= sec - 0.25 + 1e-4]
                interior_hzs.extend(interior or [hz for _, hz in pts])
            if interior_hzs:
                lo_got, hi_got = min(interior_hzs), max(interior_hzs)
                if lo_got > lo_req * 1.12 or hi_got < hi_req * 0.88:
                    print(
                        f"WARN {sound.name}: interior notes span [{lo_got:.1f}, {hi_got:.1f}] Hz "
                        f"narrower than target voicing.span [{lo_req:.1f}, {hi_req:.1f}] Hz",
                        file=sys.stderr,
                    )

    manifest_entry = {
        "name": sound.name,
        "group": sound.group,
        "loop": looped,
        "level": float(sound.level),
        "takes": manifest_takes,
    }
    return manifest_entry, audit_jobs


def run_faber_audits(
    audit_jobs: list[dict[str, Any]],
    *,
    session_id: str,
    faber_bin: str,
) -> None:
    """Batch `sound_audit_sfx` calls grouped by `(expected_channels, expect_loop, expect_pitch_curve)`."""
    buckets: dict[tuple[int, bool, bool], list[str]] = {}
    for job in audit_jobs:
        key = (job["expected_channels"], job["expect_loop"], job["expect_pitch_curve"])
        buckets.setdefault(key, []).extend(job["paths"])

    failures: list[str] = []
    for (ch, exp_loop, exp_curve), paths in buckets.items():
        # Chunk paths to keep CLI JSON arguments compact.
        for start in range(0, len(paths), 40):
            chunk = paths[start : start + 40]
            payload: dict[str, Any] = {
                "paths": chunk,
                "expected_channels": ch,
                "expect_loop": exp_loop,
                "expect_pitch_curve": exp_curve,
            }
            res = call_faber("sound_audit_sfx", payload, session_id=session_id, faber_bin=faber_bin)
            details = res.get("details", {})
            if not details.get("all_passed", False):
                for report in details.get("reports", []):
                    if not report.get("passed", False):
                        failures.append(f"{report.get('path')}: {report.get('faults')}")
    if failures:
        raise RuntimeError("`sound_audit_sfx` failed:\n  " + "\n  ".join(failures))


def validate_engine_shells(entries: dict[str, dict[str, Any]], *, require_complete_shells: bool = False) -> None:
    """Verify `idle < low < mid < high` rising by `> 1.15x` per shell."""
    shells: dict[str, dict[str, float]] = {}
    for name, entry in entries.items():
        m = ENGINE_LOOP_RE.match(name)
        if m:
            slug, speed = m.groups()
            hz = entry["takes"][0].get("hz")
            if hz is None:
                raise RuntimeError(f"{name}: missing `hz`")
            shells.setdefault(slug, {})[speed] = float(hz)

    speeds = ("idle", "low", "mid", "high")
    for slug, found in sorted(shells.items()):
        if len(found) < 4:
            if require_complete_shells:
                missing = [s for s in speeds if s not in found]
                raise RuntimeError(f"engine/{slug}: incomplete speeds, missing {missing}")
            continue
        vals = [found[s] for s in speeds]
        if vals[0] <= 4.0:
            raise RuntimeError(f"engine/{slug}: idle hz={vals[0]} must be > 4.0")
        for s0, s1, v0, v1 in zip(speeds, speeds[1:], vals, vals[1:]):
            if not (v1 > v0 * 1.15):
                raise RuntimeError(
                    f"engine/{slug}: {s1} ({v1} Hz) must exceed {s0} * 1.15 ({v0 * 1.15:.2f} Hz); got {vals}"
                )


def _ron_value(value: Any) -> str:
    if isinstance(value, list):
        return "[" + ", ".join(f"({float(a)}, {float(b)})" for a, b in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def write_manifest_atomic(entries: dict[str, dict[str, Any]]) -> Path:
    """Atomically write `assets/audio/manifest.ron` matching `crates/sound_files/src/lib.rs`."""
    order = {s.name: i for i, s in enumerate(CATALOG_SFX)}
    lines = [
        "#![enable(implicit_some)]",
        "// Written by tools/audio/faber_sfx.py from tools/audio/catalog. Read by crates/sound_files.",
        "[",
    ]
    for name in sorted(entries, key=lambda n: (order.get(n, len(order)), n)):
        e = entries[name]
        lines.append(
            f'    (name: "{name}", group: {e["group"]}, loop: {str(e["loop"]).lower()}, level: {e["level"]:.1f}, takes: ['
        )
        for take in e["takes"]:
            ordered_keys = [
                "file",
                "seconds",
                "frames",
                "channels",
                "loudness",
                "peak",
                "hz",
                "notes",
                "maker",
                "model",
                "date",
                "generation",
                "prompt",
            ]
            body = ", ".join(
                f"{k}: {_ron_value(take[k])}"
                for k in ordered_keys
                if take.get(k) is not None
            )
            lines.append(f"        ({body}),")
        lines.append("    ]),")
    lines.append("]")

    ASSETS_AUDIO.mkdir(parents=True, exist_ok=True)
    manifest_path = ASSETS_AUDIO / "manifest.ron"
    tmp_path = ASSETS_AUDIO / "manifest.ron.tmp"
    tmp_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.replace(tmp_path, manifest_path)
    return manifest_path


def clean_orphan_oggs(entries: dict[str, dict[str, Any]]) -> int:
    """Remove any `.ogg` under `assets/audio/` not listed in `entries`, plus empty directories."""
    if not ASSETS_AUDIO.exists():
        return 0
    listed = {take["file"] for entry in entries.values() for take in entry["takes"]}
    removed = 0
    for ogg in sorted(ASSETS_AUDIO.rglob("*.ogg")):
        rel = str(ogg.relative_to(ASSETS_AUDIO))
        if rel not in listed:
            ogg.unlink()
            removed += 1
    for dirpath in sorted((p for p in ASSETS_AUDIO.rglob("*") if p.is_dir()), reverse=True):
        try:
            dirpath.rmdir()
        except OSError:
            pass
    return removed


def select_sounds(args: argparse.Namespace) -> list:
    if args.all or args.manifest_only:
        return list(CATALOG_SFX)
    selected = list(CATALOG_SFX)
    if args.group:
        wanted = args.group.strip().lower()
        valid_lower = {g.lower(): g for g in VALID_GROUPS}
        if wanted not in valid_lower:
            raise ValueError(f"Unknown --group {args.group!r}; expected one of {', '.join(VALID_GROUPS)}")
        group_name = valid_lower[wanted]
        selected = [s for s in selected if s.group == group_name]
    if args.only:
        prefixes = args.only
        selected = [s for s in selected if any(s.name.startswith(p) for p in prefixes)]
    return selected


def run_dry_run(sounds: list, recipes: dict[str, dict[str, Any]]) -> None:
    missing = [s.name for s in sounds if s.name not in recipes]
    if missing:
        raise RuntimeError(f"Missing recipes for selected sounds ({len(missing)}): {missing[:10]}")
    preview = []
    for sound in sounds:
        spec = recipes[sound.name]
        calls = build_sound_calls(sound, spec)
        total_takes = sum(int(c["payload"]["variations"]) for c in calls)
        dest_files = (
            [f"assets/audio/{sound.name}.ogg"]
            if total_takes == 1
            else [f"assets/audio/{sound.name}_{i}.ogg" for i in range(1, total_takes + 1)]
        )
        preview.append({
            "name": sound.name,
            "group": sound.group,
            "loop": is_sound_looped(sound, spec),
            "calls": [{"output_path": c["output_rel"], "payload": c["payload"]} for c in calls],
            "assets": dest_files,
        })
    print(json.dumps({"dry_run": True, "count": len(preview), "sounds": preview}, indent=2))


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Generate and validate Rug Burn SFX via Faber Studio.")
    parser.add_argument("--group", help="Process one catalog group (Engine, Ground, Impact, Weapon, Game, Interface, Place).")
    parser.add_argument("--only", action="append", help="Filter sounds by name prefix (repeatable).")
    parser.add_argument("--all", action="store_true", help="Validate all 342 recipes, generate, audit, assemble manifest.ron, and clean orphans.")
    parser.add_argument("--audit-only", action="store_true", help="Skip sound_design_sfx generation; validate existing Exports/sfx and run sound_audit_sfx.")
    parser.add_argument("--manifest-only", action="store_true", help="Validate all 342 entries from Exports/sfx + assets/audio, write manifest.ron, and clean orphans.")
    parser.add_argument("--dry-run", action="store_true", help="Validate recipes and print planned Faber calls without running Faber.")
    parser.add_argument("--session", default=DEFAULT_SESSION, help=f"Faber session ID (default: {DEFAULT_SESSION}).")
    parser.add_argument("--workers", type=int, default=1, help="Concurrent Faber calls within this run (default: 1).")
    parser.add_argument("--faber-bin", default=None, help="Path to `faber` executable.")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if not (args.all or args.manifest_only or args.group or args.only):
        print("Specify --all, --manifest-only, --group <Group>, or --only <prefix>.", file=sys.stderr)
        return 2
    if args.workers < 1:
        print("--workers must be >= 1", file=sys.stderr)
        return 2

    recipes, _ = load_recipes()
    if args.all or args.manifest_only:
        validate_complete(recipes)

    sounds = select_sounds(args)
    if not sounds:
        print("No catalog sounds matched selection.", file=sys.stderr)
        return 2

    missing = [s.name for s in sounds if s.name not in recipes]
    if missing:
        raise RuntimeError(f"Missing recipes for {len(missing)} selected sound(s): {missing[:10]}")

    if args.dry_run:
        run_dry_run(sounds, recipes)
        return 0

    ensure_safe_workspace(FABER_WORKSPACE)
    faber_bin = resolve_faber_bin(args.faber_bin)

    generate = not (args.audit_only or args.manifest_only)
    copy_assets = not args.audit_only

    entries: dict[str, dict[str, Any]] = {}
    all_audit_jobs: list[dict[str, Any]] = []

    if args.workers == 1 or not generate:
        for sound in sounds:
            entry, jobs = process_sound(
                sound,
                recipes[sound.name],
                session_id=args.session,
                faber_bin=faber_bin,
                generate=generate,
                copy_assets=copy_assets,
            )
            entries[sound.name] = entry
            all_audit_jobs.extend(jobs)
    else:
        with ThreadPoolExecutor(max_workers=args.workers) as pool:
            futures = {}
            for idx, sound in enumerate(sounds):
                worker_session = f"{args.session}_w{idx % args.workers}"
                fut = pool.submit(
                    process_sound,
                    sound,
                    recipes[sound.name],
                    session_id=worker_session,
                    faber_bin=faber_bin,
                    generate=True,
                    copy_assets=copy_assets,
                )
                futures[fut] = sound.name
            for fut in as_completed(futures):
                name = futures[fut]
                entry, jobs = fut.result()
                entries[name] = entry
                all_audit_jobs.extend(jobs)

    if generate or args.audit_only:
        run_faber_audits(all_audit_jobs, session_id=args.session, faber_bin=faber_bin)

    validate_engine_shells(entries, require_complete_shells=bool(args.all or args.manifest_only))

    if args.all or args.manifest_only:
        manifest_path = write_manifest_atomic(entries)
        removed = clean_orphan_oggs(entries)
        total_takes = sum(len(e["takes"]) for e in entries.values())
        total_bytes = sum(f.stat().st_size for f in ASSETS_AUDIO.rglob("*.ogg"))
        print(
            f"Wrote {manifest_path}: {len(entries)} sounds, {total_takes} takes, "
            f"{total_bytes / 1e6:.2f} MB (removed {removed} orphan .ogg)"
        )
    else:
        total_takes = sum(len(e["takes"]) for e in entries.values())
        mode = "Audited" if args.audit_only else "Generated"
        print(f"{mode} {len(entries)} sounds ({total_takes} takes) [manifest.ron unchanged]")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
