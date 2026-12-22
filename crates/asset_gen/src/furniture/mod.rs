//! The bedroom itself and everything a carpenter made: walls, bed, desk, dresser, shelves, lamp, fan.
//!
//! Every generator takes a spec with the size along the world axes (the same numbers as the floor plan
//! in `arena_bedroom::plan`) and the direction the front looks, and returns a [`Piece`] with its
//! origin in the middle of the bottom face. Things on walls have it in the middle of their back.
//! Meshes and collision shapes come out of one function, so they cannot disagree;
//! `Detail::SolidsOnly` skips the meshes.
//!
//! [`Piece`]: crate::piece::Piece

pub mod basket;
pub mod bed;
pub mod bins;
pub mod bookshelf;
pub mod chair;
#[cfg(test)]
mod check;
pub mod clock;
pub mod desk;
pub mod drawer;
pub mod dresser;
#[cfg(test)]
mod drive;
pub mod fan;
#[cfg(test)]
mod faults;
pub mod hardware;
pub mod kit;
pub mod lamps;
pub mod motif;
pub mod nightstand;
pub mod power;
pub mod room;
pub mod rug;
pub mod shapes;
pub mod turnery;
pub mod wall_art;
pub mod wall_board;
pub mod wall_play;
pub mod wall_shelf;

pub use basket::{BasketSpec, paper_ball, waste_basket};
pub use bed::{BedSpec, bed};
pub use bins::{BinSpec, ToyChestSpec, storage_bin, toy_chest};
pub use bookshelf::{BookshelfSpec, bookshelf};
pub use chair::{ChairSpec, chair};
pub use clock::alarm_clock;
pub use desk::{DeskSpec, desk};
pub use dresser::{DrawerCut, DresserSpec, dresser};
pub use fan::{FanSpec, fan, fan_blades, fan_head, fan_stand};
pub use kit::{Build, Facing, bounds, solid_bounds};
pub use lamps::{DeskLampSpec, desk_lamp, nightlight};
pub use nightstand::{NightstandSpec, nightstand};
pub use power::{cable, power_strip, wall_plug};
pub use room::{
    BlindsSpec, ClosetDoorsSpec, OnWall, Opening, RoomSpec, blinds, closet_doors, curtain_rod, room,
};

pub use motif::Motif;
pub use rug::rug;
pub use wall_art::{PictureSpec, PosterSpec, picture, poster};
pub use wall_board::{coat_rack, height_chart, pinboard};
pub use wall_play::{bunting, hoop, paper_plane, wall_clock};
pub use wall_shelf::{trophy, wall_shelf};

use crate::catalog::{Entry, Mount};
use crate::piece::Piece;
use crate::surface::{Surface, SurfaceKind};
use bevy::math::{Vec2, Vec3};
use bevy::transform::components::Transform;

/// The pieces of this module for the viewer, each at the size of the floor plan.
pub fn catalog() -> Vec<Entry> {
    let floor = |name, build| Entry {
        name,
        build,
        mount: Mount::Floor,
    };
    let wall = |name, build| Entry {
        name,
        build,
        mount: Mount::Wall,
    };
    let whole = |name, build| Entry {
        name,
        build,
        mount: Mount::Room,
    };
    vec![
        whole("room", |detail| {
            let spec = RoomSpec::default();
            let mut piece = room(&spec, detail);
            let window = spec.window.center();
            let on = OnWall::new(window.x, window.y, spec.min.z, Facing::South).transform();
            piece.place(blinds(&BlindsSpec::default(), detail), on);
            let on = OnWall::new(window.x, 229.0, spec.min.z, Facing::South).transform();
            piece.place(curtain_rod(172.0, detail), on);
            let on = OnWall::new(spec.closet.center().x, 0.0, spec.max.z, Facing::North);
            piece.place(
                closet_doors(&ClosetDoorsSpec::default(), detail),
                on.transform(),
            );
            piece
        }),
        wall("window", |detail| {
            room::window(Vec2::new(124.0, 120.0), 12.0, detail)
        }),
        wall("blinds", |detail| blinds(&BlindsSpec::default(), detail)),
        wall("curtain_rod", |detail| curtain_rod(172.0, detail)),
        wall("door", |detail| {
            room::door(Vec2::new(86.0, 205.0), 12.0, detail)
        }),
        wall("closet_doors", |detail| {
            closet_doors(&ClosetDoorsSpec::default(), detail)
        }),
        floor("closet_loft", |detail| {
            room::closet_loft(Vec3::new(40.0, 40.0, 56.0), detail)
        }),
        wall("outlet", room::outlet),
        wall("light_switch", room::light_switch),
        wall("vent", |detail| room::vent(Vec2::new(36.0, 15.0), detail)),
        floor("dresser", |detail| dresser(&DresserSpec::default(), detail)),
        floor("bed", |detail| bed(&BedSpec::default(), detail)),
        floor("desk", |detail| desk(&DeskSpec::default(), detail)),
        floor("chair", |detail| chair(&ChairSpec::default(), detail)),
        floor("nightstand", |detail| {
            nightstand(&NightstandSpec::default(), detail)
        }),
        floor("bookshelf", |detail| {
            bookshelf(&BookshelfSpec::default(), detail)
        }),
        floor("desk_lamp", |detail| {
            desk_lamp(&DeskLampSpec::default(), detail)
        }),
        wall("nightlight", nightlight),
        wall("pinboard", |detail| pinboard(Vec2::new(52.0, 64.0), detail)),
        wall("height_chart", |detail| height_chart(60, 150, detail)),
        wall("coat_rack", |detail| coat_rack(52.0, 4, detail)),
        wall("hoop", hoop),
        wall("wall_clock", |detail| wall_clock(15.0, 3, 47, detail)),
        wall("bunting", |detail| bunting(2, 90.0, 11.0, detail)),
        floor("paper_plane", |detail| {
            paper_plane([246, 246, 240], 0.3, 60.0, detail)
        }),
        floor("alarm_clock", |detail| alarm_clock(4, 10, detail)),
        floor("storage_bin", |detail| {
            storage_bin(&BinSpec::default(), detail)
        }),
        floor("toy_chest", |detail| {
            toy_chest(&ToyChestSpec::default(), detail)
        }),
        floor("fan", |detail| fan(&FanSpec::default(), 0.4, detail)),
        floor("power_strip", |detail| {
            let mut piece = power_strip(5, detail);
            let start = power::strip_cable(5);
            let path = [
                start,
                Vec3::new(24.0, power::CABLE, 0.6),
                Vec3::new(32.0, power::CABLE, 6.0),
                Vec3::new(28.0, power::CABLE, 14.0),
                Vec3::new(14.0, power::CABLE, 16.0),
                Vec3::new(2.0, power::CABLE, 22.0),
            ];
            piece.place(cable(&path, detail), Transform::IDENTITY);
            piece
        }),
        wall("wall_plug", |detail| {
            let mut piece = room::outlet(detail);
            let at = Transform::from_xyz(0.0, room::SOCKET, -0.6);
            piece.place(wall_plug(detail), at);
            piece
        }),
        floor("waste_basket", |detail| {
            waste_basket(&BasketSpec::default(), detail)
        }),
        floor("paper_ball", |detail| {
            let mut piece = Piece::default();
            piece.place(
                paper_ball(3.4, 4, detail),
                Transform::from_xyz(0.0, 3.1, 0.0),
            );
            piece
        }),
        floor("rug", |detail| rug(Vec3::new(226.0, 1.2, 180.0), detail)),
        wall("picture", |detail| picture(&PictureSpec::default(), detail)),
        wall("picture_mountains", |detail| {
            let spec = PictureSpec {
                size: Vec2::new(42.0, 34.0),
                frame: Surface::tinted(SurfaceKind::PaintedWood, [240, 238, 231]),
                motif: Motif::Mountains,
            };
            picture(&spec, detail)
        }),
        wall("poster", |detail| poster(&PosterSpec::default(), detail)),
        wall("poster_racer", |detail| {
            let spec = PosterSpec {
                motif: Motif::Racer,
                curl: [0.0, 0.3, 3.0, 1.2],
                ..PosterSpec::default()
            };
            poster(&spec, detail)
        }),
        wall("wall_shelf", |detail| {
            let mut piece = wall_shelf(Vec2::new(60.0, 15.0), detail);
            piece.place(trophy(detail), Transform::from_xyz(-14.0, 0.0, -7.5));
            piece
        }),
        floor("trophy", trophy),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::Detail;

    #[test]
    fn every_piece_is_sound_and_affordable() {
        for entry in catalog() {
            let piece = (entry.build)(Detail::Full);
            check::piece_is_sound(&piece).unwrap_or_else(|e| panic!("{}: {e}", entry.name));
            let triangles: usize = piece.parts.iter().map(|p| p.mesh.triangle_count()).sum();
            let budget = match entry.name {
                "room" => 160_000,
                // Most pictures show it from one hand above, and its borders follow every yarn.
                "rug" => 130_000,
                _ => 60_000,
            };
            assert!(triangles <= budget, "{}: {triangles} triangles", entry.name);
        }
    }

    /// The server builds without meshes and must bump into exactly the same things.
    #[test]
    fn solids_are_the_same_without_meshes() {
        for entry in catalog() {
            let full = (entry.build)(Detail::Full);
            let bare = (entry.build)(Detail::SolidsOnly);
            assert!(bare.parts.is_empty(), "{} draws for the server", entry.name);
            let text = |p: &crate::piece::Piece| format!("{:?}", p.solids);
            assert_eq!(text(&full), text(&bare), "{}", entry.name);
        }
    }
}
