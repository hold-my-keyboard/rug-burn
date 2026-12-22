//! Loud things push quieter groups down for a moment, so an explosion can be big without everything
//! being turned up, and an announcement is heard over the music.

use super::proto::Group;
use crate::dsp::{db, smoothstep};

/// Below this level (linear, average over a block) a group pushes nobody; above the second value it
/// pushes with full force.
const STARTS: f32 = 0.035;
const FULL: f32 = 0.24;
const ATTACK: f32 = 0.004;
const RELEASE: f32 = 0.28;

/// Groups with many voices, and the average level from which on they are a crowd: what is above it is
/// turned down by [`PRESS`]. One explosion stays as big as it is, ten in a row do not become a wall.
const CROWDS: [(Group, f32); 2] = [(Group::Sfx, 0.13), (Group::Cars, 0.06)];
const PRESS: f32 = 0.6;
/// Slow enough to let the first moment of every blast through.
const CROWD_ATTACK: f32 = 0.22;
const CROWD_RELEASE: f32 = 0.8;

/// Who pushes whom, and by how many decibels at most.
const RULES: [(Group, Group, f32); 14] = [
    // What the player does comes first.
    (Group::Mine, Group::Sfx, 4.0),
    (Group::Mine, Group::Cars, 4.0),
    (Group::Mine, Group::Music, 3.0),
    (Group::Mine, Group::Ambience, 9.0),
    // Who fires is a car, and it must be heard where it comes from.
    (Group::Sfx, Group::Cars, 3.5),
    (Group::Sfx, Group::Ambience, 9.0),
    (Group::Sfx, Group::Music, 4.5),
    // The player's own car gives way least: it must always be clear.
    (Group::Sfx, Group::Own, 2.5),
    (Group::Own, Group::Ambience, 5.0),
    (Group::Announcer, Group::Music, 5.0),
    (Group::Announcer, Group::Cars, 3.0),
    (Group::Announcer, Group::Sfx, 2.0),
    (Group::Announcer, Group::Ambience, 5.0),
    // A button that is pressed answers. The quiet tick of moving through a menu is below the threshold.
    (Group::Ui, Group::Music, 3.0),
];

#[derive(Default)]
pub struct Ducker {
    level: [f32; Group::COUNT],
    gain: [f32; Group::COUNT],
    /// Average energy of the [`CROWDS`].
    crowd: [f32; CROWDS.len()],
    fresh: bool,
}

impl Ducker {
    pub fn new() -> Self {
        Self {
            level: [0.0; Group::COUNT],
            gain: [1.0; Group::COUNT],
            crowd: [0.0; CROWDS.len()],
            fresh: true,
        }
    }

    /// Takes the average level of every group in this block and returns the gains before and after.
    pub fn follow(
        &mut self,
        levels: &[f32; Group::COUNT],
        n: usize,
        rate: f32,
    ) -> ([f32; Group::COUNT], [f32; Group::COUNT]) {
        let seconds = n as f32 / rate;
        for (smooth, now) in self.level.iter_mut().zip(levels) {
            let tau = if now > smooth { ATTACK } else { RELEASE };
            *smooth += (now - *smooth) * (1.0 - (-seconds / tau).exp());
        }
        let before = self.gain;
        let mut push = [0.0f32; Group::COUNT];
        for (from, to, most) in RULES {
            let force = most * smoothstep(STARTS, FULL, self.level[from as usize]);
            let felt = &mut push[to as usize];
            *felt = felt.max(force);
        }
        for (gain, push) in self.gain.iter_mut().zip(push) {
            *gain = db(-push);
        }
        for (energy, (group, most)) in self.crowd.iter_mut().zip(CROWDS) {
            let now = levels[group as usize].powi(2);
            let tau = if now > *energy {
                CROWD_ATTACK
            } else {
                CROWD_RELEASE
            };
            *energy += (now - *energy) * (1.0 - (-seconds / tau).exp());
            let above = (energy.sqrt() / most).max(1.0);
            self.gain[group as usize] *= above.powf(-PRESS);
        }
        if self.fresh {
            self.fresh = false;
            return (self.gain, self.gain);
        }
        (before, self.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_pushes_the_music_down_and_lets_it_come_back() {
        let mut ducker = Ducker::new();
        let mut levels = [0.0; Group::COUNT];
        levels[Group::Sfx as usize] = 0.5;
        for _ in 0..20 {
            ducker.follow(&levels, 64, 48_000.0);
        }
        assert!(ducker.gain[Group::Music as usize] < 0.6);
        assert!(ducker.gain[Group::Own as usize] > 0.7);
        assert_eq!(ducker.gain[Group::Ui as usize], 1.0);
        levels[Group::Sfx as usize] = 0.0;
        for _ in 0..3000 {
            ducker.follow(&levels, 64, 48_000.0);
        }
        assert!(ducker.gain[Group::Music as usize] > 0.97);
    }

    #[test]
    fn a_button_is_heard_over_the_music_and_a_tick_leaves_it_alone() {
        let music_beside = |ui: f32| {
            let mut ducker = Ducker::new();
            let mut levels = [0.0; Group::COUNT];
            levels[Group::Ui as usize] = ui;
            for _ in 0..40 {
                ducker.follow(&levels, 64, 48_000.0);
            }
            ducker.gain[Group::Music as usize]
        };
        assert!(music_beside(0.2) < 0.8);
        assert!(music_beside(0.04) > 0.98);
    }

    #[test]
    fn a_blast_passes_and_a_wall_of_noise_does_not() {
        let mut ducker = Ducker::new();
        let mut levels = [0.0; Group::COUNT];
        ducker.follow(&levels, 64, 48_000.0);
        levels[Group::Sfx as usize] = 0.4;
        let mut gains = Vec::new();
        for _ in 0..1500 {
            ducker.follow(&levels, 64, 48_000.0);
            gains.push(ducker.gain[Group::Sfx as usize]);
        }
        // The first 15 ms are free, after two seconds it is pressed by more than half of the excess.
        assert!(gains[10] > 0.85, "{}", gains[10]);
        assert!((0.4..0.6).contains(&gains[1499]), "{}", gains[1499]);
    }
}
