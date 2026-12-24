# soft: cloth, shoes, plush

Files: `tools/blender/soft`, `assets/models/soft` and `asset_gen/src/soft.rs`.

## How it works

* `soft::ITEMS` lists every item, `soft::piece(name, detail)` loads one. One `.glb` per item, built by a script in
  `tools/blender/soft`; only the most detailed level is in the file, the renderer makes the others
  (`asset_gen::simplify`).
* The colour in a slot name (`Canvas#2f5d9e`) is a tint: the game multiplies it with the natural colour of the kind.
  Plush, ColorLeather, Canvas, Knit, Terry and Nylon are white by nature, so there the tint is the colour. Blender's
  previews show the tint alone, `Denim` without a tint is right.
* `softlib.py` is the front door (`import softlib as sl`) to `softshape.py` (noise, skins, ribbons, tubes, cloth with a
  body: `thicken`), `softparts.py` (things sewn on: `project`, `flat_shape`, `cast`), `softsolid.py` (collision shapes
  measured from the finished model: `top_solid` for roads, `copy_solid` for hollow things) and `softstudio.py`
  (`report`, pictures from car height: `shoot`).
* `asset_gen/src/soft/fit.rs` corrects models when they are loaded, where picture and physics do not agree: a height map
  from `top_solid` has walls straight down to the floor, which fill the air under everything round. `CUTS` lists things
  that get convex blocks cut out of their own skin instead (whale, bottom of the backpack, lowest part of the way up to
  the bed), one behind the other along a level line; `FEET` presses a round hull flat below, so that it lies still;
  `press` flattens cloth that stands up where cars drive (corner of the play mat, the curtain beside the yardstick).
  A new thing that stops cars in front of nothing, or that they drive through, needs one entry there and no Blender.
* `clothsim.py`: Blender's cloth solver, numpy in and out. `footwear.py`: shoe parts by address on the upper (panels,
  stitches, eyelets, soles). `cushions.py`: pillows. `sewing.py`: patterns: flat patches sewn together, hung and
  simulated, then collars, pockets, stitches, buttons and zips addressed in flat centimetres (`Sheet`).
* `bedshape.py`: the landscape of the bed (hills, valley, pillows, slide) that the quilt settles on.
* A script builds all its items, or only the named ones: `tools/game model soft/plush --preview -- whale`.

| script | items |
| --- | --- |
| `bedding.py` | `bedding` (about 1 minute, cloth simulation; `reuse=1` keeps the last simulation) |
| `sneaker.py` | `sneaker_ramp`, `sneaker_side` |
| `shoes.py` | `slipper`, `slipper_left`, `slide_sandal`, `flip_flop`, `boot_standing`, `boot_lying` |
| `socks.py` | `sock_tunnel`, `sock_crumpled`, `sock_ball` |
| `garments.py` | `raincoat`, `bathrobe`, `hoodie`, `jeans`, each `_0` hanging still and `_1` just pushed (about 3 minutes, simulated) |
| `plush.py` | `bear` (Captain Button), `snake` (Mile), `whale` (Ramp Oh) |
| `litter.py` | `dust_bunny_s/m/l`, `paper_ball`, `tissue` |
| `household.py` | `curtain_left/right`, `bed_skirt`, `lamp_shade`, `scarf`, `towel`, `cap` |
| `bulky.py` | `backpack`, `bean_bag` (3 minutes, simulated), `laundry_basket` |
| `folded.py` | `drawer_fill_a`, `drawer_fill_b`, `drawer_spill` |
| `lying.py` | `tshirt`, `jeans_floor` (a flat cut that falls on the floor, `Dropped`), `jeans_chair` (the same cut over a rail), `cushion_star`, `cushion_stripe` |
| `playmat.py` | `playmat`: canvas with a printed town, 112 x 80 |
| `friends.py` | `octopus` (Olga Eightshoes), `rabbit` (Mister Listen) |

## Contract with the layout

* Origin `bedding` = `BED.base()`. The slide leaves the bed's east edge around world (-131, 52, 54) at 45 degrees and
  reaches the floor at about (-34, 0, 151); 34 wide, 26 degrees.
* Hanging things have their origin on the axis of the rail and swing around X. They have no solids. The front of the
  clothes looks to +Z, the rod runs along Z like in every closet. Down to the hem: raincoat and bathrobe 100, jeans 85,
  hoodie 67. `_0` and `_1` are two falls of the cloth. `arena_bedroom/src/clothes.rs` lists the clothes in the closet
  and swings them when a car pushes through, no farther than the furniture beside them allows; this is only for the eye,
  the drag is a volume of the level. It also keeps the picture free: a garment that hangs in the tube from the lens to the car (radius 3 at the lens, on all sides, and 5
  at the car) pulls its hem up over it within a tenth of a second and lets it down slowly. The place of the car comes
  from `LensFocus` (`distance - range + 5` along the view), which is right in every view of the camera.
* Folded clothes: front of the drawer at -X, origin `soft::DRAWER_TOP` (3.6) below the drivable top. Only the upper
  layer is modelled, a sleeve or a sock hangs over the front board (1.9 thick). Solid = one box.
* The curtains fit the ten rings at each end of `furniture::curtain_rod(172.0)`: origin at x = -59.7 and +59.7 on the
  rod's axis. Both are tied back to the outer side.
* `snake` and `whale` are roads that start at the tail (+Z). `cap`: up the brim from -Z. `scarf` and `towel`: along Z.
  `bean_bag`: the hollow opens to +Z. `backpack` leans back towards -Z, its front looks to +Z.
* Shoes point with the toe to -Z. `sneaker_ramp` is driven from -Z up its insole. `boot_lying` and `sock_tunnel` are
  caves open to +Z; the foot of `boot_lying` sticks out to +X (19 cm). `slide_sandal` is a road under a strap,
  `flip_flop` a ramp from +Z under its straps. `sneaker_side` opens to +X, both slippers to +Z, `boot_standing` to the
  sky, but nobody gets into these four: small cars jammed in there, so `CUTS` fills them up to the edge of the hole.

## The dressing of the room

`arena_bedroom/src/level/dress/soft.rs` is a list: thing, place, turns, size. Run the match scene after a change and read
the log: `arena data: ...` names nodes, spawns and gates that a thing stands on. Thick things carry a solid core
(`top_solid(core=0.5)`) or blocks (`CUTS`), otherwise the floor grid finds a free place inside them. The whale and the snake on the rug are
roads for the bots, layout knows their places. The curtains hang at the axis of furniture's rod (96, 228, -203). Thin
cloth does not lie well on the rug, the pile comes through: put it on the floor or on furniture.

`playmat` lies with its middle at (128, 0, 118); its main street runs where the race does, from (98, 158) to (123, 78).
`sneaker_ramp` lies before the closet's doors, `slide_sandal` before the door of the room: beside the wall of loose bricks
it pushed them over. Layout moved his roads around the octopus at the foot of the bed. `rabbit` sits on the pillows: the shelf board at 146 is full of books and trophies.
`jeans_chair` hangs with the middle of its waist fold on the top of the chair's back rest, the legs on +Z of the item.
Cloth that hangs where no car gets has thin blocks inside (`BACKINGS`), so that the arm of the camera stops before it:
both curtains and the legs of the trousers. The curtains are built for the axis of the rod in size 1.0 and hang in size
0.94, 16 above the desk, so that the camera behind a car at its back edge is not in the cloth.
