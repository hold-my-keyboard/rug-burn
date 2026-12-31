//! The paint shop. The left panel ([`mixer`]) makes colours and finishes, the right one
//! ([`stickers`]) puts on stripes, the number and stickers. Everything goes through [`Draft::paint`], so the car changes
//! while a knob moves and one drag is one step back.

mod art;
mod colors;
mod knobs;
mod mixer;
mod random;
mod sheet;
mod stickers;

pub use art::PaintArt;
pub use mixer::spawn;
pub use stickers::spawn as spawn_stickers;

use super::Section;
use super::draft::Draft;
use bevy::prelude::*;
use colors::{to_hsv, to_rgb};
use core_sim::loadout::{DecalArt, DecalFace, PaintJob};
use core_sim::prelude::*;

/// What the number behind a slider needs.
const READOUT: f32 = 112.0;

/// What the picker paints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Base,
    Accent,
    /// The sticker in the chosen slot.
    Sticker,
}

impl Target {
    const ALL: [Self; 3] = [Self::Base, Self::Accent, Self::Sticker];

    fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::Base => ("Base", "Most of the body"),
            Self::Accent => ("Accent", "Stripes, trim and other second colours"),
            Self::Sticker => ("Sticker", "The sticker chosen on the right"),
        }
    }

    /// Changes with the same tag are one step back.
    fn tag(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Accent => "accent",
            Self::Sticker => "sticker color",
        }
    }
}

/// The picker: what it paints and where its knobs are.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Brush {
    pub target: Target,
    /// The sticker being worked on, 0 to 3.
    pub slot: usize,
    /// Kept apart from the colour itself: black has no hue, but the knob should not jump.
    hsv: Vec3,
}

impl Brush {
    fn read(&self, paint: &PaintJob) -> [u8; 3] {
        match self.target {
            Target::Base => paint.base,
            Target::Accent => paint.accent,
            Target::Sticker => paint.decals[self.slot].color,
        }
    }

    fn write(&self, draft: &mut Draft, rgb: [u8; 3]) {
        let Self { target, slot, .. } = *self;
        draft.paint(target.tag(), |paint| match target {
            Target::Base => paint.base = rgb,
            Target::Accent => paint.accent = rgb,
            Target::Sticker => paint.decals[slot].color = rgb,
        });
    }
}

/// A picture that fills its node, whatever shape that has.
fn stretched(image: Handle<Image>) -> ImageNode {
    ImageNode {
        image,
        image_mode: NodeImageMode::Stretch,
        ..default()
    }
}

/// An empty slot has no colour to pick: the picker falls back to the base.
fn check_brush(draft: Res<Draft>, mut brush: ResMut<Brush>) {
    if !draft.is_changed() && !brush.is_changed() {
        return;
    }
    let paint = draft.build().paint;
    let mut next = *brush;
    if next.target == Target::Sticker && paint.decals[next.slot].art == DecalArt::None {
        next.target = Target::Base;
    }
    let rgb = next.read(&paint);
    if to_rgb(next.hsv) != rgb {
        let hsv = to_hsv(rgb);
        // Greys keep the hue that was there, black also the saturation.
        next.hsv = Vec3::new(
            if hsv.y == 0.0 { next.hsv.x } else { hsv.x },
            if hsv.z == 0.0 { next.hsv.y } else { hsv.y },
            hsv.z,
        );
    }
    brush.set_if_neq(next);
}

/// Run condition: the paint shop is open.
fn painting(section: Res<Section>) -> bool {
    *section == Section::Paint
}

/// Where the camera should look: the face the chosen sticker is on.
pub fn sticker_face(brush: &Brush, build: &Loadout) -> Option<DecalFace> {
    let decal = build.paint.decals[brush.slot];
    (brush.target == Target::Sticker && decal.art != DecalArt::None).then_some(decal.face)
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Brush>()
        .init_resource::<PaintArt>()
        .add_systems(Update, check_brush.run_if(painting).run_if(super::open))
        .add_plugins((
            mixer::plugin,
            stickers::plugin,
            knobs::plugin,
            sheet::plugin,
        ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brush_paints_what_it_shows() {
        let mut draft = Draft::new(Loadout::default());
        for (target, slot) in [(Target::Base, 0), (Target::Accent, 0), (Target::Sticker, 2)] {
            let brush = Brush {
                target,
                slot,
                ..default()
            };
            brush.write(&mut draft, [9, 8, 7]);
            assert_eq!(brush.read(&draft.build().paint), [9, 8, 7]);
        }
        assert_eq!(draft.build().paint.decals[2].color, [9, 8, 7]);
    }
}
