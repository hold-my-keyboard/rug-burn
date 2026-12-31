//! The commentator: one voice, one line at a time.
//!
//! Whoever wants something said puts in a [`Wish`]. Of all wishes the most important one is spoken
//! as soon as the voice is free; what is out of date by then is never said. Without recorded lines the
//! commentator is silent and the signals of [`announcer`](super::announcer) do the work alone.

use super::bank::Bank;
use super::stage::Stage;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use client_base::state::AppState;
use sound_gen::dsp::{Rng, db};
use sound_gen::mix::{Blast, Command, Group, PlayCmd, Source, Start, VoiceId, VoiceParams};

/// Average loudness of the voice in dB. Above everything except an explosion.
const LEVEL: f32 = -15.0;
/// Seconds between two lines, when the second one must be said. See [`pause`].
const BREATH: f32 = 0.18;
/// Seconds at the end of every recorded line in which only the arena answers. The next line may begin over that.
const RING: f32 = 0.5;
/// A line this much more important cuts off the one that is being spoken.
const INTERRUPTS: u8 = 4;
/// Nobody wants to hear the same line twice within this many seconds.
const OLD_NEWS: f32 = 5.0;

/// Something to say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// Name of the lines, without `voice/`.
    pub occasion: &'static str,
    /// Higher goes first. Small talk is 1, the end of the match 9.
    pub weight: u8,
    /// Seconds to wait, and seconds after which it is no longer worth saying.
    pub delay: f32,
    pub fresh: f32,
}

impl Wish {
    pub fn new(occasion: &'static str, weight: u8) -> Self {
        Self {
            occasion,
            weight,
            delay: 0.0,
            fresh: 1.6,
        }
    }

    pub fn after(self, delay: f32) -> Self {
        Self { delay, ..self }
    }

    pub fn fresh(self, fresh: f32) -> Self {
        Self { fresh, ..self }
    }
}

/// Seconds of silence a line waits for after the one before. Somebody who never stops talking is not
/// listened to: only what decides the match comes right away, and most of the rest is old by then.
fn pause(weight: u8) -> f32 {
    match weight {
        0..=2 => 7.0,
        3 | 4 => 4.0,
        5 => 2.2,
        _ => BREATH,
    }
}

struct Speaking {
    voice: VoiceId,
    weight: u8,
    until: f32,
}

#[derive(Resource)]
pub struct Commentator {
    wishes: Vec<(Wish, f32)>,
    speaking: Option<Speaking>,
    /// When the last line ended or will end.
    quiet: f32,
    /// When each occasion was last spoken about, and with which words.
    said: HashMap<&'static str, (f32, usize)>,
    now: f32,
    rng: Rng,
}

impl Default for Commentator {
    fn default() -> Self {
        Self {
            wishes: Vec::new(),
            speaking: None,
            quiet: f32::NEG_INFINITY,
            said: HashMap::default(),
            now: 0.0,
            rng: Rng::named("commentator", 0),
        }
    }
}

impl Commentator {
    pub fn say(&mut self, wish: Wish) {
        self.wishes.push((wish, self.now + wish.delay));
    }

    /// Small talk: said only now and then.
    pub fn maybe(&mut self, chance: f32, wish: Wish) {
        if self.rng.chance(chance) {
            self.say(wish);
        }
    }

    /// Whose turn it is, if the voice is free or this is worth interrupting for.
    fn next(&mut self, can_say: impl Fn(&str) -> bool) -> Option<Wish> {
        let now = self.now;
        let said = &self.said;
        self.wishes.retain(|(wish, due)| {
            now <= due + wish.fresh
                && can_say(wish.occasion)
                && said
                    .get(wish.occasion)
                    .is_none_or(|(at, _)| now - at > OLD_NEWS)
        });
        if self.speaking.as_ref().is_some_and(|s| now >= s.until) {
            self.speaking = None;
        }
        let silence = now - self.quiet;
        let best = (0..self.wishes.len())
            .filter(|i| {
                let (wish, due) = &self.wishes[*i];
                *due <= now && (self.speaking.is_some() || silence >= pause(wish.weight))
            })
            .max_by_key(|i| self.wishes[*i].0.weight)?;
        let bar = self.speaking.as_ref().map_or(0, |s| s.weight + INTERRUPTS);
        if self.wishes[best].0.weight < bar {
            return None;
        }
        Some(self.wishes.swap_remove(best).0)
    }

    /// Any of the lines for an occasion, but not the one from last time.
    fn choose(&mut self, occasion: &'static str, count: usize) -> usize {
        let last = self
            .said
            .get(occasion)
            .map_or(usize::MAX, |(_, take)| *take);
        let mut take = self.rng.index(count);
        if take == last {
            take = (take + 1) % count;
        }
        self.said.insert(occasion, (self.now, take));
        take
    }
}

pub fn speak(
    time: Res<Time<Real>>,
    bank: Res<Bank>,
    mut commentator: ResMut<Commentator>,
    mut stage: ResMut<Stage>,
) {
    let commentator = &mut *commentator;
    commentator.now += time.delta_secs();
    if commentator.wishes.is_empty() {
        return;
    }
    let lines = |occasion: &str| bank.lines(&format!("voice/{occasion}"));
    let Some(wish) = commentator.next(|occasion| !lines(occasion).is_empty()) else {
        return;
    };
    let takes = lines(wish.occasion);
    let take = commentator.choose(wish.occasion, takes.len());
    let Some(line) = takes.get(take) else { return };
    if let Some(old) = commentator.speaking.take() {
        stage.tell(Command::Stop {
            id: old.voice,
            fade: 0.06,
        });
    }
    let voice = stage.new_voice();
    stage.tell(Command::Play(PlayCmd {
        id: voice,
        source: Source::Sample(line.clone()),
        group: Group::Announcer,
        params: VoiceParams {
            gain: db(LEVEL),
            ..Default::default()
        },
        looped: false,
        start: Start::Beginning,
        flat: true,
        fade_in: 0.0,
        delay: 0.0,
        priority: 19,
        blast: Blast::No,
    }));
    commentator.quiet = commentator.now + (line.seconds() - RING).max(0.0);
    commentator.speaking = Some(Speaking {
        voice,
        weight: wish.weight,
        until: commentator.quiet,
    });
}

/// The player left the match: nothing of it is worth a word any more.
pub fn hush(mut commentator: ResMut<Commentator>, stage: Res<Stage>) {
    commentator.wishes.clear();
    if let Some(line) = commentator.speaking.take() {
        stage.tell(Command::Stop {
            id: line.voice,
            fade: 0.25,
        });
    }
}

/// The name of the game, once, as soon as the menu and the voice are there.
pub fn title(
    app: Res<State<AppState>>,
    bank: Res<Bank>,
    mut commentator: ResMut<Commentator>,
    mut said: Local<bool>,
) {
    if !*said && *app.get() == AppState::Menu && !bank.lines("voice/title").is_empty() {
        *said = true;
        commentator.say(Wish::new("title", 5).after(0.9));
    }
}

/// Somebody comes to the workbench.
pub fn welcome(mut commentator: ResMut<Commentator>) {
    commentator.maybe(0.7, Wish::new("garage", 1).after(1.7));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets time pass with lines of a second each, and lists what is said when.
    fn listen(commentator: &mut Commentator, seconds: f32) -> Vec<(&'static str, f32)> {
        let mut heard = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            commentator.now += 1.0 / 60.0;
            if let Some(wish) = commentator.next(|_| true) {
                commentator.choose(wish.occasion, 3);
                commentator.quiet = commentator.now + 1.0;
                commentator.speaking = Some(Speaking {
                    voice: VoiceId(1),
                    weight: wish.weight,
                    until: commentator.quiet,
                });
                heard.push((wish.occasion, commentator.now));
            }
        }
        heard
    }

    #[test]
    fn never_two_at_once_and_the_important_one_first() {
        let mut commentator = Commentator::default();
        commentator.say(Wish::new("lead_gained", 6));
        commentator.say(Wish::new("streak_3", 7));
        let heard = listen(&mut commentator, 3.0);
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].0, "streak_3");
        assert!(heard[1].1 - heard[0].1 >= 1.0);
    }

    #[test]
    fn small_talk_waits_for_a_pause() {
        let mut commentator = Commentator::default();
        commentator.say(Wish::new("low_health", 3));
        commentator.say(Wish::new("own_wreck", 4).after(1.5));
        commentator.say(Wish::new("zone_moving", 4).after(4.5));
        commentator.say(Wish::new("result_draw", 9).after(5.8).fresh(3.0));
        let heard = listen(&mut commentator, 8.0);
        // The wreck is old news when the voice has had its rest; the result does not wait for one.
        let said: Vec<_> = heard.iter().map(|(what, _)| *what).collect();
        assert_eq!(said, ["low_health", "zone_moving", "result_draw"]);
    }

    #[test]
    fn the_end_of_the_match_interrupts_small_talk() {
        let mut commentator = Commentator::default();
        commentator.say(Wish::new("big_jump", 1));
        listen(&mut commentator, 0.2);
        commentator.say(Wish::new("result_victory", 9));
        let heard = listen(&mut commentator, 0.2);
        assert_eq!(heard.len(), 1);
    }

    #[test]
    fn old_news_is_not_told() {
        let mut commentator = Commentator::default();
        commentator.say(Wish::new("result_draw", 8));
        listen(&mut commentator, 0.1);
        commentator.say(Wish::new("wreck", 3).fresh(0.5));
        assert!(listen(&mut commentator, 2.0).is_empty());
        // The same twice within seconds is once too often.
        commentator.say(Wish::new("result_draw", 8));
        assert!(listen(&mut commentator, 1.0).is_empty());
    }
}
