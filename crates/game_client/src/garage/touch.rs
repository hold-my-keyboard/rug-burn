//! Pressing a part of the car opens its page, and in the paint shop it puts the chosen sticker where
//! the pointer is. Boxes around the parts are precise enough for that.

use super::draft::Draft;
use super::paint::Brush;
use super::set::Bench;
use super::stage::{DisplayCar, Rig};
use super::{Cue, Section};
use crate::ui::ViewMetrics;
use asset_gen::garage::{CORE_PAD, JARS, MAT_TOP};
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::ui_widgets::{SelectedTab, TabList};
use core_sim::loadout::{Decal, DecalArt, DecalFace};
use core_sim::prelude::*;
use render_rt::prelude::*;

/// A press that moves further than this many pixels was a drag.
const STEADY: f32 = 6.0;

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    /// A part with a page of its own.
    Page(Section),
    /// A spot on the body, in the space of the car, and the side of the car it is on.
    Body(Vec3, DecalFace),
}

/// A straight line from the eye.
#[derive(Clone, Copy, Debug)]
struct Sight {
    from: Vec3,
    along: Vec3,
}

impl Sight {
    /// Through a point of the window: `at` runs from the top left (0, 0) to the bottom right (1, 1).
    fn through(at: Vec2, aspect: f32, fov: f32, eye: &GlobalTransform) -> Self {
        let up = (fov / 2.0).tan();
        let ray = Vec3::new(
            (at.x * 2.0 - 1.0) * up * aspect,
            (1.0 - at.y * 2.0) * up,
            -1.0,
        );
        Self {
            from: eye.translation(),
            along: eye.rotation() * ray,
        }
    }

    /// The same line in the space of something.
    fn seen_by(self, thing: &GlobalTransform) -> Self {
        let into = thing.affine().inverse();
        Self {
            from: into.transform_point3(self.from),
            along: into.transform_vector3(self.along),
        }
    }

    /// Where it enters a box: how far along, and the side it comes in through.
    fn hits(self, center: Vec3, half: Vec3) -> Option<(f32, Vec3)> {
        // A line along an axis would divide by zero.
        let safe = |v: f32| if v.abs() < 1e-6 { 1e-6 } else { v };
        let along = Vec3::new(safe(self.along.x), safe(self.along.y), safe(self.along.z));
        let a = (center - half - self.from) / along;
        let b = (center + half - self.from) / along;
        let near = a.min(b);
        let enter = near.max_element();
        if enter > a.max(b).min_element() || enter < 0.0 {
            return None;
        }
        let side = if near.x == enter {
            Vec3::X
        } else if near.y == enter {
            Vec3::Y
        } else {
            Vec3::Z
        };
        Some((enter, side * -along.signum()))
    }
}

/// The nearest thing on the car along this line.
fn on_the_car(build: &Loadout, sight: Sight, body_only: bool) -> Option<Thing> {
    let spec = build.shell.spec();
    let body = spec.hull.iter().filter_map(|part| {
        let (far, side) = sight.hits(part.center, part.half)?;
        let face = if side.y != 0.0 {
            DecalFace::Top
        } else if side.x != 0.0 {
            DecalFace::Sides
        } else if side.z < 0.0 {
            DecalFace::Front
        } else {
            DecalFace::Rear
        };
        Some((far, Thing::Body(sight.from + sight.along * far, face)))
    });
    let part = |section, center, half| {
        let (far, _) = sight.hits(center, half)?;
        Some((far, Thing::Page(section)))
    };
    let wheels = spec.wheels.iter().filter_map(|wheel| {
        // A little wider than it is: wheels stand inside of the box of the body.
        let wide = wheel.width / 2.0 + 0.2;
        if wheel.radius > 0.0 {
            let half = Vec3::new(wide, wheel.radius, wheel.radius);
            return part(Section::Drivetrain, wheel.pos, half);
        }
        // A pad has no radius in the table. Its skirt hangs from this point to the ground.
        let middle = wheel.pos.y / 2.0;
        part(
            Section::Drivetrain,
            wheel.pos.with_y(middle),
            Vec3::new(wide, middle, wide),
        )
    });
    let weapon = part(
        Section::Primary,
        spec.primary_mount + Vec3::new(0.0, 0.75, -0.6),
        Vec3::new(0.8, 0.75, 1.7),
    );
    let gadget = part(
        Section::Secondary,
        build.secondary.mount(build.shell) + Vec3::Y * 0.4,
        Vec3::new(1.0, 0.65, 0.9),
    );
    let parts = wheels.chain(weapon).chain(gadget).filter(|_| !body_only);
    body.chain(parts)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, thing)| thing)
}

/// Things beside the car: the motors open their page, the jars open the paint shop.
fn on_the_bench(sight: Sight) -> Option<Section> {
    let motors = Vec3::new(CORE_PAD.x + 3.4, MAT_TOP + 1.6, 5.4);
    if sight.hits(motors, Vec3::new(6.4, 1.8, 8.6)).is_some() {
        return Some(Section::Core);
    }
    let (low, high) = JARS;
    sight
        .hits((low + high) / 2.0, (high - low) / 2.0)
        .map(|_| Section::Paint)
}

/// The place of a sticker for a spot on the body: from 0 to 1 both ways, `y` upwards.
pub(super) fn place_on(face: DecalFace, spot: Vec3, size: Vec3) -> Vec2 {
    let across = spot.x / size.x;
    let forward = 0.5 - spot.z / size.z;
    let up = spot.y / size.y;
    match face {
        DecalFace::Sides => Vec2::new(forward, up),
        DecalFace::Top => Vec2::new(0.5 + across, forward),
        DecalFace::Front => Vec2::new(0.5 - across, up),
        DecalFace::Rear => Vec2::new(0.5 + across, up),
    }
}

/// Moves a sticker to a spot on the body.
fn stick_at(decal: &mut Decal, spot: Vec3, face: DecalFace, size: Vec3) {
    let place = place_on(face, spot, size);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    decal.face = face;
    decal.u = byte(place.x);
    decal.v = byte(place.y);
}

/// A click on the scene behind the panels.
pub(super) fn press(
    ev: On<PointerClick>,
    view: Res<ViewMetrics>,
    scale: Res<UiScale>,
    eyes: Query<(&GlobalTransform, &Projection), With<GameCamera>>,
    cars: Query<&GlobalTransform, With<DisplayCar>>,
    benches: Query<&GlobalTransform, With<Bench>>,
    tabs: Query<(Entity, &Children), With<TabList>>,
    section: Res<Section>,
    mut brush: ResMut<Brush>,
    mut rig: ResMut<Rig>,
    mut draft: ResMut<Draft>,
    mut cues: MessageWriter<Cue>,
    mut commands: Commands,
) {
    if rig.take_drag() > STEADY || ev.button != PointerButton::Primary {
        return;
    }
    let (Ok((eye, Projection::Perspective(lens))), Ok(car), Ok(bench)) =
        (eyes.single(), cars.single(), benches.single())
    else {
        return;
    };
    let window = view.size * scale.0;
    if window.min_element() < 1.0 {
        return;
    }
    let at = ev.pointer.position / window;
    let sight = Sight::through(at, window.x / window.y, lens.fov, eye);
    let painting = *section == Section::Paint;
    let thing = on_the_car(draft.build(), sight.seen_by(car), painting)
        .or_else(|| on_the_bench(sight.seen_by(bench)).map(Thing::Page));
    let page = match thing {
        None => return,
        Some(Thing::Body(spot, face)) if painting => {
            let slot = brush.slot;
            if draft.build().paint.decals[slot].art != DecalArt::None {
                let size = draft.build().shell.spec().size;
                draft.end_step();
                draft.paint("sticker place", |paint| {
                    stick_at(&mut paint.decals[slot], spot, face, size);
                });
                draft.end_step();
                brush.target = super::paint::Target::Sticker;
                cues.write(Cue::Painted);
            }
            return;
        }
        Some(Thing::Body(..)) => Section::Shell,
        Some(Thing::Page(page)) => page,
    };
    let index = Section::ALL.iter().position(|s| *s == page).unwrap_or(0);
    for (list, kids) in &tabs {
        if let Some(tab) = kids.get(index) {
            commands.entity(list).insert(SelectedTab(Some(*tab)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks at a point of the car from somewhere outside.
    fn look(at: Vec3, from: Vec3) -> Sight {
        Sight {
            from: at + from * 30.0,
            along: -from,
        }
    }

    #[test]
    fn a_press_finds_the_part_under_it_on_every_car() {
        for shell in Shell::ALL {
            let build = Loadout::stock(shell);
            let spec = shell.spec();
            for wheel in spec.wheels {
                let side = Vec3::X * wheel.pos.x.signum();
                // Low on the wheel or the skirt, where no body hangs over it.
                let low = wheel.pos - Vec3::Y * (wheel.radius * 0.7).max(0.3);
                assert_eq!(
                    on_the_car(&build, look(low, side), false),
                    Some(Thing::Page(Section::Drivetrain)),
                    "{shell:?}"
                );
            }
            let gun = spec.primary_mount + Vec3::Y * 1.0;
            assert_eq!(
                on_the_car(&build, look(gun, Vec3::Y), false),
                Some(Thing::Page(Section::Primary)),
                "{shell:?}"
            );
            let door = spec.hull[0].center;
            assert!(
                matches!(
                    on_the_car(&build, look(door, Vec3::X), true),
                    Some(Thing::Body(_, DecalFace::Sides))
                ),
                "{shell:?}"
            );
            let past = Vec3::Y * (spec.size.y + 9.0);
            assert_eq!(on_the_car(&build, look(past, Vec3::X), false), None);
        }
    }

    #[test]
    fn a_sticker_lands_where_the_pointer_was() {
        let size = Vec3::new(3.6, 2.2, 8.0);
        let mut decal = Decal::default();
        stick_at(
            &mut decal,
            Vec3::new(1.8, 1.1, -4.0),
            DecalFace::Sides,
            size,
        );
        assert_eq!((decal.face, decal.u, decal.v), (DecalFace::Sides, 255, 128));
        stick_at(&mut decal, Vec3::new(0.0, 2.2, 0.0), DecalFace::Top, size);
        assert_eq!((decal.face, decal.u, decal.v), (DecalFace::Top, 128, 128));
        // Seen from the front, the car's right side is on the left.
        stick_at(
            &mut decal,
            Vec3::new(1.8, 0.0, -4.0),
            DecalFace::Front,
            size,
        );
        assert_eq!((decal.u, decal.v), (0, 0));
        stick_at(&mut decal, Vec3::new(1.8, 0.0, 4.0), DecalFace::Rear, size);
        assert_eq!((decal.u, decal.v), (255, 0));
    }

    #[test]
    fn the_middle_of_the_window_is_straight_ahead() {
        let eye =
            GlobalTransform::from(Transform::from_xyz(0.0, 3.0, 20.0).looking_at(Vec3::Y, Vec3::Y));
        let sight = Sight::through(Vec2::splat(0.5), 1.8, 0.4, &eye);
        assert!(sight.along.normalize().dot(*eye.forward()) > 0.9999);
        let above = Sight::through(Vec2::new(0.5, 0.0), 1.8, 0.4, &eye);
        assert!((above.along.angle_between(*eye.forward()) - 0.2).abs() < 1e-3);
        assert!(above.along.y > sight.along.y);
    }

    #[test]
    fn jars_and_motors_open_their_pages() {
        let (low, high) = JARS;
        let jars = look((low + high) / 2.0, Vec3::Z);
        assert_eq!(on_the_bench(jars), Some(Section::Paint));
        let motor = look(CORE_PAD + Vec3::Y, Vec3::new(0.0, 0.3, 1.0));
        assert_eq!(on_the_bench(motor), Some(Section::Core));
        assert_eq!(on_the_bench(look(Vec3::ZERO, Vec3::Y)), None);
    }
}
