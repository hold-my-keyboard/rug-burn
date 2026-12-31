# Big Rigs: Longhaul and Slabside

Two scripted Blender models. `tools/game model vehicles/longhaul` (or `slabside`) builds one in about
10 seconds; add `--preview` for pictures with stand-in wheels in `captures/models/vehicles/`.

## Files (`tools/blender/vehicles/`)

| File | What is in it |
| --- | --- |
| `bigrig_shape.py` | numbers, frames, outlines, lines: `lerp`, `curve`, `fillet`, `rrect`, `resample`, `tangents` |
| `bigrig_kit.py` | `Bag`: geometry as plain lists per material slot. `box`, `lathe`, `prism`, `loft`, `tube`, `sweep`, `rivet`, `bolt`, `text`, `tread` |
| `bigrig_skin.py` | sheet metal: `Skin` (smooth surface to cast lines on), `shell`, `boolean`, shut lines, glass, `finish` (makes the four levels) |
| `bigrig_gear.py` | handles, hinges, latches, seats, mirrors, lamps, warning stripes, patches, gun collar, aerial, maker's mark |
| `driver.py` | the toy driver, made for every shell of the game, not only for the trucks |
| `bigrig_chassis.py` | frame, axles, coil-overs, air bags, shafts, tanks, stack, base plate, `running_gear` |
| `lh_*.py`, `longhaul.py` | Longhaul: layout, nose, cab, engine, rear, and the script that puts it together |
| `sb_*.py`, `slabside.py` | Slabside: layout, cab, face, box, gear, and the script that puts it together |

## How a body panel is made

1. Slices of the body become a `Skin`, a smooth surface without thickness.
2. `skin.trace(points, direction)` projects a drawn line onto it. Windows, arches, shut lines, gaskets,
   stripes and rivets all start as such lines, so they follow the curve of the panel by themselves.
3. `skin.shell(...)` gives the sheet its thickness, `S.boolean` cuts holes and grooves in one go and stops
   with an error when a cut removed nothing.
4. `S.finish` copies the normals of the uncut `Skin` onto the panel. That is why reflections run straight
   over door gaps although the mesh under them is a boolean result.

## Decisions

- Budget: Longhaul 109,950 and Slabside 95,800 triangles with all parts (limit 110,000). `round_enough` takes only as many
  sides as a radius needs (0.0025 cm of error), rivets have 5 or 6 sides with the shading of a dome.
- Levels 100 / 42 / 16 / 5 %. Small loose pieces go first (letters of a word all together), lamps go last
  and stay round in level 1, because the eye is drawn to them.
- Slabside carries its launcher in a pit in the box roof (planks, steel rim), so the rack does not stand
  5 cm above the ground. The gun sits on a collar on four posts: it stays when the roof is shot off.
- Longhaul's launcher stands on the deck behind the cab. The big plate there is the fifth wheel.
- Both share an invented maker's mark, a snail shell in a hexagon nut. It is in the grille, on Slabside's
  roller door and on nothing else.
- What is under a lost part is finished: radiator, fan and horns behind Slabside's panel, a complete
  engine under Longhaul's hood, cabins with seats, crates and a made bed under the roofs, air tank and
  battery behind the tool boxes.
- Longhaul's back is what the chase camera shows most: divided window, five red lamps, air lines, stacks.
- Lamps are a polished bowl with the burning lens at its bottom. A bowl deeper than 0.45 of its radius
  mirrors nothing but the lens and looks like a flat white disc.
- Undersides that lie on a panel are left open (strips, rivets, louvres): nobody sees them, 4,000 triangles
  saved. Bars and strips drop points that are within 0.0025 cm of the straight way (`needed`), and `tube`
  carries the normals of the true circle, so rails with five sides still shine like round ones.
- Inside walls of the cabs are light (`LINING`), or nothing would be seen through tinted glass. A dome lamp
  (`ColorGlow`, on while the car has power) shows the driver where it is dark.
- Slabside's roof lamps are covered down to slits, because four open floods laid a haze over the whole
  truck. Their bar reaches over the front edge of the roof: on top of it barrels that point down hit it.

## The driver

`driver.figure(hip=, room=, **driver.at_wheel(hub, radius, tilt))` returns `(slot, points, faces)` pieces
for any kit, `driver.build(name, ...)` a Blender object. About 2,000 triangles, 2,500 with legs. `room` is
the height from the cushion to the ceiling and makes the figure small enough. Helmet in `TrimPaint`, so it
wears the player's colours. Limbs bend and the back leans by themselves; a steering wheel that is out of
reach is an error with the missing distance in it.

## Moving nodes (rules of `vehicles/`, see assembly's note)

`Axle_F`, `Axle_R`, `Axle_R2`; `Shock_FL/FR` (coil-overs), `Shock_R*_Bag0/1` (air bags), each with `_End`;
`Shaft_R`, `Shaft_R2` with `_End`; `Spin_Z_Fan`; `Exhaust_*`; `Antenna_*`; Slabside also `Beacon_0/1`.

## Checked

- Both fit the size box of the shell table. Only the aerials stand above it: Longhaul's by 0.10, Slabside's by 0.06.
- Tyres at full lock (30 and 35 degrees) and with flat springs touch nothing on either truck.
  The ends of the leaf springs then disappear in the frame rails, which nobody can see. Tread pods touch
  the front lip of the arch by 0.03 at most (the older 0.12 counted a pod as a box).
- All five guns turn free all the way round on both trucks, from the lowest to the highest elevation.
