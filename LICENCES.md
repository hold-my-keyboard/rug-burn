# Who made what, and under which terms

Rug Burn is free to play, read and mod for non-commercial use, under the
[PolyForm Noncommercial License 1.0.0](LICENSE). Commercial rights are reserved by the author, © 2026 Mannsion/HMKGames.
Some parts come from others or have conditions of their own; this page names them. It also lies in every release, next to the folder `licences/` with
the full texts.

| Part | Where | Terms |
| :-- | :-- | :-- |
| Program code of the game and the server | `crates/`, `tools/` without `tools/blender/` | PolyForm Noncommercial 1.0.0 |
| Scripts that build the models in Blender | `tools/blender/` | GNU GPL 3.0 or later, see below |
| Ray-traced lighting `room_solari` | `vendor/room_solari/` | MIT or Apache-2.0, changed, see below |
| Bevy and about 600 other open source packages | inside the two programs | Each under its own licence, see below |
| Fonts Noto Sans and Noto Serif | `assets/fonts/` | SIL Open Font License 1.1, see below |
| Models, textures, pictures, names, logos | `assets/models/`, `assets/textures/`, `crates/asset_gen/` | Made for this game, by scripts in Blender and by the game itself. PolyForm Noncommercial 1.0.0 |
| Recorded sounds, announcer and music | **not in this repository**; one file `audio.pack` in a release | Made with ElevenLabs and Suno for this game, with conditions, see below |
| All other sounds | `crates/sound_gen/` | Computed by the game. PolyForm Noncommercial 1.0.0 |

## Blender scripts

Blender is under the GNU GPL, and [its makers ask](https://www.blender.org/about/license/) that published scripts which use its
Python interface come under a licence that is compatible with it. So everything in `tools/blender/` is free software under the
[GNU General Public License](tools/blender/LICENSE), version 3 or, at your choice, any later version. That goes for the earlier
versions of these scripts in this repository too.

It covers the scripts only. The finished models in `assets/models/`, the rest of the game, its name and its logos keep the
terms above. The scripts are not part of a release.

## room_solari

`room_solari` is a **changed** copy of `bevy_solari` 0.20.1, a part of the [Bevy engine](https://bevy.org) by its
contributors, licensed under MIT or Apache-2.0 at your choice. Every change is listed in `CHANGES.md` next to its
code. Both licence texts lie there too, and in `licences/room_solari/` of a release.

## Open source packages

`licences/crates.txt` of a release names every package inside the two programs with its version, its licence and the
place of its source code, followed by the licence texts. `tools/game release` writes it from what was really built. To
see it without a release:

```bash
python3 tools/release/licences.py crates.txt
```

A few of them (the sound decoder Symphonia and its parts, `dyn-eq`, `option-ext`, `triple_buffer`) are under the
Mozilla Public License 2.0: whoever gets the game has to be told where their source code is. The list does that. They
are used unchanged. None of the packages asks for the source code of the game.

## Fonts

Copyright 2022 The Noto Project Authors (https://github.com/notofonts/latin-greek-cyrillic). The fonts are unchanged.
They may be shipped with any program but not sold on their own, and their licence has to come along:
`assets/fonts/OFL.txt`.

## Recorded sounds

The motors, weapons, blasts, the announcer and the music you hear in our films were generated with ElevenLabs under a
paid plan. They live in `assets/audio/`, and that folder is not in this repository:

* They may be shipped **inside the game**, never offered as files of their own. That is why git ignores the folder, and
  why a release has one file `audio.pack` instead. Whoever builds the game from this repository hears the sounds the game
  computes by itself: every motor, shot, blast and crash has one, and there is music. About fifty small sounds, such as the
  sneeze of a turbo, and the voice of the commentator are missing.
* The recipes are here (`tools/audio`): every word that was asked for, which takes were chosen and how they are cut and
  layered, so anybody can make their own set. The game plays whatever `assets/audio/manifest.ron` names.
* The music has narrower terms than the rest. `tools/game release --no-music` leaves it out.
* Five songs in the game come from [Suno](https://suno.com), made and downloaded under a paid plan; `maker` in the manifest
  says which. Whoever makes a song that way owns it and may use it in a game, for good. The terms say nothing about files that
  everybody can copy out of a public repository, so these songs stay in `audio.pack` like the others.
* This is how we read the terms in December 2026. They belong to a contract with the service, so read them yourself
  before you publish sounds made that way.
