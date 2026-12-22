# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bakes the smoke and fire pictures of the particle system: assets/textures/vfx/*.png.

    tools/game model vfx/flipbooks            all three, in final quality (about 10 minutes)
    tools/game model vfx/flipbooks puff 64    one of them, with a coarse grid, to try something

Blender's gas solver plays a puff of smoke and an explosion; the flame is painted (`flame.py`). Every
frame is drawn eight times over:

* `<name>_a.png`: brightness when lit from the right, the top and the back; coverage in alpha.
* `<name>_b.png`: brightness when lit from the left, the bottom and the front; fire in alpha.

With those the shader lights a flat picture as if it were the real cloud, whatever lamp goes off next
to it. A picture is 8 x 8 frames of 256 pixels, frame after frame from the top left. Each frame is
scaled to the size of its cloud (the particle does the growing), so no pixels are wasted. All values
are premultiplied and stored as square roots, which spends the 8 bits where the eye looks.
"""

import math
import os
import random
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor

import bpy
import numpy as np
import openvdb

from vfx.flame import paint_flame

GRID = 8
FRAMES = GRID * GRID
CELL = 256
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
OUT = os.path.join(ROOT, "assets/textures/vfx")
SCRATCH = os.path.join(ROOT, "captures/bake")


def domain(size, middle, resolution, frames, **settings):
    """An empty scene with a box of air in it."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 1, frames
    scene.render.fps = 24
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=middle)
    box = bpy.context.object
    box.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    modifier = box.modifiers.new("Fluid", "FLUID")
    modifier.fluid_type = "DOMAIN"
    air = modifier.domain_settings
    air.domain_type = "GAS"
    air.resolution_max = resolution
    air.cache_type = "ALL"
    air.cache_data_format = "OPENVDB"
    air.cache_frame_start, air.cache_frame_end = 1, frames
    for side in ("left", "right", "front", "back", "top", "bottom"):
        setattr(air, f"use_collision_border_{side}", False)
    for name, value in settings.items():
        setattr(air, name, value)
    return box, air


def source(position, radius, until, seed, squash=1.0, **settings):
    """A lumpy ball that gives off gas until the given frame."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=radius, location=position)
    ball = bpy.context.object
    rng = random.Random(seed)
    bumps = [([rng.gauss(0, 1) for _ in range(3)], rng.uniform(2, 5), rng.uniform(0, 6)) for _ in range(6)]
    for vertex in ball.data.vertices:
        n = vertex.co.normalized()
        lump = sum(math.sin(f * (n.x * d[0] + n.y * d[1] + n.z * d[2]) + p) for d, f, p in bumps) / 6
        vertex.co = vertex.co * (1.0 + 0.45 * lump)
        vertex.co.z *= squash
    modifier = ball.modifiers.new("Fluid", "FLUID")
    modifier.fluid_type = "FLOW"
    flow = modifier.flow_settings
    flow.flow_behavior = "INFLOW"
    flow.subframes = 2
    flow.surface_distance = 0.5
    for name, value in settings.items():
        setattr(flow, name, value)
    if until:
        flow.use_inflow = True
        flow.keyframe_insert("use_inflow", frame=until)
        flow.use_inflow = False
        flow.keyframe_insert("use_inflow", frame=until + 1)
    return ball


def wind(strength, size, seed):
    """Restless air that keeps tearing at the cloud after its own swing is used up."""
    bpy.ops.object.effector_add(type="TURBULENCE", location=(0, 0, 0))
    field = bpy.context.object.field
    field.strength = strength
    field.size = size
    field.flow = 0.4
    field.seed = seed


def around(count, rng, wobble=0.35):
    """Directions spread evenly over a ball, each a little off."""
    for i in range(count):
        z = 1.0 - 2.0 * (i + 0.5) / count
        angle = i * math.pi * (3.0 - math.sqrt(5.0))
        r = math.sqrt(1.0 - z * z)
        out = [r * math.cos(angle), r * math.sin(angle), z]
        out = [c + rng.gauss(0, wobble) for c in out]
        length = math.sqrt(sum(c * c for c in out))
        yield [c / length for c in out]


def bake(box, air, name):
    folder = os.path.join(SCRATCH, name)
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder)
    air.cache_directory = folder
    bpy.context.view_layer.objects.active = box
    box.select_set(True)
    with bpy.context.temp_override(active_object=box, object=box, scene=bpy.context.scene):
        print(name, "bake:", bpy.ops.fluid.bake_all())
    return folder


def read(folder, frame, name):
    """One field of one frame as an array [x, y, z], the detailed version of it."""
    path = os.path.join(folder, "noise", f"fluid_noise_{frame:04d}.vdb")
    grid = openvdb.read(path, f"{name}_noise")
    low, high = grid.evalActiveVoxelBoundingBox()
    shape = [max(h, 0) + 1 for h in high]
    values = np.zeros(shape, np.float32)
    if grid.activeVoxelCount():
        grid.copyToArray(values, ijk=(0, 0, 0))
    return np.maximum(values, 0.0)


def halve(volume):
    """Averages 2 x 2 x 2 cells into one."""
    x, y, z = (n // 2 * 2 for n in volume.shape)
    v = volume[:x, :y, :z]
    v = v[0::2] + v[1::2]
    v = v[:, 0::2] + v[:, 1::2]
    return (v[:, :, 0::2] + v[:, :, 1::2]) / 8.0


def double(volume, shape):
    """Back to the full size, smoothly."""
    for axis, size in enumerate(shape):
        at = np.clip((np.arange(size) + 0.5) / 2.0 - 0.5, 0, volume.shape[axis] - 1)
        low = np.floor(at).astype(int)
        high = np.minimum(low + 1, volume.shape[axis] - 1)
        share = (at - low).astype(np.float32).reshape([-1 if a == axis else 1 for a in range(3)])
        volume = np.take(volume, low, axis) * (1 - share) + np.take(volume, high, axis) * share
    return volume


# How deep light gets into the cloud. Beside the straight ray, light that was scattered a few times
# arrives too, and it is stopped less and less: that is what makes smoke look soft and not like stone.
SCATTER = [(1.0, 1.0), (0.42, 0.30), (0.16, 0.08)]
RIGHT, TOP, BACK, LEFT, BOTTOM, FRONT = range(6)


def light_from(depth, direction):
    """Share of the light from a side that reaches every cell. `depth`: optical depth per cell."""
    axis = (0, 2, 1)[direction % 3]
    # Right is +x, top is +z, the back is +y (the viewer looks along +y).
    towards_plus = direction < 3
    flipped = np.flip(depth, axis) if towards_plus else depth
    before = np.cumsum(flipped, axis) - 0.5 * flipped
    if towards_plus:
        before = np.flip(before, axis)
    total = sum(weight for weight, _ in SCATTER)
    return sum(weight / total * np.exp(-share * before) for weight, share in SCATTER)


def draw(density, flame, look):
    """All eight pictures of one frame, [channel, x, z]: six lights, coverage, fire."""
    # Fire hides behind smoke but lets light through; a little of it is opaque so it has a shape.
    depth = density * look["thickness"] + flame * look["fire_thickness"]
    before = np.cumsum(depth, 1) - depth
    seen = np.exp(-before)
    stopped = seen * (1.0 - np.exp(-depth))
    coverage = stopped.sum(1)
    small = halve(depth) * 2.0
    channels = []
    for direction in range(6):
        light = double(light_from(small, direction), depth.shape)
        channels.append((stopped * light).sum(1))
    # Hot soot glows where the eye is stopped by it, like the surface of a coal.
    fire = (stopped * flame ** look["fire_power"]).sum(1) * look["fire_brightness"]
    return np.stack(channels + [coverage, np.minimum(fire, 1.0)])


def framing(pictures):
    """Middle and half width of every frame, in cells, following the cloud smoothly."""
    middles, halves = [], []
    for picture in pictures:
        mass = np.clip(np.maximum(picture[6], picture[7]), 0, 1) ** 1.5 + 1e-9
        x, z = np.arange(mass.shape[0]) + 0.5, np.arange(mass.shape[1]) + 0.5
        middle = np.array([(mass.sum(1) * x).sum(), (mass.sum(0) * z).sum()]) / mass.sum()
        there = np.argwhere(mass > 0.03 ** 1.5) + 0.5
        reach = np.abs(there - middle).max(1) if len(there) else np.array([1.0])
        middles.append(middle)
        halves.append(np.quantile(reach, 0.999) * 1.06 + 2.0)
    # The camera must neither shake nor zoom back in, and it zooms out before it has to.
    halves = np.maximum.accumulate(halves)
    halves = np.maximum(halves, np.concatenate([halves[3:], np.repeat(halves[-1:], 3)]))
    kernel = np.exp(-0.5 * (np.arange(-9, 10) / 3.0) ** 2)
    kernel /= kernel.sum()

    def smooth(values):
        padded = np.concatenate([np.repeat(values[:1], 9, 0), values, np.repeat(values[-1:], 9, 0)])
        return np.convolve(padded, kernel, "valid")

    middles = np.array(middles)
    halves = np.maximum(smooth(halves), halves * 0.98)
    return [
        ((mx, h), (mz, h)) for mx, mz, h in zip(smooth(middles[:, 0]), smooth(middles[:, 1]), halves)
    ]


def crop(picture, window):
    """Cuts the window out of a picture and scales it to one cell, first row at the top."""
    (mx, hx), (mz, hz) = window

    def axis(middle, half, size):
        at = middle + ((np.arange(CELL * 2) + 0.5) / CELL - 1.0) * half - 0.5
        low = np.floor(at).astype(int)
        share = (at - low).astype(np.float32)
        inside = (low >= 0) & (low < size - 1)
        return np.clip(low, 0, size - 2), share, inside

    x, sx, ix = axis(mx, hx, picture.shape[1])
    z, sz, iz = axis(mz, hz, picture.shape[2])
    rows = picture[:, x] * (1 - sx)[None, :, None] + picture[:, x + 1] * sx[None, :, None]
    out = rows[:, :, z] * (1 - sz) + rows[:, :, z + 1] * sz
    out = out * ix[None, :, None] * iz[None, None, :]
    # Two samples per pixel and axis.
    out = (out[:, 0::2] + out[:, 1::2]) / 2
    out = (out[:, :, 0::2] + out[:, :, 1::2]) / 2
    # Nothing may touch the edge of a cell, or neighbours bleed into each other.
    ramp = np.clip(np.minimum(np.arange(CELL), CELL - 1 - np.arange(CELL)) / (CELL * 0.03), 0, 1)
    out = out * ramp[None, :, None] * ramp[None, None, :]
    return np.flip(out.transpose(0, 2, 1), 1)


def save(path, pixels):
    """8-bit PNG through Blender. `pixels`: [row from the top, column, RGBA], 0 to 1."""
    height, width, _ = pixels.shape
    image = bpy.data.images.new("out", width, height, alpha=True)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    image.pixels.foreach_set(np.flip(pixels, 0).astype(np.float32).ravel())
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)
    print("wrote", os.path.relpath(path, ROOT), f"{os.path.getsize(path) / 1e6:.1f} MB")


def sheet(cells):
    """Puts [frame, channel, row, column] on an 8 x 8 sheet: [row, column, channel]."""
    frames, channels, rows, columns = cells.shape
    out = cells.reshape(GRID, GRID, channels, rows, columns).transpose(0, 3, 1, 4, 2)
    return out.reshape(GRID * rows, GRID * columns, channels)


def render(folder, name, look, resolution):
    def one(index):
        density = read(folder, index + 1, "density")
        flame = read(folder, index + 1, "flame")
        full = [np.zeros([resolution * 2] * 3, np.float32) for _ in range(2)]
        for to, values in zip(full, (density, flame)):
            values = values[tuple(slice(0, n) for n in to.shape)]
            to[tuple(slice(0, n) for n in values.shape)] = values
        # Optical depth must not depend on how fine the grid is.
        per_cell = 1.0 / (resolution * 2)
        return draw(full[0] * per_cell, full[1], dict(look, fire_thickness=look["fire_thickness"] * per_cell))

    with ThreadPoolExecutor(6) as pool:
        pictures = list(pool.map(one, range(FRAMES)))
    windows = framing(pictures)
    cells = np.stack([crop(p, w) for p, w in zip(pictures, windows)])
    print(name, "size of the cloud:", [round(float(w[0][1]) / resolution / 2, 3) for w in windows[::9]])
    publish(name, cells)


def paint_fire():
    """The flame is painted. It hardly hides anything and needs no light from outside."""
    fire = paint_flame(FRAMES, CELL)
    soot = fire * 0.3
    publish("flame", np.stack([soot * 0.3] * 6 + [soot, fire], 1))


def publish(name, cells):
    """Writes [frame, side, row, column] as the two textures the game loads."""
    cells = np.clip(cells, 0, 1)
    os.makedirs(OUT, exist_ok=True)
    store = np.sqrt(cells)
    save(os.path.join(OUT, f"{name}_a.png"), sheet(store[:, [RIGHT, TOP, BACK, 6]]))
    save(os.path.join(OUT, f"{name}_b.png"), sheet(store[:, [LEFT, BOTTOM, FRONT, 7]]))
    preview(name, cells)


def preview(name, cells):
    """What it looks like in evening sun from the upper right, on grey, for people."""
    sun, sky = np.array([1.0, 0.86, 0.66]) * 1.5, np.array([0.55, 0.65, 0.85]) * 0.5
    lit = (
        cells[:, RIGHT, ..., None] * sun * 0.45 + cells[:, TOP, ..., None] * (sun * 0.35 + sky * 0.5)
        + cells[:, FRONT, ..., None] * (sun * 0.2 + sky * 0.25) + cells[:, LEFT, ..., None] * sky * 0.2
        + cells[:, BOTTOM, ..., None] * sky * 0.12
    )
    heat = cells[:, 7, ..., None]
    fire = (heat * 0.35 + heat ** 3 * 1.65) * (np.array([1.0, 0.18, 0.01]) + heat * np.array([0.0, 0.42, 0.14])) * 3.0
    picture = lit * 0.8 + fire + (1 - cells[:, 6, ..., None]) * 0.16
    picture = sheet(np.clip(picture / (1 + picture * 0.35), 0, 1).transpose(0, 3, 1, 2)) ** (1 / 2.2)
    picture = np.concatenate([picture, np.ones_like(picture[..., :1])], 2)
    save(os.path.join(SCRATCH, f"{name}_preview.png"), picture)


def simulate_puff(resolution):
    box, air = domain(
        (2.4, 2.4, 2.4), (0, 0, 0.1), resolution, FRAMES + 2,
        use_noise=True, noise_scale=2, noise_strength=0.45, noise_pos_scale=1.4,
        vorticity=0.45, alpha=0.0, beta=0.10,
        use_dissolve_smoke=True, dissolve_speed=42, use_dissolve_smoke_log=True,
        time_scale=0.9,
    )
    rng = random.Random(5)
    for i, out in enumerate(around(14, rng)):
        reach = rng.uniform(0.10, 0.20)
        speed = rng.uniform(1.0, 2.3)
        source(
            [c * reach for c in out], rng.uniform(0.09, 0.16), 5, i,
            flow_type="SMOKE", density=1.0, temperature=1.0,
            use_initial_velocity=True, velocity_factor=0.0, velocity_normal=0.5,
            velocity_coord=[c * speed for c in out],
        )
    wind(1.1, 0.35, 4)
    return bake(box, air, "puff")


def simulate_blast(resolution):
    box, air = domain(
        (2.6, 2.6, 2.6), (0, 0, 0.25), resolution, FRAMES + 2,
        use_noise=True, noise_scale=2, noise_strength=0.5, noise_pos_scale=1.4,
        vorticity=0.40, alpha=0.0, beta=0.35,
        burning_rate=0.55, flame_smoke=1.6, flame_vorticity=0.7,
        flame_ignition=1.2, flame_max_temp=2.6,
        use_dissolve_smoke=True, dissolve_speed=85, use_dissolve_smoke_log=True,
        time_scale=0.9,
    )
    rng = random.Random(12)
    for i, out in enumerate(around(16, rng)):
        reach = rng.uniform(0.08, 0.17)
        speed = rng.uniform(1.6, 3.8)
        source(
            [c * reach for c in out], rng.uniform(0.08, 0.15), 4, 40 + i,
            flow_type="BOTH", density=0.5, temperature=1.2, fuel_amount=rng.uniform(1.4, 2.4),
            use_initial_velocity=True, velocity_factor=0.0, velocity_normal=0.8,
            velocity_coord=[c * speed for c in out],
        )
    wind(1.2, 0.35, 9)
    return bake(box, air, "blast")


KINDS = {
    "puff": (simulate_puff, {
        "thickness": 30.0, "fire_thickness": 0.0, "fire_power": 1.0, "fire_brightness": 0.0,
    }),
    "blast": (simulate_blast, {
        "thickness": 30.0, "fire_thickness": 8.0, "fire_power": 1.8, "fire_brightness": 1.15,
    }),
}

if __name__ == "__main__":
    words = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    numbers = [int(w) for w in words if w.isdigit()]
    resolution = numbers[0] if numbers else 128
    # Blender leaves a noise table in the folder it runs in.
    os.makedirs(SCRATCH, exist_ok=True)
    os.chdir(SCRATCH)
    for name in [w for w in words if w == "flame" or w in KINDS] or ["flame", *KINDS]:
        if name == "flame":
            paint_fire()
            continue
        simulate, look = KINDS[name]
        # With "again" only the drawing is repeated.
        folder = os.path.join(SCRATCH, name) if "again" in words else simulate(resolution)
        render(folder, name, look, resolution)
