# Changelog

Newest first. All changes since the demo of 22 December 2026, tag
[`opus-5.6-max-test`](https://github.com/hold-my-keyboard/rug-burn/tree/opus-5.6-max-test).

[Every changed line](https://github.com/hold-my-keyboard/rug-burn/compare/opus-5.6-max-test...main) · [Known problems](TODO.md)

## 0.3.0, 31 December 2026

Tag [`v0.3.0`](https://github.com/hold-my-keyboard/rug-burn/tree/v0.3.0).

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

Tag [`v0.2.0`](https://github.com/hold-my-keyboard/rug-burn/tree/v0.2.0). First version with a number.

### Music

* **New**: title screen song, four minutes, loops. Replaces a computed tune.
* **New**: one garage song for each class of car.
* **Removed**: wind and room hum in the menu.

### Title screen

* **New**: the camera visits all twelve cars around the room, on the bar lines of the song.
* **New**: a tag in the corner names the car.

### Sound effects

* **New**: 342 sound effects in 775 takes, made in Faber Studio. They replace the computed ones and add about fifty that were missing.
* **Changed**: the sounds are part of the repository.

### Garage

* **New**: the camera, the desk lamp and the car move with the song. Turning the car or the camera stops that for four seconds.

## 24 December 2026

### Licences

* **Fixed**: [LICENCES.md](LICENCES.md) lists every font. Fira Mono, Cantarell and the letters on the toys were missing.
* **Removed**: the section on recorded sounds, there were none in the source.

## 23 December 2026

### Room

* **Fixed**: cars got stuck between the wall and the notebook ramp at both ends of the bookshelf.
* **Fixed**: four more places where wide cars got stuck: behind the boot in the closet, behind the toy crane, between the two dinosaurs,
  and behind the books on the desk.
* **Changed**: the reset hint also shows when a car rocks back and forth in a narrow place, and says when the key is locked because of
  recent damage.
* **New**: a test that searches the room for places a car cannot leave.
* **Fixed**: knocked over blocks and balls trembled without end. They come to rest within fifteen seconds.
* **Fixed**: the bathrobe in the closet and the clothes in the dresser went through the wood.

### Graphics

* **Fixed**: noise on the rug and the floor behind the player's car, on furniture highlights and over dark plastic.
* **Changed**: every pixel is rendered. On large screens it was as little as a quarter. In 4K and above the game starts with fewer rays.
* **Changed**: film grain and lens blur while driving are off, both can be switched on.
* **Changed**: 7680x2160 takes 31 ms on an RTX 3090 Ti, was 37 with the same rays.
* **New**: choice of resolutions in Settings, Picture. Upscaling is there too, off by default.
* **New**: choice of graphics card in Settings, Screen, from the next start on. `--gpu 3090` does it for one start.
* **New**: Automatic takes the fastest card, or the next one if the fastest is busy. Load is only known for NVIDIA cards.
* **Fixed**: the game took the card in the first slot, not the fastest.

### Driving

* **Changed**: all cars are heavier. Top speed and boost are about 40 % lower.
* **Changed**: springs absorb bumps, landings and crashes. Hits push cars instead of throwing them.
* **Changed**: steering builds up smoothly, tyres hold until the handbrake is pulled.
* **Changed**: tracks are wider. The camera is higher.
* **Changed**: missiles are slower, hit points are rebalanced. Every class wins 44 to 60 % of its duels between bots, was 39 to 65 %.
* **New**: lane help on tracks, and aim help for the mouse too.
* **New**: Settings, Driving: speed, grip, steering, weight, bounce, both helps, camera.
* **Fixed**: cars left the track in tight curves at full speed. Bots fall off 0.8 times in a four minute race, was 3.8.
* **Fixed**: the jam at the hairpin before the drawer road, the open side of the track at the fan, and narrow ramps at the chair.

## 22 December 2026

### Sound

* **Changed**: new mix. Music lowers other sounds, the player's own sounds come first, menu and garage clicks are audible.
* **Changed**: motors use three long gears. The dial and the exhaust flames follow them.
* **Changed**: match music switches between a reduced and a full version on a bar line.

### Project

* **New**: `tools/game install` builds and installs a package for Arch Linux.
* **New**: [CONTRIBUTING.md](CONTRIBUTING.md).
* **Changed**: the Blender scripts are under the GNU GPL, version 3 or later. The game stays under the PolyForm Noncommercial License
  1.0.0.

### Demo

* First public version: twelve cars, one room, four modes, bots, network play, ray tracing.
