# Textures: how they are made

Files: `crates/asset_gen/src/textures`, `cache.rs`, `surface.rs`.

## How it works

* `texture_set(surface, size)` returns ready GPU images: albedo BC7 sRGB (alpha = tint mask), normal BC5
  (OpenGL, two channels), ORM BC7 linear (red occlusion, green roughness, blue metallic), height BC4 only for
  deep surfaces. All with full mip chains. Colour of the `Surface` is ignored: tinting is
  `rgb * mix(1, tint, mask)` in the shader.
* The maps of a set may differ in size. From 2048 texels up, ORM has half the edge length of the albedo (not on
  deep surfaces), and so has the normal map of prints. Read the size from each image.
* A recipe (`textures/recipes/*.rs`) fills one `Texel` per point: height in centimetres, colour,
  roughness, metallic, occlusion. Normals and crevices are computed from the height, so all maps agree.
* `size` is the size the game asks for. `recipe::detail` makes big or close surfaces finer (floorboards four
  times).
* Cache key = recipe file + shared tools + fonts + `look()` of the kind + size. Changing one recipe file
  makes only its kinds again.
* Looking for a set goes: the player's cache folder, the folder `cache` next to the program (a release brings it
  along, it is only read), a finer set of the same kind with its biggest levels left out, and only then the recipe.
* Woven kinds say how far apart their threads are (`Maps::threads`). `mips::chain` takes the threads out of a
  level before they get too fine for it. A plain average turns them into moire that no filter removes later.

## Directions

* U is right, V is down in the image. Wood grain, wear lines of the track and brush strokes run along V.
  Brushed metal runs along U.

## Tools

* `raster`: thousands of wrapping fibres or lines on all cores. `yarn`: twisted yarn. `timber`: wood from a
  growth-ring model. `wear`: scratches, scuffs, lint, dust, fingerprints.
* Look at a kind: `cargo run --profile play -p asset_gen --example texture_sheet -- ShagRug` writes
  `captures/textures/ShagRug_{tile,close,view,maps}.png`; `--sheet KIND...` one contact sheet; `--time` all.

## Speed

* A set costs what its texels cost: at the size 1024 the seven sets of 4096 px (floor, oak, quilt, four print
  sheets) hold more than half of all texels. Turn `recipe::detail` down before anything else.
* The game is built for every 64-bit processor. There `floor`, `round` and `ceil` are calls into the maths library
  and `rem_euclid` is a division: inside of loops over texels use `noise::{split, round_up, wrap, wrap_to}`.
* What is smooth over centimetres (`wear::patches`, `wear::tarnish`) is worked out on a coarse grid and looked up.
* BC7 uses the "fast" settings, and the ones without an alpha channel wherever the mask is full. So give a surface
  that takes no tint a full mask if it is always white anyway, as the prints do.

## Prints

* `SurfaceKind::Print` seeds 0 to 3 are four sheets of 64 x 64 cm: posters and small prints, school pages, book
  covers, games. `textures::recipes::print` knows what lies where (`Print { sheet, at, size }`, `uv(x, y)` from 0 to 1).
* `asset_gen::prints` makes paper out of them: `hanging` (posters, with tape), `lying` (pages), `detour` (the
  board game). `arena_bedroom/src/level/dress/prints.rs` hangs and drops them in the room.
* Drawing: `canvas` (vector shapes and text in centimetres), `motifs` (car, rocket, cat, ...), `scrawl` (a child's
  handwriting, letters as strokes), `ink` (what printing does to a material). A page has four layers: print, pen,
  pencil, crayon. Pencil and crayon break up on the grain of the paper.
* To add a picture: a function that draws it in `recipes/print/`, a place on a sheet in `recipes/print.rs`.

## Seeds that differ

Floorboards 0 = endless boards, 1 = finished floor with planks and gaps. Nothing uses 1 at present, because the room
lays real boards, so `required_surfaces()` leaves it out; it is made when somebody asks for it. PaperSheet 0 blank,
1 ruled, 2 squared. BookCover 0 linen, 1 laminate, 2 embossed. SodaCan 0 to 2 three labels. Print 0 to 3.

## Decisions

* No photographs, no images in the repository: everything is drawn by code from fonts (Noto, OFL) and shapes.
* Noise always has a whole number of cells per tile. That is the only way to be sure there is no seam.
* The average colour of a set equals `look()`, so far mips, reflections and the plain look before loading agree.
* Lenses, lamps, body paint and clear glass have recipes, but the materials do not ask for them: their shader
  draws finer structure than a texture could hold.
* Marks that follow the shape of a thing (worn edges, creases of trousers) do not belong into a tiling texture. It
  shows only what could be anywhere: a few small chips, soft stripes, soft stains.
* Lines along the zero of a noise (`1 - |noise|`) close into a net that looks like marble. Fade them out with a
  second noise, or leave them away.
* The cut edge of cardboard is not a texture: `toys::cardboard` models the flutes.
