//! Three wooden letter blocks to stand on.

use crate::menus::stage::{Spot, across};
use crate::state::MatchView;
use crate::ui::art::{Shape, Sketch};
use crate::ui::{Face, color};
use asset_gen::prelude::*;
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use render_rt::prelude::*;

/// One block of the podium.
pub struct Step {
    /// Middle of the block to the right of the winner's, seen from the camera, and towards it.
    x: f32,
    z: f32,
    size: Vec3,
    digit: &'static str,
    tint: Color,
}

impl Step {
    /// Middle of its top, relative to the spot of the podium.
    pub fn top(&self) -> Vec3 {
        Vec3::new(self.x, self.size.y, self.z)
    }

    #[cfg(test)]
    pub fn size(&self) -> Vec3 {
        self.size
    }
}

/// First, second, third.
pub const PODIUM: [Step; 3] = [
    Step {
        x: 0.0,
        z: 0.0,
        size: Vec3::new(14.0, 9.0, 15.0),
        digit: "1",
        tint: color::ORANGE,
    },
    Step {
        x: -14.6,
        z: 0.8,
        size: Vec3::new(14.0, 6.0, 15.0),
        digit: "2",
        tint: color::BLUE,
    },
    Step {
        x: 14.6,
        z: 0.8,
        size: Vec3::new(14.0, 4.0, 15.0),
        digit: "3",
        tint: color::MINT,
    },
];

/// Edge length of the printed label's drawing, in design pixels per world unit.
const PRINT: f32 = 22.0;

/// The print on the front: a frame and the digit, as on a letter block.
fn print(step: &Step) -> Image {
    let size = step.size.truncate() * PRINT;
    let mut sketch = Sketch::new(size);
    let margin = 0.7 * PRINT;
    let frame = Shape::block(
        Vec2::splat(margin),
        size - Vec2::splat(margin * 2.0),
        0.6 * PRINT,
    );
    let hole = Shape::block(
        Vec2::splat(margin + 0.45 * PRINT),
        size - Vec2::splat((margin + 0.45 * PRINT) * 2.0),
        0.3 * PRINT,
    );
    let letters = Shape::text(step.digit, Face::Display, size.y * 0.72);
    let bounds = letters.bounds();
    let digit = letters.moved(size / 2.0 - bounds.center());
    sketch.cut_outs(&[(frame, true), (hole, false), (digit, true)]);
    sketch.finish(Color::WHITE)
}

/// A point next to the podium's spot, seen from the camera.
fn place(spot: &Spot, local: Vec3) -> Transform {
    Transform::from_translation(spot.0 + across() * local).with_rotation(across())
}

pub(super) fn build(
    mut commands: Commands,
    spot: Res<Spot>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
) {
    let wood = surfaces.get(SurfaceKind::PineRaw);
    for step in &PODIUM {
        let block = rounded_box(step.size / 2.0, 0.35, 3);
        commands.spawn((
            Name::new("Podium block"),
            DespawnOnExit(MatchView::Results),
            visual(meshes.add(block.mesh(SurfaceKind::PineRaw)), &wood),
            place(&spot, step.top() - Vec3::Y * step.size.y / 2.0),
        ));
    }
}

/// The digits, a hair in front of the wood.
pub(super) fn paint(
    mut commands: Commands,
    spot: Res<Spot>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for step in &PODIUM {
        let front = Vec3::new(0.0, -step.size.y / 2.0, step.size.z / 2.0 + 0.02);
        commands.spawn((
            Name::new("Podium print"),
            DespawnOnExit(MatchView::Results),
            Mesh3d(meshes.add(Rectangle::from_size(step.size.truncate()))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: step.tint,
                base_color_texture: Some(images.add(print(step))),
                alpha_mode: AlphaMode::Mask(0.5),
                perceptual_roughness: 0.45,
                ..default()
            })),
            place(&spot, step.top() + front),
        ));
    }
}
