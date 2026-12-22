//! Which music plays, and how loud.
//!
//! In a match two tunes of the same length and tempo run in step, one for quiet moments and one for
//! fights, and the mix between them follows what happens around the player. The last minute has a tune
//! of its own.

use super::alarm::{About, Nags};
use super::bank::Bank;
use super::stage::Stage;
use crate::prefs::AudioPrefs;
use crate::state::{AppState, MatchView, PauseState};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Tune;
use sound_gen::dsp::{clamp01, db};
use sound_gen::mix::{Blast, Command, Group, PlayCmd, Source, Start, VoiceId, VoiceParams};
use std::f32::consts::FRAC_PI_2;

/// Seconds for the excitement to fall to a third.
const CALM_DOWN: f32 = 9.0;
/// Seconds the mix takes to follow it, so that a single shot does not swing the music.
const FOLLOW: f32 = 1.6;
/// Seconds to fade in, and to fade out when a tune is no longer wanted.
const FADE: (f32, f32) = (0.8, 1.4);
/// Seconds of silence after a match, for the fanfare.
const FANFARE: f32 = 6.0;
/// The music moves back this far behind the pause menu, in dB.
const PAUSED: f32 = -7.0;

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
        self.felt += (self.heat.min(1.0) - self.felt) * (1.0 - (-dt / FOLLOW).exp());
    }
}

struct Playing {
    voice: VoiceId,
    gain: f32,
}

/// What is playing, and what the player has been through.
#[derive(Default)]
pub struct Jukebox {
    playing: HashMap<Tune, Playing>,
    excitement: Excitement,
    nags: Nags,
    /// Seconds until the menu music may start.
    silence: f32,
}

/// The state of the screens, as far as the music cares.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Screens<'w> {
    app: Res<'w, State<AppState>>,
    view: Option<Res<'w, State<MatchView>>>,
    pause: Option<Res<'w, State<PauseState>>>,
}

pub fn music(
    time: Res<Time<Real>>,
    prefs: Res<AudioPrefs>,
    screens: Screens,
    state: Res<MatchState>,
    me: Query<&Combatant, With<LocalPlayer>>,
    mut cues: MessageReader<FxCue>,
    bank: Res<Bank>,
    mut stage: ResMut<Stage>,
    mut jukebox: Local<Jukebox>,
) {
    let me = me.iter().next().map(|c| c.slot);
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
        jukebox.excitement.stir(weight(cue, me));
    }
    let dt = time.delta_secs();
    jukebox.excitement.settle(dt);
    jukebox.silence = (jukebox.silence - dt).max(0.0);

    let paused = screens
        .pause
        .is_some_and(|p| *p.get() == PauseState::Paused);
    let results = screens.view.is_some_and(|v| *v.get() == MatchView::Results);
    if state.phase == MatchPhase::Over && !results {
        jukebox.silence = FANFARE;
    }
    let mut wanted = if prefs.music <= 0.0 {
        Vec::new()
    } else {
        match screens.app.get() {
            AppState::Menu | AppState::Lobby => vec![(Tune::Menu, 1.0)],
            AppState::Garage => vec![(Tune::Garage, 1.0)],
            AppState::Match if results && jukebox.silence <= 0.0 => vec![(Tune::Menu, 0.8)],
            AppState::Match if !results => match_mix(&state, jukebox.excitement.felt),
            AppState::Match | AppState::Loading | AppState::Viewer | AppState::UiKit => Vec::new(),
        }
    };
    if paused {
        for (_, gain) in &mut wanted {
            *gain *= db(PAUSED);
        }
    }
    play(&wanted, &bank, &mut stage, &mut jukebox.playing);
}

/// The two halves of the match music, always equally loud together.
fn match_mix(state: &MatchState, excitement: f32) -> Vec<(Tune, f32)> {
    if state.phase != MatchPhase::Live {
        return Vec::new();
    }
    if state.clock <= MatchState::LAST_MINUTE || state.sudden_death {
        return vec![(Tune::LastMinute, 1.0)];
    }
    let turn = clamp01(excitement) * FRAC_PI_2;
    vec![(Tune::MatchCalm, turn.cos()), (Tune::MatchHot, turn.sin())]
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

fn play(
    wanted: &[(Tune, f32)],
    bank: &Bank,
    stage: &mut Stage,
    playing: &mut HashMap<Tune, Playing>,
) {
    playing.retain(|tune, now| {
        let stays = wanted.iter().any(|(t, _)| t == tune);
        if !stays {
            stage.tell(Command::Stop {
                id: now.voice,
                fade: FADE.1,
            });
        }
        stays
    });
    for (tune, share) in wanted {
        let gain = share * db(tune.level());
        if let Some(now) = playing.get_mut(tune) {
            if (now.gain - gain).abs() > 0.02 * db(tune.level()) {
                now.gain = gain;
                stage.tell(Command::Set {
                    id: now.voice,
                    params: loudness(gain),
                    ramp: 0.25,
                });
            }
            continue;
        }
        let Some(sample) = bank.tune(*tune) else {
            continue;
        };
        // In step with whatever plays already. Tunes that do not belong together never do.
        let start = playing
            .values()
            .next()
            .map_or(Start::Beginning, |p| Start::With(p.voice));
        let voice = stage.new_voice();
        stage.tell(Command::Play(PlayCmd {
            id: voice,
            source: Source::Sample(sample),
            group: Group::Music,
            params: loudness(gain),
            looped: true,
            start,
            flat: true,
            fade_in: FADE.0,
            delay: 0.0,
            priority: 20,
            blast: Blast::No,
        }));
        playing.insert(*tune, Playing { voice, gain });
    }
}

fn loudness(gain: f32) -> VoiceParams {
    VoiceParams {
        gain,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(clock: f32) -> MatchState {
        MatchState {
            phase: MatchPhase::Live,
            clock,
            ..Default::default()
        }
    }

    #[test]
    fn a_fight_turns_the_music_hot_and_peace_cools_it_down() {
        let mut excitement = Excitement::default();
        let hot = |e: &Excitement| match_mix(&live(200.0), e.felt)[1].1;
        assert!(hot(&excitement) < 0.01);
        for _ in 0..240 {
            excitement.stir(0.03);
            excitement.settle(1.0 / 60.0);
        }
        assert!(hot(&excitement) > 0.9);
        for _ in 0..60 * 40 {
            excitement.settle(1.0 / 60.0);
        }
        assert!(hot(&excitement) < 0.1);
    }

    #[test]
    fn the_last_minute_has_its_own_tune() {
        assert_eq!(match_mix(&live(59.0), 0.0)[0].0, Tune::LastMinute);
        assert!(match_mix(&MatchState::default(), 1.0).is_empty());
    }
}
