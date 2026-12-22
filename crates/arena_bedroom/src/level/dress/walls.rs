//! What hangs on the walls, and the lamps and the clocks: blinds, curtain rod, posters, pictures,
//! pinboard, shelf, hoop, height chart, medals, flags, paper planes, desk lamp, night light.
//!
//! Every wall has one big thing and smaller ones around it at different heights. The printed posters in
//! `prints.rs` are part of that: these things hang around them. It is ten to four in the afternoon: both
//! clocks and the sun agree on that.

use super::{Builder, show, stand};
use crate::plan::*;
use asset_gen::furniture::{
    BlindsSpec, DeskLampSpec, Facing, Motif, OnWall, PictureSpec, PosterSpec, alarm_clock, blinds,
    bunting, cable, coat_rack, curtain_rod, desk_lamp, height_chart, hoop, nightlight, paper_plane,
    picture, pinboard, poster, room, trophy, wall_clock, wall_shelf,
};
use asset_gen::prelude::{Surface, SurfaceKind};
use bevy::prelude::*;

/// Ten to four, or nearly.
const TIME: (u32, u32) = (3, 47);
/// How far the blinds are let down. A kid pulled them up and let go.
const BLINDS_DROP: f32 = 0.34;
/// Height and length of the curtain rod over the window. The curtains in `soft.rs` hang on it.
const CURTAIN_ROD: (f32, f32) = (228.0, 172.0);
/// Everything over the bed starts above the fairy lights, which hang from 128 down to 117.
const OVER_BED: f32 = 170.0;

/// A place on a wall: `along` is the world's x or z, `tilt` hangs it askew.
fn on(wall: Facing, along: f32, y: f32, tilt: f32) -> Transform {
    // The way a wall faces is into the room: the north wall looks south.
    let place = match wall {
        Facing::South => OnWall::new(along, y, ROOM.min.z, wall),
        Facing::North => OnWall::new(along, y, ROOM.max.z, wall),
        Facing::West => OnWall::new(ROOM.max.x, y, along, wall),
        Facing::East => OnWall::new(ROOM.min.x, y, along, wall),
    };
    place.transform() * Transform::from_rotation(Quat::from_rotation_z(tilt))
}

pub fn dress(b: &mut Builder) {
    window(b);
    over_the_bed(b);
    over_the_nightstand(b);
    over_the_chest(b);
    over_the_dresser(b);
    around_the_door(b);
    from_the_ceiling(b);
    lamps(b);
}

/// Pictures in a group: place along the wall, height, tilt, size, frame and what they show.
fn pictures(b: &mut Builder, wall: Facing, group: &[(f32, f32, f32, [f32; 2], Surface, Motif)]) {
    for &(along, y, tilt, size, frame, motif) in group {
        let size = Vec2::from(size);
        let spec = PictureSpec { size, frame, motif };
        show(b, picture(&spec, b.kit.detail), on(wall, along, y, tilt));
    }
}

const OAK: Surface = Surface::new(SurfaceKind::OakVarnish);
const WALNUT: Surface = Surface::new(SurfaceKind::WalnutDark);
const WHITE: Surface = Surface::tinted(SurfaceKind::PaintedWood, [240, 238, 230]);
const YELLOW: Surface = Surface::tinted(SurfaceKind::PaintedWood, [238, 184, 62]);

fn window(b: &mut Builder) {
    let d = b.kit.detail;
    let (size, middle) = (WINDOW.size(), WINDOW.center());
    let spec = BlindsSpec {
        opening: size.xy(),
        drop: BLINDS_DROP,
        ..default()
    };
    let at = on(Facing::South, middle.x, middle.y, 0.0);
    show(b, blinds(&spec, d), at);
    let (y, length) = CURTAIN_ROD;
    show(
        b,
        curtain_rod(length, d),
        on(Facing::South, middle.x, y, 0.0),
    );
}

/// Three posters, as high as a kid on a mattress can reach. At the foot of the bed, over the night light,
/// is written how tall everybody was.
fn over_the_bed(b: &mut Builder) {
    let d = b.kit.detail;
    let size = Vec2::new(42.0, 60.0);
    for (z, y, tilt, motif, curl) in [
        (
            -46.0,
            OVER_BED + 4.0,
            0.03,
            Motif::Planets,
            [0.0, 0.5, 1.4, 2.6],
        ),
        (
            0.0,
            OVER_BED - 3.0,
            -0.045,
            Motif::Rocket,
            [0.4, 0.0, 3.4, 0.9],
        ),
        (
            58.0,
            OVER_BED + 1.0,
            0.02,
            Motif::Mountains,
            [0.0, 2.8, 0.6, 1.8],
        ),
    ] {
        let spec = PosterSpec { size, motif, curl };
        show(b, poster(&spec, d), on(Facing::East, z, y, tilt));
    }
    let chart = height_chart(60, 150, d);
    show(b, chart, on(Facing::East, 133.0, 0.0, 0.0));
}

/// Flags over the posters behind the spiral of tracks, and a picture beside the pillow.
fn over_the_nightstand(b: &mut Builder) {
    let flags = bunting(2, 72.0, 9.0, b.kit.detail);
    show(b, flags, on(Facing::South, -166.0, 226.0, 0.0));
    let small = [(-130.0, 134.0, -0.025, [26.0, 34.0], WALNUT, Motif::Racer)];
    pictures(b, Facing::East, &small);
}

/// The pinboard, beside the window and over the fan.
fn over_the_chest(b: &mut Builder) {
    let d = b.kit.detail;
    let at = on(Facing::South, 212.0, 150.0, 0.012);
    stand(b, pinboard(Vec2::new(52.0, 64.0), d), at);
    // Around the corner, over the school bag: medals and a skipping rope on hooks.
    let at = on(Facing::West, -168.0, 126.0, 0.0);
    stand(b, coat_rack(52.0, 4, d), at);
}

/// A shelf with a trophy, a clock over it and two frames beside it, where the winner of a race drives
/// past.
fn over_the_dresser(b: &mut Builder) {
    let d = b.kit.detail;
    let shelf = on(Facing::West, -26.0, 138.0, 0.0);
    stand(b, wall_shelf(Vec2::new(62.0, 15.0), d), shelf);
    stand(b, trophy(d), shelf * Transform::from_xyz(-14.0, 0.0, -7.5));
    let (hour, minute) = TIME;
    let clock = on(Facing::West, -26.0, 192.0, 0.0);
    stand(b, wall_clock(15.0, hour, minute, d), clock);
    // A small picture leans against the wall beside the trophy.
    let spec = PictureSpec {
        size: Vec2::new(16.0, 20.0),
        frame: YELLOW,
        motif: Motif::Planets,
    };
    let lean = Transform::from_xyz(12.0, 9.88, -1.9).with_rotation(Quat::from_rotation_x(0.16));
    show(b, picture(&spec, d), shelf * lean);
    pictures(
        b,
        Facing::West,
        &[
            (30.0, 150.0, 0.012, [34.0, 44.0], WALNUT, Motif::Racer),
            (60.0, 136.0, -0.02, [28.0, 22.0], WHITE, Motif::Mountains),
        ],
    );
    // The tape of the big one by the closet has come off at one corner.
    let spec = PosterSpec {
        size: Vec2::new(60.0, 84.0),
        motif: Motif::Racer,
        curl: [0.0, 0.8, 2.2, 5.0],
    };
    show(b, poster(&spec, d), on(Facing::West, 164.0, 122.0, -0.02));
}

/// The hoop on the door, flags over it, and a small picture on each side of the poster over the bins.
fn around_the_door(b: &mut Builder) {
    let d = b.kit.detail;
    let south = Facing::North;
    // The leaf lies a little behind the wall's face.
    let leaf = Transform::from_xyz(0.0, 0.0, 0.7);
    stand(b, hoop(d), on(south, DOOR.center().x, 170.0, 0.0) * leaf);
    // Its tips end above the frames of door and closet.
    show(b, bunting(3, 92.0, 8.0, d), on(south, 50.0, 236.0, 0.0));
    pictures(
        b,
        south,
        &[
            (-216.0, 138.0, -0.015, [32.0, 40.0], YELLOW, Motif::Rocket),
            (-121.0, 118.0, 0.02, [24.0, 18.0], OAK, Motif::Mountains),
        ],
    );
}

/// Three paper planes chase each other over the foot of the bed.
fn from_the_ceiling(b: &mut Builder) {
    for (x, y, z, yaw, roll, color) in [
        (-84.0, 182.0, 34.0, 0.7, 0.3, [248, 246, 238]),
        (-112.0, 197.0, 70.0, 1.1, 0.42, [250, 206, 84]),
        (-72.0, 168.0, 92.0, 1.6, 0.36, [120, 190, 214]),
    ] {
        let plane = paper_plane(color, roll, ROOM.max.y - y, b.kit.detail);
        let turn = Quat::from_rotation_y(yaw);
        show(b, plane, Transform::from_xyz(x, y, z).with_rotation(turn));
    }
}

fn lamps(b: &mut Builder) {
    let d = b.kit.detail;
    let foot = desk_lamp_stand().translation;
    stand(b, desk_lamp(&DESK_LAMP, d), desk_lamp_stand());
    // Its cable goes over the back of the desk, past the end of the colour strip, and ends behind the panel
    // under it.
    let (top, back) = (DESK.max.y, DESK.min.z);
    let x = foot.x + 2.4;
    let way = [
        foot + Vec3::new(0.0, 0.6, -5.8),
        foot + Vec3::new(1.2, 0.4, -9.0),
        Vec3::new(x, top + 0.4, back + 1.2),
        Vec3::new(x, top + 0.1, back - 0.6),
        Vec3::new(x, top - 1.8, back - 1.2),
        Vec3::new(x, 38.0, back - 1.2),
    ];
    show(b, cable(&way, d), Transform::IDENTITY);
    // Facing whoever lies in the bed.
    let clock = Vec3::new(-222.0, NIGHTSTAND.max.y, -138.0);
    let at =
        Transform::from_translation(clock).looking_at(Vec3::new(-160.0, clock.y, -60.0), Vec3::Y);
    stand(b, alarm_clock(TIME.0, TIME.1, d), at);
    // The socket at the bed's foot belongs to the night light.
    let socket = on(Facing::East, NIGHT_LIGHT.z, NIGHT_LIGHT.y, 0.0);
    show(b, room::outlet(d), socket);
    show(b, nightlight(d), socket);
}

/// The desk lamp bends so that its bulb is at [`DESK_LAMP_BULB`].
const DESK_LAMP: DeskLampSpec = DeskLampSpec {
    base_radius: 6.6,
    arms: [27.0, 25.0],
    lean: [0.25, 0.93],
    nod: 0.72,
};

/// Under the bulb, turned so that the light falls on [`DESK_LAMP_TARGET`].
fn desk_lamp_stand() -> Transform {
    let target = DESK_LAMP_TARGET.with_y(0.0) - DESK_LAMP_BULB.with_y(0.0);
    let turn = Transform::default().looking_to(target, Vec3::Y).rotation;
    let foot = DESK_LAMP_BULB - turn * DESK_LAMP.bulb();
    Transform::from_translation(foot.with_y(DESK.max.y)).with_rotation(turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desk_lamp_shines_from_its_bulb() {
        let bulb = desk_lamp_stand().transform_point(DESK_LAMP.bulb());
        assert!(bulb.distance(DESK_LAMP_BULB) < 0.5, "bulb at {bulb}");
        let aim = desk_lamp_stand().rotation * DESK_LAMP.aim();
        let wanted = (DESK_LAMP_TARGET - DESK_LAMP_BULB).normalize();
        assert!(aim.dot(wanted) > 0.995, "shines along {aim}, not {wanted}");
    }

    #[test]
    fn the_desk_lamp_stands_on_the_desk() {
        let at = desk_lamp_stand().translation;
        let r = DESK_LAMP.base_radius;
        assert!(at.x + r <= DESK.max.x && at.z - r >= DESK.min.z, "{at}");
    }
}
