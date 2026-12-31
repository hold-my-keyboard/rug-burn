# client: everything from starting the program to driving, and back

Files: `client_ui/src`, `client_menus/src`, `client_base/src/{prefs,state.rs,cli.rs,flow.rs,music.rs}` and
`game_client/src/{flow,app.rs,main.rs,capture.rs,film.rs,crash.rs}`.

## Where things are

| | |
| :-- | :-- |
| `state.rs` | `AppState` and its sub states: `LoadPhase`, `MenuPage`, `MatchView`, `PauseState` |
| `flow/` | `Go` messages (the one way to change the screen), the curtain, loading with shader warm-up, starting, pausing and ending matches, following the server. `flow/tests.rs` plays ten matches in a row and counts what is left behind |
| `prefs/` | what the player can set, one resource per group; saved as `settings.ron`; window, frame limit and tier |
| `client_ui/src/` | the kit: theme, stickers and icons (`art/`), widgets, one focus for mouse, keys and gamepad. Documented at the top of each file, shown by `--scene ui` |
| `client_menus/src/` | the screens. `stage.rs` is the 3D scene behind them, `rows.rs` the lines of settings and rules. `lobby/` has a page for the door (host or join) and one for the room |
| `film.rs` | `--film`: every picture in full quality with its sound, handed to `ffmpeg` |
| `crash.rs` | what the player reads when the game cannot go on; the details go to `~/.local/state/rug-burn/crash.txt` |

## Decisions

* The kit is built on Bevy's headless widgets. A `Skin` (colours, sticker depth, tilt) plus `Motion`
  (animated 0..1 values) is drawn by one system, so every widget moves the same way.
* Lettering and icons are drawn at start with `tiny-skia` from the font's outlines, with a die-cut rim.
  No image files, sharp at every size.
* The layout is drawn for a 1080 px high window; `UiScale` follows the real height. Every screen goes
  through `ui::screen(name, content)`, which keeps it in a centred 21:9 area.
* Layers of the interface are `NavScope`s: screens 0, panels 5 (settings, rules; the screen below hides),
  dialogs 10, 100 swallows all keys (curtain, "press a key"). Arrows never leave the top layer.
* The curtain (`flow::Curtain`) covers every change of scene. Menu and lobby share one scene, so nothing
  closes between them. `hold` keeps it closed until something is ready. A match opens it when the cars
  are complete and nothing is left to compile (10 s at most); offline the countdown waits for it.
* The pause and every open dialog belong to the screen they were opened on. `clear_the_table` in
  `flow/curtain.rs` ends them with every change of screen, so nobody has to think of it.
* `--mode`, `--minutes`, `--combatants`, `--skill` and `--seed` also fill in the match setup and the lobby,
  for this run, and the car of `--shell` is the player's car (`PlayerBuild`) from the first frame on. The
  file keeps the player's own rules and car (`Profile::kept_rules`, `kept_build`).
* The network hears of every change of `PlayerBuild` at once, the first time in the first frame
  (`bring_the_car` in `flow/online.rs`). Nobody else has to send it: whoever joins a match that is already
  running gets a seat without ever seeing the lobby.
* The way into a match on a server (`Go::NetMatch`) only leads there while the server plays. If the line
  breaks while the curtain closes, it leads to the lobby, which says why. The whistle and the numbers of the
  last match are still around when the next one begins; `Seen::running` in `flow/online.rs` keeps them from
  being taken for its end.
* After a broken line the game knocks again by itself for about twenty seconds (`net_sync`). The lobby says
  that the line broke (`LineBroke` in `client_menus/src/lobby/mod.rs`), and the reason when nobody opens any more.
* A system that is run by hand again and again (`start` in `flow/session.rs`) is registered when the game
  starts. Otherwise its first use leaves something in the world, and "ten matches in a row" fails.
* The loading screen comes before the big shaders (`flow/shaders.rs`) and before every other long job
  (`LoadPhase::Window`): Bevy stops the game until the shader that fills the window is compiled, the same
  threads make models, textures and furniture, and whoever asks first is served first. In the test of 21
  December one window was black for about nine seconds, most likely behind the models and the furniture.
* Files that no version has used for three weeks leave the cache after loading (`tidy_up` in
  `flow/loading.rs`), not before: after a long break those of this version are old too, until they are read.
* A full graphics card lowers the picture instead of ending the game (`crash/relief.rs`): three steps, for
  this run only, never saved as the player's choice. Not with `--bench`, that ends with an error. The
  settings page shows and changes what was chosen (`GraphicsPrefs::chosen`), not what is left of it.
* The cars behind the menus stand in the gap between the whale and the posts of the orange track
  (`CAR_SPOT` in `client_menus/src/stage.rs`). It fits one to twelve cars and the podium, but nothing more. The tests
  there measure it in the real room and fail when new furniture stands in it or hides a car. The cars
  stand `PILE` above the ground that wheels touch, or the drawn pile would hide their wheels.
* The title screen is cut to the title song (`client_menus/src/tour.rs`). `client_base::music::TitleBar` says which
  bar is heard, and every `Shot` begins on one; the picture goes dark for half a second around a cut. With the music
  off, or with a recording of another length, a clock of the same length keeps the time. Whoever changes the song
  has to look at the shots again. The tests measure in the real room that every car stands free and that nothing
  gets between it and the camera. `tools/game test client_menus tour::tests::views --run-ignored only --no-capture`
  prints what can be seen around every car.
* In the lobby the camera is as close as the list of players allows: a row of four fills what is free of the
  picture. Name tags hang right over the roofs. Where two would cover each other, the one of the car further
  back goes up.
* The views behind the menus are composed for 16:9. `fit` in `client_menus/src/stage.rs` lets a narrower window show as
  much from side to side, or cars would slide under the menus.
* The clipboard is that of the desktop (Bevy's feature `system_clipboard`). Text fields use it by themselves,
  buttons through `ui::ClipboardAccess`. A scripted run gets a scrap of paper instead.
* The lobby shows the address friends have to type, with the port only when it is not the usual one. Texts
  that depend on the server stay empty until it has spoken (`head_count`, `missing` in `lobby/room.rs`).
* The pause menu stands a little above the middle, so that the instruments can be read.
* Up and down lead to the best widget anywhere above or below, not only straight ahead (`client_ui/src/neighbour.rs`).
  Before, the last line of the match setup was a dead end, and in the garage the arrows never reached the
  buttons at the lower right. A line made with `rows::row` is `Labelled`: its label counts as part of the
  first widget, so the arrows do not pass it.
* The arrows reach a stepper only through `navigate` in `client_ui/src/nav.rs`, as `UiAdjust`. A widget that reads the
  same key by itself would move twice.
* The loading screen counts the parts of a long job. When the start puts new files into the cache (first
  start, or first one after an update), it says so after 8 s (`makes_new_things` in `flow/loading.rs`).
* Offline, pausing stops `Time<Virtual>`. The interface runs on `Time<Real>`.
* The results screen copies the numbers into its own `Report`, then the match is gone.
* The settings write straight into the resources of `prefs`. A section of the file that cannot be read
  falls back to its defaults, the others still count. Numbers that make no sense are brought into range
  (`prefs/limits.rs`): people edit the file by hand, and nobody after that expects a window without height.
* A scripted run (`--shots`, `--frames`, `--bench`, `--offscreen`) reads and writes no settings and has no
  curtain, so the same arguments give the same picture. Frames count from the end of loading. If a picture
  never comes from the graphics card, the run ends with an error (`LATEST` in `capture.rs`).

## Adding to it

* Something to load: a line in `JOBS` in `flow/loading.rs`: a sentence for people, a weight, and a function
  that gives (done, total). Begin the work in `OnEnter(LoadPhase::Assets)`, not in `Startup`: before that the
  loading screen itself is on its way into the window.
* Something whose shaders must be ready before the first match: spawn it in `OnEnter(LoadPhase::WarmUp)`
  around `WARM_UP_SPOT` with a `WarmUpEntity`.
* A setting: a field in `prefs`, a row in `client_menus/src/settings`. Nothing else, it is saved by itself.
* A list that scrolls: `ScrollArea`, and `ui::more_below()` right behind it. The rows then fade out at the
  lower edge while more of them wait below.
* A screen that needs other people or a finished match: made-up ones in `client_menus/src/samples.rs`, only in
  developer builds, `--page room` and `--page results`.
