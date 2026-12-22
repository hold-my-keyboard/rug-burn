//! The material wall: a sample of every surface and a row of paint jobs, to look at up close and to
//! compare with their reflection in the mirror behind them.

use crate::materials::state::{Glow, PaintDamage};
use crate::surfaces::{Surfaces, visual};
use asset_gen::prelude::*;
use bevy::prelude::*;
use core_sim::loadout::{Decal, DecalArt, DecalFace, PaintJob, StripePattern};

/// Distance between samples, in centimetres.
const COLUMN: f32 = 4.6;
/// Samples on one page.
const COLUMNS: usize = 8;
/// Distance between the painted cars.
const CAR_COLUMN: f32 = 9.2;
/// Height of whatever carries the bench. Its top is at 0.
const BENCH_BOTTOM: f32 = -1.0;
/// The body box of the sample car.
pub const CAR_SIZE: Vec3 = Vec3::new(3.0, 2.3, 7.0);

/// Bright colours for the kinds that take any.
const COLORS: [[u8; 3]; 6] = [
    [214, 40, 34],
    [28, 96, 200],
    [250, 190, 24],
    [40, 150, 74],
    [240, 110, 24],
    [120, 60, 170],
];

/// The surfaces in the order of the wall.
pub fn samples() -> Vec<Surface> {
    use SurfaceKind as K;
    SurfaceKind::ALL
        .iter()
        .filter(|kind| !matches!(kind, K::BodyPaint | K::TrimPaint | K::SkyBackdrop))
        .enumerate()
        .map(|(i, kind)| {
            let colored = matches!(
                kind,
                K::ColorPlastic
                    | K::EnamelMetal
                    | K::ColorGlow
                    | K::PaintedWood
                    | K::Knit
                    | K::Terry
                    | K::Nylon
                    | K::Canvas
                    | K::BookCover
                    | K::CardStock
                    | K::MarbleGlass
                    | K::BrickPlastic
                    | K::SodaCan
            );
            match colored {
                true => Surface::tinted(*kind, COLORS[i % COLORS.len()]),
                false => Surface::new(*kind),
            }
        })
        .collect()
}

/// Paint jobs that together use every stripe, sticker, gloss and flake setting.
pub fn paint_jobs() -> Vec<PaintJob> {
    let sticker = |art, face, u, v, size, color| Decal {
        art,
        face,
        u,
        v,
        size,
        turn: 0,
        color,
    };
    let job = |base, accent, stripes, number| PaintJob {
        base,
        accent,
        stripes,
        number,
        ..default()
    };
    let mut jobs = vec![
        PaintJob::default(),
        job([18, 60, 170], [245, 245, 240], StripePattern::Center, 7),
        job([240, 180, 20], [20, 20, 22], StripePattern::Chevron, 12),
        job([16, 17, 20], [250, 96, 10], StripePattern::Flames, 33),
        job([120, 200, 190], [245, 238, 220], StripePattern::TwoTone, 58),
        job([235, 235, 232], [18, 18, 20], StripePattern::Checker, 99),
        job([44, 120, 58], [240, 214, 60], StripePattern::SideWedge, 81),
        job([150, 30, 120], [230, 230, 240], StripePattern::None, 5),
    ];
    let art = [
        DecalArt::Bolt,
        DecalArt::Skull,
        DecalArt::Star,
        DecalArt::Crown,
        DecalArt::Paw,
        DecalArt::Cherry,
        DecalArt::Eye,
        DecalArt::Rocket,
    ];
    for (i, job) in jobs.iter_mut().enumerate() {
        job.flake = [120, 200, 0, 60, 0, 30, 160, 255][i];
        job.roughness = [70, 30, 90, 200, 60, 120, 50, 20][i];
        job.weathering = [60, 0, 120, 90, 30, 200, 80, 10][i];
        job.decals[1] = sticker(art[i], DecalFace::Top, 128, 210, 170, job.accent);
        job.decals[2] = sticker(art[(i + 3) % 8], DecalFace::Rear, 128, 120, 150, job.accent);
    }
    jobs
}

/// A soap-bar car in body space: round nose, cabin, arches, enough edges for chips.
pub fn sample_car() -> MeshData {
    let mut body = rounded_box(Vec3::new(1.42, 0.42, 3.4), 0.16, 4);
    let lower = Transform::from_xyz(0.0, 0.86, 0.0);
    body = body.transformed(lower);
    body.append(
        &rounded_box(Vec3::new(1.18, 0.42, 1.55), 0.3, 6),
        Transform::from_xyz(0.0, 1.55, 0.5),
    );
    body.append(
        &rounded_box(Vec3::new(1.3, 0.07, 0.35), 0.05, 3),
        Transform::from_xyz(0.0, 1.9, 3.05),
    );
    for x in [-1.05, 1.05] {
        body.append(
            &rounded_box(Vec3::new(0.09, 0.28, 0.22), 0.05, 3),
            Transform::from_xyz(x, 1.55, 3.05),
        );
    }
    body
}

/// The usual sample: a tile leaning back with a ball in front of it.
fn sample_mesh(kind: SurfaceKind) -> MeshData {
    use SurfaceKind as K;
    let ball = |radius: f32| {
        let profile: Vec<Vec2> = (0..=28)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 28.0;
                Vec2::new(radius * a.cos().max(0.0), radius * a.sin())
            })
            .collect();
        lathe(&profile, 48)
    };
    match kind {
        K::MarbleGlass => ball(1.3).transformed(Transform::from_xyz(0.0, 1.3, 0.0)),
        K::SodaLiquid => {
            let profile = [
                Vec2::new(1.85, 0.0),
                Vec2::new(1.82, 0.05),
                Vec2::new(1.7, 0.1),
                Vec2::new(1.45, 0.13),
                Vec2::new(0.8, 0.14),
                Vec2::new(0.0, 0.14),
            ];
            lathe(&profile, 64)
        }
        _ => {
            let mut mesh = rounded_box(Vec3::new(1.7, 1.5, 0.22), 0.07, 4).transformed(
                Transform::from_xyz(0.0, 1.55, -0.6).with_rotation(Quat::from_rotation_x(-0.22)),
            );
            mesh.append(&ball(0.8), Transform::from_xyz(0.55, 0.8, 1.1));
            mesh.append(
                &rounded_box(Vec3::new(0.5, 0.35, 0.5), 0.05, 3),
                Transform::from_xyz(-0.95, 0.35, 1.0),
            );
            mesh
        }
    }
}

/// Eye and target for one page: eight samples each, then the cars, four on a page, then a window.
pub fn page_view(page: usize) -> (Vec3, Vec3) {
    let x = (page * COLUMNS) as f32 * COLUMN + COLUMN * (COLUMNS as f32 - 1.0) / 2.0;
    (Vec3::new(x, 9.0, 25.0), Vec3::new(x, 1.2, 0.0))
}

/// Eye and target for a close look at one kind and its neighbours.
pub fn close_view(name: &str) -> Option<(Vec3, Vec3)> {
    let index = samples().iter().position(|s| s.kind.name() == name)?;
    let x = index as f32 * COLUMN;
    Some((Vec3::new(x, 3.6, 9.0), Vec3::new(x, 1.2, 0.0)))
}

/// The box around what `name` stands for: the number of a page, or a kind with its neighbours.
/// Anything else is the first page.
pub fn view_box(name: &str) -> (Vec3, Vec3) {
    let (middle, half) = match (name.parse::<usize>(), close_view(name)) {
        (Err(_), Some((_, target))) => (target.x, COLUMN * 0.8),
        (page, _) => {
            let (_, target) = page_view(page.unwrap_or(0));
            (target.x, COLUMN * COLUMNS as f32 / 2.0)
        }
    };
    (
        Vec3::new(middle - half, BENCH_BOTTOM, -1.0),
        Vec3::new(middle + half, 3.2, 2.0),
    )
}

/// One small thing for every pipeline behind the surfaces, for warming up the shaders.
pub fn one_of_each_family(
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Surfaces,
) -> Vec<impl Bundle + use<>> {
    use SurfaceKind as K;
    let bead = rounded_box(Vec3::splat(0.4), 0.1, 2);
    let mut all = Vec::new();
    for kind in [
        K::ColorPlastic,
        K::BedSheet,
        K::ShagRug,
        K::HeadlightLens,
        K::LampShade,
        K::MarbleGlass,
        K::SodaLiquid,
        K::SkyBackdrop,
        K::WindowGlass,
    ] {
        let handle = surfaces.get(kind);
        all.push(visual(meshes.add(bead.mesh(kind)), &handle));
    }
    let paint = Surface::new(K::BodyPaint);
    let handle = surfaces.paint(paint, &PaintJob::default(), CAR_SIZE);
    all.push(visual(meshes.add(bead.mesh(paint.kind)), &handle));
    all
}

/// Pages in front of the first car.
fn sample_pages() -> usize {
    samples().len().div_ceil(COLUMNS)
}

/// Spawns the wall along +X, with the first sample at the origin.
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, surfaces: &mut Surfaces) {
    let mut show = |mesh: &MeshData, surface: Surface, at: Transform| {
        let handle = surfaces.get(surface);
        commands
            .spawn((visual(meshes.add(mesh.mesh(surface.kind)), &handle), at))
            .id()
    };
    let cars_at = (sample_pages() * COLUMNS) as f32 * COLUMN;
    let window_at = cars_at + (paint_jobs().len() + 1) as f32 * CAR_COLUMN;
    let half = (window_at + 40.0) / 2.0;
    let bench = rounded_box(Vec3::new(half, 0.5, 22.0), 0.2, 2);
    show(
        &bench,
        SurfaceKind::OakVarnish.into(),
        Transform::from_xyz(half - 20.0, -0.5, 8.0),
    );
    let mirror = rounded_box(Vec3::new(window_at / 2.0 + 2.0, 2.2, 0.08), 0.04, 2);
    show(
        &mirror,
        SurfaceKind::Mirror.into(),
        Transform::from_xyz(window_at / 2.0 - 8.0, 2.2, -5.4),
    );
    for (i, surface) in samples().iter().enumerate() {
        show(
            &sample_mesh(surface.kind),
            *surface,
            Transform::from_xyz(i as f32 * COLUMN, 0.0, 0.0),
        );
    }
    // The garden behind a pane of glass.
    let backdrop = rounded_box(Vec3::new(11.0, 7.0, 0.1), 0.05, 1);
    show(
        &backdrop,
        SurfaceKind::SkyBackdrop.into(),
        Transform::from_xyz(window_at + 6.0, 7.0, -9.0),
    );
    let pane = rounded_box(Vec3::new(5.0, 5.0, 0.05), 0.04, 1);
    show(
        &pane,
        SurfaceKind::WindowGlass.into(),
        Transform::from_xyz(window_at + 6.0, 5.0, -4.0),
    );

    let car = sample_car();
    let paint = Surface::new(SurfaceKind::BodyPaint);
    let per_page = COLUMNS / 2;
    for (i, job) in paint_jobs().iter().enumerate() {
        let handle = surfaces.paint(paint, job, CAR_SIZE);
        // The first four are fine, the others have been in worse and worse fights.
        let hurt = match i.checked_sub(per_page) {
            Some(fight) => 0.25 + 0.25 * fight as f32,
            None => 0.0,
        };
        commands.spawn((
            visual(meshes.add(car.mesh(paint.kind)), &handle),
            Transform::from_xyz(cars_at + i as f32 * CAR_COLUMN + 2.0, 0.0, 2.0)
                .with_rotation(Quat::from_rotation_y(-2.4)),
            PaintDamage {
                front: hurt,
                right: hurt * 0.8,
                left: hurt * 0.5,
                top: hurt * 0.4,
                rear: 0.0,
                soot: hurt * 0.5,
            },
        ));
    }

    // Hot metal from cold to white, and one lens from off to overdriven.
    let bead = rounded_box(Vec3::new(0.5, 0.5, 0.5), 0.2, 4);
    for step in 0..6 {
        let glow = step as f32 / 5.0;
        let x = step as f32 * 1.6;
        for (kind, level, z) in [
            (SurfaceKind::HotMetal, glow, 4.6),
            (SurfaceKind::TaillightLens, glow * 2.0, 6.2),
        ] {
            let handle = surfaces.get(kind);
            commands.spawn((
                visual(meshes.add(bead.mesh(kind)), &handle),
                Transform::from_xyz(x, 0.5, z),
                Glow(level),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_place_on_the_wall() {
        for surface in samples() {
            let (_, target) = close_view(surface.kind.name()).expect("a sample");
            let (lo, hi) = view_box(surface.kind.name());
            assert!(lo.x < target.x && target.x < hi.x, "{:?}", surface.kind);
        }
        assert_eq!(view_box("nonsense"), view_box("0"));
        assert!(view_box("3").0.x > view_box("0").1.x);
    }
}
