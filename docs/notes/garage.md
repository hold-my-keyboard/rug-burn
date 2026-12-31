# garage: build your car

Files: `crates/client_garage/src`, meshes and card drawings in `crates/asset_gen/src/garage`. What other parts of the client
also need lives in `crates/client_base/src`: `parts.rs` (the parts), `bench.rs` (`Cue`, `Turntable`), `music.rs`.

## How it works

| File | What it does |
| :-- | :-- |
| `lib.rs` | `Section` (open tab), `Pointed` (part under the pointer and the build it would give), keeps `prefs::PlayerBuild` equal to the draft while that is legal |
| `client_base/src/parts.rs` | `Slot` and `Part`: every part as one type, dry lines, why something cannot be bolted on |
| `draft.rs` | `Draft`: the build on the turntable, undo and redo, `verdict(part)` |
| `facts.rs` | bars, pros and cons, all computed from `VehicleStats`, weapon specs and `GroundSurface` |
| `shelf.rs`, `share.rs`, `saves/` | saved builds as RON files, share codes, the Saves page |
| `paint/` | the paint shop: `mixer` (colours, coat), `stickers`, `knobs`, `sheet` (sticker pictures), `random` |
| `screen.rs`, `cards.rs`, `dash.rs`, `icons.rs` | the interface: left panel, right panel, footer |
| `portraits.rs` | the drawings on the cards, made in the background from the real models by `asset_gen::garage::portrait` |
| `set.rs` | the workbench, its sun, sky and desk lamp, the motors that hop to their pad |
| `asset_gen/src/garage/light.rs` | everything of the set that is there for the light: window, blinds, light bar, shelf with its strip |
| `stage.rs`, `drop.rs`, `touch.rs` | turntable and camera; parts that fall, bounce and shake the springs; clicks on the car |
| `choreography.rs` | moves camera, desk lamp and car with the song: a profile per class, a view per section and cue of its timeline |
| `show_off.rs` | what a new part does once it sits: the gun looks about and spins up, the rack opens, the fork lifts; nothing is fired |

Data folder: `$GAME_DATA_DIR`, or `rug-burn` in the user's data folder. Scripted runs keep saves in memory.

## For others

* Sounds: read the message `client_base::bench::Cue`; `client_base::bench::Turntable` is the platter, its rotation is the
  motor's speed.
* `ui::plane` (a knob on a field), `ui::ClipboardAccess`, `ui::ToastInset` (how far from the top messages appear) and
  `ui::Pad` (the gamepad in use) came with the garage, see their files.
* `PaintJob::factory(shell)` is the paint a shell is sold in; `Loadout::stock` uses it. `Decal::side_spot(shell)` is
  where a sticker sits whole on the side of a shell, as measured on the models.
* `asset_gen::garage::portrait` draws any model without a graphics card, `cast` lists what it can draw.

## Decisions

* A part that cannot be bolted on is greyed out with the reason. A part that only breaks the budget can be fitted:
  swapping two heavy parts would otherwise need a detour. The game keeps driving the last legal build.
* Another shell comes with the parts it had last time (or stock). A name and paint job of the player's own come along.
* The bench stands at `stage::HOME`, 20 m outside the bedroom, turned so that the bedroom's sun comes in through its
  window, from the right and a little from the front. `stage::FACING` and `asset_gen::garage::TO_SUN` belong together,
  a test compares them with `arena_bedroom::plan::SUN_DIRECTION`.
* The car is lit like a model in a photographer's studio:
  * Key: the sun through the one open casement. It falls on a strip 22 wide with the turntable in it. The casement in
    front is shut by a blind, so the air between camera and car is dark (lit dust there lay over the car like milk),
    the one behind throws stripes on the paint jars. Tests in `light.rs` check all three.
  * The long line on the flank is the mirror image of the light bar at the right edge of the bench. It is a mesh and no
    `PointLight`: rays find it, and it lights the flank with about 900 lux on the side.
  * Rim: a strip below the shelf on the back wall. Its board hides it from the camera, not from the car.
  * Fill: the desk lamp, from the left and the front, about a quarter of the sun.
  * Exposure by hand (`stage::STUDIO`, `render_rt::lens::Studio`): the meter opened up on the black platter and burnt
    the car out. It also takes a share off the glow and most of the light in the air. It goes away with the garage.
* Rules for whoever changes the light: every glowing thing needs a tint of its own (things of one `Surface` become one
  mesh, and a mesh is one lamp); no lamp may stand inside the box of a glowing mesh, or that mesh becomes its lens and
  gives no light; keep one `SkyPortal`, the air knows only the window nearest to the eye.
* A side that gets a sticker is turned 14 degrees into the sun (`stage::INTO_SUN`), straight on it would be dark.
* The field for the place of a sticker shows this side of this car, drawn from the boxes and wheels in `shells.rs`
  (`paint/art.rs`), stretched like the numbers of the sticker: the knob stands where the sticker sits.
* An undo that brings back another car brings its file along (`draft.rs`, `Step`). Otherwise "Save" wrote the car that
  had come back over the file of the one that was loaded last.
* Parts fall about a quarter as fast as in reality for their size, else nobody would see it. Nothing on the car is
  scripted per part: weight decides how far the springs give.
* The nook is dark (petrol walls, wooden ceiling, black lacquer on the platter): glossy paint shows what stands round
  it, with cream walls red looked like salmon.
* The song of a class says what the camera does, through `client_base::music::GaragePlayback` and the
  `.timeline.json` beside the song. A hand on the car or the camera has priority: the choreography waits until
  nothing has been touched for `IDLE_RESUME_SECS`. The paint shop keeps its own view, there only the lamp and the
  car move, a fifth as much. A song without a timeline gets an even one.
* Pictures on cards are drawn on the processor from the game's own models (ink outline, three tones), so they never
  show something else than the game does.
