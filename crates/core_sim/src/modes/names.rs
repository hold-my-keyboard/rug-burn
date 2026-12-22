//! Names for bots. Short, a little silly, and nobody else's.

use crate::rng::SimRng;

/// The longest name a seat can have, as in [`Loadout::sanitized`](crate::loadout::Loadout::sanitized).
pub const MAX_NAME: usize = 24;

const NAMES: [&str; 72] = [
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
    "Bad Haircut",
    "Sticky Note",
    "Pillow Fort",
    "Lost Sock",
    "Snack Attack",
    "Bean Bag",
    "Night Owl",
    "Dust Bunny",
    "Stubbed Toe",
    "Carpet Crawler",
    "Crumb Trail",
    "Wet Floor",
    "Hand Me Down",
    "Spare Key",
    "Grape Soda",
    "Cold Pizza",
    "Sleepover",
    "Growth Spurt",
    "Bedtime Story",
    "Thumb War",
    "Pinky Swear",
    "Time Out",
    "Grounded",
    "Recess",
    "Hall Pass",
    "Pop Quiz",
    "Gold Star",
    "Show And Tell",
    "Lunch Money",
    "Hide And Seek",
    "Training Wheels",
    "Ice Pop",
    "Packing Peanut",
    "Rubber Duck",
    "Scraped Knee",
    "Small Fry",
    "Tin Whistle",
    "Jelly Bean",
    "Piggy Bank",
    "Toy Chest",
    "Remote Control",
    "Mix Tape",
    "Flip Flop",
    "Sidewalk Chalk",
    "Slow Cooker",
    "Cardboard Box",
    "Leftovers",
    "Report Card",
];

/// Hands out names nobody uses yet, in an order that depends on the seed.
#[derive(Debug)]
pub struct NamePool {
    order: Vec<usize>,
    next: usize,
}

impl NamePool {
    /// `taken` are the names already on the grid (people choose their own).
    pub fn new(rng: &mut SimRng, taken: &[String]) -> Self {
        let mut order: Vec<usize> = (0..NAMES.len())
            .filter(|i| !taken.iter().any(|t| t.eq_ignore_ascii_case(NAMES[*i])))
            .collect();
        for i in (1..order.len()).rev() {
            order.swap(i, rng.index(i + 1));
        }
        Self { order, next: 0 }
    }

    pub fn draw(&mut self) -> String {
        let name = self.order.get(self.next).map_or_else(
            || format!("Bot {}", self.next + 1),
            |i| NAMES[*i].to_owned(),
        );
        self.next += 1;
        name
    }
}

/// A name a person typed, made safe to show: no control characters, trimmed, not too long, never
/// empty. `taken` are the names of the seats already placed; a clash gets a number.
pub fn clean(name: &str, taken: &[String]) -> String {
    let base: String = name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_NAME - 3)
        .collect();
    let base = if base.is_empty() {
        "Player".to_owned()
    } else {
        base
    };
    let is_free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if is_free(&base) {
        return base;
    }
    (2..100)
        .map(|n| format!("{base} {n}"))
        .find(|n| is_free(n))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_short_and_unique() {
        for (i, name) in NAMES.iter().enumerate() {
            assert!(name.len() <= MAX_NAME, "{name}");
            assert!(!NAMES[..i].contains(name), "{name} twice");
        }
    }

    #[test]
    fn a_seed_gives_the_same_names_and_taken_ones_are_skipped() {
        let drawn = |seed| {
            let mut pool = NamePool::new(&mut SimRng::seeded(seed), &["lint trap".to_owned()]);
            (0..11).map(|_| pool.draw()).collect::<Vec<_>>()
        };
        assert_eq!(drawn(5), drawn(5));
        assert_ne!(drawn(5), drawn(6));
        assert!(!drawn(5).iter().any(|n| n == "Lint Trap"));
    }

    #[test]
    fn people_names_are_cleaned_and_made_unique() {
        let taken = vec!["Robin".to_owned()];
        assert_eq!(clean("  Ro\u{7}bin\n ", &[]), "Robin");
        assert_eq!(clean("robin", &taken), "robin 2");
        assert_eq!(clean("   ", &taken), "Player");
        assert!(clean(&"x".repeat(80), &[]).len() <= MAX_NAME);
    }
}
