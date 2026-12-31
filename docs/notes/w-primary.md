# w-primary: main weapons and projectiles

## Where things are
* `tools/blender/weapons/<slug>.py`: one script per weapon and projectile, `tools/game model weapons/<slug>`
  builds the glb. Pictures: `--preview --views front,right,rear,side,side2,top,nose,tail,low,under,chase`
  (chase = from behind at 15 units, real pixel size), `--level 0..3`, `--pitch 45 --yaw 30 --recoil 0.2`,
  `--tag _x`.
* `wshapes.py` outlines and closed shapes, `wlib.py` the `Mesh` builder, `wparts.py` shared parts (ring,
  yoke, battery, saw blade), `wrig.py` skeleton, checks and export, `wview.py` pictures.
* `tools/game model weapons/fit` stands every gun on every real shell, turns it all the way round at seven
  elevations and lists what it cuts into, up to which elevation, in which directions and where. With
  `--shells a,b --guns c --preview --views player` it makes pictures (player = what an opponent sees from
  behind at 15 units). `--items` does the same for missile rack (closed, on its way, open), mines, glue, oil and
  EMP coil on their mounts; what it names in a bumper is the bolted plate, everything else is a fault.
* A gun needs a free disc of 0.95 x `mount_scale` around its axis, from 0.1 x
  `mount_scale` over the mounting face up.
* `crates/asset_gen/src/weapons.rs`: `WeaponModel` gives names of nodes their jobs. For a `WeaponPose` it
  answers `local/global` (where a node is), `muzzle`, `glow` (lamps and hot metal), `shown` (rounds) and
  `spin_speed`. Tests compare it with `core_sim::combat::muzzle`.
* `crates/client_cars/src/projectiles/`: hangs a model on every `Projectile` and moves it (`motion.rs`):
  grows out of the muzzle, shells spin, blades roll and lean, mines tumble and blink, globs wobble. Look at
  all of them with `--scene viewer --model shots`. Trails, lights, puddles and flying nails belong to vfx.

## Decisions
* Muzzle of every primary: 0.45 up, 1.6 forward at scale 1, as `core_sim` computes it. One number for all
  five, so shots and pictures cannot drift apart. The rail zapper's rails end there as well.
* Levels of detail are not made by a decimator. Every part is a function that runs once per level with
  a coarser `Mesh`: fewer corners, no roundings, no screws. Paint and silhouette survive to level 3; look at
  `--level 2` and `3` after every change, painted rings and emblems are the first to sink in.
* Magazines and tanks sit so that the gun can tilt from -18 to +45 degrees without its tail going through
  the roof: the ring is open in the middle, and the carriage has channels (`gaps` of `wparts.turntable`)
  for what swings low. `wrig.report` measures it on every build, and also lists every contact between
  the tilting and the fixed part, with and without recoil. A build without WARNING is clean.
* Enamel wears through to steel on bends tighter than a few millimetres (`worn` in the material recipes).
  It is for plates and cans; small round things and letters are `ColorPlastic`, or they turn grey.
* Every primary shows its heat on the gun, in nodes `Hot_*` made of `HotMetal`: the barrel tips of the
  gatling, the liner behind the slots of the cannon's brake, the rail ends of the zapper, the burner of the
  torch, the motors of the saw launcher. Cold they are blued steel, near the overheat limit they glow.
* The wheels of the saw launcher turn slowly by themselves and rev up as the blade is charged and when it leaves.
* Below 0.76 a weapon keeps inside the slot of a tank turret (half width 0.54, wall 0.79 behind, corners
  rounded with 0.28); `wrig.report` warns. The biggest recoil that fits is 0.2 (cannon).
* One colour and one big object per weapon, readable from behind: orange tin of nails, five red shells on
  olive, teal box with blue capacitors and glowing coils, red gas can with a gauge, yellow with saw blades.
* The travel of the recoil and the speeds of spinning parts are in `motion()` in `weapons.rs`. The Blender
  scripts check clearance with the same travel (`recoil=` of `wrig.report`), keep them equal.
* A projectile's own entity is never touched: the model hangs on a child, so the simulation, the network
  and the pictures cannot disturb each other.

## Known problems
* Some shells still touch the barrels at the lowest elevation, measured in steps of one degree:
  Thimble below -7 and Bulwark below -8 (of 9), Ridgeback below -14 and Big Gulch below -17 (of 18). All other
  shells are free. The game draws the barrels of the tanks no lower than their hulls allow
  (`vehicles::barrel_pitch`).
* Nails, shells and spare blades of the primaries never get used up: they have no `Ammo_n` nodes, because
  primaries run on heat, not on ammunition.
