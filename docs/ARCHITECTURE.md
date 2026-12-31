# Architecture

Rug Burn is a Cargo workspace on Bevy 0.20.1 and Vulkan. The full design brief is in
[BRIEF.md](BRIEF.md).

```
core_sim ──► asset_gen ──► render_rt ──┐
   │             │             │       │
   │             └──► arena_bedroom ◄──┘ (render_rt only with the `visuals` feature)
   ├──► bot_ai            │
   └──► net_sync ◄────────┤ (arena without visuals, bots)
                          ▼
client_base ──► client_ui ────┬──► client_hud, client_garage, client_menus ──┐
     └──► client_cars ────────┼──► client_vfx, client_audio ─────────────────┼──► game_client  (binary `rug_burn`)
               └──► client_camera (──► client_hud) ──────────────────────────┘
net_sync also builds the dedicated server, binary `rug_burn_server`.
sound_gen is used only by client_audio, sound_files also by client_base and client_garage. Both know nothing about the others.
vendor/room_solari = Bevy Solari 0.20.1 with our changes, used only by render_rt.
```

| Crate | Job | Must never |
| :-- | :-- | :-- |
| `core_sim` | Rules: vehicles, weapons, damage, pickups, modes, on Avian physics at 60 Hz | draw, play sound, read input devices, open sockets |
| `asset_gen` | Meshes, collision shapes, UVs, textures; loads the Blender models | depend on the renderer |
| `sound_gen` | Recordings that follow a car, the table of all sounds, the real-time mixer | know the game or Bevy |
| `sound_files` | The recorded sounds and songs: reads their manifests and the timelines of the songs, decodes them, packs them into one file for a release | choose or mix sounds |
| `render_rt` | Everything between a list of meshes and the picture | know about gameplay |
| `arena_bedroom` | The bedroom: layout, props, hazards, lights, navigation graph | contain mesh generators (they belong in `asset_gen`) |
| `bot_ai` | Turns the world into `DriveInput` for bots | touch vehicles in any other way |
| `net_sync` | Server, prediction, interpolation, lobby | contain rules |
| `client_base` | What the parts of the client share: command line, screens, settings, keys, and the types by which they talk | draw or play anything |
| `client_ui` | The interface kit: buttons, lists, dialogs, letters, icons | know a screen of the game |
| `client_cars` | Cars, items and shells as one sees them; the viewer | change the simulation |
| `client_camera` | The camera, and driving where it looks | |
| `client_audio`, `client_vfx` | What is heard; fire, smoke, sparks | |
| `client_hud`, `client_garage`, `client_menus` | One screen each | use another screen: what they have in common belongs into `client_base` or `client_ui` |
| `game_client` | Puts all of it together: window, loading, starting matches, going from screen to screen | change the simulation except through `DriveInput`, `StartMatch`, `EndMatch` and `NetCommand`, and the same goes for every `client_*` |

The arena is data (`arena_bedroom/src/level`) and becomes a world through Bevy scenes: `scenes.rs` has one `bsn!`
function for each kind of solid, hazard, pickup pad, mover and loose thing, `light.rs` one for each lamp.

## One tick

`FixedUpdate` runs `SimSet::{Flow, Input, Status, Control, Weapons, Projectiles, Hazards}`, Avian steps
in `FixedPostUpdate`, then `SimPostSet::{Impacts, Damage, Death, Scoring, Cleanup}` react
([schedule.rs](../crates/core_sim/src/schedule.rs)). Exactly 60 ticks per second, whatever the frame
rate. Gameplay code lives in these sets and uses `units::TICK`, never frame time.

## Who decides

`SimRole::Authority` is offline play and the server: it decides damage, scores, spawns, pickups and
bots. `SimRole::Client` is a network client: it runs the controller for its own `Simulated` vehicle and
shows what the server says about the rest. Systems that decide something run under
`run_if(is_authority)`. Systems that move the player's own vehicle must also run on clients and must be
deterministic: no `HashMap` iteration order, no wall clock, no unseeded randomness (`SimRng`).

## Entities

* **Seat** (`Combatant`, `Loadout`, `Score`, `RespawnTimer`): one per human or bot for the whole match.
* **Vehicle** (`Vehicle { slot, shell }` plus state components): comes and goes with every respawn.
* `SlotId` is the link between them, and the only identity used in messages, scores and netcode. Never
  put an `Entity` into anything that is sent, saved or shown.
* **Props** carry a `PropId` that is the same number in every copy of the game.
* The entity origin of a vehicle is on the ground under its middle; `-Z` is forward.

## Data flow

```
keyboard, gamepad ─┐
bots ──────────────┼─► DriveInput ─► core_sim ─► components (Transform, Health, Wheels, Turret, ...)
network ───────────┘                     │
                                         └─► FxCue messages (one-shot events)
                                                   │
        HUD, sound, particles, camera shake, debris┘   read only
```

Presentation reads components for things that last and `FxCue` for things that happen. It never
writes simulation state. The server forwards cues, so a networked client needs no special cases.

## Units

One world unit is one centimetre of the real bedroom ([units.rs](../crates/core_sim/src/units.rs)).
Cars are 5 to 11 units long, the room is 480 x 420 x 250. Gravity is 40 units/s². The speedometer shows
scale km/h.

## Surfaces instead of materials

Nothing outside `render_rt` creates a material. A mesh carries a `Surface` (kind, colour, seed) and
`Surfaces::get` turns that into shaders and textures. Spawn everything visible with
`visual(mesh, &surface)` or `visual_lods(...)`, so it exists in the raster passes and in the
ray-traced scene.

Everything solid comes from an `asset_gen::Piece`: visible parts and collision shapes made by one
function from the same numbers. The server asks for `Detail::SolidsOnly`.

## Files at run time

`asset_gen::assets_dir()` is the one place that knows where `assets/` lies: `$BEVY_ASSET_ROOT`, else beside the
program, else the workspace. A release (`tools/game release`, built with `GAME_RELEASE` set) does not know the workspace.
It has the recorded sounds in one file, `assets/audio.pack`, and a folder `cache` beside the program with everything
that takes long to make. `asset_gen::cache` looks into the player's own cache first, then there, and never writes there.
The Arch package (`tools/game install --full`) is the same release without that cache: programs in `/usr/lib/rug-burn`, `assets` beside them as
a link to `/usr/share/rug-burn/assets`. Without `--full` the package holds the program of `tools/game play` instead.

## Code rules

* No `todo!`, `unimplemented!`, stub returns, or commented-out code. `unsafe` is denied.
* Clippy is clean with `-D warnings` (`tools/game check`).
* Files stay below about 600 lines; split by topic, not by kind.
* Comments say why, in plain words. Public items get a one-line doc comment.
* Numbers that designers tune are named constants or table fields, not literals in the middle of code.
* Game code never panics on bad data: skip the frame, log once, carry on.
* Tests run without a window or a GPU. Physics tests use the helpers in
  `crates/core_sim/tests/all/track/` and `support/`.
* Do not store what you can compute. Do not add a setting nobody asked for.
* Every name, logo, pattern and model is our own. No real brands, no shapes that are somebody's
  trademark, no lookalikes of existing characters.
