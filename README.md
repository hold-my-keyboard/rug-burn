<div align="center">

<img src="docs/pictures/banner.jpg" width="100%" alt="RUG BURN: toy cars with real weapons on a bedroom floor">

# RUG BURN

**Toy cars. Real weapons. A kid's bedroom as big as a town.**

A ray-traced car combat game in Rust and Bevy, built by an AI in one night.<br>
**An Opus 5.6 Max test.** Initial design by Gemini Neon.

[![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm_Noncommercial-ff8c1a?style=for-the-badge)](LICENSE)
[![Bevy 0.20](https://img.shields.io/badge/Bevy-0.20-1d1b3a?style=for-the-badge)](https://bevy.org)
[![Rust](https://img.shields.io/badge/Rust-222k_lines-1d1b3a?style=for-the-badge&logo=rust)](docs/ARCHITECTURE.md)
[![Vulkan ray tracing](https://img.shields.io/badge/Vulkan-ray_traced-1d1b3a?style=for-the-badge&logo=vulkan)](docs/RENDERING.md)
[![Built by Claude Opus 5.6](https://img.shields.io/badge/built_by-Claude_Opus_5.6-ff8c1a?style=for-the-badge&logo=anthropic)](#one-brief-one-night)

[Play it](#play-it) · [The cars](#the-cars) · [The room](#the-room) · [How it was made](#one-brief-one-night) · [Since then](#since-that-night) · [Changelog](CHANGELOG.md) · [How an AI listened](#how-an-ai-listened) · [Speed](#how-fast-it-runs) · [Roadmap](ROADMAP.md) · [To do](TODO.md)

</div>

[![Watch the film](docs/pictures/loop.webp)](https://youtu.be/f0dstpO4Cw4)
<p align="center"><b><a href="https://youtu.be/f0dstpO4Cw4">Watch the whole film with sound, in 4K</a></b></p>

**New since the demo:** the cars drive like heavy cars instead of light toys, the picture is sharp and calm, and blocks lie
still. The film shows the driving of the first night. **[What changed](CHANGELOG.md)**

Twelve die-cast cars, five main weapons, seven dirty tricks and one very large bedroom: under the bed, over the desk, along
the plastic stunt track, up to the top of the dresser. Play alone against bots or with up to twelve people over the network.
Everything you see here is the running game.

| | |
| :-: | :-: |
| ![](docs/pictures/race.jpg) | ![](docs/pictures/fight.jpg) |
| **Race-to-Kill**: three laps through the whole room, weapons hot | **Weapons hot**: the Nail Gatling at work, empty cases all over the floorboards |
| ![](docs/pictures/garage.jpg) | ![](docs/pictures/underbed.jpg) |
| **The garage**: every part changes how the car drives | **Under the bed** there is only your headlights |

## One brief, one night

**Gemini Neon** wrote the [design brief](docs/BRIEF.md): six kinds of vehicles, a garage, a whole bedroom as an arena, bots,
an authoritative server, ray tracing for three generations of graphics cards, and no stubs allowed. **Claude Opus 5.6** got
that text on its highest effort setting, together with the words "full send", and built it: the plan, the code, the shaders,
the models, the textures, the tests, the film above and this page.

| | |
| :-- | --: |
| From the brief to this repository | one night, 8 hours |
| Rust | 211,723 lines in 9 crates |
| Shaders | 9,466 lines of WESL |
| Python, for Blender and for the sounds | 43,420 lines |
| Automatic tests | 1,309 |
| Helpers that worked side by side | 94 sessions |
| Written in all, everything thrown away included | 27 million tokens |
| Models or textures bought or downloaded | 0 |

A person gave the direction, played, looked at pictures and films, said what was not good enough, and picked the name.

**The small print of the test.** In the first 19 minutes a wrong setting sent 28 of the helpers to Sonnet 5.5; Opus 5.6 took
over their drafts and wrote everything since. The light is computed by a changed copy of Bevy's own ray tracer, Solari. The
sounds in the film were generated with ElevenLabs and most of its music with Suno, from requests that Opus wrote. The film was
recorded picture by picture at full 4K, slower than the game runs live ([how fast it runs](#how-fast-it-runs)). And it is a test, not a finished game.
[TODO.md](TODO.md) lists what we know to be wrong, with numbers; [ROADMAP.md](ROADMAP.md) says what comes next.

## Since that night

The test ends here. The game as it stood that morning, with its page and all its faults, is kept under the tag
[`opus-5.6-max-test`](https://github.com/hold-my-keyboard/rug-burn/tree/opus-5.6-max-test). `main` goes on from there, made the
same way: a person says what is not good enough, Opus 5.6 does the work. The [changelog](CHANGELOG.md) has all of it in short.

### The second pass: all of the sound, again

The sound of the first night was weak. Opus cannot hear: it had set every sound by measuring it, and that is how it sounded. So
on 22 December 2026 it went through all of it again. This time it ordered new sounds and songs itself, through the MCP
connectors of **ElevenLabs** and **Suno**, and had another AI listen: [how that
worked, and how far to trust it](#how-an-ai-listened).

| Who | What |
| :-- | :-- |
| **ElevenLabs**, over MCP | Motors, tyres, weapons, crashes, menu clicks, a new announcer with 139 lines, and the rest of the music |
| **Suno**, over MCP | 32 songs. Five won a place: the first song of King of the Dresser, Team Demolition and Race-to-Kill, the second one of Deathmatch and of the menu |
| **Gemini Neon** | The ears: 1,056 [blind comparisons](#how-an-ai-listened) of old and new, without knowing which was which |
| **Claude Opus 5.6** | Wrote every request, cut the takes and loops, and built the mixer |

* **Sounds**: 305 of the 420 are new or changed, chosen from 1,800 takes. Motors climb through three long gears, and tyres bite.
* **Music**: big beat for the fights, skate punk for the menu and the last minute. Every mode has two songs, every song a full
  band and a bare groove, and the game goes from one to the other on a bar line when a fight begins. A toy piano counts every
  match in; the band drops on the green light.
* **Every Suno song had to win its place**, blind against the song in the game: first whole, then cut into loops, then the way a
  match plays it. Suno also hands out every instrument of a song by itself, so its bare grooves are really bare.
* **Mix**: everything makes room for the music, and what you do yourself comes first. In the first blind round of whole fights the
  old mix got 4.2 out of 10 and the best new one 7.2; the one that went in got 6.8 in the last round. In the menus and the garage
  every click is heard now, and every kind of part has a sound of its own.

More about [how the sounds were made](docs/notes/sounds.md) and [how the mixer works](docs/notes/audio.md). The recordings are not
in this repository; [this is why](LICENCES.md#recorded-sounds), and what you hear instead.

### How an AI listened

Opus cannot hear, so **Gemini Neon** (`gemini-4-neon-high`) listened for it, the model that also wrote the brief. A script asked it
1,365 times, in a new talk every time, so it never knew what it had said before, and played it about 22 hours of sound. The logs
show that it opened the sound and nothing else: no other file, no other program.

**One comparison.** The sound of the first night and all new takes go into one clip: shuffled, equally loud, named only A, B, C.
Gemini Neon is told what the sound is for. It gives each one 1 to 10 points with a reason and names the best. 5 is passable, 8 would
ship in a big production. It answered 1,056 such comparisons, with 5,783 candidates. Four of them, in its own words:

| What the sound is for | First night | In the game now |
| :-- | :-- | :-- |
| A car knocks an empty soda can | **2** · “Sounds like hitting thick steel or a wrench, not a light hollow aluminum soda can” | **7** · “Punchy, crunchy, snappy hollow aluminum crack-tink with fast decay” |
| A car crashes into wooden furniture at full speed | **1** · “sounds like a polite knuckle knock on a wooden door” | **9** · “Explosive, crunchy splintering wood smash” |
| The nitro boost kicks in | **1** · “Wispy aerosol or leaky-tire puff with zero punch” | **8** · “Thick, ferocious rising engine-to-afterburner roar” |
| Only one minute left | **2** · “sounds like an elevator or gentle UI ding” | **8** · “Thick, crunchy four-note 90s arcade brass fanfare” |

**The single sounds.** 200 were compared like that. Those of the first night averaged 3.1 points, the best new takes 7.4. In 15 cases
the old one won.

**Suno against ElevenLabs.** Songs for the same place in the game, played the way the game plays them, in changing order:

| Place in the game | Suno | ElevenLabs | Rounds won by Suno |
| :-- | --: | --: | --: |
| King of the Dresser | 8.0 | 4.8 | 4 of 4 |
| Deathmatch, second song | 7.5 | 3.8 | 4 of 4 |
| Menu, second song | 7.3 | 5.7 | 3 of 3 |
| Team Demolition | 7.3 | 6.5 | 5 of 8 |
| Race-to-Kill | 7.3 | 6.6 | 5 of 8 |

The last two are close to a coin toss. The race song had even lost its first final, 5.5 to 7.0, and came back without the bars
in which somebody shouts.

**How far to trust it:**

* **One judge, and it wavers.** The same song in another order got a score 1 point off on average, and at least 2 off in 27 % of the
  cases. Two rounds agreed on the best one only 127 times out of 226. Half a point says nothing, four points do.
* **It prefers what it hears second.** In the finals the second song won 28 of 40 rounds. Both songs were first equally often, so
  that evens out. But in 20 early pairs of motors, tyres and loops a mistake in the script always put the newer one second, and it
  won 17 times.
* **It read the names of the files.** Asked which part of a car a click belongs to, it was right 29 times out of 30 while the file was
  named after the part, and 8 times out of 30 when the name said nothing. In the comparisons the name never told which one was new.
* **It lost count.** In long clips it was one place off with its letters. Short beeps now announce every candidate there.
* **The winners look a little better than they are.** The best of a dozen wavering scores is always a bit too high, and the winners
  were not scored again one by one.
* **No person compared anything.** All this says that one AI prefers the new sounds, not that you will.

The full record has the question word for word, a whole answer, every round of the finals and all 200 verdicts:
[docs/notes/listening.md](docs/notes/listening.md).

### The third pass: how it drives

The cars of the first night drove like what they are: toys of 1:64 that weigh nothing. They were far too fast for the room,
bounced off everything, and hardly anybody hit the entrance of a track. The person who plays it asked for the pace of the old
car combat games instead. So on 23 December 2026 Opus 5.6 rebuilt the driving of all twelve cars. The idea: **heavy, full-size
cars that were shrunk together with their weight.**

* **Pace**: top speed and boost are about 40 % lower, and every car still gets going quickly.
* **On the ground**: springs swallow bumps, landings and crashes, a hit pushes a car instead of throwing it, and long jumps
  begin at ramps only.
* **Steering** builds up smoothly and the tyres hold. A car slides when you pull the handbrake, and tanks turn on the spot.
* **Tracks** are wider and open like a funnel, and a light pull leads you to the middle of the lane.
* **Aim**: the guns lean toward the car nearest to the crosshair, with the mouse too, and the camera stands higher.
* **Your call**: Settings, Driving has a slider for speed, grip, steering, weight, bounce, lane help and aim help, also in the
  middle of a match. Online everybody drives with the normal numbers.

Opus cannot play either, so it wrote a stand-in: a driver with a keyboard who sees everything a fifth of a second late and never
lets go of the gas. All twelve cars, the first night against now:

| | First night | Now |
| :-- | --: | --: |
| Gets cleanly onto a track from the side, 96 tries | 2 | 83 |
| Misses the track altogether | 42 | 0 |
| Time spent scraping along the rail in a wide bend | 58 % | 0 % |
| Wheels in the air on a floor full of books | 17 % | 8 % |
| Falls off the course per car, bots in a race of four minutes | 3.8 | 0.3 |

The film shows the driving of the first night. More in the [notes about the driving](docs/notes/dynamics.md) and
[about the camera and the aim](docs/notes/camera.md).

### The fourth pass: a sharp and calm picture

The picture was grainy, highlights crawled over the furniture, and on a large screen the game drew a quarter of the pixels and
stretched them. On the same day Opus 5.6 went through that as well:

* **Every pixel is drawn.** Resolution, upscaling and a frame rate to hold are up to you, in Settings, Picture. Upscaling is off
  until you turn it on.
* **No film grain**, and no blur from the lens while you drive. Both have a switch.
* **Calmer light**: with a camera that stands still the picture flickers a third as much as before (0.5 instead of 1.6 steps
  of 255). The rug and the floor behind your own car are no longer grainy, and the thin smoke that seemed to hang over dark
  plastic is gone. All of it was noise.
* **Faster**: a full picture of 7680x2160 takes the RTX 3090 Ti 31 ms, where it was 37 with the same rays before.
* **The right graphics card**: with more than one in the computer the game takes the fastest that is not busy. It used to take
  the one in the first slot.
* **Blocks lie still** again after somebody knocked them over, where they used to tremble for ever, and clothes no longer reach
  through wood.

**Next:** what the person says after driving it ([Roadmap](ROADMAP.md)).

## Play it

You need **Linux**, a graphics card with a current **Vulkan** driver, and [Rust](https://rustup.rs), which fetches the right
version by itself.

```bash
git clone https://github.com/hold-my-keyboard/rug-burn
cd rug-burn
tools/game play
```

The first build takes many minutes and up to 30 GB of disk space. The first start paints every surface of the room once and
counts along while it does; after that the game starts in seconds.

On **Arch Linux** you can install it instead, as a real package:

```bash
git clone https://github.com/hold-my-keyboard/rug-burn
cd rug-burn
tools/game install
```

This runs `makepkg -si` with [this PKGBUILD](tools/arch/PKGBUILD): it fetches what the build needs, builds the game and has
pacman install it, which asks for your password. Then **Rug Burn** is among your games and `rug-burn` starts it in a terminal.
The same command again updates it after a `git pull`, and `sudo pacman -R rug-burn` removes it.

> [!NOTE]
> The recorded sounds of the film are not in this repository, because their terms allow them inside the finished game only
> ([LICENCES.md](LICENCES.md)). The game notices and plays its own: every motor, shot, crash and tune also exists as a sound
> computed in Rust.

<details>
<summary><b>Packages the build needs</b></summary>

```bash
# Arch
sudo pacman -S base-devel pkgconf alsa-lib libx11 libxcursor libxrandr libxi wayland libxkbcommon
# Debian, Ubuntu
sudo apt install g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev
# Fedora
sudo dnf install gcc-c++ libX11-devel alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel
```

With more than one graphics card, `GAME_GPU=3090 tools/game play` takes the one with that in its name, else the strongest.
A file `.dev-env` with the line `GAME_GPU=3090` does it for good.

</details>

<details>
<summary><b>Controls</b></summary>

Everything can be changed in Settings, Controls. How the cars drive and how much the game helps you is in Settings, Driving.

| | Keyboard and mouse | Gamepad |
| :-- | :-- | :-- |
| Drive, brake and reverse | W, S or arrow keys | right and left trigger |
| Steer | A, D or arrow keys | left stick |
| Sideways (loaders and hovercraft) | Q, E, or Space with A, D | D-pad left and right, or X with the stick |
| Aim | mouse | right stick |
| Main weapon | left mouse button | right shoulder button |
| Tactical item | right mouse button | left shoulder button |
| Boost | left Shift | A, or press the left stick |
| Handbrake | Space | X |
| Special move of the car | F | Y |
| Back onto the wheels | R | D-pad up |
| Look back | C | press the right stick |
| Headlights | H | D-pad down |
| Scoreboard | Tab | View |
| Pause | Esc | Menu |
| Numbers about speed and picture | F3 | |
| Free camera for pictures (WASD, E and Q, Shift, wheel; F holds the world still) | F8 | |

</details>

<details>
<summary><b>Playing together</b></summary>

One player chooses Multiplayer, Host. The others choose Join and type that computer's address. Everybody needs the same
version of the game. Through the internet the host's router has to pass **UDP port 6464** on to that computer. Free seats
are taken by bots, and whoever comes later drops into the running match.

A server without a player needs no graphics card, only the folder `assets/` beside it or this repository:

```bash
cargo run --release -p net_sync --bin rug_burn_server -- --name "Friday evening" --combatants 12 --skill veteran
```

Whoever joins first chooses the rules there; with `--autostart 2` nobody does and a match starts as soon as two people are
ready. Ctrl+C, `kill` or `systemctl stop` end it properly, and the players are told. `--help` lists the rest.

</details>

<details>
<summary><b>Command line, files and releases</b></summary>

`tools/game play --help` lists everything the game understands. The most useful ones:

| | |
| :-- | :-- |
| `--tier raster\|baseline\|recommended\|extreme` | quality for this start, for example when the saved one does not run |
| `--gpu 3090` | part of the name of the graphics card, if it is not to be the fastest one |
| `--size 2560x1440` | a window of that size |
| `--lines 1080` | a picture with fewer lines than the screen has |
| `--scene match --mode race --shell zipline` | straight into a match |
| `--host 6464`, `--join 192.168.1.20`, `--name Ann` | straight into a network game |
| `--mute` | no sound |

| Where things lie | |
| :-- | :-- |
| Settings and keys | `~/.config/rug-burn/settings.ron` |
| Your cars | `~/.local/share/rug-burn/builds`, the ones to hand on in `share` beside it. `GAME_DATA_DIR` names another folder |
| Generated textures and other things that take long to make | `~/.cache/rug-burn`, about 1 GB. May be deleted at any time, then the next start takes minutes. `GAME_CACHE_DIR` names another folder |
| Report after a crash | `~/.local/state/rug-burn/crash.txt` |

`tools/game release` makes `target/dist/rug-burn-VERSION-linux-x86_64`: a folder that runs by itself, with the game, the
server, all files, the finished textures, the licences and a page that says how to start.

</details>

## The cars

Six classes with two bodies each. Mass is real: a car that is much heavier than another one rolls right over it.

![All twelve cars](docs/pictures/lineup.jpg)

| Class | Bodies | |
| :-- | :-- | :-- |
| Micro-Buggy | Dustmite, Zipline | tiny and quick, breaks easily |
| Die-Cast Muscle | Brickhouse, Nightshift | fast, drifts, can do everything |
| Monster Crawler | Big Gulch, Ridgeback | climbs over what stops the others, small cars included |
| Big Rig | Longhaul, Slabside | turns badly and stops worse; get out of its way |
| Mini-Tank | Thimble, Bulwark | the slowest and the toughest, turns on the spot |
| Utility Loader | Forkful, Skiff | drives sideways, with a fork or a claw |

Every car carries a drivetrain (4), a **main weapon** (5: Nail Gatling, HE Cannon, Rail-Coil Zapper, Torch, Sawblade
Launcher), a **tactical item** (7: homing missiles, mines, glue, oil, static shock, ram plow, sentry trailer) and a power
core (3), within what it can carry, feed and cool. Paint, patterns, stickers and numbers are yours. What gets hit, dents,
smokes and comes off.

## The room

![The kid's bedroom](docs/pictures/room.jpg)

A whole bedroom of 480 by 420 units, one unit being a centimetre, on three levels with 1,010 pieces of road for the bots: hardwood and
shag rug, the cave under the bed, half-open dresser drawers as ramps and tunnels, an orange stunt track from the bed to the
desk, hairpins made of books. Marbles roll, bricks and blocks fall, the desk fan blows cars off the track, the spilled soda
sticks.

| Mode | |
| :-- | :-- |
| Deathmatch | Everybody against everybody, first to 20 wrecks within 6 minutes. A draw goes into sudden death |
| Team Demolition | Two teams, first to 50. Wrecks count double in the last minute |
| King of the Dresser | Hold the zone that wanders through the room, alone, for 60 seconds in all |
| Race-to-Kill | Three laps through the room, armed |

## How fast it runs

The game draws every pixel of your screen. Measured on an **RTX 3090 Ti** with a Ryzen 9 9950X3D, in a match with 12 cars in the
whole room (720 frames each, 540 measured after warm-up):

| Quality | Screen | Light | Frames a second | 99% of them within |
| :-- | :-- | :-- | --: | --: |
| Raster | 1920x1080 | no rays | 124 | 13.2 ms |
| Baseline | 1920x1080 | some rays | 186 | 5.7 ms |
| Recommended | 1920x1080 | all rays | 80 | 18.8 ms |
| Recommended | 2560x1440 | all rays | 53 | 21.1 ms |
| Recommended | 3840x2160 | some rays | 60 | 23.0 ms |
| Extreme | 7680x2160 | some rays | 32 | 60.0 ms |

An **RTX 4090** was 1.8 times as fast the last time both were measured, which was before the game drew every pixel. The cards
each setting is made for; nobody has measured it on the RTX 2080 Ti yet:

| Quality | Made for | Light |
| :-- | :-- | :-- |
| Raster | any card with Vulkan | shadow maps, and light that is worked out once and kept |
| Baseline | GeForce RTX 2080 Ti, 1920x1080 | ray-traced shadows and reflections on top of that |
| Recommended | GeForce RTX 3090, up to 3840x2160 | everything ray-traced up to 2560x1440, above that like Baseline |
| Extreme | GeForce RTX 4090, up to 7680x2160 | the same with the finest models and the most particles |

The game picks one on the first start, with as many rays as your card has time for at the full resolution of the screen.
Settings, Picture changes all of it at any time: quality, rays, resolution, upscaling, and a frame rate to hold. The upscaler
is the game's own and off until you turn it on. How all of that works: [RENDERING.md](docs/RENDERING.md).

## What is inside

| Crate | |
| :-- | :-- |
| `core_sim` | the rules: driving, weapons, damage, modes. The same on every computer, no picture, no sound |
| `asset_gen` | furniture, track, toys and every texture, made in code |
| `arena_bedroom` | the room: what stands where, roads for the bots, hazards |
| `bot_ai` | bots that plan routes over jumps, aim ahead, and fight like their class should |
| `net_sync` | the server, prediction and correction for the players, lobby |
| `render_rt` | ray-traced light, denoiser, upscaler, materials, lens |
| `sound_gen`, `sound_files` | the mixer and the computed sounds; the recorded ones |
| `game_client` | menus, garage, camera, HUD, effects: the game |

* **Computed in Rust when the game first starts**: the furniture, the stunt track, blocks, books and most toys, every
  texture of every surface, and the light of the room.
* **Built in Blender by scripts**, never by hand: cars, weapons, pickups, bedding, clothes and soft toys, smoke and fire
  (`tools/blender`, results in `assets/`). Blender is only needed to change them.
* **Made by others**: the engine and its packages, and the fonts Noto Sans and Noto Serif.

Want to work on it? [docs/WORKING.md](docs/WORKING.md) is the place to start: commands, layout, and what has cost hours
before. Then [Architecture](docs/ARCHITECTURE.md), [Rendering](docs/RENDERING.md), [Art](docs/ART.md), [Play testing without
a window](docs/PLAYTESTING.md), and a page for every part of the game in [docs/notes](docs/notes).

## License

Rug Burn is source-available: free to play, read and mod for non-commercial use, under the [PolyForm Noncommercial License 1.0.0](LICENSE).\
The scripts that build the models in Blender, `tools/blender`, are free software under the [GNU GPL 3.0 or later](tools/blender/LICENSE).\
This is a non-commercial educational and experimental project (© 2026 Mannsion/HMKGames), with no intention of selling it. Third-party code and fonts, such as the Bevy engine, keep [the licenses of their makers](LICENCES.md); pull requests come in under [the same licenses](CONTRIBUTING.md) with no commercial CLA, so contributed code cannot be sold either.
