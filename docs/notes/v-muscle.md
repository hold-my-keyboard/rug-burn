# v-muscle: Brickhouse and Nightshift

Build: `tools/game model vehicles/brickhouse [--sheet front34,rear34@2,side] [--name x] [--chrome]`.
`--sheet` renders several views with stand-in wheels into `captures/models/vehicles/<slug>_<name>.png` (`@2` = level
of detail 2). `--chrome` dresses the paint in a mirror under striped lights to find dents, `--clear` makes the windows see-through,
`--without Part_Hood,Part_Side` leaves parts out. View names are in `muscle_studio.py`. Pictures come from the card
named in `GAME_GPU` (else the 3090 Ti) and never from the processor.

## How it works
* A body is a **formula** (`<slug>_shape.py`): softened polylines for the lines of the car, two rounded blocks
  (lower body, cabin) welded with a fillet. `muscle_surface.skin()` lays a quad grid over it.
* `muscle_mesh.py` cuts openings (boolean, MANIFOLD solver) with cutters that bring their own rounded edge, and
  gives painted faces the normals of the formula. So reflections do not depend on the triangles, also in LOD1-3.
* `muscle_kit.py`: small parts as points and faces; `Group` merges them. `rank` 1 and 2 pieces vanish at LOD2 / LOD1.
* `muscle_parts.py`: lamps, glass, wells, seats, struts, weapon ring. `muscle_chassis.py`: base plate, bulkheads,
  arms, coilovers, rivets and raised names. Both cars use them.
* `<slug>_{shape,panels,face,engine,inside,under}.py`, plus `nightshift_trim.py` (glass, wing, skirts, rivets).

## Decisions
* Theme of Brickhouse is masonry: grille laid like a wall, tail lamps are bricks of red glass with dark joints, the
  badge is a brick house. Nightshift wears a moon in a hexagon, blue halo rings and blue light under the sills.
* Parts: doors with their windows are `Part_Side*`, ducktail and wing are `Part_Topside`. The scoop belongs to the
  engine and stays when the hood goes. Below every part is something finished: stubs, brackets, lamps, engine.
* Nodes: `Arm_F*` + `Axle_R` (Brickhouse), `Arm_*` (Nightshift), `Shock_*` with `_End`, `Spin_Z_Fan*`.
* The kit rounds small edges with a single chamfer; area-weighted normals do the rest. That halves the triangles.
* The driver is the shared `driver.py`, seated by `muscle_parts.driver_at()`. Seats stand a little in the floor to
  make room for him; what is seen through the tinted windows (seats, suit, helmet) is pale on purpose.
* The missile rack stands on two rails over the deck (`muscle_parts.rack_rails`, on both cars, bolted through the sheet).
  They follow `rack_mount`: high enough that the closed and the open rack clear rear window, louvres, ducktail and wing,
  and without a rack they pass for a luggage rack. Brickhouse's script on the lid sits between them.
* Triangles (LOD0): Brickhouse 109,757, Nightshift 106,888. The limit is 110,000, so Brickhouse is full.
* Lamps are deep and divided by dark lines, because the lit lenses are far brighter than the paint in the game.
* The bores of the exhaust tips have a sleeve of `HotMetal` that glows with heat and boost. The tips belong to
  `Body`, so that tip and pipe crumple as one piece. `Exhaust_*` nodes would also shake, but only by 0.005 units.

## Known limits
* The wheel travel of the simulation (0.32 / 0.28) is twice the room under the fenders (measured: Brickhouse 0.19
  front, 0.16 rear, Nightshift 0.12 front, 0.20 rear). So the body rises on its bump stops (`suspension::headroom`) and
  the tyre stays on the floor. Guns, items and full steering lock are free.
* Nightshift's flares look a little boxy from exactly in front. The bodies are 0.03 and 0.02 wider than the contract.
