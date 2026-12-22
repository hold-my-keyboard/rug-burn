# v-crawler: Big Gulch and Ridgeback

State and decisions. Newest facts first; keep it short.

## How the models are made

`tools/game model vehicles/big_gulch` and `tools/game model vehicles/ridgeback` build the files. The first run of a
changed shape is slow (minutes), all others take seconds: finished carvings are kept in `cache/carve/`.

* `sculpt.py`: solids as distance fields on numpy arrays, with real fillets at every join and cut, turned into
  triangles by `carve`. All painted panels, castings, seats and lamps are made this way. No Blender booleans.
  Normals come from the field, so reflections stay clean at every level of detail. The key of the cache is made of
  all numbers of the shape and of the source files it uses; delete the folder if you ever doubt it.
  A fillet or a gap below 1.5 cells frays: `EDGE` (smallest fillet) and `FINE` (cell) of the shells belong together.
  `carve(..., hidden=back)` thins the inside of a panel first, so that the triangles go to the side one sees.
* Size at LOD0 with the driver: Big Gulch 109,526, Ridgeback 109,951 triangles (limit 110,000); LOD1 to 3 about
  45,000 / 15,000 / 4,500. New detail has to be paid for: `ridge_engine.ancillaries` (under the hood) is the first
  place to save.
* `crawler_kit.py`: `Kit` collects tubes, bolts, plates and springs with the four levels of detail built in.
* `crawler_model.py`: `Model` merges everything into the node tree and writes the `.glb` itself (Blender's exporter
  rounds custom normals and splits twice as many vertices).
* `crawler_chassis.py`: axles, coil-overs, links and shafts for both shells.
* `gulch_*.py`: Big Gulch, `ridge_*.py`: Ridgeback. `*_shape.py` is the form, all other modules measure from it.
* `crawler_fittings.py`: weapon ring, seat, driver (the shared figure of `driver.py`), belts, steering wheel, antenna,
  lamps, ribbed headlight glass, spare wheel, number plate.
* `lettering.py`: our own stroke alphabet for embossed text.
* `crawler_look.py`: draws a finished file with stand-in wheels, any wheel travel and steering, and measures
  clearances: `blender -b --python tools/blender/vehicles/crawler_look.py -- big_gulch front rear:0.9,-0.9,0,0,0 test`.
  Like every Blender picture of the project it is drawn by the one card named in `GAME_GPU` (else the 3090 Ti), see
  `toylib.use_one_card`; without that card it stops, it never falls back to the processor or to another card.

## Nodes beyond docs/ART.md

`Shock_*`, `Link_*` and `Shaft_*` are struts: node at the chassis pivot, child empty `<name>_End` bolted to the axle
whose letter follows the prefix (`F` or `R`). In the node's frame the end is at (0, -L, 0): aim, then scale Y.
Two shocks per corner (`_A`, `_B`). `<shock>_Upper` and `<shock>_Lower` should keep their length.
`Exhaust_L`, `Exhaust_R` are the stacks of Big Gulch. `Antenna_0` (both shells) sways around its foot.
`Spin_Z_Fan` (both) is the cooling fan, it turns with the engine.

## Clearances (measured by `test` with the stand-in wheels at full size)

Clear on both: rest, rest with full lock both ways, one side up and one down, crossed axles, hanging.
From about 0.3 of compression with full lock the tyres touch the arches; at 0.95 / 1.05 straight up the axle housing
touches sump and frame. That is geometry (tyre 1.05 wide, 32 degrees of lock), not a fault of the shell. The cure is the
bump stop at 0.65 (`headroom` in `vehicles/suspension.rs`): from there on the body goes up instead of the wheel.

The game's own list (`--model clearances:big_gulch`) says the same with the real wheels: at full travel and full
lock tyres go 0.18 to 0.40 into Big Gulch and 0.23 to 0.36 into Ridgeback, treads up to 0.54. That was before the bump
stop, and pods counted as boxes; with their real outline they touch nothing. Two of its lines are no
faults: the plow's bracket sits in the face of the bumper it is bolted to, and the glue tank "hovers" beside its plate.

## Decisions

* The missile rack fills the bed of Big Gulch (x 0.97, y -1.49 to -3.08, from z 3.03 up; open, its lids swing out over
  the rails above z 3.8). So nothing on the floor is higher than 3.03, the lamp bar stands in front of it on the bed rails
  (`gulch_bed.TOWER_*`), its braces end where the lids begin, and the whip stands outside on the left rail. Free closed,
  half open and open, by calculation on the exported files.
* The rack mount of Ridgeback is at (0, 3.05, 2.42): behind the spare wheel, above the tailgate. The rear shocks stand
  beside it (`REAR_TOWER`) with slim coils (`REAR_COIL`), the whip on its own foot at the bed's edge. Its main mount is at
  4.2, on a riser (`MOUNT_RISER`): the roof load is 4.16 high at most.
* The four lamps of Big Gulch just look over the roof. Barrels that are turned back pass over them.
* Where a wheel opening runs into the face or the tail, the panel ends in a soft corner (`FRONT_TIP`, `REAR_TIP`).
* Letters are metal (chrome, brushed steel): in the accent colour they vanish on the stripes.
* Hood, fenders and cab of a shell are one field, split by real gaps; the parts under every `Part_*` are finished
  (engine, radiator, inner arches, bed frame).
