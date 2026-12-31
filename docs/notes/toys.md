# Toys (`crates/asset_gen/src/toys`)

Small things a child owns, made by functions of size and seed. Same seed, same thing; other seed, other colours,
titles, pictures. Look at any of them with `--scene viewer --model piece:NAME`; the names are in `toys/catalog.rs`.

## What there is

| File | Functions |
|---|---|
| `track/` | `Walk` (turtle: `straight, left, right, spiral_left, hump, rise, loop_the_loop, kicker, jump, booster`) or `Route::from_waypoints` for your own samples; `build(&route, &style, ground, detail)` returns `Track { piece, centre, boosters, jumps }` |
| `blocks.rs`, `bricks.rs`, `brick_models.rs`, `heap.rs` | `letter_block`; `brick, plate, brick_wall, brick_tower` (loose bodies); `brick_model, brick_fort, brick_heap, bin_of_bricks` (one still piece, cheap) |
| `books/` | `book, shelved_book, book_row, book_stack, open_book` (ramp), `notebook` |
| `stationery/`, `desk.rs`, `art.rs` | `pencil, crayon, marker, ruler, eraser, sharpener, paper_clip, push_pin, craft_stick, dowel`; `protractor, scissors`; `drawing, sticker, pencil_cup` |
| `cardboard/` | `cardboard_sheet, cardboard_tunnel, shoebox, shoebox_lid, cardboard_tube, tape_roll` |
| `games/`, `board_game.rs` | `domino, domino_row, die, marble, coin, playing_card, jigsaw_piece, pawn`; `game_board, card_pile` |
| `kitchen.rs`, `spinning.rs` | `soda_can, puddle, snack_bowl, cereal_ring, paper_cup`; `play_ball, bouncy_ball, spinning_top, yo_yo` |
| `figures/`, `train/`, `sticks.rs` | `robot, rocket, dinosaur`; `train_engine, train_wagon, train, train_track, train_oval, on_oval`; `stick_frame, stick_gate, stick_crane` |
| `shatter.rs` | `shatter(&toy, seed)` and `remains(PropKind, seed)`: chunks with mesh, one convex solid, mass and place |

`Toy { piece, kind, mass, hit_points, rest }` is one body: put it at ground height + `rest`. `hit_points` 0 = never
breaks. `Group { toys, places }` is many bodies; equal ones are stored once, so share their meshes. `Group::frozen()`
turns it into one still `Piece`.

## Decisions

- Figures, trains, pencils and roads point to `-Z`; books lie with their spine to `-X`.
- Letters, titles, ticks and pictures are geometry, so they are sharp from a car's height. They never share a plane
  with what is below: carved, or 0.03 above, or cut into the same surface (`geom::carve::{carve, stamped, inlay}`).
- Brick solids leave out the studs, so stacks rest exactly. A letter block is one plain box for the same reason: with cut
  corners each side has eight of them, physics keeps four for a contact, and the block creeps and turns.
- What lies on a road ends at most 0.02 above the ground, all of it: wheels stand on the ground and go through whatever is
  higher. So drawings are 0.006 thin with 0.00018 between two strokes, playing cards are let into the floor, and
  `prints::lying` presses a sheet flat and keeps its curls only in the light. Sheets never lie on top of each other.
- `geom/` is a small modelling kit: triangulation (`poly`), profiles, sweeps, turned bodies, extrusions with bevels,
  bending, `Blob` (round things that melt into each other, for the dinosaur), `paint::divide` (two colours with a
  sharp border), and `check::analyze`, which every test uses to find open edges and flipped triangles.
- The track's solid is one closed mesh per run without seams. Wheels are rays, so a joint would be felt; there is none.
- Bodies do feel the triangles: colliders of tracks need `TrimeshFlags::FIX_INTERNAL_EDGES` (`solid_collider` in
  the level sets it by `GroundSurface::PlasticTrack`), or a car that slides along a rail stops dead at a seam.
- Rails are 2.0 high, outside of curves up to 3.8 (radius 36 and less), and that wall goes on for 10 before and behind
  the curve before it comes down (`track/settle.rs`). Wheels look for the ground from up to 1.92 above it; a lower rail
  lifts a wheel that is pressed against it. Straight rails stay low, so that guns fire over them. The wall does not lean
  in at its top: wheels are rays from above and would take an overhang for the ground. The climbing help of the cars
  (`core_sim/src/vehicle`) leaves `GroundSurface::PlasticTrack` alone, or it would lift a car over any rail.
- A road leans around its middle, so beside the middle it goes up or down while it twists. `ease_lean` spreads the
  twist over 40 units; within the 9 units in which a curve begins it threw cars at 80 units/s with ten times their weight.
- A climb that levels out lifts cars off when `speed^2 * change of grade / length` is more than gravity (40). Spirals of
  `Walk` round their ends over 52 units, which is good for 68 units/s with 75 of height in one and a half turns.
- Along an apron the rails run out sooner than the road, or their ends would stand at the lip like two kerbs.

## In the room

`crates/arena_bedroom/src/level/dress/toys.rs`: one function per corner. Whatever is solid stays off the roads and off
the floor grid; flat things (`show`) have no solids. `lighter` and `lighten` take triangles out of things nobody
gets near.
