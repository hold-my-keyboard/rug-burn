# Play testing without disturbing anybody

Everything here runs without opening a window on the desktop and without sound.

| | |
| :-- | :-- |
| `tools/game check` | format, type check, lint |
| `tools/game test [crate...]` | the small tests, seconds, no window or GPU needed |
| `tools/game test --all` | every test, with whole matches, drives and a server: about a minute |
| `tools/game shot FILE.png [game args]` | picture after 4 seconds of game time (frame 240). The very first run on a computer makes all textures before that, which takes minutes |
| `tools/game bench FILE.json [game args]` | frame and GPU pass times over 720 frames |
| `tools/game hidden [game args]` | the real windowed game on an invisible KDE desktop, for menus, input and resizing. It starts with default settings and does not touch yours, nor your saved cars |
| `tools/game online FOLDER` | a server and two real games on invisible desktops that play each other, pictures and numbers in the folder |
| `tools/game release` | makes the finished game and tries it out from another folder with an empty home |
| `tools/game play [game args]` | on your real screen |

Useful game arguments (`rug_burn --help` lists all):

* `--scene match|garage|menu|viewer`, `--mode deathmatch|teams|king|race`, `--shell brickhouse`,
  `--combatants 12`, `--skill veteran`, `--seed 7`, `--minutes 0.5`, `--autoplay` (a bot drives your car)
* `--page home|setup|lobby|settings|room|results` with `--scene menu`: that page of the menus. The last two
  are filled with made-up players. `driving`, `picture`, `screen`, `sound`, `controls` and `player` open the settings there
* `--shots "120:a.png,240:b.png"` with `--frames 250`. Frames count from the end of loading
* `--camera "x,y,z:tx,ty,tz:fov"` for a fixed camera anywhere in the room
* `GAME_ORBIT="yaw,height,distance,fov"` (environment variable, developer builds) puts the camera next to your own car
  during a match, for close pictures: `GAME_ORBIT="150,2.2,9,30"` shows it from the front right. A fifth number turns
  the camera around the car, in degrees per second
* `GAME_TV=1` (environment variable, developer builds): a camera team that stands beside the way of your car and
  follows it with a long lens. Another number finds other places
* `GAME_TOUR="bar,speed"` (environment variable, developer builds): the camera of the title screen begins at this bar of the
  song and runs so many times faster. `GAME_TOUR="0,8"` shows the whole tour in half a minute
* `--film clip.mp4 --sound clip.wav` with `--offscreen --fixed-step --frames N` films a match at 60 pictures per
  second, however long a picture takes. `clip.txt` next to it says what happened when, and where the film begins in
  the sound. `GAME_FILM_CODEC` replaces the encoder's options
* `--stems` next to `--sound clip.wav`: one more file for every group of sounds (own car, own weapons, other cars, effects,
  room, music, interface, announcer, echo), to try another balance or another song on the same fight
* `--tier baseline|recommended|extreme|raster`, `--rt off|hybrid|full|reference`, `--size 3840x2160`, `--lines 1440` for a
  picture of fewer lines than the screen, `--scale 0.67` for upscaling
* `--shaders crates/render_rt/src` takes the renderer's shaders from that folder instead of the built-in ones: to try a change
  without a build

Scripted runs advance exactly 1/60 s per frame, so the same arguments give the same match.

`tools/game` starts them on the graphics card named by `GAME_GPU`, from the environment or from a file `.dev-env` in the
workspace; without it the game takes the strongest one. It stops a run that takes longer than two minutes, unless
textures are still being made; `GAME_TIMEOUT` sets another limit in seconds.

## Driving the running game from a script

The `dev` feature (on by default) opens Bevy's remote control on `BRP_EXTRAS_PORT` (15702). It speaks
JSON-RPC over HTTP:

```
curl -s localhost:15702 -d '{"jsonrpc":"2.0","id":1,"method":"brp_extras/send_keys","params":{"keys":["KeyW"],"duration_ms":1500}}'
curl -s localhost:15702 -d '{"jsonrpc":"2.0","id":1,"method":"brp_extras/screenshot","params":{"path":"/abs/path.png"}}'
curl -s localhost:15702 -d '{"jsonrpc":"2.0","id":1,"method":"world.query","params":{"data":{"components":["core_sim::combat::Health"]}}}'
curl -s localhost:15702 -d '{"jsonrpc":"2.0","id":1,"method":"brp_extras/shutdown"}'
```

`brp_extras/type_text` types into a text field, `brp_extras/move_mouse` and `brp_extras/click_mouse` use the
mouse. Use it with `tools/game hidden ... &`: a screenshot this way needs a window, a run with `--offscreen` takes its
pictures with `--shots`. Components must derive `Reflect` and be registered to show up.
