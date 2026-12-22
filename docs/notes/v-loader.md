# v-loader: Forkful and Skiff

Models: `tools/blender/vehicles/forkful*.py`, `skiff*.py`; shared kit in `tools/blender/vehicles/loader_kit/`.
Build one with `tools/game model vehicles/skiff --preview`.

## How the kit works

* A body is one smooth B-spline surface (`Skin`). Panels are cut out of it with `panel(...)`: each has its own
  thickness, rolled lips, exact normals and a real gap to its neighbour. There are no booleans.
* `make()` returns `Node`s. It runs once per level of detail with `Q.level` set, so a coarse level is built coarse
  (fewer segments, small parts left out) and not crushed afterwards. `Q.finer(2)` makes one shape rounder, which is
  what lamps and other small round things near the lens need.
* Handy flags: `--fast` (one level, no export), `--views nose,tail`, `--pose Lift=1,LiftStage=1`,
  `--without Part_Hood`, `--level 2`, `--bare` (no stand-in wheels), `--tag x` (other file names),
  `--heavy` (heaviest pieces), `--clash` (which pieces cut each other while parts move).
* The script prints triangles, bounds in game axes, open edges, and what stands in the way of a wheel.

## Moving parts

A node `X` with a sibling empty `X_Open` travels from its rest pose to the pose of `X_Open`.

| Model | Nodes |
|---|---|
| Forkful | `LiftStage`, `Lift` (mast, follow `VehicleState.lift`), `Forks` (child of `Lift`, hidden for a plow), `Beacon_0`, `Exhaust_L`, `Antenna_0` |
| Skiff | `LiftStage`, `Lift` (the boom slides out of the bow), `Claw_R`, `Claw_L` (children of `Lift`, geared together), `Spin_Y_FanR/L`, `Spin_Z_Prop`, `Rudder_R/L` (children of `Part_RearBumper`, origin on the post), `Exhaust_R/L`, `Antenna_0` |

The claws need the boom more than half out: closed they pass the mouth in every position, open they do not.

## Decisions

* Forkful is a streamlined tin toy: cast tail, pontoon fenders, tube guard. The gun ring sits on two cross beams of
  the guard, so the roof sheet (`Part_Topside`) can come off without the gun.
* Skiff is a racing boat on an air bag. The duct with its rudders is `Part_RearBumper`; motor and propeller stay when
  it is shot off. Its hover pads sit in the base plate inside the skirt, at 0.62 of the table's x and 0.92 of its z.
* Both have the team's driver (`person(...)` in the kit, made from `vehicles/driver.py`; it gets lighter with every
  level). Forkful's seat, wheel, levers and driver are laid out from `SEAT`, `WHEEL`, `LEVERS` and `REST` in
  `forkful_cab.py`. The seat is high above the floor, so the feet rest on a plate. Skiff's pilot sits as low as the
  base plate allows, at 0.72 of full size; the tub is lined in a light colour, because behind tinted glass a dark one
  is a black hole.
* Forkful's rear guard posts stand almost upright: the missile rack is as wide as the guard and begins at y = -1.62.
* Skiff's chrome name stands on a black plate: on white paint in the sun chrome alone cannot be read. The plate ends
  short of the race number.
* The missile rack covers the deck between Forkful's rear posts (from y -1.62 back, x 0.73 to both sides), so the filler
  cap sits in front of it. On Skiff it fills the deck between cabin and duct guard to a hundredth; its front edge
  stands against the coaming, because at the guard it would show when the rack tilts up.
* Triangles (LOD0): Forkful 105,480, Skiff 109,922. The limit is 110,000, so Skiff is full.
* Places for the race number (bytes of `Decal`): Forkful Sides u 105, v 64, size 46, the plain field of the battery
  door; Skiff Sides u 171, v 154, size 45, between the name and the side pod.
* Wheels need 0.015 of air over their whole travel; the script checks it.
* What `--clash` still lists is meant to touch: tubes in their flanges and guides, pins in their plates, chains in
  their sheaves, the propeller's shaft in the motor.
