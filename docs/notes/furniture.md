# furniture: the room and what a carpenter built

Files: `asset_gen/src/furniture`.

## How it works

* One generator per piece: `piece(&Spec, Detail) -> Piece`. `Spec::default()` has the sizes of the floor plan
  (`arena_bedroom::plan`), `size` is along the world axes, `facing` is the way the front looks.
* Origin: middle of the bottom face. Things on walls: middle of their back, looking toward `-Z` before turning;
  `OnWall { at, facing }.transform()` puts them on a wall. The room itself is in world coordinates.
* `kit::Build` collects meshes (merged by name and surface) and solids. All mesh calls return at once for
  `Detail::SolidsOnly`, so solids are the same with and without visuals. Never use `Build::dice` for a solid.
* `shapes/`: `slab` (rounded board), `extrude_with_holes`, `moulding` (mitred), `tube`, `coil`, `turned`, `sheet`.
  UVs in cm, V along the grain.
* The parts that move are pieces of their own: `fan_stand`, `fan_head` (turn it around Y at `FanSpec::pivot`),
  `fan_blades` (spin it around Z at `FanSpec::axle`). `DeskLampSpec::{bulb, aim}` say where its light belongs.
* `cable(points)` makes a cable with low ridges as solids; `strip_cable`, `wall_plug` + `PLUG_CABLE` are its ends.
* `wall_art.rs` (pictures, posters), `wall_board.rs` (pinboard, height chart, hooks with medals), `wall_play.rs`
  (hoop, clock, flags, paper planes), `wall_shelf.rs`. Drawings are `Motif`s in `motif.rs` (the two crayon drawings in
  `motif/crayon.rs`): flat outlines in layers; `lettering` writes with the letters of the toys' blocks.
* `arena_bedroom/src/level/dress/walls.rs` hangs all of it. Every wall has one big thing and smaller ones around it at
  different heights. Both clocks show 3:47, which fits the sun.

## Tests (`tools/game test asset_gen furniture`)

* `check.rs`: every mesh must be finite, have unit normals, face outwards and not stretch its texture.
* `drive.rs`: rays from above compare solids with what one sees, on 17 surfaces: a car must not sink in or float by more
  than 0.1.
* `faults.rs`: rays from every side a piece can be seen from find back faces and two faces in one plane.

## Looking at pieces

* In the game: `--scene viewer --model piece:dresser` puts a piece into the furnished shell in the sun, `studio:dresser`
  on the viewer's table. `--camera` takes the same numbers as the next one (mirrored in x and z on the table).
* `cargo run --profile play -p asset_gen --example piece_sheet -- dresser out.png ["x,y,z:tx,ty,tz:fov" ...]`: flat
  shading on the CPU in under a second, good for shape and size.
* `asset_gen::catalog` lists every piece by name.

## Decisions

* The defaults of every spec are the sizes from the floor plan.
* Pictures are layers of coloured paper made of geometry: they stay sharp in front of a parked car.
* Dovetails are at the front corners of a drawer: the rear ones never leave the carcass.
* What stops a car has to be seen. A solid may be simpler than the picture, but where the picture is open at the height of a car,
  the solid is open too or something visible closes it.
* Walls are one closed mesh each with real holes, and overlap by 4: the ray-traced sun found every seam.
* Floor planks are geometry (gaps, bevels, up to 0.05 lower than the solid), so the texture has no joints.
* Board-to-board variety comes from 3 fixed tints per wood (`Build::shade`) and random UV offsets, not seeds.
