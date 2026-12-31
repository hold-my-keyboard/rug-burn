//! The icons, cut from simple shapes. An icon is 100 units wide, its middle is (0, 0), Y points
//! down. They have to read at 24 pixels, so: one strong silhouette, few cuts, no thin lines.

use super::shape::{Drawing, bow, disc, poly, rod, slab};
use bevy::prelude::*;
use core_sim::prelude::*;

macro_rules! icons {
    ($($name:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon { $($name),+ }

        impl Icon {
            pub const ALL: &[Self] = &[$(Self::$name),+];
        }
    };
}

icons!(
    // Weapons and other ways to go.
    Nails, Mortar, Rail, Torch, Saw, Missile, Mine, Glue, Oil, Emp, Plow, Sentry, Ram, Crush, Fire,
    Hazard, Fall, //
    // Pickups and states.
    Wrench, Ammo, Boost, Bolt, Shield, Rocket, FlatTire, Heat, //
    // Match.
    Burst, Crown, Flag, Gate, Clock, Star, Robot, Person, //
    // Marks.
    Arrow, Chevron, Car, Cross,
);

impl Icon {
    pub fn primary(weapon: PrimaryWeapon) -> Self {
        match weapon {
            PrimaryWeapon::NailGatling => Self::Nails,
            PrimaryWeapon::Mortar => Self::Mortar,
            PrimaryWeapon::RailZapper => Self::Rail,
            PrimaryWeapon::Torch => Self::Torch,
            PrimaryWeapon::SawLauncher => Self::Saw,
        }
    }

    pub fn secondary(weapon: SecondaryWeapon) -> Self {
        match weapon {
            SecondaryWeapon::HomingMissiles => Self::Missile,
            SecondaryWeapon::CapMines => Self::Mine,
            SecondaryWeapon::GlueDispenser => Self::Glue,
            SecondaryWeapon::OilDispenser => Self::Oil,
            SecondaryWeapon::EmpShock => Self::Emp,
            SecondaryWeapon::RamPlow => Self::Plow,
            SecondaryWeapon::SentryTrailer => Self::Sentry,
        }
    }

    pub fn source(source: DamageSource) -> Self {
        match source {
            DamageSource::Primary(weapon) => Self::primary(weapon),
            DamageSource::Secondary(weapon) => Self::secondary(weapon),
            DamageSource::Ram => Self::Ram,
            DamageSource::Crush => Self::Crush,
            DamageSource::Fire => Self::Fire,
            DamageSource::Hazard => Self::Hazard,
            DamageSource::Fall => Self::Fall,
        }
    }

    pub fn pickup(kind: PickupKind) -> Self {
        match kind {
            PickupKind::Repair => Self::Wrench,
            PickupKind::Ammo => Self::Ammo,
            PickupKind::Boost | PickupKind::Fuel => Self::Boost,
            PickupKind::Overcharge => Self::Bolt,
            PickupKind::Shield => Self::Shield,
            PickupKind::SuperGun => Self::Star,
            PickupKind::SuperItem => Self::Rocket,
        }
    }

    pub(super) fn drawing(self) -> Drawing {
        let new = Drawing::default();
        match self {
            Self::Nails => {
                [(6.0, -27.0), (-8.0, 0.0), (8.0, 27.0)]
                    .into_iter()
                    .fold(new, |drawing, (x, y)| {
                        drawing
                            .slab(x - 34.0, y, 5.0, 11.0, 2.0)
                            .slab(x - 8.0, y, 28.0, 5.5, 1.0)
                            .poly(
                                &[(x + 18.0, y - 5.5), (x + 40.0, y), (x + 18.0, y + 5.5)],
                                0.5,
                            )
                    })
            }
            Self::Mortar => new
                .slab(-6.0, 39.0, 36.0, 8.0, 3.0)
                .add(slab(-10.0, 13.0, 27.0, 14.0, 5.0, -45.0))
                .add(slab(8.0, -5.0, 6.0, 20.0, 3.0, -45.0))
                .disc(28.0, -26.0, 15.0),
            Self::Rail => new
                .slab(-2.0, -27.0, 44.0, 8.0, 3.0)
                .slab(-2.0, 27.0, 44.0, 8.0, 3.0)
                .rod(-42.0, 0.0, 16.0, 0.0, 6.0)
                .poly(&[(12.0, -15.0), (47.0, 0.0), (12.0, 15.0)], 1.0),
            Self::Torch => new
                .slab(-36.0, 0.0, 12.0, 13.0, 3.0)
                .poly(
                    &[(-27.0, -7.0), (-15.0, -14.0), (-15.0, 14.0), (-27.0, 7.0)],
                    1.0,
                )
                .poly(
                    &[
                        (-12.0, -5.0),
                        (6.0, -20.0),
                        (31.0, -28.0),
                        (25.0, -14.0),
                        (48.0, -11.0),
                        (35.0, 0.0),
                        (50.0, 13.0),
                        (25.0, 14.0),
                        (29.0, 28.0),
                        (4.0, 20.0),
                        (-12.0, 5.0),
                    ],
                    1.0,
                )
                .cut(poly(
                    &[(-1.0, 0.0), (11.0, -6.0), (23.0, 0.0), (11.0, 6.0)],
                    1.5,
                )),
            Self::Saw => {
                let on = |radius: f32, degrees: f32| {
                    let angle = degrees.to_radians();
                    (radius * angle.sin(), -radius * angle.cos())
                };
                (0..9)
                    .map(|tooth| tooth as f32 * 40.0)
                    .fold(new.disc(0.0, 0.0, 34.0), |drawing, a| {
                        drawing.poly(
                            &[on(31.0, a - 20.0), on(49.0, a + 12.0), on(31.0, a + 18.0)],
                            0.5,
                        )
                    })
                    .cut(disc(0.0, 0.0, 10.0))
                    .cut(bow(0.0, 0.0, 22.0, 2.8, 20.0, 80.0))
                    .cut(bow(0.0, 0.0, 22.0, 2.8, 200.0, 80.0))
            }
            Self::Missile => new
                .add(turned(
                    &[
                        (-24.0, -11.0),
                        (16.0, -11.0),
                        (46.0, 0.0),
                        (16.0, 11.0),
                        (-24.0, 11.0),
                    ],
                    1.5,
                ))
                .add(turned(
                    &[(-14.0, -8.0), (-28.0, -28.0), (-38.0, -28.0), (-32.0, -8.0)],
                    1.0,
                ))
                .add(turned(
                    &[(-14.0, 8.0), (-28.0, 28.0), (-38.0, 28.0), (-32.0, 8.0)],
                    1.0,
                ))
                .add(turned(&[(-36.0, -7.0), (-56.0, 0.0), (-36.0, 7.0)], 1.0))
                .cut(turned(
                    &[(8.0, -14.0), (13.0, -14.0), (13.0, 14.0), (8.0, 14.0)],
                    0.0,
                )),
            Self::Mine => (0..7)
                .fold(new.slab(0.0, 20.0, 40.0, 13.0, 7.0), |drawing, bump| {
                    drawing.disc(-36.0 + bump as f32 * 12.0, 33.0, 7.0)
                })
                .slab(0.0, -1.0, 14.0, 8.0, 5.0)
                .add(bow(0.0, 2.0, 27.0, 4.0, -42.0, 84.0))
                .add(bow(0.0, 2.0, 43.0, 4.0, -36.0, 72.0)),
            Self::Glue => new
                .slab(0.0, 19.0, 25.0, 29.0, 9.0)
                .poly(
                    &[(-20.0, -8.0), (-9.0, -26.0), (9.0, -26.0), (20.0, -8.0)],
                    2.0,
                )
                .poly(
                    &[(-7.0, -30.0), (-3.0, -47.0), (3.0, -47.0), (7.0, -30.0)],
                    1.0,
                )
                .cut(disc(0.0, 24.0, 11.0))
                .cut(poly(&[(-9.5, 19.0), (0.0, 1.0), (9.5, 19.0)], 0.5)),
            Self::Oil => new
                .poly(
                    &[(-42.0, 38.0), (-30.0, 0.0), (6.0, 0.0), (18.0, 38.0)],
                    4.0,
                )
                .slab(-12.0, -12.0, 11.0, 7.0, 3.0)
                .rod(6.0, 16.0, 38.0, -30.0, 5.0)
                .disc(39.0, 0.0, 7.5)
                .poly(&[(32.5, -3.0), (39.0, -16.0), (45.5, -3.0)], 0.5),
            Self::Emp => new
                .disc(0.0, 0.0, 31.0)
                .cut(bolt(0.58))
                .add(bow(0.0, 0.0, 43.0, 4.5, 15.0, 75.0))
                .add(bow(0.0, 0.0, 43.0, 4.5, 135.0, 75.0))
                .add(bow(0.0, 0.0, 43.0, 4.5, 255.0, 75.0)),
            Self::Plow => new
                .poly(
                    &[
                        (-12.0, -46.0),
                        (8.0, -46.0),
                        (46.0, -6.0),
                        (46.0, 6.0),
                        (8.0, 46.0),
                        (-12.0, 46.0),
                        (18.0, 0.0),
                    ],
                    2.0,
                )
                .rod(-42.0, -17.0, 8.0, -17.0, 6.0)
                .rod(-42.0, 17.0, 8.0, 17.0, 6.0)
                .slab(-41.0, 0.0, 6.5, 26.0, 3.0),
            Self::Sentry => new
                .slab(4.0, 12.0, 36.0, 7.0, 3.0)
                .rod(-28.0, 14.0, -45.0, 24.0, 4.5)
                .disc(8.0, 30.0, 15.0)
                .cut(disc(8.0, 30.0, 5.5))
                .slab(2.0, -6.0, 17.0, 13.0, 9.0)
                .rod(6.0, -10.0, 42.0, -26.0, 6.0)
                .slab(-8.0, -26.0, 5.0, 9.0, 3.0),
            Self::Ram => new
                .poly(
                    &[
                        (-49.0, -13.0),
                        (-29.0, -13.0),
                        (-29.0, -28.0),
                        (-5.0, 0.0),
                        (-29.0, 28.0),
                        (-29.0, 13.0),
                        (-49.0, 13.0),
                    ],
                    1.0,
                )
                .poly(
                    &[
                        (49.0, 13.0),
                        (29.0, 13.0),
                        (29.0, 28.0),
                        (5.0, 0.0),
                        (29.0, -28.0),
                        (29.0, -13.0),
                        (49.0, -13.0),
                    ],
                    1.0,
                )
                .rod(0.0, -30.0, 0.0, -44.0, 4.0)
                .rod(0.0, 30.0, 0.0, 44.0, 4.0),
            Self::Crush => new
                .poly(
                    &[
                        (-13.0, -47.0),
                        (13.0, -47.0),
                        (13.0, -16.0),
                        (31.0, -16.0),
                        (0.0, 16.0),
                        (-31.0, -16.0),
                        (-13.0, -16.0),
                    ],
                    1.0,
                )
                .slab(0.0, 32.0, 45.0, 9.0, 7.0)
                .disc(-26.0, 41.0, 7.0)
                .disc(26.0, 41.0, 7.0),
            Self::Fire => new.add(flame(1.0, 0.0)).cut(flame(0.42, 21.0)),
            Self::Hazard => new
                .poly(&[(0.0, -38.0), (42.0, 35.0), (-42.0, 35.0)], 7.0)
                .cut(slab(0.0, 1.0, 5.5, 16.0, 3.0, 0.0))
                .cut(disc(0.0, 27.0, 6.0)),
            Self::Fall => new
                .slab(-30.0, 22.0, 18.0, 26.0, 3.0)
                .add(bow(-6.0, -8.0, 30.0, 7.0, -40.0, 130.0))
                .slab(24.0, 3.0, 7.0, 12.0, 0.0)
                .poly(&[(4.0, 12.0), (44.0, 12.0), (24.0, 45.0)], 1.5),
            Self::Wrench => new
                .rod(-24.0, 24.0, 12.0, -12.0, 9.5)
                .disc(20.0, -20.0, 25.0)
                .cut(slab(32.0, -32.0, 21.0, 9.5, 2.0, -45.0))
                .disc(-28.0, 28.0, 16.0)
                .cut(disc(-28.0, 28.0, 6.0)),
            Self::Ammo => [-29.0, 0.0, 29.0].into_iter().fold(new, |drawing, x| {
                drawing.slab(x, 23.0, 11.0, 21.0, 2.0).poly(
                    &[
                        (x - 10.0, -4.0),
                        (x - 9.0, -20.0),
                        (x, -40.0),
                        (x + 9.0, -20.0),
                        (x + 10.0, -4.0),
                    ],
                    1.5,
                )
            }),
            Self::Boost => [0.0, 38.0].into_iter().fold(new, |drawing, x| {
                drawing.poly(
                    &[
                        (x - 45.0, -35.0),
                        (x - 22.0, -35.0),
                        (x + 7.0, 0.0),
                        (x - 22.0, 35.0),
                        (x - 45.0, 35.0),
                        (x - 16.0, 0.0),
                    ],
                    1.0,
                )
            }),
            Self::Rocket => new
                .poly(
                    &[
                        (0.0, -48.0),
                        (17.0, -26.0),
                        (19.0, 8.0),
                        (38.0, 26.0),
                        (38.0, 40.0),
                        (14.0, 28.0),
                        (0.0, 48.0),
                        (-14.0, 28.0),
                        (-38.0, 40.0),
                        (-38.0, 26.0),
                        (-19.0, 8.0),
                        (-17.0, -26.0),
                    ],
                    2.0,
                )
                .cut(disc(0.0, -10.0, 8.0)),
            Self::Bolt => new.add(bolt(1.0)),
            Self::Shield => new
                .poly(
                    &[
                        (0.0, -43.0),
                        (36.0, -31.0),
                        (34.0, 8.0),
                        (21.0, 29.0),
                        (0.0, 44.0),
                        (-21.0, 29.0),
                        (-34.0, 8.0),
                        (-36.0, -31.0),
                    ],
                    3.0,
                )
                .cut(poly(
                    &[
                        (1.0, -31.0),
                        (26.0, -22.0),
                        (24.0, 6.0),
                        (15.0, 21.0),
                        (1.0, 32.0),
                    ],
                    1.0,
                )),
            Self::FlatTire => new
                .disc(0.0, -4.0, 41.0)
                .cut(disc(0.0, -4.0, 17.0))
                .cut(slab(0.0, 54.0, 60.0, 20.0, 0.0, 0.0))
                .slab(0.0, 32.0, 46.0, 9.0, 7.0)
                .cut(rod(14.0, -52.0, 23.0, -36.0, 3.5))
                .cut(rod(23.0, -36.0, 11.0, -29.0, 3.5))
                .cut(rod(11.0, -29.0, 17.0, -16.0, 3.5)),
            Self::Heat => new
                .rod(0.0, -36.0, 0.0, 20.0, 12.0)
                .disc(0.0, 26.0, 22.0)
                .cut(rod(0.0, -20.0, 0.0, 20.0, 4.0))
                .cut(disc(0.0, 26.0, 11.0)),
            Self::Burst => new.add(star(8, 48.0, 25.0, 1.0)),
            Self::Crown => new
                .poly(
                    &[
                        (-36.0, 34.0),
                        (-42.0, -18.0),
                        (-20.0, 4.0),
                        (0.0, -34.0),
                        (20.0, 4.0),
                        (42.0, -18.0),
                        (36.0, 34.0),
                    ],
                    3.0,
                )
                .disc(-43.0, -23.0, 7.0)
                .disc(0.0, -39.0, 7.5)
                .disc(43.0, -23.0, 7.0)
                .cut(slab(0.0, 21.0, 31.0, 3.2, 1.0, 0.0)),
            Self::Flag => {
                let flag = new
                    .rod(-37.0, -43.0, -37.0, 45.0, 5.0)
                    .slab(8.0, -16.0, 38.0, 27.0, 1.0);
                // A chequered pattern of 4 by 3 fields with a frame around it.
                (0..12)
                    .map(|field| (field % 4, field / 4))
                    .filter(|(x, y)| (x + y) % 2 == 1)
                    .fold(flag, |drawing, (x, y)| {
                        let (x, y) = (x as f32 * 17.0 - 17.5, y as f32 * 16.0 - 32.0);
                        drawing.cut(slab(x, y, 8.0, 7.5, 0.0, 0.0))
                    })
            }
            Self::Gate => new
                .slab(-36.0, 10.0, 8.0, 37.0, 3.0)
                .slab(36.0, 10.0, 8.0, 37.0, 3.0)
                .slab(0.0, -31.0, 45.0, 13.0, 4.0)
                .cut(poly(&[(-14.0, -38.0), (0.0, -24.0), (14.0, -38.0)], 0.5)),
            Self::Clock => new
                .disc(0.0, 7.0, 39.0)
                .cut(disc(0.0, 7.0, 29.0))
                .rod(0.0, 9.0, 0.0, -10.0, 5.0)
                .rod(0.0, 9.0, 13.0, 9.0, 5.0)
                .slab(0.0, -40.0, 10.0, 7.0, 2.0)
                .rod(29.0, -28.0, 35.0, -34.0, 5.5),
            Self::Star => new.add(star(5, 47.0, 21.0, 2.0)),
            Self::Robot => new
                .slab(0.0, 11.0, 34.0, 31.0, 9.0)
                .slab(-41.0, 11.0, 6.0, 13.0, 3.0)
                .slab(41.0, 11.0, 6.0, 13.0, 3.0)
                .rod(0.0, -20.0, 0.0, -34.0, 4.0)
                .disc(0.0, -39.0, 8.0)
                .cut(disc(-14.0, 5.0, 8.0))
                .cut(disc(14.0, 5.0, 8.0))
                .cut(slab(0.0, 27.0, 16.0, 4.0, 2.0, 0.0)),
            Self::Person => new
                .disc(0.0, -21.0, 22.0)
                .slab(0.0, 42.0, 38.0, 34.0, 26.0)
                .cut(slab(0.0, 67.0, 60.0, 22.0, 0.0, 0.0)),
            Self::Arrow => new.poly(
                &[(0.0, -45.0), (35.0, 38.0), (0.0, 20.0), (-35.0, 38.0)],
                2.0,
            ),
            Self::Chevron => new.poly(
                &[
                    (0.0, -30.0),
                    (43.0, 13.0),
                    (28.0, 28.0),
                    (0.0, 0.0),
                    (-28.0, 28.0),
                    (-43.0, 13.0),
                ],
                1.0,
            ),
            Self::Car => new
                .slab(0.0, 0.0, 23.0, 44.0, 11.0)
                .slab(-25.0, -23.0, 7.0, 12.0, 3.0)
                .slab(25.0, -23.0, 7.0, 12.0, 3.0)
                .slab(-25.0, 24.0, 7.0, 12.0, 3.0)
                .slab(25.0, 24.0, 7.0, 12.0, 3.0)
                .cut(poly(
                    &[(-16.0, -14.0), (16.0, -14.0), (12.0, -1.0), (-12.0, -1.0)],
                    1.0,
                ))
                .cut(slab(0.0, 25.0, 13.0, 4.5, 1.0, 0.0)),
            Self::Cross => new
                .rod(-30.0, -30.0, 30.0, 30.0, 11.0)
                .rod(30.0, -30.0, -30.0, 30.0, 11.0),
        }
    }
}

/// A polygon drawn pointing right, turned to point up and to the right.
fn turned(points: &[(f32, f32)], round: f32) -> super::shape::Shape {
    let points: Vec<(f32, f32)> = points
        .iter()
        .map(|(x, y)| {
            let p = Vec2::from_angle(-45f32.to_radians()).rotate(Vec2::new(*x, *y));
            (p.x, p.y)
        })
        .collect();
    poly(&points, round)
}

fn bolt(scale: f32) -> super::shape::Shape {
    let points = [
        (14.0, -47.0),
        (-31.0, 9.0),
        (-5.0, 9.0),
        (-14.0, 47.0),
        (31.0, -11.0),
        (5.0, -11.0),
    ]
    .map(|(x, y)| (x * scale, y * scale));
    poly(&points, 1.5 * scale)
}

fn flame(scale: f32, down: f32) -> super::shape::Shape {
    let points = [
        (2.0, -47.0),
        (12.0, -27.0),
        (26.0, -12.0),
        (33.0, 8.0),
        (29.0, 28.0),
        (15.0, 42.0),
        (0.0, 46.0),
        (-15.0, 42.0),
        (-29.0, 28.0),
        (-33.0, 8.0),
        (-24.0, -14.0),
        (-15.0, -2.0),
        (-7.0, -22.0),
    ]
    .map(|(x, y)| (x * scale, y * scale + down));
    poly(&points, 1.5)
}

fn star(points: u32, outer: f32, inner: f32, round: f32) -> super::shape::Shape {
    let corners: Vec<(f32, f32)> = (0..points * 2)
        .map(|corner| {
            let angle = corner as f32 * std::f32::consts::PI / points as f32;
            let radius = if corner % 2 == 0 { outer } else { inner };
            (radius * angle.sin(), -radius * angle.cos())
        })
        .collect();
    poly(&corners, round)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of covered cells on a coarse grid, and whether anything leaves the square.
    fn sample(icon: Icon) -> (Vec<bool>, bool) {
        let drawing = icon.drawing();
        let inside = |x: i32, y: i32| drawing.depth(Vec2::new(x as f32, y as f32)) > 0.0;
        let grid = (-48..=48)
            .step_by(4)
            .flat_map(|y| (-48..=48).step_by(4).map(move |x| (x, y)))
            .map(|(x, y)| inside(x, y))
            .collect();
        let outside = (-60..=60).any(|t| {
            [(t, -54), (t, 54), (-54, t), (54, t)]
                .into_iter()
                .any(|(x, y)| inside(x, y))
        });
        (grid, outside)
    }

    #[test]
    fn icons_fill_their_square_and_look_different() {
        let all: Vec<_> = Icon::ALL.iter().map(|icon| (icon, sample(*icon))).collect();
        for (icon, (grid, outside)) in &all {
            let share = grid.iter().filter(|c| **c).count() as f32 / grid.len() as f32;
            assert!((0.15..0.75).contains(&share), "{icon:?} covers {share}");
            assert!(!outside, "{icon:?} is too big");
        }
        for (i, (a, (grid_a, _))) in all.iter().enumerate() {
            for (b, (grid_b, _)) in &all[i + 1..] {
                let differ = grid_a.iter().zip(grid_b).filter(|(a, b)| a != b).count();
                assert!(differ > 60, "{a:?} and {b:?} look alike ({differ})");
            }
        }
    }

    /// Writes all icons, big and small, to `$GAME_ICON_SHEET` (a PGM picture) for a look.
    #[test]
    fn icon_sheet() {
        let Ok(path) = std::env::var("GAME_ICON_SHEET") else {
            return;
        };
        const COLUMNS: usize = 9;
        let (cell, small) = (150, 28);
        let rows = Icon::ALL.len().div_ceil(COLUMNS);
        let (width, height) = (COLUMNS * cell, rows * (cell + small + 8));
        let mut pixels = vec![30u8; width * height];
        for (index, icon) in Icon::ALL.iter().enumerate() {
            let drawing = icon.drawing();
            let (left, top) = (index % COLUMNS * cell, index / COLUMNS * (cell + small + 8));
            for (size, x0, y0) in [(cell, left, top), (small, left + 8, top + cell)] {
                let unit = 116.0 / size as f32;
                for y in 0..size {
                    for x in 0..size {
                        let p = (Vec2::new(x as f32, y as f32) + 0.5) * unit - 58.0;
                        let cover = (drawing.depth(p) / unit + 0.5).clamp(0.0, 1.0);
                        pixels[(y0 + y) * width + x0 + x] = (30.0 + cover * 220.0) as u8;
                    }
                }
            }
        }
        let mut file = format!("P5 {width} {height} 255\n").into_bytes();
        file.extend(pixels);
        std::fs::write(path, file).unwrap();
    }
}
