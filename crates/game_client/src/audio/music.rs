//! Which music plays, and how loud.
//!
//! Every way to play has a song of its own, cut into two loops: the whole band for a fight and the bare
//! groove for quiet moments. Both run in step all the time, and the music goes from one to the other on
//! a bar line, the way a DJ does it. A toy piano counts the match in, so that the band drops on the green
//! light. A drum roll leads into the last minute, which has a tune of its own. And while the player's car
//! lies in pieces, the band plays on behind a closed door.

use super::alarm::{About, Nags};
use super::bank::{Bank, Track};
use super::stage::Stage;
use crate::flow::LoadProgress;
use crate::prefs::{AudioPrefs, PlayerBuild};
use crate::state::{AppState, MatchView, PauseState};
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_files::{Timeline, TimelineSnapshot};
use sound_gen::bank::{Sfx, Tune};
use sound_gen::dsp::db;
use sound_gen::mix::{
    Blast, Command, Group, OPEN, PlayCmd, Sample, Source, Start, VoiceId, VoiceParams,
};
use std::sync::Arc;

/// Seconds for the excitement to fall to a third.
const CALM_DOWN: f32 = 9.0;
/// Seconds the music takes to notice it, so that a single shot does not turn it.
const NOTICE: f32 = 1.0;
/// The band comes in above this excitement, and leaves below that.
const FIGHT: f32 = 0.45;
const PEACE: f32 = 0.2;
/// The band leaves only after this many bars, where a phrase ends.
const PHRASE: f64 = 4.0;
/// After this many bars even the wildest fight gets a breather: the last few bars of the band's loop are left to the
/// groove, and the band drops in again with its first bar, which is its strongest.
const LONGEST: f64 = 24.0;
const BREATHER: f64 = 8.0;
/// Seconds one half takes to give way to the other, just before the bar line.
const CUT: f32 = 0.06;
/// Seconds to fade in, and to fade out when a song is no longer wanted.
const FADE: (f32, f32) = (0.5, 1.0);
/// The final whistle ends the music at once.
const WHISTLE: f32 = 0.15;
/// Seconds of silence after a match and behind the finish line, for the fanfare.
const FANFARE: f32 = 8.0;
/// The music moves back this far behind the pause menu, in dB.
const PAUSED: f32 = -7.0;
/// Loudness in the menus and at the workbench, in dB: no motor and no gun is in its way there, and every button wants to be
/// heard.
const SCREENS: f32 = -7.5;
const BENCH: f32 = -5.5;
/// From one screen to the next: the door falls shut on the old song, which is gone after so many seconds, and the new one
/// begins so many seconds later with its first beat.
const LEAVE: (f32, f32) = (0.5, 0.36);
/// Crossfade when swapping vehicles inside the garage: old fades out cleanly without a door filter,
/// and the new theme fades in smoothly right after.
const GARAGE_SWAP_OUT: f32 = 0.45;
const GARAGE_SWAP_DELAY: f32 = 0.10;
const GARAGE_SWAP_IN: f32 = 0.35;
/// Highest frequency and loudness behind the closed door.
const DOOR: (f32, f32) = (420.0, -2.0);
/// A green light that comes this many seconds sooner or later than it was announced: set the clock anew.
const LATE: f64 = 0.09;

/// How exciting it is around the player.
#[derive(Default)]
pub struct Excitement {
    heat: f32,
    felt: f32,
}

impl Excitement {
    fn stir(&mut self, amount: f32) {
        self.heat = (self.heat + amount).min(1.4);
    }

    fn settle(&mut self, dt: f32) {
        self.heat *= (-dt / CALM_DOWN).exp();
        self.felt += (self.heat.min(1.0) - self.felt) * (1.0 - (-dt / NOTICE).exp());
    }
}

/// Which vehicle class's theme the garage requests while in [`AppState::Garage`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GarageClass(pub Option<VehicleClass>);

/// Real-time playback & timeline state of the garage song currently coming out of the mixer.
#[derive(Resource, Clone, Debug, Default)]
#[allow(dead_code)] // Fields are consumed by garage choreography (M3).
pub struct GaragePlayback {
    pub active: bool,
    pub class: Option<VehicleClass>,
    pub position_secs: f64,
    pub position_frames: u64,
    pub duration_secs: f64,
    pub timeline: Option<Arc<Timeline>>,
    pub snapshot: Option<TimelineSnapshot>,
}

/// What the music is for, and whether it is the first or the second song for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Menu(usize),
    Garage(VehicleClass, usize),
    /// A match, from the countdown on.
    Match(GameMode, usize),
    /// Its last minute, sudden death, or the player's last lap.
    Finale,
}

impl Scene {
    /// The loops of its song, the loudest first.
    fn tunes(self) -> &'static [Tune] {
        match self {
            Self::Menu(_) => &[Tune::Menu],
            Self::Garage(VehicleClass::Buggy, _) => &[Tune::GarageBuggy],
            Self::Garage(VehicleClass::Muscle, _) => &[Tune::GarageMuscle],
            Self::Garage(VehicleClass::Crawler, _) => &[Tune::GarageCrawler],
            Self::Garage(VehicleClass::BigRig, _) => &[Tune::GarageBigRig],
            Self::Garage(VehicleClass::Tank, _) => &[Tune::GarageTank],
            Self::Garage(VehicleClass::Loader, _) => &[Tune::GarageLoader],
            Self::Match(GameMode::Deathmatch, _) => &[Tune::WreckHot, Tune::WreckCalm],
            Self::Match(GameMode::TeamDemolition, _) => &[Tune::TeamsHot, Tune::TeamsCalm],
            Self::Match(GameMode::KingOfTheDresser, _) => &[Tune::KingHot, Tune::KingCalm],
            Self::Match(GameMode::RaceToKill, _) => &[Tune::RaceHot, Tune::RaceCalm],
            Self::Finale => &[Tune::LastMinute],
        }
    }

    fn side(self) -> usize {
        match self {
            Self::Menu(side) | Self::Garage(_, side) | Self::Match(_, side) => side,
            Self::Finale => 0,
        }
    }

    /// Everything it needs, or `None` while some of it is still being read.
    fn tracks(self, bank: &Bank) -> Option<Vec<Track>> {
        let side = self.side();
        // Ask for all of them at once, so that they are read side by side.
        let tracks: Vec<_> = self.tunes().iter().map(|t| bank.tune(*t, side)).collect();
        tracks.into_iter().collect()
    }
}

/// What should be heard right now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wish {
    scene: Scene,
    /// Loudness in dB on top of the table.
    level: f32,
    /// Heard through a closed door.
    behind: bool,
    /// Seconds until the green light, before a match.
    green: Option<f32>,
}

impl Wish {
    fn new(scene: Scene) -> Self {
        Self {
            scene,
            level: 0.0,
            behind: false,
            green: None,
        }
    }
}

struct Layer {
    voice: VoiceId,
    level: f32,
}

/// A song that plays: loops that began in the same moment.
struct Song {
    scene: Scene,
    layers: Vec<Layer>,
    /// When its first bar begins or began, on the clock of the jukebox.
    began: f64,
    /// Seconds of one bar, and how many of them the band plays before it begins again.
    bar: f64,
    round: f64,
    /// Loop duration in seconds.
    duration_secs: f64,
    /// Musical timeline for the primary track (real sidecar or synthetic fallback in the garage).
    timeline: Option<Arc<Timeline>>,
    /// Which layer is heard, and since when.
    loud: usize,
    since: f64,
    /// The band stays away until then.
    breather: f64,
    /// Loudness and door, as last told to the mixer.
    told: (f32, bool),
}

impl Song {
    /// Lets the loops begin some seconds from now, all of them silent but the first or the last one.
    fn play(
        wish: &Wish,
        tracks: &[Track],
        hot: bool,
        (now, delay, fade_in): (f64, f32, f32),
        stage: &mut Stage,
    ) -> Self {
        let loud = if hot { 0 } else { tracks.len() - 1 };
        let primary = tracks.first();
        let bar = primary.map_or(2.0, |t| f64::from(t.bar));
        let sample_secs = primary.map_or(0.0, |t| f64::from(t.sample.seconds()));
        let round = (sample_secs / bar.max(1e-6)).round().max(1.0);
        let timeline = primary
            .and_then(|t| t.timeline.clone())
            .filter(|tl| tl.duration_secs.is_finite() && tl.duration_secs > 0.0)
            .or_else(|| {
                (matches!(wish.scene, Scene::Garage(..)) && sample_secs > 0.0)
                    .then(|| Arc::new(Timeline::synthetic(round as u32, sample_secs)))
            });
        let duration_secs = timeline.as_ref().map_or(sample_secs, |tl| tl.duration_secs);
        let told = (wish.level, wish.behind);
        let mut first = None;
        let mut layers = Vec::new();
        for (i, (track, tune)) in tracks.iter().zip(wish.scene.tunes()).enumerate() {
            let level = tune.level();
            let voice = stage.new_voice();
            stage.tell(Command::Play(PlayCmd {
                looped: true,
                start: first.map_or(Start::Beginning, Start::With),
                fade_in,
                delay,
                ..piece(voice, &track.sample, params(level, told, i == loud))
            }));
            first.get_or_insert(voice);
            layers.push(Layer { voice, level });
        }
        Self {
            scene: wish.scene,
            layers,
            began: now + f64::from(delay),
            bar,
            round,
            duration_secs,
            timeline,
            loud,
            since: now + f64::from(delay),
            breather: 0.0,
            told,
        }
    }

    fn stop(&self, fade: f32, stage: &Stage) {
        for layer in &self.layers {
            stage.tell(Command::Stop {
                id: layer.voice,
                fade,
            });
        }
    }

    /// The player goes to another screen: the door falls shut, and behind it the band fades away.
    fn leave(&self, stage: &Stage) {
        for (i, layer) in self.layers.iter().enumerate() {
            stage.tell(Command::Set {
                id: layer.voice,
                params: params(layer.level, (self.told.0, true), i == self.loud),
                ramp: 0.1,
            });
        }
        self.stop(LEAVE.0, stage);
    }

    /// Seconds until the next line after `bars` bars.
    fn until(&self, bars: f64, now: f64) -> f32 {
        let phrase = bars * self.bar;
        (phrase - (now - self.began).rem_euclid(phrase)) as f32
    }

    /// Whether the band should play, given how exciting it is.
    fn wants_band(&self, felt: f32, now: f64) -> bool {
        if self.loud != 0 {
            return felt > FIGHT && now >= self.breather;
        }
        let fight = felt > PEACE;
        let tired = now - self.since > LONGEST * self.bar;
        if fight && !tired {
            return true;
        }
        if self.round <= BREATHER || self.round % PHRASE != 0.0 {
            return false;
        }
        // The end of its loop leads up to the first bar. A band that stops there has promised a drop that never comes, so
        // it plays on for one more phrase.
        let line = now + f64::from(self.until(PHRASE, now));
        let played = ((line - self.began) / self.bar).round() % self.round;
        if fight {
            played + BREATHER != self.round
        } else {
            played == 0.0
        }
    }

    /// Follows the excitement and the wish. Called every frame, `dt` seconds after the last one.
    fn mix(&mut self, wish: &Wish, felt: f32, now: f64, dt: f32, stage: &Stage) {
        let told = (wish.level, wish.behind);
        let mut ramp = None;
        if told != self.told {
            // A door shuts fast and opens on the spot.
            ramp = Some(if told.1 == self.told.1 { 0.25 } else { 0.12 });
            self.told = told;
        }
        let band = self.wants_band(felt, now);
        if self.layers.len() > 1 && band != (self.loud == 0) && now > self.began {
            let line = self.until(if band { 1.0 } else { PHRASE }, now);
            if line <= CUT + dt {
                self.breather = now + BREATHER * self.bar;
                self.since = now + f64::from(line);
                self.loud = usize::from(!band);
                ramp = Some(CUT);
            }
        }
        let Some(ramp) = ramp else { return };
        for (i, layer) in self.layers.iter().enumerate() {
            stage.tell(Command::Set {
                id: layer.voice,
                params: params(layer.level, self.told, i == self.loud),
                ramp,
            });
        }
    }
}

/// What is playing, and what the player has been through.
#[derive(Default)]
pub struct Jukebox {
    song: Option<Song>,
    /// The count-in, and when the green light comes that it was started for.
    intro: Option<VoiceId>,
    green: Option<f64>,
    excitement: Excitement,
    nags: Nags,
    /// Seconds until music may start again.
    silence: f32,
    /// The player has crossed the finish line.
    home: bool,
    /// Matches since the start of the game, and whether one is on.
    matches: u64,
    playing: bool,
    now: f64,
}

/// How many bars the title song has that comes with the game.
pub const TITLE_BARS: f32 = 96.0;

/// Which bar of the title song is heard, counted from 0. `None` while there is something else to hear, also a title song
/// of another length: the picture of the title screen is cut to this one.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TitleBar(pub Option<f32>);

impl Jukebox {
    fn title_bar(&self) -> Option<f32> {
        let song = self.song.as_ref()?;
        let ours = matches!(song.scene, Scene::Menu(_)) && song.round == f64::from(TITLE_BARS);
        ours.then(|| (((self.now - song.began) / song.bar).max(0.0) % song.round) as f32)
    }

    fn garage_playback(&self, app_state: AppState) -> GaragePlayback {
        if app_state != AppState::Garage {
            return GaragePlayback::default();
        }
        let Some(song) = self.song.as_ref() else {
            return GaragePlayback::default();
        };
        let Scene::Garage(playing_class, _) = song.scene else {
            return GaragePlayback::default();
        };
        let raw_elapsed = (self.now - song.began).max(0.0);
        let duration_secs = song.duration_secs.max(0.0);
        let Some(timeline) = song.timeline.clone() else {
            let position_secs = if duration_secs > 0.0 {
                let wrapped = raw_elapsed.rem_euclid(duration_secs);
                if wrapped >= duration_secs {
                    0.0
                } else {
                    wrapped
                }
            } else {
                0.0
            };
            return GaragePlayback {
                active: true,
                class: Some(playing_class),
                position_secs,
                position_frames: 0,
                duration_secs,
                timeline: None,
                snapshot: None,
            };
        };
        let snapshot = timeline.snapshot_at(raw_elapsed);
        GaragePlayback {
            active: true,
            class: Some(playing_class),
            position_secs: snapshot.loop_secs,
            position_frames: snapshot.sample_frame,
            duration_secs,
            timeline: Some(timeline),
            snapshot: Some(snapshot),
        }
    }

    fn follow(&mut self, wish: Option<Wish>, fade: f32, dt: f32, bank: &Bank, stage: &mut Stage) {
        let now = self.now;
        let Some(wish) = wish else {
            if let Some(song) = self.song.take() {
                song.stop(fade, stage);
            }
            self.forget_countdown(stage);
            return;
        };
        match wish.green {
            Some(left) => self.count_in(now + f64::from(left), left, bank, stage),
            None => self.green = None,
        }
        let felt = self.excitement.felt;
        if let Some(song) = &mut self.song {
            let closing = matches!(song.scene, Scene::Match(..)) && wish.scene == Scene::Finale;
            if song.scene == wish.scene {
                song.mix(&wish, felt, now, dt, stage);
                return;
            }
            if closing && song.until(1.0, now) > CUT + dt {
                // The drum roll begins on a bar line. Until then everything goes on.
                song.mix(&wish, felt, now, dt, stage);
                return;
            }
        }
        let Some(tracks) = wish.scene.tracks(bank) else {
            return;
        };
        let mut delay = wish.green.unwrap_or(0.0);
        let mut fade_in = if wish.green.is_some() { 0.0 } else { FADE.0 };
        if let Some(old) = self.song.take() {
            match transition_kind(old.scene, wish.scene, wish.green) {
                Transition::Finale => {
                    delay = old.until(1.0, now);
                    old.stop(CUT, stage);
                    delay += roll(delay, &wish, bank, stage);
                    fade_in = 0.0;
                }
                Transition::GarageSwap => {
                    old.stop(GARAGE_SWAP_OUT, stage);
                    delay = GARAGE_SWAP_DELAY;
                    fade_in = GARAGE_SWAP_IN;
                }
                Transition::ScreenLeave => {
                    old.leave(stage);
                    delay = LEAVE.1;
                    fade_in = 0.0;
                }
                Transition::CountInStop => {
                    old.stop(FADE.1, stage);
                }
            }
        }
        if let Scene::Match(..) = wish.scene {
            // It must be there when the last minute comes.
            bank.tune(Tune::LastMinute, 0);
        }
        let hot = wish.green.is_some() || felt > FIGHT;
        self.song = Some(Song::play(
            &wish,
            &tracks,
            hot,
            (now, delay, fade_in),
            stage,
        ));
    }

    /// Starts the count-in so that it ends with the green light, wherever that puts its beginning.
    fn count_in(&mut self, green: f64, left: f32, bank: &Bank, stage: &mut Stage) {
        if self.green.is_some_and(|told| (told - green).abs() < LATE) {
            return;
        }
        self.forget_countdown(stage);
        self.green = Some(green);
        if let Some(song) = self.song.take() {
            song.stop(CUT, stage);
        }
        if let Some(sample) = bank.takes(Sfx::Overture).first() {
            let early = left - sample.seconds();
            let voice = stage.new_voice();
            let level = params(Sfx::Overture.card().level, (0.0, false), true);
            stage.tell(Command::Play(PlayCmd {
                start: if early < 0.0 {
                    Start::At(-early)
                } else {
                    Start::Beginning
                },
                delay: early.max(0.0),
                ..piece(voice, sample, level)
            }));
            self.intro = Some(voice);
        }
    }

    fn forget_countdown(&mut self, stage: &Stage) {
        self.green = None;
        if let Some(id) = self.intro.take() {
            stage.tell(Command::Stop { id, fade: CUT });
        }
    }
}

/// The drums before the finale. Gives how long they take.
fn roll(delay: f32, wish: &Wish, bank: &Bank, stage: &mut Stage) -> f32 {
    let Some(sample) = bank.takes(Sfx::DrumRoll).first() else {
        return 0.0;
    };
    let voice = stage.new_voice();
    let told = (wish.level, wish.behind);
    let level = params(Sfx::DrumRoll.card().level, told, true);
    stage.tell(Command::Play(PlayCmd {
        delay,
        ..piece(voice, sample, level)
    }));
    sample.seconds()
}

/// `told`: loudness in dB on top of the level, and whether a door is in the way.
fn params(level: f32, told: (f32, bool), audible: bool) -> VoiceParams {
    let (cutoff, door) = if told.1 { DOOR } else { (OPEN, 0.0) };
    VoiceParams {
        gain: if audible {
            db(level + told.0 + door)
        } else {
            0.0
        },
        cutoff,
        ..Default::default()
    }
}

/// Music that begins right now and is heard once.
fn piece(id: VoiceId, sample: &Arc<Sample>, params: VoiceParams) -> PlayCmd {
    PlayCmd {
        id,
        source: Source::Sample(sample.clone()),
        group: Group::Music,
        params,
        looped: false,
        start: Start::Beginning,
        flat: true,
        fade_in: 0.0,
        delay: 0.0,
        priority: 20,
        blast: Blast::No,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transition {
    Finale,
    GarageSwap,
    ScreenLeave,
    CountInStop,
}

fn transition_kind(old: Scene, new: Scene, green: Option<f32>) -> Transition {
    if new == Scene::Finale {
        Transition::Finale
    } else if matches!((old, new), (Scene::Garage(a, _), Scene::Garage(b, _)) if a != b) {
        Transition::GarageSwap
    } else if green.is_none() {
        Transition::ScreenLeave
    } else {
        Transition::CountInStop
    }
}

/// Whose turn it is, the first song (0) or the second one (1), where there are two for the same purpose.
#[derive(Clone, Copy)]
struct Turns {
    menu: usize,
    garage: usize,
    game: usize,
}

impl Turns {
    /// They change with every match. The first match of the evening, and the menu before it, get the first songs.
    fn after(matches: u64, mode: GameMode, garage_class: VehicleClass, bank: &Bank) -> Self {
        let turn = |scene: Scene, count: u64| {
            let two = scene.tunes().iter().all(|tune| bank.has_second(*tune));
            usize::from(two && !count.is_multiple_of(2))
        };
        Self {
            menu: turn(Scene::Menu(0), matches),
            garage: turn(Scene::Garage(garage_class, 0), matches),
            game: turn(Scene::Match(mode, 0), matches + 1),
        }
    }
}

/// The state of the screens and of the match, as far as the music cares.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Situation<'w, 's> {
    app: Res<'w, State<AppState>>,
    loading: Option<Res<'w, LoadProgress>>,
    garage_class: Option<Res<'w, GarageClass>>,
    build: Option<Res<'w, PlayerBuild>>,
    view: Option<Res<'w, State<MatchView>>>,
    pause: Option<Res<'w, State<PauseState>>>,
    game: Res<'w, Time<Virtual>>,
    config: Res<'w, MatchConfig>,
    state: Res<'w, MatchState>,
    me: Query<'w, 's, (&'static Combatant, &'static Score), With<LocalPlayer>>,
    car: Query<'w, 's, (), With<LocalVehicle>>,
}

impl Situation<'_, '_> {
    fn garage_class(&self) -> VehicleClass {
        self.garage_class
            .as_ref()
            .and_then(|c| c.0)
            .or_else(|| self.build.as_ref().map(|b| b.0.shell.class()))
            .unwrap_or_default()
    }

    fn results(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|v| *v.get() == MatchView::Results)
    }

    fn paused(&self) -> bool {
        let pause = self.pause.as_ref();
        pause.is_some_and(|p| *p.get() == PauseState::Paused)
    }

    fn score(&self) -> Option<&Score> {
        self.me.iter().next().map(|(_, score)| score)
    }

    /// The music for this moment, `None` when there is nothing to be heard.
    fn wish(&self, silence: f32, turns: &Turns) -> Option<Wish> {
        let resting = silence > 0.0;
        let menu = Scene::Menu(turns.menu);
        let mut wish = match self.app.get() {
            AppState::Menu | AppState::Lobby => Wish {
                level: SCREENS,
                ..Wish::new(menu)
            },
            // The band is next door already, and with the menu the door flies open. The very first start takes
            // minutes: nobody has to spend them in front of a door.
            AppState::Loading => {
                let long = self.loading.as_ref().is_some_and(|progress| progress.fresh);
                Wish {
                    level: if long { SCREENS } else { 0.0 },
                    behind: !long,
                    ..Wish::new(menu)
                }
            }
            AppState::Garage => Wish {
                level: BENCH,
                ..Wish::new(Scene::Garage(self.garage_class(), turns.garage))
            },
            AppState::Match if self.results() => (!resting).then_some(Wish {
                level: SCREENS,
                ..Wish::new(menu)
            })?,
            AppState::Match => {
                let laps = self.score().map(|s| (s.lap, s.finish));
                let scene = scene(&self.state, &self.config, laps, turns.game)?;
                let countdown = self.state.phase == MatchPhase::Countdown;
                if resting || countdown && self.game.is_paused() {
                    return None;
                }
                let wrecked = laps.is_some() && self.car.is_empty();
                Wish {
                    green: countdown.then_some(self.state.clock),
                    behind: wrecked && self.state.phase == MatchPhase::Live,
                    ..Wish::new(scene)
                }
            }
            AppState::Viewer | AppState::UiKit => return None,
        };
        if self.paused() {
            wish.level += PAUSED;
        }
        Some(wish)
    }
}

/// The song for a moment of a match. `me`: the laps the player has done, and the place at the finish line.
fn scene(
    state: &MatchState,
    config: &MatchConfig,
    me: Option<(u8, u8)>,
    side: usize,
) -> Option<Scene> {
    let normal = Scene::Match(config.mode, side);
    match state.phase {
        MatchPhase::Countdown => Some(normal),
        MatchPhase::Live => {
            let (lap, finish) = me.unwrap_or_default();
            let racing = config.mode == GameMode::RaceToKill;
            if racing && finish > 0 {
                return Some(normal);
            }
            let last_lap = racing && me.is_some() && config.laps > 1 && lap + 1 >= config.laps;
            let last_minute = config.has_last_minute() && state.clock <= MatchState::LAST_MINUTE;
            Some(if last_lap || last_minute || state.sudden_death {
                Scene::Finale
            } else {
                normal
            })
        }
        MatchPhase::Idle | MatchPhase::Over => None,
    }
}

pub fn music(
    time: Res<Time<Real>>,
    prefs: Res<AudioPrefs>,
    situation: Situation,
    mut cues: MessageReader<FxCue>,
    bank: Res<Bank>,
    mut stage: ResMut<Stage>,
    mut jukebox: Local<Jukebox>,
    mut title: ResMut<TitleBar>,
    mut garage_playback: ResMut<GaragePlayback>,
) {
    let me = situation.me.iter().next().map(|(c, _)| c.slot);
    for cue in cues.read() {
        // A seeker that loses and finds the player ten times in a row is one fright.
        if let FxCue::LockOn { target, .. } = cue
            && jukebox
                .nags
                .age(About::Locked(*target), time.elapsed_secs())
                > 0.0
        {
            continue;
        }
        if let FxCue::Announce(Announcement::Go) = cue {
            // The drop. It lasts until nothing has happened for a while.
            jukebox.excitement = Excitement {
                heat: 1.2,
                felt: 1.0,
            };
        }
        jukebox.excitement.stir(weight(cue, me));
    }
    let dt = time.delta_secs();
    jukebox.now += f64::from(dt);
    jukebox.excitement.settle(dt);
    jukebox.silence = (jukebox.silence - dt).max(0.0);

    let state = &situation.state;
    let home = state.phase == MatchPhase::Live && situation.score().is_some_and(|s| s.finish > 0);
    let whistle = state.phase == MatchPhase::Over && !situation.results();
    if whistle || home && !jukebox.home {
        jukebox.silence = FANFARE;
        jukebox.excitement = Excitement::default();
    }
    jukebox.home = home;
    let playing = matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live);
    jukebox.matches += u64::from(playing && !jukebox.playing);
    jukebox.playing = playing;
    let turns = Turns::after(
        jukebox.matches,
        situation.config.mode,
        situation.garage_class(),
        &bank,
    );
    let wish = situation
        .wish(jukebox.silence, &turns)
        .filter(|_| prefs.music > 0.0);
    let fade = if jukebox.silence > 0.0 {
        WHISTLE
    } else {
        FADE.1
    };
    jukebox.follow(wish, fade, dt, &bank, &mut stage);
    title.set_if_neq(TitleBar(jukebox.title_bar()));
    let next_garage = jukebox.garage_playback(*situation.app.get());
    if next_garage.active || garage_playback.active {
        *garage_playback = next_garage;
    }
}

/// How much a thing that happens raises the pulse: a lot if it happens to the player.
fn weight(cue: &FxCue, me: Option<SlotId>) -> f32 {
    let mine = |slot: SlotId| me == Some(slot);
    match cue {
        FxCue::Fired { slot, .. } if mine(*slot) => 0.03,
        FxCue::Hit { victim, by, .. } if mine(*victim) || by.is_some_and(mine) => 0.05,
        FxCue::Ram { a, b, strength, .. } if mine(*a) || b.is_some_and(mine) => {
            (strength / 17_000.0).min(0.2)
        }
        FxCue::LockOn { target, .. } if mine(*target) => 0.3,
        FxCue::Wrecked { slot, by, .. } if mine(*slot) || by.is_some_and(mine) => 0.6,
        FxCue::Explosion { .. } => 0.03,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// A match song of two loops, 140 beats a minute, that began at second 0 with the band.
    fn song() -> Song {
        let layer = |voice| Layer {
            voice: VoiceId(voice),
            level: 0.0,
        };
        Song {
            scene: Scene::Match(GameMode::Deathmatch, 0),
            layers: vec![layer(1), layer(2)],
            began: 0.0,
            bar: 240.0 / 140.0,
            round: 28.0,
            duration_secs: 28.0 * (240.0 / 140.0),
            timeline: None,
            loud: 0,
            since: 0.0,
            breather: 0.0,
            told: (0.0, false),
        }
    }

    /// Lets it run for some seconds and gives the moments at which the halves changed.
    fn changes(song: &mut Song, from: f64, seconds: f64, felt: impl Fn(f64) -> f32) -> Vec<f64> {
        let stage = Stage::new(sound_gen::mix::channel().0);
        let wish = Wish::new(song.scene);
        let mut changes = Vec::new();
        for frame in 0..(seconds / f64::from(FRAME)) as u32 {
            let now = from + f64::from(frame) * f64::from(FRAME);
            let before = song.loud;
            song.mix(&wish, felt(now), now, FRAME, &stage);
            if song.loud != before {
                changes.push(now);
            }
        }
        changes
    }

    #[test]
    fn a_fight_raises_the_pulse_and_peace_calms_it_down() {
        let mut excitement = Excitement::default();
        for _ in 0..240 {
            excitement.stir(0.03);
            excitement.settle(FRAME);
        }
        assert!(excitement.felt > 0.9);
        for _ in 0..60 * 40 {
            excitement.settle(FRAME);
        }
        assert!(excitement.felt < 0.1);
    }

    #[test]
    fn the_halves_change_on_bar_lines() {
        let mut song = song();
        // Peace from the fifth second on, a fight again from the thirtieth.
        let changes = changes(&mut song, 0.0, 60.0, |now| {
            if (5.0..30.0).contains(&now) { 0.0 } else { 0.8 }
        });
        assert_eq!(changes.len(), 2, "{changes:?}");
        for (at, bars) in [(changes[0], PHRASE), (changes[1], 1.0)] {
            let phrase = bars * song.bar;
            let early = phrase - at % phrase;
            assert!(early <= 0.08, "{early} s before the line");
        }
        assert!(changes[1] - 30.0 < song.bar);
    }

    #[test]
    fn a_long_fight_gets_a_breather_and_a_drop() {
        let mut song = song();
        let changes = changes(&mut song, 0.0, 130.0, |_| 1.0);
        assert_eq!(changes.len(), 2, "{changes:?}");
        let bars: Vec<_> = changes.iter().map(|at| (at / song.bar).round()).collect();
        assert!(bars[0] >= LONGEST);
        assert_eq!(bars[1] - bars[0], BREATHER);
        assert_eq!(bars[1] % song.round, 0.0, "not on the first bar");
    }

    #[test]
    fn the_band_never_stops_where_its_loop_leads_up_to_the_first_bar() {
        for (peace, leaves) in [(17.5, 20.0), (25.5, 32.0), (29.0, 32.0)] {
            let mut song = song();
            let peace = peace * song.bar;
            let felt = |now| if now < peace { 0.8 } else { 0.0 };
            let changes = changes(&mut song, 0.0, 80.0, felt);
            assert_eq!(changes.len(), 1, "{changes:?}");
            assert_eq!((changes[0] / song.bar).round(), leaves);
        }
    }

    #[test]
    fn the_band_waits_next_door_until_the_menu_is_there() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::state::app::StatesPlugin;
        let heard = |screen: AppState, fresh: bool| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .insert_state(screen)
                .init_resource::<MatchConfig>()
                .init_resource::<MatchState>()
                .insert_resource(LoadProgress { fresh, ..default() });
            let turns = Turns {
                menu: 0,
                garage: 0,
                game: 0,
            };
            let look = move |situation: Situation| situation.wish(0.0, &turns);
            app.world_mut().run_system_once(look).unwrap().unwrap()
        };
        let loading = heard(AppState::Loading, false);
        let menu = heard(AppState::Menu, false);
        assert_eq!(loading.scene, menu.scene);
        assert!(loading.behind && !menu.behind);
        assert!(!heard(AppState::Loading, true).behind);
        // Softer than in a match, or nobody would hear the buttons.
        assert!(menu.level <= -4.0 && heard(AppState::Garage, false).level <= -4.0);
    }

    #[test]
    fn the_title_song_says_which_bar_it_plays() {
        let mut jukebox = Jukebox::default();
        assert_eq!(jukebox.title_bar(), None);
        jukebox.song = Some(Song {
            scene: Scene::Menu(0),
            bar: 2.5,
            round: 96.0,
            began: 1.0,
            ..song()
        });
        for (now, bar) in [
            (0.5, 0.0),
            (1.0, 0.0),
            (26.0, 10.0),
            (241.0, 0.0),
            (243.5, 1.0),
        ] {
            jukebox.now = now;
            assert_eq!(jukebox.title_bar(), Some(bar));
        }
        jukebox.song = Some(song());
        assert_eq!(jukebox.title_bar(), None);
    }

    #[test]
    fn the_last_minute_and_the_last_lap_have_their_own_tune() {
        let live = |clock| MatchState {
            phase: MatchPhase::Live,
            clock,
            ..Default::default()
        };
        let config = MatchConfig {
            minutes: 5.0,
            ..Default::default()
        };
        let normal = Some(Scene::Match(GameMode::Deathmatch, 0));
        assert_eq!(scene(&live(61.0), &config, None, 0), normal);
        assert_eq!(scene(&live(59.0), &config, None, 0), Some(Scene::Finale));
        assert_eq!(scene(&MatchState::default(), &config, None, 0), None);
        let race = MatchConfig {
            mode: GameMode::RaceToKill,
            laps: 3,
            ..config
        };
        let normal = Some(Scene::Match(GameMode::RaceToKill, 1));
        assert_eq!(scene(&live(200.0), &race, Some((1, 0)), 1), normal);
        let last = scene(&live(200.0), &race, Some((2, 0)), 1);
        assert_eq!(last, Some(Scene::Finale));
        // Home: the finale is over, whatever the others still do.
        assert_eq!(scene(&live(20.0), &race, Some((3, 1)), 1), normal);
    }

    fn dummy_track(bars: u32, duration_secs: f64, timeline: Option<Arc<Timeline>>) -> Track {
        let frames = (duration_secs * 48_000.0).round() as usize;
        let sample = Sample {
            data: vec![0; frames * 2],
            stereo: true,
            rate: 48_000.0,
            gain: 1.0,
        };
        Track {
            sample: Arc::new(sample),
            bar: (duration_secs / f64::from(bars.max(1))) as f32,
            timeline,
        }
    }

    #[test]
    fn garage_class_maps_to_expected_tunes_and_falls_back_gracefully() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::state::app::StatesPlugin;

        let turns = Turns {
            menu: 0,
            garage: 0,
            game: 0,
        };

        // Without GarageClass or PlayerBuild, defaults cleanly to VehicleClass::default() (Buggy).
        let mut minimal = App::new();
        minimal
            .add_plugins((MinimalPlugins, StatesPlugin))
            .insert_state(AppState::Garage)
            .init_resource::<MatchConfig>()
            .init_resource::<MatchState>();
        let wish = minimal
            .world_mut()
            .run_system_once(move |s: Situation| s.wish(0.0, &turns))
            .unwrap()
            .unwrap();
        assert_eq!(wish.scene, Scene::Garage(VehicleClass::Buggy, 0));
        assert_eq!(wish.scene.tunes(), &[Tune::GarageBuggy]);

        // PlayerBuild sets class when GarageClass is None.
        minimal.insert_resource(PlayerBuild(Loadout::stock(Shell::Thimble)));
        let wish = minimal
            .world_mut()
            .run_system_once(move |s: Situation| s.wish(0.0, &turns))
            .unwrap()
            .unwrap();
        assert_eq!(wish.scene, Scene::Garage(VehicleClass::Tank, 0));
        assert_eq!(wish.scene.tunes(), &[Tune::GarageTank]);

        // Explicit GarageClass overrides PlayerBuild for all 6 classes.
        let expected = [
            (VehicleClass::Buggy, Tune::GarageBuggy),
            (VehicleClass::Muscle, Tune::GarageMuscle),
            (VehicleClass::Crawler, Tune::GarageCrawler),
            (VehicleClass::BigRig, Tune::GarageBigRig),
            (VehicleClass::Tank, Tune::GarageTank),
            (VehicleClass::Loader, Tune::GarageLoader),
        ];
        for (class, tune) in expected {
            minimal.insert_resource(GarageClass(Some(class)));
            let wish = minimal
                .world_mut()
                .run_system_once(move |s: Situation| s.wish(0.0, &turns))
                .unwrap()
                .unwrap();
            assert_eq!(wish.scene, Scene::Garage(class, 0));
            assert_eq!(wish.scene.tunes(), &[tune]);
        }
    }

    #[test]
    fn garage_swap_uses_clean_crossfade_while_screen_change_uses_door() {
        assert_eq!(
            transition_kind(
                Scene::Garage(VehicleClass::Buggy, 0),
                Scene::Garage(VehicleClass::Muscle, 0),
                None,
            ),
            Transition::GarageSwap
        );
        assert_eq!(
            transition_kind(Scene::Menu(0), Scene::Garage(VehicleClass::Buggy, 0), None,),
            Transition::ScreenLeave
        );
        assert_eq!(
            transition_kind(Scene::Garage(VehicleClass::Buggy, 0), Scene::Menu(0), None,),
            Transition::ScreenLeave
        );
        assert_eq!(GARAGE_SWAP_OUT, 0.45);
        assert_eq!(GARAGE_SWAP_DELAY, 0.10);
        assert_eq!(GARAGE_SWAP_IN, 0.35);
    }

    #[test]
    fn garage_playback_tracks_playing_song_across_async_load_and_synthetic_fallback() {
        let bank = Bank::empty();
        let buggy_tl = Arc::new(
            Timeline::from_json_str(
                r#"{
                "sample_rate": 48000,
                "total_frames": 384000,
                "duration_secs": 8.0,
                "tempos": [{ "secs": 0.0, "bpm": 120.0 }],
                "bars": [
                    { "bar": 1, "secs": 0.0, "start_beat": 0.0, "end_beat": 4.0 },
                    { "bar": 2, "secs": 2.0, "start_beat": 4.0, "end_beat": 8.0 },
                    { "bar": 3, "secs": 4.0, "start_beat": 8.0, "end_beat": 12.0 },
                    { "bar": 4, "secs": 6.0, "start_beat": 12.0, "end_beat": 16.0 }
                ],
                "sections": [
                    { "id": "s1", "name": "Intro", "secs": 0.0, "tags": ["section", "intro"] },
                    { "id": "s2", "name": "Hook", "secs": 4.0, "tags": ["section", "hook"] }
                ]
            }"#,
            )
            .unwrap(),
        );
        bank.seed_tune(Tune::GarageBuggy, 0, dummy_track(4, 8.0, Some(buggy_tl)));

        let mut stage = Stage::new(sound_gen::mix::channel().0);
        let mut jukebox = Jukebox {
            now: 1.0,
            ..Default::default()
        };

        // Start Buggy theme.
        let wish_buggy = Wish::new(Scene::Garage(VehicleClass::Buggy, 0));
        jukebox.follow(Some(wish_buggy), FADE.1, FRAME, &bank, &mut stage);
        jukebox.now = 13.5; // 12.5 s elapsed -> wraps to 4.5 s in 8.0 s loop.
        let pb = jukebox.garage_playback(AppState::Garage);
        assert!(pb.active);
        assert_eq!(pb.class, Some(VehicleClass::Buggy));
        assert!((pb.duration_secs - 8.0).abs() < 1e-6);
        assert!((pb.position_secs - 4.5).abs() < 1e-6);
        assert_eq!(pb.position_frames, 216_000);
        let snap = pb.snapshot.as_ref().unwrap();
        assert_eq!(snap.section_name, "Hook");
        assert_eq!(snap.bar_number, 3);

        // Request Tank while Tune::GarageTank is still loading (not seeded yet).
        // GaragePlayback MUST continue reporting the playing Buggy song!
        let wish_tank = Wish::new(Scene::Garage(VehicleClass::Tank, 0));
        jukebox.follow(Some(wish_tank), FADE.1, FRAME, &bank, &mut stage);
        let pb_loading = jukebox.garage_playback(AppState::Garage);
        assert!(pb_loading.active);
        assert_eq!(pb_loading.class, Some(VehicleClass::Buggy));

        // Now Tank finishes loading WITHOUT a .timeline.json sidecar -> synthetic fallback!
        bank.seed_tune(Tune::GarageTank, 0, dummy_track(8, 16.0, None));
        jukebox.follow(Some(wish_tank), FADE.1, FRAME, &bank, &mut stage);
        // Right after swap, jukebox.now == 13.5 and song.began == 13.5 + 0.10 (delay).
        let pb_delay = jukebox.garage_playback(AppState::Garage);
        assert!(pb_delay.active);
        assert_eq!(pb_delay.class, Some(VehicleClass::Tank));
        assert_eq!(pb_delay.position_secs, 0.0);
        assert_eq!(pb_delay.position_frames, 0);
        assert!(pb_delay.timeline.is_some());
        assert_eq!(pb_delay.snapshot.as_ref().unwrap().section_name, "Intro");

        // Advance past delay + 1 loop (13.6 + 17.0 = 30.6 -> 1.0 s into 16.0 s loop).
        jukebox.now = 30.6;
        let pb_tank = jukebox.garage_playback(AppState::Garage);
        assert_eq!(pb_tank.class, Some(VehicleClass::Tank));
        assert!((pb_tank.position_secs - 1.0).abs() < 1e-6);
        assert!(pb_tank.position_frames < (16.0 * 48_000.0) as u64);

        // Leaving AppState::Garage deactivates GaragePlayback.
        let pb_menu = jukebox.garage_playback(AppState::Menu);
        assert!(!pb_menu.active);
        assert_eq!(pb_menu.class, None);
        assert!(pb_menu.snapshot.is_none());

        // Muting / stopping music clears active song and deactivates GaragePlayback.
        jukebox.follow(None, FADE.1, FRAME, &bank, &mut stage);
        assert!(!jukebox.garage_playback(AppState::Garage).active);
    }
}
