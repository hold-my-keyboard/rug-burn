# HUD

Files: `crates/client_hud/src`. On the graphics card it costs 0.03 ms at 1920 x 1080 and 0.08 ms at 3840 x 2160.

## How it works
* Nothing in the HUD is a Bevy UI node. `ink` is a small drawing kit: rounded and leaning boxes, ring segments, letters, icons, a
  map of the room, all signed distance fields. Every frame the list is wiped and written again (`Ink::wipe`, then one system per
  widget), copied to one storage buffer and drawn with one instanced draw call after post-processing and before Bevy's UI, so
  menus, dialogs and toasts lie on top.
* Why not Bevy UI: it has no text outlines, and a gauge that moves every frame would run layout every frame.
* `stage.rs` holds the layout: design pixels (window = 1080 high), the centred 21:9 area, scale, opacity and minimal mode from
  `prefs::HudPrefs`. Three kinds of pens: `Canvas::hung(anchor)` in a corner, `Canvas::instrument(anchor)` the same for the
  dashboard (slides in when the player sits in a car), `Canvas::spot(point)` for marks on something in the world.
* Everything is read from components that are replicated, from `MatchState` and from `FxCue`. `roster.rs` collects who is who and in
  which colour; ask it instead of asking for a team. `eye.rs` turns places in the world into places on the screen.
* Letters come straight from the font files (`ink/font.rs`), icons are built from shapes in code (`ink/icon.rs`). Look at all icons:
  `GAME_ICON_SHEET=/tmp/icons.pgm tools/game test client_hud icon_sheet`.

## The two clever parts
* **Radar map** (`ink/chart.rs`, `KIND_MAP` in `ink.wesl`): when an arena has been built, a background task cuts all static
  colliders into columns, two per unit, and keeps up to eight floors per column on which a car fits. The shader looks for the highest
  floor that is not above the car's head, so from the rug you see below the desk and from the desk down on the rug. Track
  overhead stays visible in orange. New furniture shows up by itself; puddles and props are left out. Of the pickups the
  fuel bottles are not marked: they are everywhere and would cover the map.
* **Damage silhouette** (`silhouette/outline.rs`): the car's own model seen from above, cut by its `Part_*` nodes, turned into distance
  fields in the background. Without a model the hull boxes of the shell table do the same.

## Rules of the look
* Dark plate, cream edge, ink rim: readable over the white bed and under it. `Pen::plate` draws it; never put something light below a
  dark face, it shines through while fading.
* Yellow is always the player. Friends are round, rivals are pointed, so colour is never the only sign. With "colour-blind" rivals are
  orange instead of red and health goes blue, yellow, orange.
* The middle third of the screen belongs to the crosshair and the road. Nothing lasting goes there.
* A rival who has the gun colours the crosshair, also when the crosshair is only beside them. The small ring that runs after it shows
  where the gun points.

## A new widget
One file, one system `draw(mut canvas: Canvas, ...queries)`, added to a chain in `client_hud/src/lib.rs` at the right depth.

## Who sits where
* Large instruments in a narrow window would run into each other. `Stage::below_bar` and `Stage::above_plates` say how far something
  has to move; the kill feed, the status chips and the overlay ask them.
* The crosshair stands about 162 above the middle of the screen, where the aim line meets the picture; `Aim` says where. Middle
  column, in design pixels below the crosshair: "WEAPONS IN 5" 90, missile warning 178. From the middle of the screen: "WRECKED
  NAME" -50, flip hint 214, and the countdown and GO! -330, above the crosshair, or they would cover the road at the start. From
  the match bar down: announcer 106 to 194 (its second line to 233), wrong-way sign 245. Lower edge: wreck card -62, the line
  "WATCHING NAME" -20, or -152 while the card is there: above it stands the car that is watched.
* The words of the announcer cover a gate or a zone behind them. `Announcer::covers` says where they are; the mark of the goal
  (`goals.rs`) moves out below them and points up to its place. New marks that must be seen should ask, too.
* The kill feed measures its longest line. If that does not fit beside the match bar, the whole feed sinks below the bar and stays there
  until it is empty.
* The boxes of the teams beside the clock: colour of the team, name at the outer end, points at the clock. The own one has its name in
  yellow and "YOUR TEAM" below it (not in King of the Dresser, where the plate of the zone hangs).
* At the start of a race weapons are locked (`MatchState::weapons_locked_for`): grey plates with LOCKED, the seconds below the crosshair,
  and both plates light up when it is over.
* Dial: the outer arc is the speed, the thin line at its edge the engine speed, red at the limit. The cells around it are the boost tank, which also pays for the move in
  the air and the rocket. They blink red when a boost is asked for and none comes.
* Two shields: NEW CAR (cream) ends with the first shot, SHIELD (mint) comes from a pickup and does not.
* Without a car, and in every view but the driver's own, the dashboard slides out. In the free camera nothing is drawn at all.

## Try it
* F3 or the setting shows the performance overlay. "Instruments" is the HUD's own time on the processor, the median of 170 frames, from
  wiping the sheet to the overlay itself; other systems that run in between count too. The pass `hud` is in the report of `--bench`.
* Pictures of every mode: `tools/game shot captures/a.png --scene match --mode race --autoplay --shell thimble`. States that need a hand on
  the controls (Tab, F3, options, effects) work through the remote control: change `HudPrefs` or the car's `Status`, then take a picture.
