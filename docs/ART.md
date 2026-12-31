# Art contract

What a model or generator must deliver so that everything fits together. Read
[ARCHITECTURE.md](ARCHITECTURE.md) first.

## The look

Real toys, photographed with a macro lens. Everything was made in a factory or by a carpenter, then
lived in a child's room for a year: mould lines, slightly rounded edges, worn corners, dust where nobody
wipes. Nothing in the world is a perfect box or has a razor-sharp edge. Seen from a car, a book is a
building and the rug is a field.

The bar is a close-up product photo. If a part would look wrong with the camera 3 units away, it is not
finished.

## Two ways to make things

| | Rust generator in `asset_gen` | Blender script in `tools/blender` |
| :-- | :-- | :-- |
| For | furniture, room shell, stunt track, bricks, blocks, books, tyres, tracks, rims | vehicle bodies, weapons, pickups, cloth, sneakers, plush |
| Result | a `Piece` or `MeshData` built at startup | `assets/models/**.glb`, committed together with its script |
| Because | sizes come from the floor plan and the shell table | sculpted, asymmetric, many small parts |

Models are made by **scripts**, never by hand, so they can be rebuilt:
`tools/game model vehicles/dustmite --preview` runs `tools/blender/vehicles/dustmite.py`, writes the
`.glb` and renders previews to `captures/models/`. Helpers are in
[toylib.py](../tools/blender/toylib.py), and small parts ready to use (bolts, screws, hinges, hoses, coils, raised
lettering, liquid) in [toyparts.py](../tools/blender/toyparts.py). `tools/game inspect FILE.glb` prints what the game sees, and
`tools/game shot out.png --scene viewer --model vehicles/dustmite.glb` shows it in the game's renderer.
Blender draws on the one card named in `GAME_GPU`, else on the 3090 Ti, and never on the processor
(`toylib.use_one_card`, call it in every script that makes pictures).

## Axes and size

* 1 Blender unit = 1 game unit = 1 cm.
* Blender: `+Y` forward, `+Z` up, `+X` right. The exporter turns that into the game's `-Z` forward, `+Y`
  up. `toylib.contract(slug)` returns positions already converted to Blender axes.
* Vehicles and props stand on the ground: origin at floor level, under the middle.

## Materials

A material slot is named after a `SurfaceKind` ([surface.rs](../crates/asset_gen/src/surface.rs)), with an
optional colour: `Chrome`, `BodyPaint`, `ColorPlastic#ff8800`. Anything else fails to load. If a kind is
missing, add it to the list instead of misusing another one.

Vehicle bodies use `BodyPaint` for the painted shell (the paint shop colours it), `TrimPaint` for accent
areas, `BlackPlastic`, `Chrome`, `WindowTint`, `ZincAlloy`, `InteriorDark` and the lens kinds for the rest.
Lenses are emissive and light the scene: keep them small and separate from their housing.

UVs are in **centimetres**: one UV unit is one centimetre of surface, no stretching. `toylib.finish` makes
box-projected UVs. Wood needs its grain along the V axis of the UVs.

## Shape

* Bevel every edge a finger could touch: 0.03 to 0.12 units on vehicles, 0.1 to 0.6 on furniture.
* Model what is bigger than 0.05 units: panel gaps, vents, rivets, screw heads, hinges, tread. Smaller
  things belong in the material.
* Closed surfaces with outward normals. Rays see both sides, and holes leak light.
* Nothing coplanar with anything else; sink parts into each other by at least 0.01.
* No part thinner than 0.03.
* Levels of detail: `Name_LOD0` to `Name_LOD3` at roughly 100 %, 40 %, 15 % and 5 % of the triangles.
  Silhouettes must survive to LOD2. `toylib.finish` makes them.

| Triangles at LOD0 | |
| :-- | --: |
| Vehicle body with all its parts | 40,000 to 110,000 |
| Weapon | 5,000 to 25,000 |
| Pickup, projectile | 1,000 to 8,000 |
| One piece of furniture | up to 60,000 |
| Small toy that appears many times | 500 to 6,000 |

## Vehicles: `assets/models/vehicles/<slug>.glb`

The numbers (size box, wheels, mounts, lights, exhausts) are in `tools/blender/contract.json`, generated
from [shells.rs](../crates/core_sim/src/shells.rs). The body must fit `size`, stand at the right height
over the wheels, leave room for wheel travel and steering, and have its lights, exhausts and mounts where
the table says. If a number makes a good model impossible, change it in `shells.rs`, then regenerate the
JSON; the test `core_sim/tests/all/contract.rs` fails while its measures are old.

| Node | Meaning |
| :-- | :-- |
| `Body` | The shell with underbody, wheel wells, interior, lights and a flat ring (diameter 1.0 x `mount_scale`) at `primary_mount` |
| `Part_FrontBumper`, `Part_RearBumper`, `Part_Hood`, `Part_Topside`, `Part_SideLeft`, `Part_SideRight` | Come off when destroyed. All six exist on every vehicle, whatever they are there (skirts, tanks, wings, stacks). Origin in their own middle. What is underneath must look finished: engine under the hood, frame behind the bumper |
| `Turret` | Tanks only. Turns with the gun around its origin at `primary_mount`: ring, cheeks and bustle that leave a slot 1.1 x `mount_scale` wide, open to the front and top, where the weapon stands |
| `Arm_FL`, `Arm_FR`, `Arm_RL`, `Arm_RR` | Optional suspension arms. Origin at the inner pivot, outer end at the wheel centre. Swing with the wheel |
| `Axle_F`, `Axle_R` | Optional solid axles instead of arms. Origin in the middle of the axle |
| `Shock_FL` ... `Shock_RR` | Optional spring struts. Origin at the upper mount, with a child empty `Shock_FL_End` at the lower one. Aimed and stretched by the game |
| `Lift*` | Part of a mast or boom (Forkful's fork carriage). Goes where its `X_Open` empty stands as the lift rises |
| `Forks` | The tines of a forklift. A plow takes their place |
| `Claw_L`, `Claw_R` | Halves of a grapple, each with an `_Open` empty: open while the lift is up and nothing is held |
| `Hub_FL` ... `Hub_RR` | Optional. What sits on one wheel: rises, falls and steers with it |
| `Link_*`, `Shaft_*` | Optional rods and drive shafts, with an `_End` child: aimed and stretched like the springs |
| `Antenna_*` | Sways on its stem when the car accelerates |
| `Exhaust*` | Exhaust pipe: shakes with the engine |
| `Rudder_*` | Turns around its post when the car turns |
| `Beacon_*` | Blinking warning light |
| `Spin_X_Key` (also `_Y_`, `_Z_`) | Wind-up key: turns slowly, faster while driving |
| `Spin_X_*`, `Spin_Y_*`, `Spin_Z_*` | Turns all the time around that axis of the **game** (fans, propellers) |

Wheels, tyres, tracks and hover pads are **not** in the model: they depend on the drivetrain part and come
from `asset_gen::wheels`. Leave wells for them.

## Weapons: `assets/models/weapons/<slug>.glb`

Built at scale 1; the game scales them by `mount_scale`. Origin at the mounting face.

| Node | Meaning |
| :-- | :-- |
| `Base` | Stays fixed to the vehicle |
| `Yaw` | Child of `Base` or the root, turns around the vertical axis at its origin |
| `Pitch` | Child of `Yaw`, tilts around the X axis at its origin |
| `Muzzle_0`, `Muzzle_1`, ... | Empties where shots come out, facing forward |
| `Recoil` | Child of `Pitch`, slides back when firing |
| `Spin_X_*`, `Spin_Y_*`, `Spin_Z_*` | Turns with the weapon's spin-up around that game axis |
| `Glow_0`, `Glow_1`, ... | `EnergyGlow` parts that light up one after the other as the charge rises |
| `Hot*` | `HotMetal` that glows with the heat of the vehicle |
| `Needle` | Gauge needle, turns around its own (game) Y axis with the heat |
| `Ammo_0`, `Ammo_1`, ... | Rounds that disappear one by one as the magazine empties |
| `Loaded` | The round in the breech: gone right after a shot, the next one slides in |
| `Beacon_*` | Blinking light |
| `Tow` | The pin a trailer swings and tilts around |
| `Roll_L`, `Roll_R` | Wheels of a trailer, turn around the X axis at their origin |
| `X_Open`, `X_Low` | Empties beside a node `X`: it moves there while the item works, or as the magazine empties |

`asset_gen::weapons::WeaponModel` turns these names into motion.

Primaries at scale 1: ring diameter 1.0, whole weapon inside 1.7 wide, 1.5 high, 3.0 long. Below 0.6
they are at most 1.08 wide, because a tank turret leaves a slot of 1.1. They tilt around a point 0.45
above the mounting face and `Muzzle_0` is 1.6 in front of it; `core_sim::combat::muzzle` uses the same
numbers.

Tactical items use the same nodes. Two of them need more than a file name:

* A ram plow has to cover the front of the car, so there are three (`ram_plow`, `_wide`, `_tall`), and the
  node `Blade` slides up or down to the height of the car. `asset_gen::tactical` picks and adjusts it.
* The sentry trailer is its own ammunition: `Ammo_0` is the whole trailer, `Base` the hitch plate that stays
  on the truck. The empty `Ground` lies under its gun, where the simulation has the position of a `Sentry`.
  `client_cars::items::Towed` works out how it follows its truck; the numbers of pin, axle and wheels in
  `items/tow.rs` and in the Blender script have to agree.

Projectiles are `assets/models/weapons/shot_<kind>.glb`, world size, facing forward; a mine stands on its
origin. Pickups are `assets/models/pickups/<kind>.glb`: one node, about 2.6 units, origin in the middle,
with one `ColorGlow` colour that belongs to the kind. `pickups/pad.glb` is what they hover over, with the
light segments `Ring_0` to `Ring_11`, clockwise from the front.

## Collision shapes in Blender models

Nodes called `Solid_<Ground>` (convex hull) and `SolidMesh_<Ground>` (exact triangles, only for things
that never move) become collision shapes, for example `Solid_Rubber`, `SolidMesh_Fabric_top`. `<Ground>` is
a `GroundSurface` name. They are never drawn. Drivable shapes must match what the eye sees within 0.2
units, and be smooth: a car is 0.6 units off the ground.

Vehicles have no solids; their hulls are in the shell table.
