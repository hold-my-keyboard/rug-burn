# Tactical items, pickups and their shots (w-secondary)

## What is where

| Path | What |
| :-- | :-- |
| `tools/blender/toyparts.py` | Shapes: plates with holes, turned parts, hoses, coils, bolts, screws, hinges, raised and wrapped text, crown caps, liquid |
| `tools/blender/toymodel.py` | Nodes, poses (`_Open`, `_Low`), normals, checks (open edges, unknown slots), export, one contact sheet per model |
| `tools/blender/itemkit.py`, `ordnance.py`, `globs.py` | Parts that several models share: brackets, the missile and the mine, blobs of liquid |
| `tools/blender/weapons/`, `tools/blender/pickups/` | One script per model |
| `asset_gen::tactical` | Which plow a shell gets, and how far its blade slides. `mounted(item, shell)` gives the finished model |
| `client_cars::items` | Pickup pads with their items, dropped sentries, and how the towed trailer follows its truck |

`tools/game model weapons/cap_mines --preview` builds one and renders `captures/models/weapons/cap_mines.png`.

To look at them in the game's own light (`--scene viewer --model ...`):

| Words | What |
| :-- | :-- |
| `items:homing_missiles` | The item on every shell that can carry it, full |
| `items:homing_missiles,open` | The same at work, half of the rounds gone |
| `items:cap_mines,skiff,thimble` | Only on the shells that are named. Quicker, because only their paint is made |
| `pickups` | All pickups on their pads, in front one that was taken |
| `sentry` | A dropped sentry |
| `sentry:bang` | The same, shot apart after two seconds |
| `sheet:longhaul,sentry_trailer` | One car with an item from four sides |

## Decisions

- **Only the finest level is exported.** The game makes the others with a bounded error
  (`asset_gen::simplify`), and hand-made ones would not be better.
- **`X_Open` and `X_Low`** are empties next to node `X`. `X` moves from its rest place to `X_Open` while the item
  works (rack rising, tap turning, legs folding down) and to `X_Low` as the magazine empties (follower of the mine
  column, oil column, glue gauge). The Blender script decides how everything moves, no code per item.
- **Three plows instead of one that is stretched.** Rivets, arrows and the ruler would tear when stretched. The three
  sizes are at most 12 % off in width on every shell, and the blade slides on its rails to the right height.
  The tests in `tactical.rs` check the floor and the steering wheels for every shell.
- **The missile rack is flat** (0.6 high at scale 1), because every gun has to turn over it.
- **The trailer is the round of its own magazine** (`Ammo_0`): when it is dropped it disappears from the truck and only
  the hitch plate stays. The dropped one is drawn by `client_cars::items`, with `Ground` on the position of the
  `Sentry`.
- **Colours**: blue-grey brackets everywhere, then one strong colour per item, so that you see from behind what somebody
  carries: yellow with red and white missiles, yellow column with coloured caps, turquoise and pink glue, black and amber
  oil, copper tower, orange plow, light blue trailer.
- **The trailer is towed for the eye only.** For the simulation it is a part of the truck. `items/tow.rs` drags the axle
  behind the pin without slipping, looks for the floor below it with one ray and turns the wheels by the way they made.
  Trucks on show in menus tow it straight. Nobody has looked at it on ramps and behind the Slabside yet.
- **A dropped trailer rolls to its place.** The simulation puts it down straight behind the truck at once; `sentry.rs`
  starts the model where it was towed and lets it glide there in 0.35 s.
- **A sentry that is shot apart flies off in nine pieces** (`scrap.rs`), as `vehicles::LostPart` messages, which `vfx`
  turns into bouncing bodies. The entity is gone when the bang arrives, so its last pose is kept for half a second.
- **Superchargers are drawn larger** than the other pickups, to be seen from the other end of the room. The fuel bottles,
  of which there are many, are the boost model drawn small (`client_cars/src/items/pickups.rs`).
- **Pads lie on the ground, items hover over them.** The place of a pickup is 1.2 above the ground, so that all cars
  touch it; `pickups::settle` looks down from there once and tilts the pad with a slope. Seen on the floor, not yet
  on the rug, on cloth and on slopes.
- **Items grow with the distance** from the camera, up to 2.2 times from 45 units on: they stay readable across the
  room without being bigger than a car up close.
- **A tint is multiplied with the colour of its material**, in the game and in the previews. White keeps the natural
  colour, and dark materials cannot be made bright.
- **The pad is the clock of its item**: a coat button with twelve lights. Dark when somebody took it, then one light
  after the other. The last one comes on together with the item.

## Known problems

- A tank's gun that looks to the rear passes through a raised missile rack.
- `globs.OIL` is dark soda and stays that: a liquid of its own among the materials was not worth its textures.

## Where the rack stands

`rack_mount` in `shells.rs` and the deck of the shell belong together. `tools/game model weapons/fit --items` names what
the closed, the rising and the open rack cut into. That is nothing but the bolts and pads it stands on,
and on Skiff the edge of the coaming. On Dustmite, Zipline, Nightshift and Brickhouse it stands on a shelf or on rails
that follow the mount, so export the car again after moving it.
