# Changelog

What came after the demo, newest first.

The demo is the game as an AI built it in one night. It has been online since 22 December 2026 and is kept under the tag
[`opus-5.6-max-test`](https://github.com/hold-my-keyboard/rug-burn/tree/opus-5.6-max-test). Everything below came later, made the
same way: a person plays and says what is not good enough, Claude Opus 5.6 does the work.

[The longer story](README.md#since-that-night) ·
[Every changed line since the demo](https://github.com/hold-my-keyboard/rug-burn/compare/opus-5.6-max-test...main) ·
[What is still wrong](TODO.md)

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
