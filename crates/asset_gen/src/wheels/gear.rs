//! Puts the parts together: which shell gets which tyres, rims, tracks and pads.

use super::hub::hub;
use super::kit::mirror_x;
use super::rim::{RimSpec, rim};
use super::store::{Shape, shape};
use super::style::{RimDesign, RimStyle};
use super::tyre::{self, Tread, TyreSpec, flat};
use super::{Anchor, GearPart, RunningGear, Side, Turn, When, hover, mecanum, track};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::loadout::Drivetrain;
use core_sim::shells::{DriveKind, Shell, ShellSpec, WheelSpec};
use rayon::prelude::*;
use std::f32::consts::PI;

/// Everything a vehicle stands on. Building it takes a moment the first time: call it from a loading
/// thread. Shapes are shared with every gear that is still alive.
pub fn running_gear(shell: Shell, drivetrain: Drivetrain, style: RimStyle) -> RunningGear {
    let spec = shell.spec();
    if spec.drive == DriveKind::Tracked {
        return RunningGear {
            shell,
            drivetrain,
            parts: track::tank(spec, style),
            drop: vec![0.0; spec.wheels.len()],
        };
    }
    let (parts, drop): (Vec<_>, Vec<_>) = (0..spec.wheels.len())
        .into_par_iter()
        .map(|index| under(spec, index, drivetrain, style))
        .unzip();
    RunningGear {
        shell,
        drivetrain,
        parts: parts.into_iter().flatten().collect(),
        drop,
    }
}

/// What hangs on one wheel mount, and how far it drops when it is popped.
fn under(
    spec: &ShellSpec,
    index: usize,
    drivetrain: Drivetrain,
    style: RimStyle,
) -> (Vec<GearPart>, f32) {
    let wheel = &spec.wheels[index];
    let mut corner = Corner::new(
        Anchor::Wheel(index),
        Side::of(wheel.pos.x),
        wheel.radius.max(0.1),
    );
    if spec.drive == DriveKind::Hover {
        let radius = wheel.width * PAD_IN_SKIRT;
        corner.center = wheel.pos * PAD_INBOARD;
        return (
            hover::pad(corner, radius, false, style),
            hover::drop(radius),
        );
    }
    match drivetrain {
        Drivetrain::Treads => (track::pod(spec, index, style), 0.0),
        Drivetrain::HoverPads => {
            let radius = wheel.radius * PAD_FOR_WHEEL;
            (hover::pad(corner, radius, true, style), hover::drop(radius))
        }
        Drivetrain::Slick | Drivetrain::Knobby if spec.drive == DriveKind::Mecanum => {
            let ribbed = drivetrain == Drivetrain::Knobby;
            let parts = mecanum::mecanum(corner, wheel, ribbed, style);
            (parts, mecanum::drop(wheel))
        }
        Drivetrain::Slick | Drivetrain::Knobby => {
            let tyre = tyre_spec(spec.shell, drivetrain, wheel);
            let parts = wheel_parts(corner, wheel, &tyre, style);
            (parts, flat::drop(&tyre))
        }
    }
}

/// The tyre one wheel of a shell wears.
pub fn tyre_spec(shell: Shell, drivetrain: Drivetrain, wheel: &WheelSpec) -> TyreSpec {
    let slick = drivetrain != Drivetrain::Knobby;
    let (tread, rim) = match (shell, slick) {
        (Shell::Dustmite, true) => (Tread::Balloon, 0.56),
        (Shell::Dustmite, false) => (Tread::Pins, 0.56),
        (Shell::Zipline, true) => (Tread::Race, 0.64),
        (Shell::Zipline, false) => (Tread::Spikes, 0.64),
        (Shell::Brickhouse, true) => (Tread::Drag, 0.66),
        (Shell::Nightshift, true) => (Tread::Street, 0.74),
        (Shell::Brickhouse, false) => (Tread::Rally, 0.62),
        (Shell::Nightshift, false) => (Tread::Rally, 0.66),
        (Shell::BigGulch, true) => (Tread::Balloon, 0.50),
        (Shell::BigGulch, false) => (Tread::Chevron, 0.50),
        (Shell::Ridgeback, true) => (Tread::Balloon, 0.52),
        (Shell::Ridgeback, false) => (Tread::Claw, 0.52),
        (_, true) => (Tread::Highway, 0.63),
        (_, false) => (Tread::Traction, 0.63),
    };
    TyreSpec {
        tread,
        radius: wheel.radius,
        width: wheel.width,
        rim: wheel.radius * rim,
        // Truck wheels that are wider than they need to be are two.
        twin: matches!(shell, Shell::Longhaul | Shell::Slabside)
            && wheel.width > wheel.radius * 1.1,
    }
}

/// Size of a hover pad that stands in for a wheel, as a share of the wheel's radius: it has to fit the
/// same arches.
const PAD_FOR_WHEEL: f32 = 0.92;
/// The hover shell carries its pads inside a big skirt: radius as a share of the width in the shell
/// table, and how far they move from their place in the table, as a share of it.
const PAD_IN_SKIRT: f32 = 0.35;
const PAD_INBOARD: Vec3 = Vec3::new(-0.38, -0.01, -0.08);

fn nuts(design: RimDesign, radius: f32) -> u32 {
    match design {
        RimDesign::TruckHub => 10,
        RimDesign::BeadLock if radius > 0.45 => 8,
        RimDesign::RcStar => 1,
        _ => 5,
    }
}

/// White rubber for raised letters.
const LETTERS: Surface = Surface::tinted(SurfaceKind::SneakerRubber, [246, 243, 235]);
/// Brake calipers are red, as they should be.
const CALIPER: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [206, 30, 24]);

/// Collects the parts that hang in one place.
pub(super) struct Corner {
    pub anchor: Anchor,
    pub side: Side,
    /// Where the parts sit on the anchor.
    pub center: Vec3,
    /// Radius on which the rolling ones roll.
    pub roll: f32,
    pub parts: Vec<GearPart>,
}

impl Corner {
    pub fn new(anchor: Anchor, side: Side, roll: f32) -> Self {
        Self {
            anchor,
            side,
            center: Vec3::ZERO,
            roll,
            parts: Vec::new(),
        }
    }

    /// A part that rolls. Left wheels wear the same shape turned round.
    pub fn rolling(&mut self, name: &'static str, when: When, surface: Surface, shape: Shape) {
        let turn = Turn::Roll { radius: self.roll };
        self.push(name, when, surface, shape, turn, self.round());
    }

    /// A part that does not roll. The left side gets the same shape turned round.
    pub fn fixed(&mut self, name: &'static str, when: When, surface: Surface, shape: Shape) {
        self.push(name, when, surface, shape, Turn::Still, self.round());
    }

    /// A part that does not roll and was made for this side.
    pub fn still(&mut self, name: &'static str, when: When, surface: Surface, shape: Shape) {
        self.push(name, when, surface, shape, Turn::Still, Quat::IDENTITY);
    }

    fn round(&self) -> Quat {
        match self.side {
            Side::Right => Quat::IDENTITY,
            Side::Left => Quat::from_rotation_y(PI),
        }
    }

    fn push(
        &mut self,
        name: &'static str,
        when: When,
        surface: Surface,
        shape: Shape,
        turn: Turn,
        rest: Quat,
    ) {
        self.parts.push(GearPart {
            name,
            anchor: self.anchor,
            center: self.center,
            rest,
            turn,
            when,
            surface,
            shapes: vec![shape],
        });
    }
}

/// Tyre, rim, brake and hub of an ordinary wheel.
fn wheel_parts(
    mut corner: Corner,
    wheel: &WheelSpec,
    spec: &TyreSpec,
    style: RimStyle,
) -> Vec<GearPart> {
    let side = corner.side;
    let rubber = SurfaceKind::TireRubber.into();
    let key = spec.key();
    corner.rolling(
        "tyre",
        When::Inflated,
        rubber,
        shape(format!("tyre:{key}"), || tyre::tyre(spec)),
    );
    if tyre::white_letters(spec.tread) {
        corner.rolling(
            "letters",
            When::Inflated,
            LETTERS,
            shape(format!("letters:{key}"), || tyre::lettering(spec)),
        );
    }
    // The flat place stays at the bottom, so this one is mirrored instead of turned.
    let sided = |mesh| match side {
        Side::Right => mesh,
        Side::Left => mirror_x(&mesh),
    };
    corner.still(
        "flat",
        When::Popped,
        rubber,
        shape(format!("flat:{side:?}:{key}"), || {
            sided(flat::carcass(spec))
        }),
    );
    corner.rolling(
        "shreds",
        When::Popped,
        rubber,
        shape(format!("shreds:{key}"), || flat::shreds(spec)),
    );

    let rim_spec = RimSpec {
        design: style.design,
        radius: spec.rim,
        bead: spec.bead(),
        twin: if spec.twin { spec.offsets()[0] } else { 0.0 },
        nuts: nuts(style.design, spec.rim),
    };
    let key = rim_spec.key();
    let finish = style.finish;
    for (name, surface, pick) in [
        ("rim_barrel", finish.barrel(), 0),
        ("rim_face", finish.face(), 1),
        ("rim_hardware", finish.hardware(), 2),
    ] {
        let made = shape(format!("{name}:{key}"), || {
            let meshes = rim(&rim_spec);
            [meshes.barrel, meshes.face, meshes.hardware]
                .into_iter()
                .nth(pick)
                .unwrap_or_default()
        });
        corner.rolling(name, When::Always, surface, made);
    }

    let reach = (wheel.width * 0.5).min(0.34);
    let make = || hub(&rim_spec, reach);
    corner.rolling(
        "brake",
        When::Always,
        SurfaceKind::BrushedSteel.into(),
        shape(format!("brake:{key}:{reach:.3}"), || make().brake),
    );
    let behind = if wheel.pos.z > 0.0 { "rear" } else { "front" };
    // Calipers sit behind the axle in front and ahead of it at the back.
    let placed = |mesh: crate::mesh::MeshData| {
        let mesh = if wheel.pos.z > 0.0 {
            mesh.transformed(Transform::from_scale(Vec3::new(1.0, 1.0, -1.0)))
        } else {
            mesh
        };
        sided(mesh)
    };
    corner.still(
        "caliper",
        When::Always,
        CALIPER,
        shape(
            format!("caliper:{side:?}:{behind}:{key}:{reach:.3}"),
            || placed(make().caliper),
        ),
    );
    corner.still(
        "hub",
        When::Always,
        SurfaceKind::ZincAlloy.into(),
        shape(format!("hub:{side:?}:{behind}:{key}:{reach:.3}"), || {
            placed(make().carrier)
        }),
    );
    corner.parts
}

#[cfg(test)]
mod tests {
    use super::super::kit::{open_edges, signed_volume};
    use super::super::rim_style;
    use super::*;
    use core_sim::loadout::PaintJob;
    use core_sim::shells::SHELLS;

    /// Every different tyre in the game.
    fn tyres() -> Vec<(String, WheelSpec, TyreSpec)> {
        let mut out = Vec::new();
        for spec in SHELLS.iter().filter(|s| s.drive == DriveKind::Wheeled) {
            for drivetrain in [Drivetrain::Slick, Drivetrain::Knobby] {
                for wheel in spec.wheels.iter().filter(|w| w.pos.x > 0.0) {
                    let name = format!("{} {drivetrain:?} z {}", spec.slug, wheel.pos.z);
                    out.push((name, *wheel, tyre_spec(spec.shell, drivetrain, wheel)));
                }
            }
        }
        out
    }

    #[test]
    fn tyres_have_the_size_of_the_table_and_are_closed() {
        for (name, wheel, spec) in tyres() {
            let mesh = tyre::tyre(&spec);
            assert_eq!(open_edges(&mesh), 0, "{name} leaks");
            assert!(signed_volume(&mesh) > 0.0, "{name} is inside out");
            let (lo, hi) = mesh.bounds().expect("a tyre has vertices");
            let radius = mesh
                .positions
                .iter()
                .map(|p| p.yz().length())
                .fold(0.0, f32::max);
            assert!(
                (radius - wheel.radius).abs() < 0.02,
                "{name}: radius {radius}, table {}",
                wheel.radius
            );
            let width = hi.x - lo.x;
            assert!(
                width < wheel.width * 1.12 && width > wheel.width * 0.9,
                "{name}: width {width}, table {}",
                wheel.width
            );
        }
    }

    #[test]
    fn popped_tyres_stand_on_the_ground_when_the_wheel_drops() {
        for (name, wheel, spec) in tyres() {
            let mesh = flat::carcass(&spec);
            let (lo, _) = mesh.bounds().expect("a tyre has vertices");
            let ground = wheel.radius - flat::drop(&spec);
            assert!((lo.y + ground).abs() < 0.01, "{name}: {} vs {ground}", lo.y);
            assert!(flat::drop(&spec) > 0.05, "{name} hardly drops");
        }
    }

    #[test]
    fn a_wheeled_shell_gets_every_part_on_every_wheel() {
        let shell = Shell::Dustmite;
        let style = rim_style(shell, &PaintJob::default());
        let gear = running_gear(shell, Drivetrain::Knobby, style);
        for index in 0..shell.spec().wheels.len() {
            for name in [
                "tyre", "flat", "shreds", "rim_face", "brake", "caliper", "hub",
            ] {
                let found = gear
                    .parts
                    .iter()
                    .filter(|p| p.name == name && p.anchor == Anchor::Wheel(index));
                assert_eq!(found.count(), 1, "{name} on wheel {index}");
            }
        }
        assert!(gear.parts.iter().all(|p| p.shapes[0].lods.len() == 4));
        // Left and right wheels share their meshes.
        let keys: std::collections::HashSet<_> = gear
            .parts
            .iter()
            .filter(|p| p.name == "tyre")
            .map(|p| p.shapes[0].key.clone())
            .collect();
        assert_eq!(keys.len(), 2, "front and rear tyres only");
    }
}
