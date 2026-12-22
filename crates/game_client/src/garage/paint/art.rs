//! The pictures of the paint shop: the colour field, what stripes look like, and the side of the car
//! a sticker is moved about on.

use super::colors::{hues, shades};
use crate::garage::icons::drawn;
use crate::garage::touch::place_on;
use bevy::prelude::*;
use core_sim::loadout::{DecalFace, StripePattern};
use core_sim::prelude::Shell;

/// Size of a stripe picture in pixels: twice its size in design pixels, for large screens.
const STRIPES: (u32, u32) = (184, 104);
/// The field a sticker is moved about on.
const FIELD: UVec2 = UVec2::new(396, 108);
/// How round the corners of the car on it are, as a share of its height.
const ROUND: f32 = 0.10;
/// How strongly the body shows beside the wheels and the roof, which lie on top of it.
const BODY: f32 = 0.5;

/// Handles of all pictures.
#[derive(Resource)]
pub struct PaintArt {
    /// Every shade of the hue being mixed. Repainted when the hue changes.
    pub shades: Handle<Image>,
    pub hues: Handle<Image>,
    /// The side of the car the chosen sticker is on. Repainted for another car or side.
    pub field: Handle<Image>,
    stripes: [Handle<Image>; 8],
}

impl PaintArt {
    /// White where the accent colour goes. The nose of the car is on the right.
    pub fn stripes(&self, pattern: StripePattern) -> Handle<Image> {
        self.stripes[pattern as usize].clone()
    }
}

impl FromWorld for PaintArt {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let stripes = StripePattern::ALL.map(|pattern| {
            images.add(drawn(STRIPES.0, STRIPES.1, |p| {
                f32::from(pattern_at(pattern, p))
            }))
        });
        Self {
            shades: images.add(shades(0.0)),
            hues: images.add(hues()),
            field: images.add(side_of(Shell::ALL[0], DecalFace::Sides)),
            stripes,
        }
    }
}

/// Whether a pattern covers this point: x runs from tail to nose, y from the top down, 0 to 1.
fn pattern_at(pattern: StripePattern, p: Vec2) -> bool {
    let from_middle = (p.y - 0.5).abs();
    match pattern {
        StripePattern::None => false,
        StripePattern::Rally => (0.07..0.21).contains(&from_middle),
        StripePattern::Center => from_middle < 0.16,
        StripePattern::SideWedge => {
            let t = (1.0 - p.x).max(0.0);
            (p.y - 0.62).abs() < 0.02 + t * 0.20
        }
        StripePattern::Chevron => ((p.x + from_middle * 0.75) * 4.5).fract() < 0.5,
        StripePattern::Flames => {
            let tongue = (p.y * std::f32::consts::PI * 3.0).sin().abs().powf(0.6);
            p.x > 0.78 - 0.52 * tongue
        }
        StripePattern::TwoTone => p.y > 0.54,
        StripePattern::Checker => {
            let cell = (p * Vec2::new(12.0, 6.0)).floor();
            p.x < 0.42 && (cell.x + cell.y) as i32 % 2 == 0
        }
    }
}

/// A box of the car, or a wheel seen from the side, on the field: from 0 to 1 both ways and `y`
/// downwards.
#[derive(Clone, Copy, Debug)]
struct Shape {
    middle: Vec2,
    half: Vec2,
    is_wheel: bool,
}

impl Shape {
    fn new(shell: Shell, face: DecalFace, center: Vec3, half: Vec3) -> Self {
        let size = shell.spec().size;
        let a = place_on(face, center - half, size);
        let b = place_on(face, center + half, size);
        let middle = (a + b) / 2.0;
        Self {
            middle: Vec2::new(middle.x, 1.0 - middle.y),
            half: (a - b).abs() / 2.0,
            is_wheel: false,
        }
    }

    fn covers(&self, p: Vec2) -> bool {
        let away = (p - self.middle).abs();
        if self.is_wheel {
            return (away / self.half).length_squared() < 1.0;
        }
        // The field is wide: corners are round in pixels, not in fractions.
        let wide = Vec2::new(FIELD.x as f32 / FIELD.y as f32, 1.0);
        let half = self.half * wide;
        let round = ROUND.min(half.min_element());
        let corner = away * wide - half + round;
        corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0) < round
    }
}

/// This side of the car from its table of boxes, stretched over the field like the places of the
/// stickers: the knob stands on the very spot the sticker sits on.
pub fn side_of(shell: Shell, face: DecalFace) -> Image {
    let (body, on_top) = shapes(shell, face);
    drawn(FIELD.x, FIELD.y, |p| shown_at(p, &body, &on_top))
}

fn shown_at(p: Vec2, body: &[Shape], on_top: &[Shape]) -> f32 {
    let covered = |shapes: &[Shape]| shapes.iter().any(|shape| shape.covers(p));
    if covered(on_top) {
        1.0
    } else if covered(body) {
        BODY
    } else {
        0.0
    }
}

/// The body, and what stands out on it: the wheels from the side, roof and hood from above.
fn shapes(shell: Shell, face: DecalFace) -> (Vec<Shape>, Vec<Shape>) {
    let spec = shell.spec();
    let wheels = spec.wheels.iter().map(|wheel| {
        // A hover pad has no radius: its skirt hangs from this point to the ground.
        let (center, half) = if wheel.radius > 0.0 {
            let half = Vec3::new(wheel.width / 2.0, wheel.radius, wheel.radius);
            (wheel.pos, half)
        } else {
            let tall = wheel.pos.y / 2.0;
            let half = Vec3::new(wheel.width / 2.0, tall, wheel.width / 2.0);
            (wheel.pos.with_y(tall), half)
        };
        Shape {
            is_wheel: wheel.radius > 0.0 && face == DecalFace::Sides,
            ..Shape::new(shell, face, center, half)
        }
    });
    let boxes = spec
        .hull
        .iter()
        .map(|part| Shape::new(shell, face, part.center, part.half));
    match face {
        DecalFace::Sides => (boxes.collect(), wheels.collect()),
        DecalFace::Top => {
            let mut boxes: Vec<Shape> = boxes.collect();
            // The first box is the lower body, the others stand on it.
            let roof = boxes.split_off(boxes.len().min(1));
            boxes.extend(wheels);
            (boxes, roof)
        }
        DecalFace::Front | DecalFace::Rear => (boxes.chain(wheels).collect(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::loadout::Decal;

    #[test]
    fn every_pattern_has_a_picture_of_its_own() {
        let covered = |pattern: StripePattern| -> Vec<bool> {
            (0..40 * 20)
                .map(|i| {
                    let p = Vec2::new((i % 40) as f32 + 0.5, (i / 40) as f32 + 0.5);
                    pattern_at(pattern, p / Vec2::new(40.0, 20.0))
                })
                .collect()
        };
        for (i, a) in StripePattern::ALL.into_iter().enumerate() {
            let share = covered(a).iter().filter(|c| **c).count() as f32 / 800.0;
            assert!(
                a == StripePattern::None || (0.1..0.7).contains(&share),
                "{a:?} {share}"
            );
            for b in StripePattern::ALL.into_iter().skip(i + 1) {
                assert_ne!(covered(a), covered(b), "{a:?} {b:?}");
            }
        }
    }

    /// What the field shows at this place of a sticker, `y` upwards.
    fn field_at(shell: Shell, face: DecalFace, place: Vec2) -> f32 {
        let (body, on_top) = shapes(shell, face);
        shown_at(Vec2::new(place.x, 1.0 - place.y), &body, &on_top)
    }

    #[test]
    fn the_field_shows_the_car_where_its_stickers_sit() {
        for shell in Shell::ALL {
            // The place a new sticker gets, measured on the models.
            let (u, v, _) = Decal::side_spot(shell);
            let door = Vec2::new(f32::from(u), f32::from(v)) / 255.0;
            assert!(field_at(shell, DecalFace::Sides, door) > 0.0, "{shell:?}");
            // Over the tip of the nose there is only air.
            let corner = Vec2::new(0.99, 0.99);
            assert_eq!(field_at(shell, DecalFace::Sides, corner), 0.0, "{shell:?}");
            for face in [DecalFace::Top, DecalFace::Front, DecalFace::Rear] {
                assert!(
                    field_at(shell, face, Vec2::splat(0.5)) > 0.0,
                    "{shell:?} {face:?}"
                );
            }
        }
        // The front wheel of the Dustmite: z -1.55 of a length of 4.6 is 0.837 from the tail,
        // 0.6 of a height of 2.3 is 0.261 above the ground.
        let wheel = Vec2::new(0.837, 0.261);
        assert_eq!(field_at(Shell::Dustmite, DecalFace::Sides, wheel), 1.0);
    }
}
