# v-tank: Thimble and Bulwark

Scripts in `tools/blender/vehicles/`: `thimble.py` and `bulwark.py` put the nodes together, `thimble_*.py` /
`bulwark_*.py` make them. Build: `VIEWS=front,rear,face tools/game model vehicles/thimble --preview`. Options (see
`tank_studio.py`): `GHOSTS=0` no stand-in tracks and gun, `HIDE=Part_Hood,Turret`, `LEVEL=2` shows a coarser level,
`HEAVY=40` lists the heaviest pieces. `LEVELS=1` builds only the finest level: fast, and it leaves the .glb alone, because
the game needs all four levels in the file (`tank_node.finish`).

## The kit
* `tank_geo.py`: pieces as arrays (lathe, sweep, prism, box with round edges) with area-weighted normals.
* `tank_surf.py`: `panel(surface, outline, ...)`, a pressed sheet that follows any smooth surface: thickness, round
  rims, holes, stamped ribs, dents and plateaus, and areas printed in another material slot, all in one closed mesh.
  Prints a WARNING when a sheet is torn. The back of a sheet stays flat, so a dent must be shallower than the sheet
  is thick; `panel` refuses deeper ones.
* `tank_loops.py`: the flat half of that: outlines in two numbers, and the triangles between them.
* `tank_node.py`: `Node` collects pieces per material, makes centimetre UVs and four levels of detail. `keep` says
  up to which level a piece survives, so rivets vanish instead of being ground to splinters.
* `tank_bits.py`: rivets, bolts, tabs, lamps, hinges, gears, welds, ropes, letters. `lathe` closes an open end off the
  axis with a flat disc: a bowl has to run down to the axis, or it gets a lid. `INK` is for prints that must stay
  readable on racing stripes, which have the colour of `TrimPaint`. `waving` lets pennants fly half outward.
* `tank_gear.py`: swing arms, bump stops, final drive, idler crank, roller stubs. `tank_base.py`: the lettered
  underside with rivets and peg hole.

## Decisions
* Thimble is a sewing thimble on a tin toy: dents and a printed border on the turret, a smile of sight slits, lamps
  for eyes, bent tabs that hold the sheets together, a clockwork that shows through a round window in the hood.
* All colour borders on painted sheets are geometry (`TrimPaint` areas), nothing is tinted. Stripes and numbers of
  the paint shop land on the skirts, the deck and the dome.
* Bulwark is a castle: flat plates given by their corners (`Plate`), a weld bead in every seam, a portcullis in the
  glacis as the driver's window, battlements on turret, bumper and (upside down) skirts, a round tower as cupola, a
  matchstick as ditching beam. "Stone" parts are `TrimPaint`. Its emblem is a tower on a shield.
* Bulwark's turret turns all the way round, so it stays within radius 1.86 (`SWING`, checked at every build): the
  missile rack stands right behind it. Its rear underside is cut away to clear the driver's hatch.
* Belts are 0.1 narrower than first planned (`shells.rs`), so that they turn inside the skirts.
* The key sweeps radius 0.66 around (y 1.44, z 3.1..3.7) in the game's axes; the missile rack stands above it, the rear
  bumper lies below it.
* The chase camera shows level 0 of the body, and level 0 or 1 of the turret, depending on resolution and quality.
  What makes the tanks recognisable from behind therefore survives in level 1: emblems, name, pennant, louvres,
  commander.
* Bulwark's commander is the shared `driver.py`, without what the tower hides. His brass helmet looks 0.2 out of the
  size box. The engine grilles are dark steel, not paint, and their slats lie in the chase camera's line of sight.
* Barrels sweep close over the decks when they point down 9 degrees. Hatches, periscopes and Thimble's gear window
  therefore lie in dents. Keep the middle of both decks below z 2.22 (Thimble) and 2.48 (Bulwark).
* Nothing on a tank is a thin upright rod: from the chase camera it is narrower than a pixel and leaves a trail in
  motion. The posts that mark the corners of Bulwark are stout and short.
* Turrets: slot 1.1 wide, back wall 0.80 behind the mount with corners rounded 0.29 (all times `mount_scale`).
