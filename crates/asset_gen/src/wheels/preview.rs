//! Running gear in the model viewer: `--scene viewer --model wheels:big_gulch:knobby`.

use super::{BELT_PHASES, RimDesign, RunningGear, Turn, rim_style, running_gear};
use crate::model::{ModelData, ModelNode, ModelPrimitive};
use bevy::prelude::*;
use core_sim::loadout::{Drivetrain, PaintJob};
use core_sim::shells::SHELLS;
use core_sim::vehicle::Wheels;

/// The gear of a shell as a model, from `wheels:<shell>:<drivetrain>` and any of these after more
/// colons: `popped` (every other tyre is flat), `matte` or `flake` (another paint job, other rims), the
/// name of a rim design such as `deepdish`, and `step1` to `step7` (belts moved on). `None` when it is
/// not such a name.
pub fn preview(name: &str) -> Option<ModelData> {
    let mut words = name.strip_prefix("wheels:")?.split(':');
    let slug = words.next()?;
    let shell = SHELLS.iter().find(|s| same_name(s.slug, slug))?.shell;
    let wanted = words.next().unwrap_or("slick");
    let drivetrain = Drivetrain::ALL
        .into_iter()
        .find(|d| same_name(&format!("{d:?}"), wanted))?;
    let mut paint = PaintJob::default();
    let mut popped = 0;
    let mut step = 0;
    let mut design = None;
    for word in words {
        match word {
            "popped" => popped = 0b1010_1010_1010,
            "matte" => paint.roughness = 220,
            "flake" => paint.flake = 220,
            _ => {
                let named = |d: &RimDesign| same_name(&format!("{d:?}"), word);
                match RimDesign::ALL.into_iter().find(named) {
                    Some(found) => design = Some(found),
                    None => step = word.strip_prefix("step")?.parse().ok()?,
                }
            }
        }
    }
    let mut style = rim_style(shell, &paint);
    style.design = design.unwrap_or(style.design);
    let gear = running_gear(shell, drivetrain, style);
    Some(gear.model(popped, step))
}

/// Whether two names differ in nothing but capitals, spaces, hyphens and underscores.
pub fn same_name(a: &str, b: &str) -> bool {
    fn letters(name: &str) -> impl Iterator<Item = u8> {
        let bare = name.bytes().filter(u8::is_ascii_alphanumeric);
        bare.map(|b| b.to_ascii_lowercase())
    }
    letters(a).eq(letters(b))
}

impl RunningGear {
    /// The gear standing still under a vehicle, one node per part. `popped` has a bit per wheel, `step`
    /// is the shape belts show; the wheels inside them are turned to match.
    pub fn model(&self, popped: u16, step: usize) -> ModelData {
        let still = Wheels::default();
        let pitch = self.parts.iter().find_map(|part| match part.turn {
            Turn::Belt { pitch } => Some(pitch),
            _ => None,
        });
        let travel = pitch.unwrap_or(0.0) * step as f32 / BELT_PHASES as f32;
        let mut model = ModelData::default();
        for part in &self.parts {
            let flat =
                matches!(part.anchor, super::Anchor::Wheel(i) if popped & (1 << i as u16) != 0);
            if !part.shows(flat) {
                continue;
            }
            let Some(shape) = part.shapes.get(step % part.shapes.len().max(1)) else {
                continue;
            };
            model.nodes.push(ModelNode {
                name: part.name.into(),
                parent: None,
                transform: self.anchor_pose(part.anchor, &still, popped) * part.pose(travel, 0.0),
                lods: shape
                    .lods
                    .iter()
                    .map(|mesh| {
                        vec![ModelPrimitive {
                            mesh: mesh.clone(),
                            surface: part.surface,
                        }]
                    })
                    .collect(),
            });
        }
        model
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_may_be_spelled_in_any_way() {
        for name in ["BigGulch", "BIG_GULCH", "big-gulch", "Big Gulch"] {
            assert!(same_name(name, "big_gulch"), "{name}");
        }
        for other in ["", "gulch", "big_gulch_2"] {
            assert!(!same_name(other, "big_gulch"), "{other}");
        }
        assert!(preview("wheels:teapot").is_none());
    }
}
