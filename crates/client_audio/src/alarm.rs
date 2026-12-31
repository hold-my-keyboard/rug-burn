//! Warnings that stop before they get on the nerves.
//!
//! A danger is news for two or three seconds. After that the player knows, and a beep that goes on
//! only covers the match. So nothing that warns is played directly: it asks here how loud it may be.
//! [`Alarm`] is for dangers that last, [`Nags`] for warnings that come as single events.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::SlotId;
use sound_gen::dsp::inverse_lerp;

/// Seconds for which a danger is announced at full loudness, and after which it is silent.
const NEWS: (f32, f32) = (1.0, 2.8);
/// How much quieter the last beep is than the first, in dB.
const FADES: f32 = -12.0;
/// A danger has to be gone for this many seconds before it is news again. A seeker that loses its
/// target behind a table leg and finds it again has nothing new to say.
const FORGOTTEN: f32 = 6.0;

/// Loudness in dB of a warning about something that began `age` seconds ago. Nothing when the player
/// has heard enough of it.
pub fn quieter(age: f32) -> Option<f32> {
    (age <= NEWS.1).then(|| FADES * inverse_lerp(NEWS.0, NEWS.1, age))
}

/// A danger that lasts, looked at in every frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Alarm {
    /// Seconds for which the player has been warned; nothing before the first moment.
    heard: Option<f32>,
    /// Seconds since the danger was over.
    gone: f32,
}

impl Alarm {
    /// Call it once per frame. Says how loud the warning is in dB, or nothing without a danger and
    /// when the player knows about it by now.
    pub fn follow(&mut self, danger: bool, dt: f32) -> Option<f32> {
        if !danger {
            self.gone += dt;
            if self.gone > FORGOTTEN {
                self.heard = None;
            }
            return None;
        }
        self.gone = 0.0;
        let age = self.heard.map_or(0.0, |age| age + dt);
        self.heard = Some(age);
        quieter(age)
    }

    /// Like [`Alarm::follow`] for a warning that sounds once: true in the frame the danger begins.
    pub fn begins(&mut self, danger: bool, dt: f32) -> bool {
        let unheard = self.heard.is_none();
        self.follow(danger, dt).is_some() && unheard
    }
}

/// What a warning is about that comes as an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum About {
    /// The player's seeker is looking at this car.
    Sought(SlotId),
    /// A seeker has got hold of this car.
    Locked(SlotId),
    /// Somebody is near the mine at this place, in whole units.
    Mine(IVec3),
    /// The player scores in the zone.
    Zone,
}

/// Remembers which warnings have been given: when each began and when it last came.
#[derive(Default)]
pub struct Nags(HashMap<About, (f32, f32)>);

impl Nags {
    /// Call it when the event comes. Returns for how many seconds this has been going on, 0 when it
    /// is news. Every repetition puts off the moment at which it is news again.
    pub fn age(&mut self, about: About, now: f32) -> f32 {
        self.0.retain(|_, (_, last)| now - *last <= FORGOTTEN);
        let (first, last) = self.0.entry(about).or_insert((now, now));
        *last = now;
        now - *first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Loudness of every frame in which the alarm sounds, for a danger that comes and goes.
    fn heard(alarm: &mut Alarm, seconds: f32, danger: impl Fn(f32) -> bool) -> Vec<f32> {
        (0..(seconds / DT) as usize)
            .filter_map(|i| alarm.follow(danger(i as f32 * DT), DT))
            .collect()
    }

    #[test]
    fn a_danger_that_stays_is_silent_after_three_seconds() {
        let mut alarm = Alarm::default();
        let levels = heard(&mut alarm, 60.0, |_| true);
        assert!(levels.len() as f32 * DT < 3.0, "{} frames", levels.len());
        assert_eq!(levels[0], 0.0);
        assert!(levels.windows(2).all(|w| w[1] <= w[0]), "gets louder again");
        assert!(levels[levels.len() - 1] < -10.0);
    }

    #[test]
    fn a_danger_that_flickers_is_one_danger() {
        let mut alarm = Alarm::default();
        let levels = heard(&mut alarm, 60.0, |t| t % 0.5 < 0.25);
        assert!(levels.len() as f32 * DT < 3.0, "{} frames", levels.len());
    }

    #[test]
    fn a_new_danger_after_a_while_is_news_again() {
        let mut alarm = Alarm::default();
        assert!(alarm.begins(true, DT));
        assert!(!alarm.begins(true, DT));
        assert!(heard(&mut alarm, FORGOTTEN + 1.0, |_| false).is_empty());
        assert!(alarm.begins(true, DT));
    }

    #[test]
    fn a_seeker_that_loses_and_finds_its_target_reports_it_once() {
        let mut nags = Nags::default();
        let target = About::Locked(SlotId(3));
        let reports = (0..100).filter(|i| nags.age(target, 0.4 * *i as f32) == 0.0);
        assert_eq!(reports.count(), 1);
        // Another car is news, and so is the first one after a while.
        assert_eq!(nags.age(About::Locked(SlotId(4)), 40.0), 0.0);
        assert_eq!(nags.age(target, 60.0), 0.0);
    }

    #[test]
    fn a_mine_beeps_a_few_times() {
        let mut nags = Nags::default();
        let mine = About::Mine(IVec3::new(4, 0, 7));
        let beeps = (0..100).filter(|i| quieter(nags.age(mine, 0.4 * *i as f32)).is_some());
        assert!((5..=8).contains(&beeps.count()));
    }
}
