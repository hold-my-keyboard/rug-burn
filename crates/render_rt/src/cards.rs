//! Which graphics card draws the game, and how fast it is.
//!
//! A computer can have several. Left to itself the driver gives out the one in the first slot, and that
//! is not always the fast one.

use crate::backends;
use bevy::prelude::*;
use bevy::tasks::block_on;
use std::process::Command;
use wgpu::{DeviceType, Instance, InstanceDescriptor, InstanceFlags};

/// How fast a card is taken to be whose name says nothing, see [`speed_of`].
pub(crate) const UNKNOWN_SPEED: f32 = 0.4;
/// Under the same name a laptop gets a smaller chip with less power.
const LAPTOP: f32 = 0.6;
/// What `Ti` and `SUPER` behind the number are worth.
const TI: f32 = 1.14;
const SUPER: f32 = 1.07;
/// An M4, from its 19 pictures a second at 1920x1080 in the hybrid mode. The other chips of Apple count as
/// the same until somebody measures them.
const APPLE: f32 = 0.10;

/// The graphics cards of this computer that can run the game, by name, the best choice first: the
/// fastest one that is not busy with something else.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphicsCards(pub Vec<String>);

impl GraphicsCards {
    /// Asks the driver.
    pub fn find() -> Self {
        let instance = Instance::new(InstanceDescriptor {
            backends: backends(),
            flags: InstanceFlags::empty(),
            ..InstanceDescriptor::new_without_display_handle()
        });
        let found: Vec<_> = block_on(instance.enumerate_adapters(backends()))
            .iter()
            .map(|card| card.get_info())
            .map(|card| (card.name, card.device_type))
            .collect();
        let choice = found
            .iter()
            .filter(|(_, kind)| *kind == DeviceType::DiscreteGpu);
        let busy = if choice.count() > 1 {
            busy_cards()
        } else {
            Vec::new()
        };
        Self::ranked(found, &busy)
    }

    /// The best choice, `None` if there is no card at all.
    pub fn best(&self) -> Option<&str> {
        self.0.first().map(String::as_str)
    }

    fn ranked(mut cards: Vec<(String, DeviceType)>, busy: &[String]) -> Self {
        // A driver that draws with the processor is no card.
        cards.retain(|(_, kind)| *kind != DeviceType::Cpu);
        let rank = |(name, kind): &(String, DeviceType)| {
            let own = match kind {
                DeviceType::DiscreteGpu => 2,
                DeviceType::IntegratedGpu => 0,
                _ => 1,
            };
            let free = !busy.contains(name);
            ((own, free), speed_of(name).unwrap_or(UNKNOWN_SPEED))
        };
        // Among equals the order of the driver stays.
        cards.sort_by(|a, b| {
            let (a, b) = (rank(a), rank(b));
            b.0.cmp(&a.0).then(b.1.total_cmp(&a.1))
        });
        let mut names: Vec<String> = Vec::new();
        for (name, _) in cards {
            // Cards are asked for by name, so two of a kind are one choice.
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Self(names)
    }
}

/// The cards on which other programs leave the game neither the time nor the room it needs. Only
/// NVIDIA's own tool is asked; without it every card counts as free.
fn busy_cards() -> Vec<String> {
    let answer = Command::new("nvidia-smi")
        .arg("--query-gpu=name,memory.used,memory.total,utilization.gpu")
        .arg("--format=csv,noheader,nounits")
        .output();
    let text = answer.map(|a| String::from_utf8_lossy(&a.stdout).into_owned());
    let text = text.unwrap_or_default();
    text.lines().filter_map(busy).map(str::to_owned).collect()
}

/// The name in a line like `NVIDIA GeForce RTX 4090, 17620, 24564, 99` (memory in use, all of it, and how
/// many percent of the time the card is working) if somebody else has it.
///
/// The last number is up to a second old. A game that has just ended still shows in it, but no longer in
/// the memory, so work only counts together with some of that.
fn busy(line: &str) -> Option<&str> {
    let mut parts = line.rsplitn(4, ',').map(str::trim);
    let work: f32 = parts.next()?.parse().ok()?;
    let all: f32 = parts.next()?.parse().ok()?;
    let used: f32 = parts.next()?.parse().ok()?;
    let taken = used > 0.5 * all || (work > 60.0 && used > 0.12 * all);
    parts.next().filter(|_| taken)
}

/// Whether this is the graphics part of one of Apple's own processors, like `Apple M4 Pro`.
pub(crate) fn is_apple(name: &str) -> bool {
    name.starts_with("Apple M")
}

/// How fast a card traces rays, as far as its name tells: an RTX 3090 Ti is 1, a card without anything
/// built in for rays 0. Reads names like `NVIDIA GeForce RTX 3090 Ti` or `AMD Radeon RX 7900 XTX`; for
/// others it is `None`.
///
/// The RTX 3090 Ti and the 4090 are measured in this game, all others follow from what they do in other
/// games with rays.
pub(crate) fn speed_of(name: &str) -> Option<f32> {
    if is_apple(name) {
        return Some(APPLE);
    }
    let name = name.to_ascii_uppercase();
    let number = |after: &str| -> Option<(u32, &str)> {
        let rest = name[name.find(after)? + after.len()..].trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        Some((rest[..end].parse().ok()?, rest[end..].trim_start()))
    };
    let speed = if let Some((model, suffix)) = number("RTX") {
        let plain = match model {
            2060 => 0.25,
            2070 => 0.34,
            2080 => 0.45,
            3050 => 0.20,
            3060 => 0.38,
            3070 => 0.57,
            3080 => 0.78,
            3090 => 0.88,
            4050 => 0.30,
            4060 => 0.46,
            4070 => 0.80,
            4080 => 1.30,
            4090 => 1.94,
            5050 => 0.35,
            5060 => 0.56,
            5070 => 0.92,
            5080 => 1.47,
            5090 => 2.40,
            _ => return None,
        };
        plain
            * if suffix.starts_with("TI") {
                TI
            } else if suffix.starts_with("SUPER") {
                SUPER
            } else {
                1.0
            }
    } else if let Some((model, _)) = number("RX") {
        match model {
            6000..=6699 => 0.20,
            6700..=6799 => 0.28,
            6800..=6899 => 0.38,
            6900..=6999 => 0.46,
            7000..=7699 => 0.30,
            7700..=7799 => 0.48,
            7800..=7899 => 0.54,
            7900..=7999 => 0.80,
            9000..=9069 => 0.50,
            9070..=9999 => 0.80,
            _ => return None,
        }
    } else if name.contains("GTX") {
        // Its driver offers rays, but works them out in ordinary shaders.
        0.0
    } else if name.contains("ARC") {
        0.38
    } else {
        return None;
    };
    let small = name.contains("LAPTOP") || name.contains("MAX-Q") || name.contains("MOBILE");
    Some(if small { speed * LAPTOP } else { speed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranked_with(busy: &[&str], cards: &[(&str, DeviceType)]) -> Vec<String> {
        let found = cards.iter().map(|(name, kind)| ((*name).into(), *kind));
        let busy: Vec<String> = busy.iter().map(|name| (*name).into()).collect();
        GraphicsCards::ranked(found.collect(), &busy).0
    }

    fn ranked(cards: &[(&str, DeviceType)]) -> Vec<String> {
        ranked_with(&[], cards)
    }

    #[test]
    fn the_fast_card_comes_first_whatever_slot_it_is_in() {
        use DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
        let cards = [
            (
                "AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)",
                IntegratedGpu,
            ),
            ("NVIDIA GeForce RTX 3090 Ti", DiscreteGpu),
            ("llvmpipe (LLVM 22.1.0, 256 bits)", Cpu),
            ("NVIDIA GeForce RTX 4090", DiscreteGpu),
            ("NVIDIA GeForce RTX 3090 Ti", DiscreteGpu),
        ];
        assert_eq!(
            ranked(&cards),
            [
                "NVIDIA GeForce RTX 4090",
                "NVIDIA GeForce RTX 3090 Ti",
                "AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)",
            ]
        );
        assert_eq!(ranked(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_card_of_its_own_beats_the_graphics_of_the_processor() {
        use DeviceType::{DiscreteGpu, IntegratedGpu};
        let old = ("NVIDIA GeForce GTX 1080", DiscreteGpu);
        let new = ("Some Future Graphics", IntegratedGpu);
        assert_eq!(ranked(&[new, old]), [old.0, new.0]);
    }

    #[test]
    fn a_card_that_works_for_somebody_else_is_left_alone() {
        use DeviceType::{DiscreteGpu, IntegratedGpu};
        let fast = "NVIDIA GeForce RTX 4090";
        // Full, working, or both.
        for numbers in ["17620, 24564, 0", "4100, 24564, 99", "17620, 24564, 99"] {
            assert_eq!(busy(&format!("{fast}, {numbers}")), Some(fast));
        }
        // A desktop with some windows, the game that ended a moment ago, no numbers at all.
        for numbers in ["2100, 24564, 20", "1200, 24564, 97", "[N/A], [N/A], [N/A]"] {
            assert_eq!(busy(&format!("{fast}, {numbers}")), None);
        }
        assert_eq!(busy("No devices were found"), None);
        let slow = "NVIDIA GeForce RTX 3090 Ti";
        let own = [(fast, DiscreteGpu), (slow, DiscreteGpu)];
        assert_eq!(ranked_with(&[], &own), [fast, slow]);
        assert_eq!(ranked_with(&[fast], &own), [slow, fast]);
        // Still better than what the processor has built in.
        let one = [("AMD Radeon Graphics", IntegratedGpu), (fast, DiscreteGpu)];
        assert_eq!(ranked_with(&[fast], &one), [fast, "AMD Radeon Graphics"]);
    }

    #[test]
    fn names_tell_how_fast_a_card_is() {
        let speed = |name: &str| speed_of(name).expect(name);
        assert!((speed("NVIDIA GeForce RTX 3090 Ti") - 1.0).abs() < 0.01);
        // What was measured here.
        assert_eq!(speed("NVIDIA GeForce RTX 4090"), 1.94);
        assert!(speed("NVIDIA GeForce RTX 5090") > speed("NVIDIA GeForce RTX 4090"));
        assert!(speed("NVIDIA GeForce RTX 4070 Ti SUPER") > speed("NVIDIA GeForce RTX 4070"));
        assert!(speed("AMD Radeon RX 7900 XTX (RADV NAVI31)") > speed("AMD Radeon RX 7800 XT"));
        assert!(speed("NVIDIA GeForce RTX 4090 Laptop GPU") < 1.2);
        assert_eq!(speed("NVIDIA GeForce GTX 1080 Ti"), 0.0);
        assert_eq!(speed("Apple M4"), speed("Apple M4 Max"));
        assert_eq!(speed_of("Some Future Card"), None);
        assert_eq!(speed_of("NVIDIA RTX 6000 Ada Generation"), None);
    }
}
