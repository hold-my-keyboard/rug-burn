# Camera and input

Files: `crates/client_camera/src/`, `crates/client_base/src/input/`.

## Order in a frame

`PreUpdate`: keys, mouse and pad become `Action`s, `Grip` decides whether the car or a menu gets
them, `LookInput` turns the view. `FixedPreUpdate`: `drive` (`client_camera/src/hands.rs`) writes `DriveInput`, with
the aim of this very frame. `PostUpdate`, set `MoveCamera`: choose the view, follow the *drawn* (interpolated)
car, work out `Aim`, feel the cues of the frame, place the lens.

## How it works

| File | |
| :-- | :-- |
| `moments.rs` | `Director` picks a `View`: fly-in, drive, wreck, killer, spectate, finale. Knows nothing about lenses. |
| `rig.rs` | Springs around the car. Exact solutions, so 30 and 240 frames per second give the same path. A steadily moving car is followed without lag; only acceleration shows. In turns the car leads by up to 24 degrees, in slides and jumps the view leans to where the car really goes. The view never turns faster than 3.6 radians per second: a car that spins does so in the picture. Also the slow circle around a wreck or the winner. |
| `framing.rs` | Distance, height and field of view from the shell table. No numbers per vehicle. **Two directions start at the eye**: the *aim line* meets the floor 80 units ahead, guns, marks and crosshair go by it. The *picture* looks further down (`dip`, 7 to 10 degrees) and the eye sits higher around the car than straight behind the aim line (`lift`). So the ground can be seen from 1.0 to 1.65 car lengths ahead of the nose, the car stands low in the middle, and the crosshair about 162 design pixels above the middle. The rear wheels are never lower than 93 % of the way down, so tall vehicles are further away, and a truck that tows its sentry as well. The vertical angle is fixed (48 degrees, 3 more with speed and 5 with boost, up to 68 with a wall in the back), the horizontal one is capped at 122 for 32:9. `Taste` is what the player set in Settings, Driving. |
| `boom.rs` | The arm: a ball is swept from over the roof to the lens. Walls pull in at once, corners are seen coming, slim things (chair legs) may pass for 0.4 s. It backs out again as far as there is room. Under a strap, a shelf or the edge of a drawer it ducks: up to 19 degrees lower, which lays the arm flat, when that wins more than 1.5 units. A sweep never begins in touch with what is overhead (`SKIN`), or it would end where it starts. |
| `follow.rs` | Puts all of this together, once per frame. The lens rises over the roofs of cars and wrecks below it. With a wall at the car's bumper it rises 2.2 over the arm and looks 8 degrees further down, so one sees the car and the ground in front of it, not only its roof. |
| `cover.rs` | Six points on the car. If less than four can be seen (a track edge, a ramp), the lens moves in along its arm until it is in front of whatever hides them. The view keeps its direction. |
| `aim.rs` | The gun turns to the point that the aim line hits. `Aim` tells the HUD where the crosshair stands, the point, the car under it, where the gun really points, what stops the shot (cannon shells are followed along their arc) and where to aim at the rival nearest to the crosshair. **Close is good enough** (`Gun::hold`): a rival within 4 degrees of the crosshair gets the gun to itself, lead included, and from 7 degrees on nothing happens. |
| `assist.rs` | How close is close (`pull`), for mouse and stick alike. The view of a mouse is never moved. A thumb gets two things on top: the stick slows down on a rival and follows them a little. "Aim assist" in Controls switches all of it off, "Aim help" in Driving makes the circle wider or smaller. |
| `shake.rs`, `senses.rs` | Cues become trauma and kicks by distance and strength; also drives `ScreenFx`: how strong and for how long. An electromagnetic pulse is all there only when it strikes, then half of it stays. Where on the screen it shows is up to `screen_fx.wesl` (effects, lens): red and static belong to the edges. |
| `optics.rs` | Field of view and `LensFocus`: sharp on car (with its trailer) and target, little blur while aiming. |
| `free.rs` | F8: WASD or stick, E or Space up, Q down, Shift fast, wheel sets the speed, fire buttons zoom, F stops the world (offline). It flies through furniture, but stays inside the walls of the room. |
| `hands.rs` | From the hands to the car: pedals, the side keys, the help along the tracks, where a flying car's nose and the gun point. |
| `orbit.rs` | Developer builds: `GAME_ORBIT` takes close pictures of the own car. |
| `tv.rs` | Developer builds: `GAME_TV` films the own car from beside its way with a long lens, for films of a match. |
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

* In the air the view is also the stick: a flying car's nose follows where its driver looks. While the handbrake is held the
  view goes free, the car keeps its line and only the gun follows. Afterwards the view returns to the nose quickly.
* The mouse moves the view at once, without smoothing. The view swings back behind the car after
  2.0 s without the mouse (0.9 s with a stick), never while the trigger is held or the car stands.
* Aiming and seeing are two directions. With one, either the crosshair lay on the car's own roof or the road
  in front of the car was hidden behind it, and nobody could line up with a track. Whatever turns the view
  works on the aim line; only `CameraRig::arm` and `CameraRig::lens` know about lift and dip.
* The picture hardly opens with speed. A picture that stretches makes a car feel fast and a track hard to hit.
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
