# Changelog

What came after the demo, newest first.

The demo is the game as an AI built it in one night. It has been online since 22 December 2026 and is kept under the tag
[`opus-5.6-max-test`](https://github.com/hold-my-keyboard/rug-burn/tree/opus-5.6-max-test). Everything below came later, made the
same way: a person plays and says what is not good enough, Claude Opus 5.6 does the work.

[The longer story](README.md#since-that-night) ·
[Every changed line since the demo](https://github.com/hold-my-keyboard/rug-burn/compare/opus-5.6-max-test...main) ·
[What is still wrong](TODO.md)

## 0.3.0, 31 December 2026

Cars that fly, new sounds and a song for the matches, kept under the tag
[`v0.3.0`](https://github.com/hold-my-keyboard/rug-burn/tree/v0.3.0). Sounds and music will be made again when the tools for them
are better: this is the place to come back to.

### Jumping and flying

* **New**: all twelve cars can jump. Before, only buggies and muscle cars could. Holding the key jumps higher.
* **New**: second jump in the air, or a sideways dodge with a direction held. Costs 12 % of the tank.
* **New**: boost works in the air. The car flies towards the camera direction.
* **New**: holding the handbrake in the air locks the flight direction, so the gun can aim elsewhere.
* **New**: A and D roll the car in the air, S flips it. It levels itself close to the ground.
* **New**: landing a flip or a roll on the wheels refills part of the tank.
* **New**: flame effects under the wheels on a jump.
* **Changed**: boost top speed is 1.5 times the normal top speed, was 1.35.
* **Changed**: a full tank lasts 5 seconds, was 2.2. It refills in 6 seconds, was 9, and only on the ground.
* **Changed**: guns can aim almost straight up and down in flight.

### Driving

* **New**: Q and E are a powerslide on cars with tyres, while moving and on the gas. Steering makes the slide wider or narrower.
* **New**: Q and E turn tanks harder, and swing out the rear of the loader.
* **New**: hovercraft and loader turn faster when strafing and steering on the gas.

### Pickups

* **New**: more than sixty fuel bottles, on the ground and in the air between furniture. Each fills 35 % of the tank and respawns after
  6 seconds.
* **New**: four superchargers in places that need flying: above the bookshelf, inside the spiral of the orange track, over the top shelf
  of the closet and above the basketball hoop. They last 15 seconds and respawn after 80.
* **New**: two of them boost the primary weapon, two the secondary. The effect depends on the weapon. The HUD shows the time left.

### Saw blades

* **New**: hold the trigger to charge a shot. Blade speed is 220 to 480 units/s, was 135.
* **Changed**: blades fly, drop, and roll on after they touch the ground. They hit cars in the air.
* **Changed**: damage is 16, was 18. Reload time is 0.75 seconds, was 0.85.
* **Changed**: bots charge blades by distance and shoot at targets above them.

### Controls

* **Changed**: jump is Space or A, handbrake is left Ctrl or X, boost is left Shift or B. Custom bindings are kept.
* **Changed**: "Strafe" is called "Slide or strafe" in the settings.

### Network

* **Changed**: the network protocol is version 5. All players need 0.3.0.

### Music

* **New**: match song with a full version for fights and a reduced one for quiet moments.
* **New**: count-in before the match, drum roll and a faster version for the last minute.
* **New**: separate endings for a win, a loss and a draw.

### Sound effects

* **Changed**: all sound effects are replaced, 347 recordings made with Stable Audio 3 in Faber Studio.
* **Changed**: every car has a new motor sound.
* **New**: sounds for the charging rail gun, rolling cans and balls, wind at speed, and the king zone.
* **Changed**: explosions are quieter and shorter, the player's own motor is louder.
* **Removed**: all computed sounds and tunes, their code and their scripts.

### Development

* **Changed**: rebuilding after a small change takes 2 to 6 seconds, was 37.
* **Changed**: the client is split from one crate into ten.
* **New**: quick builds with the preview compiler, Cranelift and mold, if installed.
* **Changed**: builds and tests through `tools/game` use half of the processor cores.
* **Changed**: `tools/game test` runs the 1,291 small tests in about 5 seconds, `tools/game test --all` runs all 1,457 in about a minute.
* **Changed**: every crate has one integration test program.
* **Changed**: `tools/game install` installs a quick build, `tools/game install --full` a release build.
* **New**: the Faber Studio projects of all songs are in the repository.

## 0.2.0, 30 December 2026

The game with songs and sounds of its own, kept under the tag
[`v0.2.0`](https://github.com/hold-my-keyboard/rug-burn/tree/v0.2.0). From here on, versions have numbers. The sound effects are a
first set: a better one is being worked on.

### A song for the title screen

* **New**: the menu has a real song, four minutes long and without a seam: a slow, quiet groove of drums, bass, electric piano,
  guitar and strings. Before, the game computed a short tune there. The matches still have theirs.
* **Changed**: no wind in the leaves and no hum of the room behind the menu any more. Under a quiet song that was only noise.

### A title screen that follows its song

* **New**: all twelve cars wait around the room behind the main menu, and the camera visits them in time with the song: it is under
  the bed, in the open and on top of the dresser when the music is. Every change comes on a bar line.
* **New**: the tag in the corner says which car that is.

### New sounds

* **New**: 342 sound effects in 775 takes, made in Faber Studio: engines for all twelve cars, weapons, crashes, tyres, menus, pickups
  and rooms. They replace the ones the game computed, and about fifty small sounds that were silent can be heard now.
* **Changed**: the sounds are part of the repository, so every copy of the game has them.

### Garage songs

* **New**: every class of car has a song of its own in the garage. Another class fades over to its song.
* **New**: the camera changes its view with the song, the desk lamp pulses and the car bounces on the beat. Whoever turns the car or
  moves the camera has it to themselves until four seconds after they let go.

## 24 December 2026

### The licences

* **Fixed**: [LICENCES.md](LICENCES.md) names every font in the game. Fira Mono, Cantarell and the letters on the toys were missing.
* **Changed**: it no longer describes recorded sounds, because there are none in the source.

## 23 December 2026

### Places without a way out

* **Fixed**: the gap between the wall and the notebook ramp at either end of the bookshelf. Cars that came off the ramp on that side
  sat in a pit, and the one beside the desk had no way out. A second notebook lies there now, so the ramp goes up to the wall.
* **Fixed**: four more places that wide cars got into and not out of: behind the boot in the closet, behind the toy crane, between
  the two dinosaurs, and behind the books on the desk.
* **Changed**: the hint with the key that puts you back on the road also comes when you rock to and fro in a narrow place. The key
  has to wait while somebody hits you, and now the game says so.
* **New**: a test that searches the whole room for places that a car drives or falls into and cannot leave. It finds none any more.

### The picture

* **Fixed**: grain on the rug and on the floor right behind your own car.
* **Fixed**: highlights that crawled over the furniture, and thin smoke that seemed to hang over dark plastic. All of it was noise.
* **Changed**: every pixel of the screen is drawn. On large screens it used to be as little as a quarter of them, stretched to fill
  the rest. To have the time for that, the game starts with some of the rays instead of all in 4K and above.
* **Changed**: no film grain, and no blur from the lens while you drive. Both have a switch.
* **Changed**: a picture of 7680x2160 takes an RTX 3090 Ti 31 ms, where it was 37 with the same rays.
* **New**: a choice of resolutions in Settings, Picture. Upscaling is there as well, and off until you turn it on.

### Swapping graphics cards

This is for computers with hybrid graphics, like the creator's PC: the screen is plugged into the graphics built into the
processor, and the game is drawn by one of two cards beside it that have no screen of their own, an RTX 4090 and an RTX 3090 Ti.

* **New**: choose the card that draws in Settings, Screen, Graphics card, for example to keep the other one free for work. It counts
  from the next start. `--gpu 3090` still does it for a single start.
* **New**: on Automatic the game takes the fastest card, or the next one if other work keeps that one busy. It can tell that with
  NVIDIA cards only.
* **Fixed**: by itself the game used to take the card in the first slot, which is not always the fast one.

### Loose things and clothes

* **Fixed**: blocks and balls that somebody had knocked over trembled for ever, also behind the title screen. Now they come to rest
  within fifteen seconds.
* **Fixed**: the bathrobe in the closet swung through the shelf beside it, and folded clothes stuck out through the wood of the
  dresser's drawers.

### The driving

* **Changed**: all twelve cars drive like heavy, full-size cars that somebody shrank, not like light toys. Top speed and boost are
  about 40 % lower, and every car still gets going quickly.
* **Changed**: the wheels stay on the ground. Springs swallow bumps, landings and crashes, and a hit pushes a car instead of
  throwing it.
* **Changed**: the steering builds up smoothly and the tyres hold. A car slides when you pull the handbrake.
* **Changed**: tracks are wider and open like a funnel. The camera stands higher and shows the road in front of the car.
* **Changed**: missiles are slower and hit points are weighed again, to go with the new pace. Every class of cars wins 44 to 60 % of
  its duels, where it was 39 to 65 %.
* **New**: lane help pulls you lightly toward the middle of a track. Aim help leans the guns toward the car nearest to the
  crosshair, with the mouse too.
* **New**: Settings, Driving, with sliders for speed, grip, steering, weight, bounce, both helps and the camera.
* **Fixed**: cars flew off tight curves at full speed although somebody was steering. In a race of eight bots over four
  minutes each now falls off the course 0.8 times, where it was 3.8.
* **Fixed**: the jam at the hairpin before the drawer road, the open side of the track where the fan blows, and ramps at the chair
  that were too narrow.

## 22 December 2026

### The sound

* **Changed**: the mixer. Everything makes room for the music, what you do yourself comes first, and every click in the menus and
  the garage can be heard.
* **Changed**: motors climb through three long gears, where they used to change several times a second in a fight. The dial and the
  flames from the exhaust go by the same gears.
* **Changed**: when a fight begins, the music goes from the bare groove to the whole band on a bar line, and back when it is over.

### The project

* **New**: `tools/game install` builds the game as a package for Arch Linux and installs it.
* **New**: [CONTRIBUTING.md](CONTRIBUTING.md), one set of terms for everybody who sends something in.
* **Changed**: the scripts that build the models in Blender are under the GNU GPL, version 3 or later. The game stays under the
  PolyForm Noncommercial License 1.0.0.

### The demo

* One night, from a design brief to twelve cars, a whole bedroom, four modes, bots, a network game and ray-traced light:
  [how it was made](README.md#one-brief-one-night).
