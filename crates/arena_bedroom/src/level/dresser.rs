//! The dresser in the east: an orange road climbs its open drawers, a cardboard tunnel runs through
//! the bottom row, and the top is the kingdom everybody wants.

use super::Builder;
use super::kit::{DECK, Road, Side};
use super::nav::{WIDE, Way};
use super::route::{Draft, NORTH, Route, SOUTH};
use crate::plan::*;
use asset_gen::furniture::{DrawerCut, DresserSpec, Facing, dresser};
use asset_gen::prelude::*;
use asset_gen::toys::cardboard::{TunnelSpec, cardboard_tunnel};
use asset_gen::toys::track::End;
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;
use core_sim::surface::GroundSurface as G;

/// Front plane of the carcass; a drawer's front stands this far west of it when pulled out.
const FACE: f32 = 193.4;
/// Thickness of a drawer front.
const FRONT: f32 = 1.9;
/// The two columns of drawers, inside their boxes.
const NORTH_COLUMN: (f32, f32) = (-56.0, -5.6);
const SOUTH_COLUMN: (f32, f32) = (1.6, 52.2);
/// Folded clothes bulge a little over the rims of two drawers: a step and a stage to turn on. The
/// road lies on them; beside it one more shirt brings them level with its deck.
pub const STEP: f32 = 26.5;
pub const STAGE: f32 = 63.4;
pub const MORE: f32 = DECK - 0.04;
/// They reach out over the side walls, which are 1.2 thick. The lowest of them stands between the rims and ends this
/// much earlier.
const TUCK: f32 = 0.6;
/// The road is narrower than others: there is only so much room between the clothes and the handles.
const LANE: f32 = 10.0;
/// East edge of the road where it climbs, and west edge where it comes back from the bend.
const ROAD_EAST: f32 = CLIMB_X + LANE / 2.0 + 1.05;
const ROAD_WEST: f32 = CLIMB_X + 2.0 * TURN - LANE / 2.0 - 1.05;
/// Drivable floors inside the drawers of the first and of the third row.
const LOW_FLOOR: f32 = 11.02;
const HIGH_FLOOR: f32 = 48.05;
/// The cardboard tunnel through the bottom drawers: middle, width and height inside, thickness.
pub const TUNNEL_X: f32 = 181.0;
const TUNNEL_W: f32 = 13.0;
const TUNNEL_H: f32 = 11.0;
const CARD: f32 = 0.7;
const TUNNEL_Y: f32 = LOW_FLOOR + CARD;
/// Middle of the road up the front, and the radius of its bend. The bend ends clear of the handles.
const CLIMB_X: f32 = 161.0;
const TURN: f32 = 11.7;
/// Radius of the clothes in the crook of the bend. They push a hair below the road's inner edge, so
/// that no slit is left there.
const CROOK: f32 = TURN - 5.95;
/// Middle of the track that leaves the top in the north.
pub const WINDY_X: f32 = 212.0;
/// Room on the top between the cap and the audience along the wall.
const PAST_CAP: f32 = 8.0;

/// Lengths of the climbs. The first is over before the drawer's front begins.
const FOOT: f32 = 8.0;
const FIRST: f32 = 51.0;
const LEVEL: f32 = 23.0;
const SECOND: f32 = 80.0;
const THIRD: f32 = 58.0;
/// Where the bend begins, and its middle, as distances along the road.
const BEND: f32 = FOOT + FIRST + LEVEL + SECOND;
pub const APEX: f32 = BEND + TURN * std::f32::consts::FRAC_PI_2;

/// The road from the floor over the bottom drawer and the stage to the top.
pub fn climb() -> Route {
    let (start, step, stage) = (DECK + 0.02, STEP + DECK, STAGE + DECK);
    Draft::new(Vec3::new(CLIMB_X, start, -124.0), SOUTH)
        .go(FOOT, 0.0)
        .go(FIRST, step - start)
        .go(LEVEL, 0.0)
        .go(SECOND, stage - step)
        .left(TURN, 180.0, 0.0, 0.0)
        .go(8.0, 0.0)
        .go(THIRD, DRESSER.max.y + 0.08 - stage)
        .go(10.0, 0.0)
        .finish()
}

pub fn build(b: &mut Builder) {
    furniture(b);
    clothes(b);
    let road = climb();
    let step = FOOT + FIRST + 7.0;
    let bend = TURN * std::f32::consts::PI;
    let end = road.length();
    // The way back crosses above the clothes, where cars are.
    let below = span(170.5, STEP - 2.0, -58.0, 190.0, DRESSER.max.y, 42.0);
    b.kit.keep_free.push(below);
    b.kit.keep_free.push(crook().1);
    let track = Road::track("drawer_road")
        .wide(LANE)
        .opens(8.0, 38.0)
        .ends(End::Apron, End::Open)
        // Off to the clothes in the bottom drawer, into the crook of the bend as soon as the road is
        // level with it, onto the top.
        .open(Side::Left, step - 2.0, step + 20.0)
        .open(Side::Left, BEND + 2.0, BEND + bend + 4.0)
        .open(Side::Right, end - 11.0, end);
    b.kit.road(&road, &track);
    // The race comes around a tight turn on the floor to get here. A board catches those who swing too
    // wide; on the inside of the turn it would only be in the way.
    b.kit.mouth(&road, &track, &[Side::Left]);
    let way = Way::both(Z::Drawers, WIDE);
    let marks = [step + 8.0, BEND, APEX, BEND + bend];
    let count = b.nav.along(&road, "dr", way, &marks);
    landing(b);
    tunnel(b);

    let n = &mut b.nav;
    // One comes north along the road and has to turn around in front of the desk. These places lie on the
    // widest curve that fits in there.
    n.node("dr_west", Vec3::new(128.0, 0.0, -117.0), Z::Floor);
    n.node("dr_turn", Vec3::new(143.0, 0.0, -137.0), Z::Floor);
    n.node("dr_foot", Vec3::new(CLIMB_X - 2.0, 0.0, -133.5), Z::Floor);
    n.chain(WIDE, &["dr_west", "dr_turn", "dr_foot", "dr0"]);
    b.floor_joints.push(("dr_west".into(), 48.0));
    b.floor_joints.push(("dr_foot".into(), 35.0));

    let y = DRESSER.max.y;
    n.node("top_nw", Vec3::new(198.0, y, -52.0), Z::DresserTop);
    // A ring around the cap that lies in the middle, in front of the audience along the wall. The
    // straight ways between these places miss the cap's brim and the start of the windy track.
    n.node("top_n", Vec3::new(212.0, y, -40.0), Z::DresserTop);
    n.node("top_w", Vec3::new(199.0, y, -14.0), Z::DresserTop);
    n.node("top_ne", Vec3::new(227.0, y, -37.0), Z::DresserTop);
    n.node("top_e", Vec3::new(228.0, y, -8.0), Z::DresserTop);
    n.node("top_se", Vec3::new(227.0, y, 8.0), Z::DresserTop);
    n.node("top_m", Vec3::new(214.0, y, 14.0), Z::DresserTop);
    n.node("top_s", Vec3::new(214.0, y, 33.0), Z::DresserTop);
    let last = format!("dr{}", count - 1);
    n.drive(&last, "top_nw", WIDE);
    n.drive(&last, "top_n", WIDE);
    n.chain(WIDE, &["top_n", "top_w", "top_m", "top_s"]);
    n.drive("top_nw", "top_w", WIDE);
    n.chain(PAST_CAP, &["top_n", "top_ne", "top_e", "top_se", "top_m"]);

    // The crook of the bend and the clothes below are places of their own.
    n.node("stage", Vec3::new(174.0, STAGE + MORE, 15.0), Z::Drawers);
    n.node("step_n", Vec3::new(178.0, STEP, -46.0), Z::Drawers);
    n.node("step_m", Vec3::new(180.0, STEP, -26.0), Z::Drawers);
    n.node("step_s", Vec3::new(180.0, STEP, 36.0), Z::Drawers);
    n.chain(WIDE, &["step_n", "step_m", "step_s"]);
    for (s, place) in [(step + 8.0, "step_n"), (APEX, "stage")] {
        let on_road = n.closest("dr", road.at(s).pos);
        n.drive(&on_road, place, WIDE);
    }
}

/// The clothes in the crook of the bend: the block between the way up and the way back, whose south
/// side is round, and the space around it in which nothing may lift the road or hold it from below.
fn crook() -> (Span, Span) {
    let bend = climb().at(BEND).pos.z;
    let middle = CLIMB_X + TURN;
    let (x0, x1) = (middle - CROOK, middle + CROOK);
    let clothes = span(x0, STAGE, bend - 8.0, x1, STAGE + MORE, bend);
    let free = span(
        x0 - 0.2,
        STAGE - 8.0,
        bend - 9.0,
        x1 + 0.2,
        DRESSER.max.y,
        bend + CROOK + 0.2,
    );
    (clothes, free)
}

/// West edge of the space behind a drawer's front.
fn behind_front(pull: f32) -> f32 {
    FACE - pull + FRONT
}

fn furniture(b: &mut Builder) {
    // The tunnel needs a hole in both side walls of both bottom drawers.
    let half = TUNNEL_W / 2.0 + CARD + 0.2;
    let cuts = [true, false]
        .into_iter()
        .flat_map(|left| {
            (0..DRESSER_COLUMNS).map(move |column| DrawerCut {
                row: 0,
                column,
                left,
                from: TUNNEL_X - half - behind_front(DRAWER_PULL[0][column]),
                width: 2.0 * half,
            })
        })
        .collect();
    let spec = DresserSpec {
        size: DRESSER.size(),
        facing: Facing::West,
        rows: DRESSER_ROWS,
        columns: DRESSER_COLUMNS,
        pulls: DRAWER_PULL.into_iter().flatten().collect(),
        cuts,
    };
    let piece = dresser(&spec, b.kit.detail);
    b.kit
        .place(piece, Transform::from_translation(DRESSER.base()));
}

/// Shirts, folded and piled up to the rims of the open drawers.
fn clothes(b: &mut Builder) {
    let roof = TUNNEL_Y + TUNNEL_H + CARD + 0.1;
    let half = TUNNEL_W / 2.0 + CARD + 0.1;
    for (column, (z0, z1), seed) in [(0, NORTH_COLUMN, 3), (1, SOUTH_COLUMN, 8)] {
        // Two piles beside the tunnel, and a layer over both that hides the rims.
        let x = behind_front(DRAWER_PULL[0][column]) + 1.3;
        for s in [
            span(x, LOW_FLOOR, z0, TUNNEL_X - half, roof, z1),
            span(TUNNEL_X + half, LOW_FLOOR, z0, FACE - 0.1, roof, z1),
        ] {
            b.kit.blocker(s, G::Fabric);
        }
        let over = span(x - 2.8, roof, z0 - 1.6, FACE - 0.1, STEP, z1 + 1.6);
        b.kit.shirts_over_rims(over, TUCK, seed);
        let more = span(ROAD_EAST, STEP, z0 - 1.0, FACE - 0.1, STEP + MORE, z1 + 1.0);
        b.kit.shirts(more, seed + 90);
    }
    // A sleeve lies across the gap between the two bottom drawers.
    let x = behind_front(DRAWER_PULL[0][1]);
    let gap = span(
        x,
        STEP - 1.6,
        NORTH_COLUMN.1 + 1.0,
        FACE - 0.1,
        STEP + MORE,
        SOUTH_COLUMN.0 - 1.0,
    );
    b.kit.shirts(gap, 13);
    let (z0, z1) = SOUTH_COLUMN;
    let x = behind_front(DRAWER_PULL[2][1]) + 1.3;
    let low = span(x, HIGH_FLOOR, z0, FACE - 0.1, STAGE - 2.6, z1);
    b.kit.blocker(low, G::Fabric);
    let over = span(x - 2.8, STAGE - 2.6, z0 - 1.6, FACE - 0.1, STAGE, z1 + 1.6);
    b.kit.shirts_over_rims(over, TUCK, 17);
    // The stage lies between the way up and the way back and fills the crook of the bend. It must
    // end where the road's edge begins: a track is lifted wherever something lies below its edge, and
    // the way up is still 4 units lower than the stage where its clothes begin.
    let (towel, _) = crook();
    let shirts = span(
        x - 2.8,
        STAGE,
        z0 - 1.0,
        ROAD_WEST + 0.6,
        STAGE + MORE,
        towel.min.z,
    );
    b.kit.shirts(shirts, 23);
    b.kit.towel(towel, 29);
}

/// Where the road ends beside the top: a plate with rails on the two open sides.
fn landing(b: &mut Builder) {
    let y = DRESSER.max.y;
    let orange = Surface::new(SurfaceKind::TrackPlastic);
    let z = (-61.0, -36.5);
    let x = (CLIMB_X + 2.0 * TURN - 6.0, DRESSER.min.x + 0.6);
    let plate = span(x.0, y - 0.9, z.0, x.1, y + 0.02, z.1);
    b.kit.deck("landing", plate, orange, G::PlasticTrack);
    // Closes the slit between the last bit of road and the top.
    let lip = span(ROAD_WEST + 12.1, y - 0.9, z.1, x.1, y + 0.02, z.1 + 11.0);
    b.kit.deck("landing", lip, orange, G::PlasticTrack);
    // Along the open edges, and on over the dresser to both sides of the windy track: whoever comes up here at
    // speed has to turn into it right away.
    let top = y + 2.0;
    let mouth = (WINDY_X - 8.6, WINDY_X + 8.6);
    let west = span(x.0 - 0.7, y - 0.9, z.0, x.0, top, z.1);
    let north = span(x.0 - 0.7, y - 0.9, z.0 - 0.7, x.1, top, z.0);
    let left = span(x.1, y, z.0 - 0.7, mouth.0, top, z.0);
    let right = span(mouth.1, y, z.0 - 0.7, DRESSER.max.x - 2.0, top, z.0);
    for rail in [west, north, left, right] {
        b.kit.deck("landing_rail", rail, orange, G::PlasticTrack);
    }
}

/// Up a cardboard ramp in the south, through both drawers, out in the north.
fn tunnel(b: &mut Builder) {
    let sheet = Road::cardboard("tunnel_ramp", 12.6);
    let up = Draft::new(Vec3::new(TUNNEL_X, 0.05, 108.0), NORTH)
        .go(6.0, 0.0)
        .go(32.0, LOW_FLOOR - 0.05)
        .go(14.0, 0.0)
        .finish();
    b.kit.road(&up, &sheet);
    let down = Draft::new(Vec3::new(TUNNEL_X, LOW_FLOOR, -59.3), NORTH)
        .go(15.0, 0.0)
        .go(30.0, 0.05 - LOW_FLOOR)
        .go(6.0, 0.0)
        .finish();
    b.kit.road(&down, &sheet);
    let (z0, z1) = (NORTH_COLUMN.0 - 5.5, SOUTH_COLUMN.1 + 5.5);
    let spec = TunnelSpec {
        width: TUNNEL_W,
        height: TUNNEL_H,
        length: z1 - z0,
        thickness: CARD,
    };
    let at = Transform::from_xyz(TUNNEL_X, LOW_FLOOR, (z0 + z1) / 2.0);
    b.kit.place(cardboard_tunnel(&spec, 7, b.kit.detail), at);

    let y = TUNNEL_Y;
    let n = &mut b.nav;
    // Well in front of the sheets, so that nobody comes to their ends at an angle, and with
    // enough places on the ramps to keep everybody in the middle.
    n.node("tu_s", Vec3::new(TUNNEL_X, 0.0, 126.0), Z::Floor);
    n.node("tu_s0", up.at(3.0).pos, Z::Drawers);
    n.node("tu_s1", up.at(22.0).pos, Z::Drawers);
    n.node("tu_1", Vec3::new(TUNNEL_X, y, 52.0), Z::Drawers);
    n.node("tu_2", Vec3::new(TUNNEL_X, y, 18.0), Z::Drawers);
    n.node("tu_3", Vec3::new(TUNNEL_X, y, -18.0), Z::Drawers);
    n.node("tu_4", Vec3::new(TUNNEL_X, y, -54.0), Z::Drawers);
    n.node("tu_n1", down.at(30.0).pos, Z::Drawers);
    n.node("tu_n0", down.at(48.0).pos, Z::Drawers);
    n.node("tu_n", Vec3::new(TUNNEL_X, 0.0, -126.0), Z::Floor);
    let way = [
        "tu_s", "tu_s0", "tu_s1", "tu_1", "tu_2", "tu_3", "tu_4", "tu_n1", "tu_n0", "tu_n",
    ];
    n.chain(WIDE, &way);
    b.floor_joints.push(("tu_s".into(), 56.0));
    b.floor_joints.push(("tu_n".into(), 56.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clothes once lifted the last bit of the climb by four units and left a slit in the crook of the
    /// bend: every car fell out of the top drawer there. A track is lifted wherever something solid is
    /// below its edge, so nothing may be.
    #[test]
    fn the_way_up_lies_as_planned_and_meets_the_clothes() {
        let mut b = Builder::new(Detail::SolidsOnly);
        build(&mut b);
        let plan = climb();
        let find = |l: &&super::super::kit::Lane| l.name == "drawer_road";
        let road = b.kit.lanes.iter().find(find).map(|l| l.route.clone());
        let road = road.expect("the road out of the drawers");
        let lifted = plan.fine.iter().zip(&road.fine).map(|(planned, built)| {
            let by = (built.pos.y - planned.pos.y).abs();
            (by, planned.pos)
        });
        let (by, at) = lifted.max_by(|a, b| a.0.total_cmp(&b.0)).expect("a road");
        assert!(by < 0.15, "lifted by {by:.2} at {at:.1}");
        let world = b.kit.world();
        let ground = |p: Vec3| world.ground(p.x, p.z, p.y + 3.0).map_or(f32::MIN, |g| g.0);
        for step in 0..=30 {
            let at = road.at(BEND - 30.0 + step as f32 * 3.0);
            for side in [-2.5, 0.0, 2.5] {
                let p = at.pos + at.right() * side;
                let off = ground(p) - p.y;
                assert!(off.abs() < 0.3, "the ground is {off:.2} off at {p:.1}");
            }
        }
        // From the middle of the bend onto the clothes, level and without a slit.
        let (from, to) = (road.at(APEX).pos, Vec3::new(174.0, STAGE + MORE, 15.0));
        for step in 0..=70 {
            let p = from.lerp(to, step as f32 / 70.0);
            let off = ground(p) - p.y;
            assert!(off.abs() < 0.3, "the ground is {off:.2} off at {p:.1}");
        }
    }
}
