//! Character. The name decides what kind of driver a bot is, so players learn whom to fear; the seed
//! of the match varies how strong it shows.

use bevy::prelude::*;

/// The ruling trait of a bot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
pub enum Temper {
    /// Repairs early, likes cover, picks fights it can win.
    #[default]
    Cautious,
    /// Attacks whatever is nearest, rams, jumps, hardly ever turns back.
    Reckless,
    /// Remembers who hurt it and goes after them.
    Vengeful,
    /// Always on the way to the next pickup, steals wrecks from others.
    Greedy,
}

impl Temper {
    pub const ALL: [Self; 4] = [Self::Cautious, Self::Reckless, Self::Vengeful, Self::Greedy];
}

/// How a character bends decisions. Every number is a factor around 1.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub struct Character {
    pub temper: Temper,
    /// Fighting, ramming, risky jumps.
    pub nerve: f32,
    /// Cover, repairs, running away.
    pub care: f32,
    /// Going after whoever did the last damage.
    pub grudge: f32,
    /// Pickups and weakened targets.
    pub greed: f32,
}

impl Default for Character {
    fn default() -> Self {
        Self {
            temper: Temper::default(),
            nerve: 1.0,
            care: 1.0,
            grudge: 1.0,
            greed: 1.0,
        }
    }
}

/// A stable hash: `std`'s hasher may change between versions, and a bot must not change character
/// with it.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Spreads the bits of a number, so neighbouring seeds give unrelated results.
pub fn scramble(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Chosen so that the game's own bot names are spread evenly over the four tempers.
const EVEN: u64 = 120;

impl Character {
    pub fn of(name: &str, seed: u64) -> Self {
        let name = hash(name) ^ EVEN;
        let temper = Temper::ALL[(scramble(name) % 4) as usize];
        // 0.75 to 1.25: the same bot is in a slightly different mood every match.
        let mood = |salt: u64| {
            let bits = scramble(name ^ seed.rotate_left(17) ^ salt.wrapping_mul(0x9e37_79b9));
            0.75 + (bits % 1000) as f32 / 2000.0
        };
        let (nerve, care, grudge, greed) = match temper {
            Temper::Cautious => (0.75, 1.5, 0.7, 1.0),
            Temper::Reckless => (1.5, 0.45, 0.9, 0.7),
            Temper::Vengeful => (1.1, 0.8, 2.6, 0.7),
            Temper::Greedy => (0.9, 1.0, 0.6, 1.7),
        };
        Self {
            temper,
            nerve: nerve * mood(1),
            care: care * mood(2),
            grudge: grudge * mood(3),
            greed: greed * mood(4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_its_temper_and_the_seed_varies_it() {
        let a = Character::of("Corporal Crumb", 1);
        let b = Character::of("Corporal Crumb", 2);
        assert_eq!(a.temper, b.temper);
        assert_ne!(a.nerve, b.nerve);
        assert_eq!(a, Character::of("Corporal Crumb", 1));
    }

    /// A sample of the names the game gives its bots; over all 72 of them it is 18 each.
    #[test]
    fn all_tempers_turn_up() {
        let names = [
            "Lint Trap",
            "Corporal Crumb",
            "Sock Thief",
            "Dustbin",
            "Gumdrop",
            "Sir Spinout",
            "Shoelace",
            "Nap Time",
            "Loose Tooth",
            "Pocket Change",
            "Juice Box",
            "Static Hair",
            "Bedhead",
            "Paperclip",
            "Glow Stick",
            "Marble Mouth",
            "Crayon Wrangler",
            "Night Light",
            "Bunk Mate",
            "Wobbly Tooth",
            "Cereal Box",
            "Spill Kit",
            "Puddle Jumper",
            "Detention",
        ];
        for temper in Temper::ALL {
            let count = names
                .iter()
                .filter(|n| Character::of(n, 64).temper == temper)
                .count();
            assert!(count >= 3, "only {count} bots are {temper:?}");
        }
    }
}
