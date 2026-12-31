# Who made what, and under which terms

Rug Burn is free to play, read and mod for non-commercial use, under the
[PolyForm Noncommercial License 1.0.0](LICENSE). It is **source-available**, not an OSI-approved open source license.
This is a non-commercial educational and experimental project, © 2026 Mannsion/HMKGames (to the extent permitted by applicable law), with no intention of commercial sale; pull requests come in under the same terms with no commercial CLA, so code contributed to the game cannot be sold either.
Some parts come from others or have conditions of their own; this page names them. It also lies in every release, which means
every finished game that `tools/game release` or `tools/game install --full` builds, next to the folder `licences/` with the full texts.

| Part | Where | Terms |
| :-- | :-- | :-- |
| Program code of the game and the server | `crates/`, `tools/` without `tools/blender/` | PolyForm Noncommercial 1.0.0 |
| Scripts that build the models in Blender | `tools/blender/` | GNU GPL 3.0 or later, see below |
| Ray-traced lighting `room_solari` | `vendor/room_solari/` | MIT or Apache-2.0, changed, see below |
| Bevy and about 600 other open source packages | inside the two programs | Each under its own licence, see below |
| Fonts | `assets/fonts/`, two files of letter shapes in `crates/asset_gen/`, and inside the game | SIL Open Font License 1.1, see below |
| Models, textures, pictures, names, logos | `assets/models/`, `assets/textures/`, `crates/asset_gen/`, `docs/pictures/`, `tools/arch/icons/` | Made for this game, by scripts in Blender and by the game itself. PolyForm Noncommercial 1.0.0 |
| Sound effects | `assets/audio/`, `tools/audio/` | Made for this game, see below. PolyForm Noncommercial 1.0.0 |
| Songs | `assets/songs/`, `music/` | Made for this game, see below. PolyForm Noncommercial 1.0.0 |
| Texts | `README.md`, `docs/` and the other pages | PolyForm Noncommercial 1.0.0 |

## Scope of rights and AI-generated material

Most code, shaders, scripts, procedural textures, models and sounds in this repository were generated with AI tools under human
direction, design choices, selection, editing and curation (see [README.md](README.md#one-brief-one-night)). Copyright and
related rights are asserted only to the extent permitted by applicable law (including human authorship, selection,
arrangement, modifications, the name *Rug Burn*, and project branding). All vehicle names, posters, book titles, cans,
stickers and other fictional brands in the game are original and unaffiliated with any real-world brand or game publisher.

## Blender scripts

Blender is under the GNU GPL, and [its makers ask](https://www.blender.org/about/license/) that published scripts which use its
Python interface come under a licence that is compatible with it. So everything in `tools/blender/` is free software under the
[GNU General Public License](tools/blender/LICENSE), version 3 or, at your choice, any later version. That goes for the earlier
versions of these scripts in this repository too.

The GPL covers the scripts in `tools/blender/` only (and carries full GPL freedoms to run, modify and redistribute those
scripts). The finished `.glb` models in `assets/models/`, the rest of the game, its textures, its name and its logos are
distributed under the PolyForm Noncommercial License 1.0.0. The scripts are not part of a release.

## room_solari

`room_solari` is a **changed** copy of `bevy_solari` 0.20.1, a part of the [Bevy engine](https://bevy.org) by its
contributors, licensed under MIT or Apache-2.0 at your choice. Rug Burn elects the **MIT** license for `room_solari`.
Every change is listed in `CHANGES.md` next to its code. Both licence texts lie there too, and in `licences/room_solari/` of a
release.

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

All of them are under the SIL Open Font License 1.1, its text is in `assets/fonts/OFL.txt`. They may be shipped with any program but
not sold on their own, and their licence has to come along.

* **Noto Sans and Noto Serif**, `assets/fonts/`, unchanged. Copyright 2022 The Noto Project Authors
  (https://github.com/notofonts/latin-greek-cyrillic).
* **Letter shapes taken from them**, `sans.txt` and `serif.txt` in `crates/asset_gen/src/toys/geom/`: outlines from Noto Sans Bold
  and Noto Serif Black, for the letters on toys. They stay under the font licence.
* **Fira Mono**, a part of it, which Bevy brings inside the game. Digitized data copyright © 2012-2015, The Mozilla Foundation and
  Telefonica S.A.
* **Cantarell**, which the package `sctk-adwaita` brings inside the game for the title bar of its window. Copyright (c) 2009-2011,
  Understanding Limited; Copyright (c) 2010-2011, Jakub Steiner.

## Sounds and music

The sound effects in `assets/audio/` were generated in Faber Studio, on our own computer, by the model Stable Audio 3 Small SFX of
Stability AI. The prompts are in `tools/audio/catalog/`, and `assets/audio/manifest.ron` says for every file which prompt and which
take it was made from. Powered by Stability AI.

The model is not in this repository, only what it made. Under the
[Stability AI Community License](https://stability.ai/community-license) the outputs belong to whoever generated them. It asks two
things that concern us: no generative foundation model may be made or improved with the outputs, and whoever uses the model
commercially has to register with Stability AI, and needs another licence from a yearly revenue of one million US dollars on.

The music in `assets/songs/`, for the title screen, the garage and the matches, was written note by note by AI models under human
direction and mixed in Faber Studio; no part of it was generated as audio. It is played by recorded instruments from sample packs
under CC0 1.0, which asks for nothing, and in the menu and the garage also by instruments that Faber models:

* Virtuosity Drums by Versilian Studios and Karoryfer Samples
* VSCO 2 Community Edition by Versilian Studios
* Big Rusty Drums, Frankensnare, and Black and Blue Basses by Karoryfer Samples
* the electric bass (YR) and electric guitar (FSBS) of FreePats
* speaker cabinets by Basilica and by Jester Dyne

The packs themselves are not in this repository.

A finished game can be built with another set of sounds, from a folder that `GAME_AUDIO` names. The terms of such a set are those of
whoever made it, not the ones on this page.
