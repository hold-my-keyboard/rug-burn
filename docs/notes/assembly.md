# Vehicles on screen, and the viewer

Files: `crates/client_cars/src/vehicles/`, `crates/client_cars/src/viewer/`.

## How it works

`VehicleModel(Loadout)` on an entity makes it look like that vehicle. Simulated vehicles get it by
themselves (`show_simulated`).

1. **Names become roles** (`role.rs`), once per file.
2. **Baking** (`bake.rs`, on a worker thread): nodes without a job melt into their parent, so a shell is
   a few dozen meshes and not hundreds. Painted meshes stay in the space of the body, because the paint
   shader works with body coordinates. A crumpled copy of every panel is made here too (`dents.rs`).
   Before that, `asset_gen::model` lights flat faces flat (`flatten`): smooth normals that lean towards the
   bevels make long thin triangles shade like a washboard, and paint wears off there as if on edges.
3. **Cache** (`assets.rs`): one `ModelAsset` per shell, set of wheels and weapon. All twelve are asked
   for at the start and at most two finish per frame, so nothing hitches when somebody spawns. A
   missing file is replaced by boxes (`boxes.rs`). Wheels and tracks come from `asset_gen::wheels`
   (`gear.rs`); shapes with the same key are one mesh for all cars.
4. **Rig** (`rig.rs`): the entities. New paint keeps the rig, new parts replace it.
5. **Pose** (`pose.rs`): `capture` stores the state of a tick in `FixedPostUpdate`, `observe` blends the
   last two ticks and runs the springs for lean, antennas and fans. Without `Wheels`, or when they are
   old, wheel speed and steering are guessed from the motion. Some shells have less room under their
   fenders than the physics lets the wheels travel (`suspension::headroom`): there the body goes up. How far a
   wheel hangs down is up to the physics alone (`WheelSpec::droop`).
6. **Transforms** (`suspension.rs`, `gear.rs`, `animate.rs`). A mesh can have several shapes: panels are
   whole or crumpled, belts are moved on by an eighth of a link each. `Instance::reshape` swaps them. The
   barrels of the tanks and the monster trucks are drawn no lower than their deck or load allows
   (`animate::barrel_pitch`). An item at the bow takes the place of forks and claw (`rig.rs`).
7. **Damage** (`damage.rs`): crumpled meshes, `PaintDamage` by side, parts taken off, flat tyres, smoke.
   What stands on a crumpled body (parts, turret, weapons, lamps, antennas) sinks in with it. Taking off sends
   `LostPart`
   with meshes, place and motion; `client_vfx/src/debris.rs` makes it fly.
8. **Lamps** (`lamps.rs`): what a lens is for follows from its material and its end of the car. Headlights
   go on by themselves under furniture and at night (five feeler rays per car, four times a second). Each
   has two lights: a narrow long beam for what is 20 to 120 units ahead, dimmed when something stands
   close in front, and a wide short one for the floor before the wheels. Both hang 1.5 above the lens, or
   they would graze the floor, and in front of whatever is mounted on the nose. Their glow in the dusty air
   starts at the glass of the lamp all the same: `HazeFrom` of `render_rt::volumetrics` says where that is.
   Brake lamps follow the pedal, or the motion of cars whose pedal we do not know.
9. **Shield** (`shield.rs`): a rounded box of thin glowing cells that fits the car, with a bright band
   running over it; golden for the pickup, blue after a respawn. It is cut into nine rings: with an even number
   the row of cells in the middle would sit on a border and be dealt out by rounding.
10. **Wrecks** (`wreck.rs`): the simulation removes a car in the tick it is wrecked, so every frame is
    remembered and the wreck starts from the last one. It is a display model with a `Wreck`, a rigid
    body that only touches the room, and lives for 9 seconds. When a network game repeats ticks, wrecks
    and debris sit them out (`replay.rs`).

Decisions: dents are real geometry, not a texture. The shown wheel speed levels off, so that wheels never
seem to turn backwards. Lean is small (below 5 degrees), so the gun stays where the simulation has it.

## For others

* `PartOffsets { body, wheels, primary, secondary }` next to a `VehicleModel` takes it apart (garage).
* `VehicleAssets::progress()` for the loading screen, `request_loadout` to load ahead.
* `SmokeEmitter { smoke, fire, radius }` sits on the motor of a hurt vehicle or a wreck.
* `Headlights::{Auto, On, Off}` next to a display car; `OwnHeadlights` is the switch of the player.
* `Wreck { slot, age }` marks the remains of a car.
* `app.add_viewer_scene("name", system)` shows your things with `--scene viewer --model name:details`;
  take a `Studio` for floor, light and camera. What the viewer knows is listed in `viewer/mod.rs`.
  The studio copies the set-up of our reference render: boards, dark walls, windows, sun and lens.
  `--model showroom` is that very picture: the same cars, places, light and camera, to compare with.
* `--scene viewer --model clearances` lists wheels that cut into bodies, guns that swing through roofs, items
  that hover and antennas that stick in a closed or open item, for every shell, drivetrain and weapon.
* The viewer takes names in any spelling: `big_gulch`, `BigGulch`, `big-gulch`.
* `--scene viewer --model piece:pinboard` (`crates/game_client/src/piece_view.rs`) hangs things for a wall on the
  west wall, which is free from end to end; doors and windows are shown in their own holes.

## Names of nodes

Body files are in the axes of the game after export: nose at -Z, up +Y, origin on the ground under the
middle. `<c>` is `FL`, `FR`, `RL`, `RR` or the number of a wheel in the table of the shell.

| Name | What it does |
|---|---|
| `Body` | the shell; every name that is not in this list melts into its parent |
| `Part_*` | comes off when destroyed, with everything below it |
| `Turret` | yaws; the gun of a tank hangs on it |
| `Arm_<c>` | swings until its `Arm_<c>_End` (else the wheel centre) is at the height of the wheel |
| `Arm_<c>_*` with `_End` straight below it at (0, -L, 0) | is aimed at the joint and stretched |
| `Hub_<c>` | rises with the wheel, stays upright |
| `Axle_F*`, `Axle_R*` | solid axle: rises and rolls with the pair of wheels nearest in Z |
| `Shock_<c>`, `Link_<c>`, `Shaft_*` with a child `_End` | from its origin to the `_End`, stretched; the end of a shock rides on `Arm_<c>`, else on the axle, else on the wheel; a shaft also turns |
| `Shock_<c>_Upper`, `_Lower` below a shock | end pieces that are not stretched |
| `Spin_X/Y/Z_*` | turns all the time; `Spin_Z_Key` is the wind-up key |
| `X` with a sibling empty `X_Open` | goes to the pose of `X_Open` (forks by the lift, claws when they grab) |
| `Antenna_*`, `Exhaust_*`, `Beacon_*` | sways, shakes, blinks |
| `Rudder_*` | turns around its own up axis against the curve, 25 degrees at most |

Lenses need no names: `HeadlightLens` in front is a headlight, at the rear a reversing lamp;
`TaillightLens` also brakes; `SignalLens` is a marker that goes on with the headlights, and blinks on a
`Beacon_*`; `HotMetal` glows with the heat of the engine, brighter while the car boosts.
