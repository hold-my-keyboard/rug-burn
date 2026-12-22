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
use crate::prefs::AudioPrefs;
use crate::state::{AppState, MatchView, PauseState};
use bevy::prelude::*;
use core_sim::prelude::*;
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

/// What the music is for, and whether it is the first or the second song for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Menu(usize),
    Garage(usize),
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
            Self::Garage(_) => &[Tune::Garage],
            Self::Match(GameMode::Deathmatch, _) => &[Tune::WreckHot, Tune::WreckCalm],
            Self::Match(GameMode::TeamDemolition, _) => &[Tune::TeamsHot, Tune::TeamsCalm],
            Self::Match(GameMode::KingOfTheDresser, _) => &[Tune::KingHot, Tune::KingCalm],
            Self::Match(GameMode::RaceToKill, _) => &[Tune::RaceHot, Tune::RaceCalm],
            Self::Finale => &[Tune::LastMinute],
        }
    }

    fn side(self) -> usize {
        match self {
            Self::Menu(side) | Self::Garage(side) | Self::Match(_, side) => side,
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
        (now, delay): (f64, f32),
        stage: &mut Stage,
    ) -> Self {
        let loud = if hot { 0 } else { tracks.len() - 1 };
        let bar = tracks.first().map_or(2.0, |t| f64::from(t.bar));
        let round = (tracks.first()).map_or(1.0, |t| (f64::from(t.sample.seconds()) / bar).round());
        let told = (wish.level, wish.behind);
        let on_time = delay > 0.0 || wish.green.is_some();
        let mut first = None;
        let mut layers = Vec::new();
        for (i, (track, tune)) in tracks.iter().zip(wish.scene.tunes()).enumerate() {
            let level = tune.level();
            let voice = stage.new_voice();
            stage.tell(Command::Play(PlayCmd {
                looped: true,
                start: first.map_or(Start::Beginning, Start::With),
                fade_in: if on_time { 0.0 } else { FADE.0 },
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

impl Jukebox {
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
        if let Some(old) = self.song.take() {
            if wish.scene == Scene::Finale {
                delay = old.until(1.0, now);
                old.stop(CUT, stage);
                delay += roll(delay, &wish, bank, stage);
            } else if wish.green.is_none() {
                old.leave(stage);
                delay = LEAVE.1;
            } else {
                old.stop(FADE.1, stage);
            }
        }
        if let Scene::Match(..) = wish.scene {
            // It must be there when the last minute comes.
            bank.tune(Tune::LastMinute, 0);
        }
        let hot = wish.green.is_some() || felt > FIGHT;
        self.song = Some(Song::play(&wish, &tracks, hot, (now, delay), stage));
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

/// Whose turn it is, the first song (0) or the second one (1), where there are two for the same purpose.
struct Turns {
    menu: usize,
    garage: usize,
    game: usize,
}

impl Turns {
    /// They change with every match. The first match of the evening, and the menu before it, get the first songs.
    fn after(matches: u64, mode: GameMode, bank: &Bank) -> Self {
        let turn = |scene: Scene, count: u64| {
            let two = scene.tunes().iter().all(|tune| bank.has_second(*tune));
            usize::from(two && !count.is_multiple_of(2))
        };
        Self {
            menu: turn(Scene::Menu(0), matches),
            garage: turn(Scene::Garage(0), matches),
            game: turn(Scene::Match(mode, 0), matches + 1),
        }
    }
}

/// The state of the screens and of the match, as far as the music cares.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Situation<'w, 's> {
    app: Res<'w, State<AppState>>,
    loading: Option<Res<'w, LoadProgress>>,
    view: Option<Res<'w, State<MatchView>>>,
    pause: Option<Res<'w, State<PauseState>>>,
    game: Res<'w, Time<Virtual>>,
    config: Res<'w, MatchConfig>,
    state: Res<'w, MatchState>,
    me: Query<'w, 's, (&'static Combatant, &'static Score), With<LocalPlayer>>,
    car: Query<'w, 's, (), With<LocalVehicle>>,
}

impl Situation<'_, '_> {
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
                ..Wish::new(Scene::Garage(turns.garage))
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
    let turns = Turns::after(jukebox.matches, situation.config.mode, &bank);
    let wish = situation
        .wish(jukebox.silence, &turns)
        .filter(|_| prefs.music > 0.0);
    let fade = if jukebox.silence > 0.0 {
        WHISTLE
    } else {
        FADE.1
    };
    jukebox.follow(wish, fade, dt, &bank, &mut stage);
}

/// How much a thing that happens raises the pulse: a lot if it happens to the player.
fn weight(cue: &FxCue, me: Option<SlotId>) -> f32 {
    let mine = |slot: SlotId| me == Some(slot);
    match cue {
        FxCue::Fired { slot, .. } if mine(*slot) => 0.03,
        FxCue::Hit { victim, by, .. } if mine(*victim) || by.is_some_and(mine) => 0.05,
        FxCue::Ram { a, b, strength, .. } if mine(*a) || b.is_some_and(mine) => {
            (strength / 30_000.0).min(0.2)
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
}
