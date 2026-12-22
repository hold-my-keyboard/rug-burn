# Camera and input

Files: `crates/game_client/src/camera/`, `crates/game_client/src/input/`.

## Order in a frame

`PreUpdate`: keys, mouse and pad become `Action`s, `Grip` decides whether the car or a menu gets
them, `LookInput` turns the view. `FixedUpdate`: `input::drive` writes `DriveInput`, with the aim of
this very frame. `PostUpdate`, set `MoveCamera`: choose the view, follow the *drawn* (interpolated)
car, work out `Aim`, feel the cues of the frame, place the lens.

## How it works

| File | |
| :-- | :-- |
| `moments.rs` | `Director` picks a `View`: fly-in, drive, wreck, killer, spectate, finale. Knows nothing about lenses. |
| `rig.rs` | Springs around the car. Exact solutions, so 30 and 240 frames per second give the same path. A steadily moving car is followed without lag; only acceleration shows. In turns the car leads by up to 24 degrees, in slides and jumps the view leans to where the car really goes. The view never turns faster than 4 radians per second: a car that spins does so in the picture. Also the slow circle around a wreck or the winner. |
| `framing.rs` | Distance, height and field of view from the shell table. No numbers per vehicle. The rear wheels always stand 93 % of the way down the picture, so tall vehicles are further away, and a truck that tows its sentry as well. The vertical angle is fixed (46 degrees, more with speed and boost, up to 66 with a wall in the back), the horizontal one is capped at 122 for 32:9. |
| `boom.rs` | The arm: a ball is swept from over the roof to the lens. Walls pull in at once, corners are seen coming, slim things (chair legs) may pass for 0.4 s. It backs out again as far as there is room. Under a strap, a shelf or the edge of a drawer it ducks: up to 9 degrees lower, when that wins more than 1.5 units. A sweep never begins in touch with what is overhead (`SKIN`), or it would end where it starts. |
| `follow.rs` | Puts all of this together, once per frame. The lens rises over the roofs of cars and wrecks below it. With a wall at the car's bumper it rises 2.2 over the arm and looks 8 degrees further down, so one sees the car and the ground in front of it, not only its roof. |
| `cover.rs` | Six points on the car. If less than four can be seen (a track edge, a ramp), the lens moves in until it is in front of whatever hides them, along its line of sight, so the aim stays. |
| `aim.rs` | The gun turns to the point under the middle of the picture. `Aim` tells the HUD the point, the car under it, where the gun really points, what stops the shot (cannon shells are followed along their arc) and where to aim at the rival nearest to the crosshair. |
| `assist.rs` | Gamepad only, and only with the setting: the stick slows down on a rival, follows him a little, and the gun is nudged by at most 1.3 degrees. |
| `shake.rs`, `senses.rs` | Cues become trauma and kicks by distance and strength; also drives `ScreenFx`: how strong and for how long. An electromagnetic pulse is all there only when it strikes, then half of it stays. Where on the screen it shows is up to `screen_fx.wesl` (effects, lens): red and static belong to the edges. |
| `optics.rs` | Field of view and `LensFocus`: sharp on car (with its trailer) and target, little blur while aiming. |
| `free.rs` | F8: WASD or stick, E/Q up and down, Shift fast, wheel sets the speed, fire buttons zoom, F stops the world (offline). It flies through furniture, but stays inside the walls of the room. |
| `orbit.rs` | Developer builds: `GAME_ORBIT` takes close pictures of the own car. |
| `ride.rs` | Tests with the whole chain without a window: keys in, simulation, interpolation, camera out, at uneven frame rates. |

Input: `bindings.rs` (what is bound to what, rebinding), `curves.rs` (stick shapes), `grip.rs` (who
has the keys and the pointer), `look.rs`, `pads.rs` (the pad in use), `rumble.rs`.

## For others

* `View` says whose picture it is. Hide the whole interface in `View::Free`.
* A picture that does not continue the last one: `CameraRig::cut`. It also sets `Upscaler::reset`.
* Which key: `Bindings` (serialisable resource), rows `Control::ALL`, `Listening::start` to rebind,
  `Rebound` message as the answer.
* Read `Action`s from the `Controls` entity; ask `Grip::pressed` for anything that must not react
  while a menu is open. `ActivePad::in_use` says whether to show gamepad glyphs.
* New cues that should be felt: one line in `Witness::feel` (camera) and one in `rumble.rs`.
* What has no solid is air for the lens. Cloth that hangs where cars drive has to get out of the way by itself:
  `arena_bedroom::hanging` pulls up the hems between the lens and the car, and takes both from `LensFocus`
  (`distance - range` ends one unit before the car's rear bumper). Loose things with a solid (shoes, toys) are walls.

## Decisions

* The mouse moves the view at once, without smoothing. The view swings back behind the car after
  1.4 s without the mouse (0.7 s with a stick), never while the trigger is held or the car stands.
* Looking back, a respawn, a change of whom we watch and any jump of the lens over more than 3 units
  are cuts, not movements.
* The wreck camera follows the burning shell through the air (`vehicles::Wreck`). It turns until the
  one who did it is in the picture behind the remains, then shows him, unless the next car comes in
  less than a second. Between things it has no room to turn: after 0.35 s with less than half of its
  distance it cuts to the side (of 12, from three heights) with the most room and stays there.

## Measured

Six automatic matches, 16,300 frames of driving: the lens
never came closer than 0.58 to anything solid; the middle of the car was hidden in 0.2 % of the
frames and below the edge of the picture in 1.2 % (backed into a corner). At 1080p the car jitters by
1 pixel (middle) to 2.5 pixels (95 %) between frames. The sweeps cost 4 microseconds, 54 at worst in
99 of 100 frames. Keys, mouse, pause, F8 and a simulated gamepad were tried in the real window.
