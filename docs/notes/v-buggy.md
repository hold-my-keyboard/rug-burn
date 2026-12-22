# v-buggy: Dustmite and Zipline

Models: `tools/blender/vehicles/dustmite.py` and `zipline.py` (which nodes there are), `dustmite_lib/` and
`zipline_lib/` (what they look like; all measurements in `dims.py`), shared kit in `buggy_kit/`.

    tools/game model vehicles/zipline --preview [--views=closefront,under] [--level=2] [--without=Part_] [--no-wheels]

Pictures go to `captures/models/vehicles/`. The script prints triangles per node and level, the box around the car,
and every fixed part that a tyre touches at full lock or full travel.

## How it works

* `Vehicle.add(name, builder, frame)`: every node has a function that fills a `Mesher`. It runs once per level of
  detail. `detail()` says how fine: error in units, degrees per step, whether there are bolts and trinkets. So a
  coarse level is built coarse and not crushed afterwards.
* `panels.Skin` is a smooth surface through rows of control points, `panels.panel` cuts a part out of it with signed
  distances (`shape`, `disc`, `stroke`) and gives it thickness and a rolled edge. Two panels cut from the same skin
  meet exactly along their gap. Panels return their borders, so rubber beads can follow a window.
* `Mesher.tube(points, bend=, weld=)` bends a tube like a pipe bender and adds the weld seams.
* `suspension.corner(car, "Arm_F%s", ...)` makes a node for both sides. `strut=True` puts its `_End` straight below
  it, so the game aims and stretches it. All arms are struts, because the long travel would tear short arms loose.
* A material that is missing at a coarser level would keep its fine mesh in the game. `keep_slot` leaves a tiny
  triangle there.

## Decisions

* Dustmite: the cage is the car. Nose, pods and roof are thin moulded skins that come off and leave frame, tank,
  steering rack and floor. A moulded driver sits in it, because an open cockpit without one looks unfinished.
  Lids over the round lamps give it the cheeky look. Its badge is a mite, its plate says 64.
* Zipline: a painted cab on a milled plate, everything else shows. `Part_Topside` is the wing; its stays belong to
  the body. `Exhaust_0` is a cardboard rocket motor, because an electric car needs a place for the boost flame.
  Its badge is a swallow with a lightning tail.
* Zipline's cabin (`zipline_lib/cabin.py`) is a moulded tray as in real RC bodies, with the team's shared driver
  (`tools/blender/vehicles/driver.py`) from the waist up. His legs would run through battery and servo. The cabin
  lining stays dark, so that the light suit and helmet stand out behind tinted glass. Glass under the louvres lets
  the chase camera look in from behind. Dustmite keeps its own driver, which is made for its small seat.
* The Blender pictures let 60 % of the light through `WindowTint`, as the game will.
* Antennas are higher than the size in the shell table. They sway and are not solid.
* Everything around the missile rack keeps out of its way while it tilts up and swings its lids open (closed x 0.60,
  open x 0.84 and 0.72 behind its mount): it stands high enough on both cars, at (0, 1.69, 1.70) on Dustmite and at
  (0, 1.64, 1.45) on Zipline (game axes), on a shelf or pad of its own. Zipline's wing hangs far back on long swan necks,
  its fins end at y -0.97, and both antennas stand on arms of their own. Gun barrels sweep a circle of 1.16 around the
  ring, which leaves Zipline's antenna the spot over the end of the left pod and Dustmite's whip the one behind the left
  rear shock. Zipline's fins are low for the same reason: a barrel that points down 12 degrees passes over them.
* A weapon at the rear mount must not stand in the exhaust, or the boost flame starts inside it. Dustmite's tail pipe
  therefore turns outwards below the rear guard and comes up beside it (x 0.68), and Zipline's rear pad sits on a hoop
  above the rocket motor (z 1.25).
* The bores of both exhausts are `HotMetal`: burnt steel until the game sets `Glow`. The Blender preview shows them hot.
* Nothing is thinner than 0.03 (`mesher.THINNEST`), thinner wires flicker.

## Known problems

* The springs are squeezed together with the eyes at their ends. `Shock_<c>_Upper` and `_Lower` would fix that for
  about 24 more meshes per car; nobody sees it at driving distance.
* Dustmite has 78 triangles left under the limit of 110,000 (Zipline 2,250): anything new has to be paid for elsewhere.
* The last 0.26 of Zipline's wing lies outside its hull box (`shells.rs`, half depth 0.25), because a longer box would
  leave the size of the shell. That much of it goes into a wall when the car backs into one.
