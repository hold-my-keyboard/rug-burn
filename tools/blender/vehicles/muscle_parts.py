# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Things both muscle shells have: lamps, trays behind openings, glass, wheel wells, seats, springs, the
weapon ring. Every function returns a `Group` (or a `Piece`) in car coordinates unless it says otherwise."""

import math

import numpy as np

import driver
import muscle_mesh as mm
from muscle_kit import TAU, Group, Piece, bolt, can, donut, lathe, outward, pipe_ring, rbox, spring, tube

# ---------------------------------------------------------------------------------------------
# Glass and trays


def pane(field, outline, look, sink=0.035, thickness=0.03, grow=0.03, spacing=0.16):
    """A window that follows the body, `sink` below the paint and a little larger than its opening."""
    points2, triangles = mm.fill(mm.grown(outline, grow), spacing)
    outer = mm.on_body(field, points2, look)
    normal = field.normal(outer)
    n, ring = len(outer), len(outline)
    front, back = outer - normal * sink, outer - normal * (sink + thickness)
    faces = [tuple(t) for t in triangles] + [tuple(i + n for i in t[::-1]) for t in triangles]
    faces += [(i, i + n, (i + 1) % ring + n, (i + 1) % ring) for i in range(ring)]
    return outward(Piece(np.concatenate([front, back]), faces))


def sheet(field, outline, look, thickness=0.05, bevel=0.018, inset=0.0, spacing=0.1, lift=0.0, lines=()):
    """A panel that follows the body: rounded rim, real thickness, its own coarser back. For hoods and lids."""
    edge = mm.Edge(field, outline, look)
    b = bevel
    rim = [
        edge.ring(-(inset + b), lift), edge.ring(-(inset + 0.293 * b), lift - 0.293 * b),
        edge.ring(-(inset + 0.076 * b), lift - 0.617 * b), edge.ring(-inset, lift - b), edge.ring(-inset, lift - thickness),
    ]
    keep = [i for i in range(3) if i != {"right": 0, "left": 0, "front": 1, "rear": 1, "top": 2}[look]]
    points2, triangles = mm.fill(rim[0][:, keep], spacing, lines)
    face = mm.on_body(field, points2, look)
    m = len(outline)
    face += field.normal(face) * lift
    points2, below = mm.fill(rim[0][:, keep], max(spacing, 0.25))
    back = mm.on_body(field, points2, look)
    back += field.normal(back) * (lift - thickness)
    rows = [face, *rim[1:], back]
    base = np.cumsum([0] + [len(r) for r in rows])
    faces = [tuple(t) for t in triangles]
    index = [np.arange(m) + base[k] for k in range(len(rows))]
    for a, c in zip(index, index[1:]):
        faces += [(a[i], c[i], c[(i + 1) % m], a[(i + 1) % m]) for i in range(m)]
    faces += [tuple(i + base[-2] for i in t[::-1]) for t in below]
    return outward(Piece(np.concatenate(rows), faces))


def tray(outline, front, back, wall=0.04, grow=0.0, taper=0.0, axis="y"):
    """An open box behind an opening in nose or tail: grille and lamp recesses. `front(x, z)` is where its rim
    starts, `back` the y of its floor."""
    inner, floor = mm.grown(outline, grow), mm.grown(outline, grow - taper)
    outer = mm.grown(outline, grow + wall)
    away = math.copysign(wall, back - float(front(np.array([0.0]), np.array([outline[:, 1].mean()]))[0]))

    def lift(ring, y):
        return np.column_stack([ring[:, 0], np.broadcast_to(y, (len(ring),)), ring[:, 1]])

    rings = [
        lift(floor, back), lift(inner, front(np.abs(inner[:, 0]), inner[:, 1])),
        lift(outer, front(np.abs(outer[:, 0]), outer[:, 1])), lift(outer, back + away),
    ]
    n = len(outline)
    faces = [tuple(range(n))]
    for k in range(3):
        a, b = k * n, (k + 1) * n
        faces += [(a + i, a + (i + 1) % n, b + (i + 1) % n, b + i)[::-1] for i in range(n)]
    faces.append(tuple(3 * n + i for i in range(n))[::-1])
    return outward(Piece(np.concatenate(rings), faces))


# ---------------------------------------------------------------------------------------------
# Lamps


def round_lamp(radius, lens="HeadlightLens", depth=0.10):
    """A lamp that looks along +Z: chrome bezel, reflector bowl, domed lens. Its rim is at z = 0. The ribs of the
    glass come from the material of the game."""
    out = Group()
    r = radius
    out.add(pipe_ring(r, r * 0.84, 0.055, 0.016, 32).at(0, 0, -0.035), "Chrome")
    bowl = lathe([(r * 0.85, -0.02), (r * 0.74, -depth * 0.55), (r * 0.55, -depth * 0.8), (0, -depth * 0.85)][::-1], 28, True)
    out.add(Piece(bowl.v, [f[::-1] for f in bowl.f]), "Chrome")
    glass = lathe(
        [(r * 0.79, -depth * 0.6), (r * 0.79, -depth * 0.35), (r * 0.70, -depth * 0.12), (r * 0.42, depth * 0.08),
         (0, depth * 0.16)], 28, True)
    out.add(glass, lens)
    return out


def placed(group, at, direction, up=(0, 0, 1)):
    """A group that looks along +Z, turned towards `direction` and put at a point."""
    out = Group()
    out.items = [(p.facing(direction, up).at(*at), s, r) for p, s, r in group.items]
    return out


# ---------------------------------------------------------------------------------------------
# Weapon ring


def weapon_ring(at, radius, roof, bolts=8, sides=40):
    """The flat ring the main weapon stands on, at the height of the mount, on a flange that follows the roof."""
    out = Group()
    x0, y0, z0 = at
    a = TAU * np.arange(sides) / sides
    flange = radius * 1.22

    def ring(r, height):
        x, y = x0 + r * np.cos(a), y0 + r * np.sin(a)
        z = roof(np.abs(x), y) + height if height is not None else np.full(sides, z0)
        return np.column_stack([x, y, z])

    rings = [ring(flange, -0.02), ring(flange, 0.014), ring(flange * 0.98, 0.022), ring(radius * 1.02, 0.026)]
    top = [(radius, -0.012), (radius * 0.98, 0.0), (radius * 0.80, 0.0), (radius * 0.78, -0.03)]
    rings += [np.column_stack([x0 + r * np.cos(a), y0 + r * np.sin(a), np.full(sides, z0 + dz)]) for r, dz in top]
    faces = []
    for k in range(len(rings) - 1):
        b, c = k * sides, (k + 1) * sides
        faces += [(b + i, b + (i + 1) % sides, c + (i + 1) % sides, c + i) for i in range(sides)]
    faces.append(tuple(range(sides))[::-1])
    faces.append(tuple((len(rings) - 1) * sides + i for i in range(sides)))
    out.add(outward(Piece(np.concatenate(rings), faces)), "Gunmetal")
    for k in range(bolts):
        b = TAU * (k + 0.5) / bolts
        r = (flange + radius) / 2 + 0.006
        x, y = x0 + r * math.cos(b), y0 + r * math.sin(b)
        out.add(bolt(0.026, 0.026).turned(z=k * 17).at(x, y, float(roof(np.abs(x), y)) + 0.018), "BrushedSteel", rank=1)
        q = radius * 0.89
        out.add(can(0.02, 0.012, 0.004, 10).at(x0 + q * math.cos(b), y0 + q * math.sin(b), z0 - 0.006), "BlackPlastic", rank=2)
    return out


# Where the missile rack stands on the car, at scale 1: its rubber feet are this far from the middle, and their soles
# lie this much below its origin.
RACK_FEET_X, RACK_SOLES = 0.63, 0.015


def rack_rails(mount, scale, deck, front, back, posts):
    """Two rails on studs behind the rear window, from y `front` to `back`. A missile rack stands on them, so that it
    clears the glass and the crown of the deck. `deck(x, y)` is the height of the sheet, `posts` where the studs are."""
    out = Group()
    x = RACK_FEET_X * scale
    top = mount[2] - RACK_SOLES * scale
    for s in (-1, 1):
        out.add(rbox(0.09, front - back, 0.04, 0.012).at(s * x, (front + back) / 2, top - 0.02), "Gunmetal")
        for y in posts:
            z = float(deck(x, y))
            out.add(can(0.03, top - 0.03 - (z - 0.02), 0.004, 12).at(s * x, y, z - 0.02), "BrushedSteel")
            out.add(can(0.055, 0.024, 0.007, 14).at(s * x, y, z - 0.006), "BlackPlastic", rank=1)
    return out


# ---------------------------------------------------------------------------------------------
# Wheel wells


def wheel_well(arch, side_x, inner=0.80, wall=0.03, bottom=0.47, slot="BlackPlastic", sides=30, clear=0.02):
    """The liner over a wheel on the right-hand side: a half tube with an inner wall, open below and outwards.
    `side_x(y, z)` is the half width of the body."""
    y0, z0, r = arch
    r_in, r_out = r + clear, r + clear + wall
    lowest = math.asin(np.clip((bottom - z0) / r_in, -1, 1))
    a = np.linspace(lowest, math.pi - lowest, sides)
    points, rows = [], []
    for radius, x_from_side in ((r_in, True), (r_in, False), (r_out, False), (r_out, True)):
        y, z = y0 + radius * np.cos(a), z0 + radius * np.sin(a)
        edge = side_x(y, z) - 0.05
        x = edge if x_from_side else np.full(sides, inner if radius == r_in else inner - wall)
        rows.append(np.arange(sides) + len(points) * sides)
        points.append(np.column_stack([x, y, z]))
    faces = []
    for k in range(4):
        a0, b0 = rows[k], rows[(k + 1) % 4]
        if k == 1:
            continue
        faces += [(a0[i], a0[i + 1], b0[i + 1], b0[i]) for i in range(sides - 1)]
    # The inner wall: a flat plate, seen from the wheel side and from the engine side.
    faces.append(tuple(rows[1][::-1]))
    faces.append(tuple(rows[2]))
    # Close the lower ends.
    for i in (0, sides - 1):
        faces.append(tuple(rows[k][i] for k in range(4)))
    # The lower edge of the inner wall.
    faces.append((rows[1][0], rows[1][-1], rows[2][-1], rows[2][0]))
    piece = Piece(np.concatenate(points), faces)
    out = Group()
    out.add(piece, slot)
    for t in (0.2, 0.4, 0.6, 0.8):
        b = lowest + (math.pi - 2 * lowest) * t
        rib = tube([(inner + 0.10, y0 + (r_in + 0.005) * math.cos(b), z0 + (r_in + 0.005) * math.sin(b)),
                    (float(side_x(y0 + r * math.cos(b), z0 + r * math.sin(b))) - 0.10,
                     y0 + (r_in + 0.005) * math.cos(b), z0 + (r_in + 0.005) * math.sin(b))], 0.018, 6)
        out.add(rib, slot, rank=2)
    return out


# ---------------------------------------------------------------------------------------------
# Inside


def cushion(x, y, z, r, puff=0.02):
    """A padded block, centred, its upper side domed."""
    ring = mm.outline([(-x / 2, -y / 2), (x / 2, -y / 2), (x / 2, y / 2), (-x / 2, y / 2)], min(r * 1.6, x * 0.45, y * 0.45), 9.0, 0.09)
    levels = [(0.6 * r, -z / 2), (0.0, -z / 2 + r), (0.0, z / 2 - r), (0.3 * r, z / 2 - 0.3 * r), (r, z / 2)]
    n = len(ring)
    rows = [np.column_stack([mm.grown(ring, -inset) if inset else ring, np.full(n, h)]) for inset, h in levels]
    inner = rows[-1] * [0.55, 0.55, 1]
    rows += [inner + [0, 0, 0.75 * puff], [[0, 0, z / 2 + puff]]]
    faces = [tuple(range(n))[::-1]]
    for k in range(len(levels)):
        faces += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    last = (len(levels) + 1) * n
    faces += [(last - n + i, last - n + (i + 1) % n, last) for i in range(n)]
    return Piece(np.concatenate(rows), faces)


SEAT_LEAN = 14  # degrees the backs of the seats lean, and the driver with them
HANDS_AT = 14  # degrees above the middle of the steering wheel


def bucket_seat(cloth=("InteriorDark", None), accent=("ColorPlastic", "#8a1f16"), shell=None, belts=None):
    """A seat facing +Y, its cushion standing on z = 0, centred on x = 0, y = 0. Every colour is (slot, tint)."""
    out = Group()
    out.add(cushion(0.40, 0.46, 0.11, 0.045).at(0, 0.02, 0.10), *cloth)
    out.add(cushion(0.24, 0.40, 0.06, 0.028).at(0, 0.02, 0.15), *accent, rank=1)
    for s in (-1, 1):
        out.add(cushion(0.09, 0.46, 0.17, 0.035, 0.0).at(s * 0.205, 0.02, 0.12), *cloth)
    back = Group()
    back.add(cushion(0.40, 0.56, 0.10, 0.045).at(0, 0.28, 0), *cloth)
    back.add(cushion(0.24, 0.42, 0.06, 0.028).at(0, 0.28, 0.045), *accent, rank=1)
    for s in (-1, 1):
        back.add(cushion(0.085, 0.50, 0.16, 0.035, 0.0).at(s * 0.20, 0.27, 0.035), *cloth)
    back.add(cushion(0.24, 0.15, 0.08, 0.035).at(0, 0.62, 0.01), *cloth)
    for s in (-1, 1):
        back.add(tube([(s * 0.05, 0.50, 0), (s * 0.05, 0.60, 0)], 0.012, 6), "Chrome", rank=2)
    if shell:
        back.add(rbox(0.46, 0.62, 0.04, 0.02).at(0, 0.29, -0.06), *shell)
    if belts:
        for s in (-1, 1):
            back.add(rbox(0.05, 0.56, 0.014, 0.006).turned(z=-s * 6).at(s * 0.075, 0.29, 0.085), *belts, rank=1)
        back.add(can(0.032, 0.02, 0.006, 14).at(0, 0.06, 0.085), "Chrome", rank=2)
    for piece, s, r in back.items:
        out.items.append((piece.turned(x=90 + SEAT_LEAN).at(0, -0.22, 0.14), s, r))
    out.add(rbox(0.36, 0.40, 0.06, 0.015).at(0, 0, 0.02), "Gunmetal", rank=1)
    return out


def driver_at(hip, hub, direction, radius, dish, heels, size, suit, stripe):
    """The shared toy driver, leaning back like `bucket_seat`, with both hands on a `steering_wheel` that was put to
    `hub` with `direction`. `hip` is the point on the cushion."""
    axis = np.asarray(direction, float) / np.linalg.norm(direction)
    up = np.array([0.0, 0.0, 1.0]) - axis * axis[2]
    up /= np.linalg.norm(up)
    a = math.radians(HANDS_AT)
    middle = np.asarray(hub, float) + axis * dish + up * radius * math.sin(a)
    hands = [tuple(middle + [s * radius * math.cos(a), 0, 0]) for s in (-1, 1)]
    out = Group()
    for look, points, faces in driver.figure(
        hip=hip, hands=hands, feet=heels, grip=tuple(up), size=size, lean=SEAT_LEAN, suit=suit, stripe=stripe
    ):
        slot, _, tint = look.partition("#")
        out.add(Piece(points, faces), slot, f"#{tint}" if tint else None)
    return out


def steering_wheel(radius=0.17, spokes=3, rim=("InteriorDark", None), metal=("Chrome", None), dish=0.05):
    """A steering wheel that looks along +Z (towards the driver), its hub at the origin."""
    out = Group()
    out.add(donut(radius, 0.017, 28, 7).at(0, 0, dish), *rim)
    for k in range(spokes):
        a = math.degrees(TAU * k / spokes) - 90
        arm = rbox(radius * 0.92, 0.034, 0.012, 0.005).at(radius * 0.48, 0, 0).turned(y=-math.degrees(math.atan2(dish, radius)))
        out.add(arm.turned(z=a), *metal, rank=1)
    out.add(can(0.036, 0.045, 0.01, 18), *rim)
    out.add(can(0.022, 0.012, 0.004, 14).at(0, 0, 0.043), *metal, rank=2)
    out.add(can(0.02, 0.40, 0.004, 12).turned(x=180), "Gunmetal")
    return out


# ---------------------------------------------------------------------------------------------
# Springs and arms


def coilover(length, radius=0.085, spring_slot=("ColorPlastic", "#d8201a"), body="Chrome"):
    """A strut hanging down from the origin along -Z with the given length."""
    out = Group()
    out.add(can(radius * 0.42, length * 0.52, 0.008, 16).at(0, 0, -length), body)
    out.add(can(radius * 0.2, length * 0.6, 0.004, 12).at(0, 0, -length * 0.62), "BrushedSteel")
    out.add(can(radius * 1.12, 0.03, 0.008, 20).at(0, 0, -0.05), "Gunmetal")
    out.add(can(radius * 1.12, 0.03, 0.008, 20).at(0, 0, -length * 0.72), "Gunmetal")
    out.add(spring(radius * 0.86, radius * 0.15, length * 0.72 - 0.08, 6, 5, 10).at(0, 0, -length * 0.72 + 0.03), *spring_slot)
    for z in (0.0, -length):
        out.add(can(radius * 0.4, radius * 0.9, 0.006, 14).at(0, 0, -radius * 0.45).turned(x=90).at(0, 0, z), "Gunmetal")
    return out


def exhaust_tip(radius=0.1, length=0.3, slot="Chrome"):
    """A rolled-edge pipe end that opens towards -Y, its mouth at the origin. Deep in the bore sits a sleeve of
    hot metal: burnt steel while the engine is cold, glowing when it is hot and while the car boosts. All of it
    belongs to the body, so that tip and pipe crumple as one piece. An `Exhaust_*` node of its own would also
    shake, but at this length only by 0.005 units."""
    r, w = radius, radius * 0.16
    profile = [
        (0, 0.05), (r - w, 0.05), (r - w, length - 0.03), (r - w * 0.5, length), (r * 1.04, length), (r * 1.09, length - 0.018),
        (r * 1.04, length - 0.04), (r, length - 0.05), (r, 0.0), (0, 0.0),
    ]
    out = Group()
    pipe = outward(lathe(profile, 26, True))
    out.add(pipe.turned(x=90).at(0, length, 0), slot)
    out.add(can(r - w * 0.9, 0.02, 0.002, 24).turned(x=90).at(0, length - 0.06, 0), "BlackPlastic")
    # The sleeve is sunk into the wall of the pipe and starts inside the black end of the bore.
    # It has as many sides as the pipe: with fewer its edge comes out of the wall here and there.
    sleeve = pipe_ring(r - w + 0.008, r - w - 0.010, length - 0.14, 0.004, 26, True)
    out.add(sleeve.turned(x=90).at(0, length - 0.07, 0), "HotMetal", rank=1)
    return out
