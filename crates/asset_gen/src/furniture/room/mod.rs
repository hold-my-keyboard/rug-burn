//! The empty bedroom: floorboards, walls, ceiling, window, door, closet and what is screwed to them.
//!
//! The origin is the middle of the floor, the axes are the world's: `+X` east, `+Z` south. The window
//! is in the north wall, the door and the closet recess are in the south wall.
//!
//! The shell must be light-tight, because the sun is ray-traced: every wall is one closed mesh with
//! real holes, and walls, floor and ceiling run into each other instead of only touching.

mod blinds;
mod closet;
mod door;
pub(in crate::furniture) mod fittings;
mod floor;
mod trim;
mod walls;
mod window;

pub use blinds::{BlindsSpec, blinds, curtain_rod};
pub use closet::{ClosetDoorsSpec, closet_doors, closet_loft};
pub use door::door;
pub use fittings::{SOCKET, ceiling_lamp, light_switch, outlet, vent};
pub use window::window;

use super::kit::{Build, Facing};
use crate::piece::{Detail, Piece};
use bevy::prelude::*;

/// Thickness of all walls. They grow outwards from the plan's room box.
const WALL_THICK: f32 = 12.0;
/// How far floor, walls and ceiling run into each other.
const OVERLAP: f32 = 4.0;

/// A rectangular hole in a wall, in world `x` and `y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub min: Vec2,
    pub max: Vec2,
}

impl Opening {
    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(self) -> Vec2 {
        (self.min + self.max) / 2.0
    }
}

/// Something screwed to a wall: the middle of its back, and the way it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnWall {
    pub at: Vec3,
    pub facing: Facing,
}

impl OnWall {
    pub const fn new(x: f32, y: f32, z: f32, facing: Facing) -> Self {
        Self {
            at: Vec3::new(x, y, z),
            facing,
        }
    }

    pub fn transform(self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_rotation_y(self.facing.yaw()))
    }
}

#[derive(Clone, Debug)]
pub struct RoomSpec {
    /// Inside of the four walls. The floor is at `min.y = 0`.
    pub min: Vec3,
    pub max: Vec3,
    /// In the north wall.
    pub window: Opening,
    /// In the south wall, down to the floor.
    pub door: Opening,
    /// Mouth of the closet in the south wall, down to the floor.
    pub closet: Opening,
    pub closet_depth: f32,
    pub outlets: Vec<OnWall>,
    pub light_switch: Option<OnWall>,
    pub vent: Option<OnWall>,
    /// Where the lamp hangs from the ceiling.
    pub lamp: Option<Vec2>,
}

impl Default for RoomSpec {
    fn default() -> Self {
        Self {
            min: Vec3::new(-240.0, 0.0, -210.0),
            max: Vec3::new(240.0, 250.0, 210.0),
            window: Opening {
                min: Vec2::new(34.0, 98.0),
                max: Vec2::new(158.0, 218.0),
            },
            door: Opening {
                min: Vec2::new(-96.0, 0.0),
                max: Vec2::new(-10.0, 205.0),
            },
            closet: Opening {
                min: Vec2::new(56.0, 0.0),
                max: Vec2::new(206.0, 205.0),
            },
            closet_depth: 60.0,
            outlets: vec![
                OnWall::new(-240.0, 20.0, 20.0, Facing::East),
                OnWall::new(14.0, 20.0, -210.0, Facing::South),
                OnWall::new(240.0, 20.0, -110.0, Facing::West),
                OnWall::new(24.0, 20.0, 210.0, Facing::North),
            ],
            light_switch: Some(OnWall::new(8.0, 112.0, 210.0, Facing::North)),
            vent: Some(OnWall::new(240.0, 22.0, 120.0, Facing::West)),
            lamp: Some(Vec2::new(0.0, 10.0)),
        }
    }
}

impl RoomSpec {
    /// Ends of the rod in the closet, for whoever hangs jackets on it.
    pub fn hanger_rod(&self) -> (Vec3, Vec3) {
        closet::rod_line(self)
    }
}

/// The room with everything that belongs to its walls. Blinds, curtain rod and closet doors are
/// separate, because the layout decides how far they are open.
pub fn room(spec: &RoomSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0200_0355);
    floor::build(&mut b, spec);
    walls::build(&mut b, spec);
    trim::build(&mut b, spec);
    closet::recess(&mut b, spec);
    let mut piece = b.finish();
    let window_at = spec.window.center();
    piece.place(
        window(spec.window.size(), WALL_THICK, detail),
        OnWall::new(window_at.x, window_at.y, spec.min.z, Facing::South).transform(),
    );
    piece.place(
        door(spec.door.size(), WALL_THICK, detail),
        OnWall::new(spec.door.center().x, 0.0, spec.max.z, Facing::North).transform(),
    );
    for place in &spec.outlets {
        piece.place(outlet(detail), place.transform());
    }
    if let Some(place) = spec.light_switch {
        piece.place(light_switch(detail), place.transform());
    }
    if let Some(place) = spec.vent {
        piece.place(vent(Vec2::new(36.0, 15.0), detail), place.transform());
    }
    // The spring that stops the door sits on the skirting it would hit.
    let mut stop = Build::new(detail, 0x0570);
    let at = Transform::from_xyz(spec.door.max.x + 48.0, 5.0, spec.max.z - 1.5);
    door::door_stop(&mut stop, at);
    piece.place(stop.finish(), Transform::IDENTITY);
    if let Some(at) = spec.lamp {
        let hook = Transform::from_xyz(at.x, spec.max.y, at.y);
        piece.place(ceiling_lamp(detail), hook);
    }
    merge(piece)
}

/// Joins parts with the same name and surface, so four outlets are not twelve meshes.
fn merge(piece: Piece) -> Piece {
    let mut out = Piece {
        solids: piece.solids,
        ..Piece::default()
    };
    for part in piece.parts {
        let same =
            |p: &&mut crate::piece::PiecePart| p.name == part.name && p.surface == part.surface;
        if let Some(known) = out.parts.iter_mut().find(same) {
            known.mesh.append(&part.mesh, part.transform);
        } else {
            let mesh = part.mesh.transformed(part.transform);
            out.add_part(part.name, mesh, part.surface, Transform::IDENTITY);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::check::piece_is_sound;
    use crate::piece::SolidShape;

    #[test]
    fn the_room_is_sound() {
        piece_is_sound(&room(&RoomSpec::default(), Detail::Full)).unwrap();
        piece_is_sound(&blinds(&BlindsSpec::default(), Detail::Full)).unwrap();
        piece_is_sound(&curtain_rod(170.0, Detail::Full)).unwrap();
        piece_is_sound(&closet_doors(&ClosetDoorsSpec::default(), Detail::Full)).unwrap();
    }

    /// Whether a ray that starts inside the room hits a visible triangle.
    fn hits(piece: &Piece, from: Vec3, direction: Vec3) -> bool {
        piece.parts.iter().any(|part| {
            let (all, _) = part.mesh.indices.as_chunks::<3>();
            all.iter().any(|t| {
                let [a, b, c] = t.map(|i| part.mesh.positions[i as usize]);
                let (e1, e2) = (b - a, c - a);
                let p = direction.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-9 {
                    return false;
                }
                let s = (from - a) / det;
                let u = s.dot(p);
                let q = s.cross(e1);
                let v = direction.dot(q);
                u >= 0.0 && v >= 0.0 && u + v <= 1.0 && e2.dot(q) > 0.0
            })
        })
    }

    #[test]
    fn no_light_leaks_in_at_the_corners() {
        let spec = RoomSpec::default();
        let piece = room(&spec, Detail::Full);
        let inside = Vec3::new(-20.0, 120.0, -5.0);
        // Along every edge of the room, a little to both sides of it.
        for step in 0..24 {
            let t = step as f32 / 23.0;
            for (y, dy) in [(0.0, 0.0), (250.0, 0.0), (0.0, 250.0)] {
                for (x, z, dx, dz) in [
                    (-240.0, -210.0, 480.0, 0.0),
                    (-240.0, 210.0, 480.0, 0.0),
                    (-240.0, -210.0, 0.0, 420.0),
                    (240.0, -210.0, 0.0, 420.0),
                ] {
                    let along = if dy > 0.0 { 0.0 } else { t };
                    let edge = Vec3::new(x + dx * along, y + dy * t, z + dz * along);
                    let direction = (edge - inside).normalize();
                    assert!(hits(&piece, inside, direction), "a gap near {edge}");
                }
            }
        }
    }

    #[test]
    fn walls_have_no_gaps_for_cars() {
        let spec = RoomSpec::default();
        let piece = room(&spec, Detail::SolidsOnly);
        let blocked = |p: Vec3| {
            piece.solids.iter().any(|s| {
                let SolidShape::Box { half } = s.shape else {
                    return false;
                };
                let local = s.transform.rotation.inverse() * (p - s.transform.translation);
                local.abs().cmple(half + 1e-3).all()
            })
        };
        for i in 0..=96 {
            let x = -240.0 + 5.0 * i as f32;
            let z = -210.0 + 4.375 * i as f32;
            assert!(blocked(Vec3::new(x, 3.0, -213.0)), "north wall at {x}");
            assert!(blocked(Vec3::new(-243.0, 3.0, z)) && blocked(Vec3::new(243.0, 3.0, z)));
            let closet = x > spec.closet.min.x && x < spec.closet.max.x;
            let south = if closet { 273.0 } else { 214.0 };
            assert!(blocked(Vec3::new(x, 3.0, south)), "south wall at {x}");
        }
    }
}
