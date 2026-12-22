//! The north-west corner: an orange track winds up from the floor past the bed and the nightstand
//! to the bookshelf. One turn and a half, clockwise as seen from above.

use super::Builder;
use super::kit::{DECK, Road, Side};
use super::nav::{WIDE, Way};
use super::route::{Draft, Route, SOUTH, WEST};
use crate::plan::*;
use asset_gen::prelude::*;
use asset_gen::toys::track::End;
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;
use core_sim::surface::GroundSurface as G;

/// Radius of the lane's middle, and the axis it winds around.
pub const RADIUS: f32 = 38.0;
pub const AXIS: Vec3 = Vec3::new(-143.0, 0.0, -153.0);
/// Flat piece on the floor before the climb.
const LEAD: f32 = 10.0;
/// Height of the road on the floor, after one turn, and where it ends beside the bookshelf.
const BOTTOM: f32 = DECK + 0.02;
const AFTER_ONE: f32 = 43.0;
const TOP: f32 = 75.06;
const LEAN: f32 = 9.0;
/// Degrees between which the track does not lean, because side roads leave it there on a tangent.
const FLAT: (f32, f32) = (250.0, 420.0);
/// Way after a fork until a side road is clear of the helix.
const PARTING: f32 = 31.0;
/// Where the side road meets the bed, south of the pillows, the curve before that, and how far the road
/// lies on the quilt.
const BED_LANE: f32 = -34.0;
const BED_CURVE: f32 = 23.0;
const ON_BED: f32 = 9.0;

const TURN: f32 = std::f32::consts::TAU * RADIUS;
/// Climb per unit of way in the first turn and in the half turn after it.
const FIRST: f32 = (AFTER_ONE - BOTTOM) / TURN;
const SECOND: f32 = (TOP - AFTER_ONE) / (TURN / 2.0);

pub fn route() -> Route {
    let degrees = TURN / 360.0;
    let (lean_ends, lean_again) = FLAT;
    let leg = |draft: Draft, turn: f32, climb: f32, lean: f32| {
        draft.right(RADIUS, turn, climb * turn * degrees, lean)
    };
    let mut draft =
        Draft::new(Vec3::new(AXIS.x + LEAD, BOTTOM, AXIS.z + RADIUS), WEST).go(LEAD, 0.0);
    draft = leg(draft, lean_ends, FIRST, LEAN);
    draft = leg(draft, 360.0 - lean_ends, FIRST, 0.0);
    draft = leg(draft, lean_again - 360.0, SECOND, 0.0);
    draft = leg(draft, 540.0 - lean_again, SECOND, LEAN);
    draft.go(24.0, 0.0).finish()
}

pub fn build(b: &mut Builder) {
    let main = route();
    // Cars come from the east onto the first turn and pass below the second one. In the north they
    // pass below both, on their way to the bookshelf.
    let (start, entrance, nook) = (AXIS.x + LEAD, AXIS.z + RADIUS, -193.0);
    let lane = |x0: f32, z: f32| span(x0, -1.0, z - 7.0, RUG.min.x + 12.0, TOP, z + 7.0);
    b.kit.keep_free.push(lane(start, entrance));
    b.kit.keep_free.push(lane(start, nook));
    // Where the two side roads leave on a tangent: at the east after three quarters of a turn, at
    // the south after a full one.
    let east = LEAD + TURN * 0.75;
    let south = LEAD + TURN;
    let road = Road::track("helix")
        .ends(End::Apron, End::Open)
        .open(Side::Left, east - 1.0, east + 31.0)
        .open(Side::Left, south - 1.0, south + 33.0);
    b.kit.road(&main, &road);
    let way = Way::both(Z::Track, WIDE);
    let count = b.nav.along(&main, "hx", way, &[east - 6.0, south - 6.0]);

    // To the bed: straight on to the south, then over its edge.
    // As long as two lanes lie in each other they must climb alike.
    let from = Vec3::new(AXIS.x + RADIUS, main.at(east).pos.y, AXIS.z);
    let end = from.x - BED_CURVE - ON_BED;
    let arrival = span(end, 0.0, BED_LANE - 5.0, BED.max.x, 62.0, BED_LANE + 5.0);
    let quilt = b.kit.world().highest(arrival).unwrap_or(BED.max.y);
    let rest = quilt + DECK - from.y - PARTING * FIRST;
    let straight = BED_LANE - BED_CURVE - AXIS.z - PARTING;
    let share = straight / (straight + BED_CURVE * std::f32::consts::FRAC_PI_2);
    let bed = Draft::new(from, SOUTH)
        .go(PARTING, PARTING * FIRST)
        .go(straight, rest * share)
        .right(BED_CURVE, 90.0, rest * (1.0 - share), 8.0)
        .go(ON_BED, 0.0)
        .finish();
    let bed_road = Road::track("helix_to_bed")
        .ends(End::Open, End::Apron)
        .open(Side::Right, 0.0, 31.0);
    b.kit.road(&bed, &bed_road);
    let on_bed = b.nav.along(&bed, "hb", way, &[24.0]);

    // To the nightstand: straight on to the west.
    let from = Vec3::new(AXIS.x, main.at(south).pos.y, AXIS.z + RADIUS);
    let rise = NIGHTSTAND.max.y + DECK - from.y - PARTING * SECOND;
    let night = Draft::new(from, WEST)
        .go(PARTING, PARTING * SECOND)
        .go(56.0 - PARTING, rise)
        .finish();
    let night_road = Road::track("helix_to_nightstand")
        .ends(End::Open, End::Apron)
        .open(Side::Right, 0.0, 33.0)
        .open(Side::Left, 52.0, 56.0)
        .open(Side::Right, 52.0, 56.0)
        .clamped(NIGHTSTAND.max.x.abs() - AXIS.x.abs(), 2.4, true);
    b.kit.road(&night, &night_road);
    let on_night = b.nav.along(&night, "hn", way, &[24.0]);

    joints(b, &main, count, on_bed, on_night);
    landing(b);
}

/// Links between the three roads, the floor, the bed and the nightstand.
fn joints(b: &mut Builder, main: &Route, count: usize, on_bed: usize, on_night: usize) {
    let n = &mut b.nav;
    n.node("hx_foot", Vec3::new(-122.0, 0.0, -115.0), Z::Floor);
    n.drive("hx_foot", "hx0", WIDE);
    b.floor_joints.push(("hx_foot".into(), 52.0));
    // The last nodes of the helix before the forks lead into the side roads and back.
    let fork = |turns: f32| main.at(LEAD + TURN * turns - 6.0).pos;
    let (east, south) = (n.closest("hx", fork(0.75)), n.closest("hx", fork(1.0)));
    n.drive(&east, "hb1", WIDE);
    n.drive(&south, "hn1", WIDE);
    n.drive(&format!("hb{}", on_bed - 1), "bed_ne", WIDE);
    n.drive(&format!("hn{}", on_night - 1), "night", WIDE);
    n.node("shelf_w", Vec3::new(-104.0, 75.0, -191.0), Z::Bookshelf);
    n.drive(&format!("hx{}", count - 1), "shelf_w", WIDE);
    // The middle of the winding track is a quiet yard.
    n.node("yard", AXIS.with_y(0.0), Z::Floor);
    b.floor_joints.push(("yard".into(), 62.0));
}

/// Wide plate between the helix and the shelf, where the ways to the desk and to the perch part.
fn landing(b: &mut Builder) {
    let orange = Surface::new(SurfaceKind::TrackPlastic);
    let z = (-206.5, -180.5);
    let x = (AXIS.x + 22.0, BOOKSHELF.min.x + 0.5);
    b.kit.deck(
        "landing",
        span(x.0, TOP - 1.1, z.0, x.1, TOP - 0.04, z.1),
        orange,
        G::PlasticTrack,
    );
    for (z0, z1) in [(z.0 - 0.7, z.0), (z.1, z.1 + 0.7)] {
        let rail = span(x.0, TOP - 1.1, z0, x.1, TOP + 1.5, z1);
        b.kit.deck("landing_rail", rail, orange, G::PlasticTrack);
    }
    let back = span(x.0 - 0.7, TOP - 1.1, z.0, x.0, TOP + 1.5, -198.0);
    b.kit.deck("landing_rail", back, orange, G::PlasticTrack);
    // Both stand outside the turns below.
    let tower = Surface::tinted(SurfaceKind::ColorPlastic, [46, 158, 164]);
    for (x, z) in [(x.0 + 3.0, -204.0), (x.1 - 2.5, -183.0)] {
        let half = Vec3::new(0.7, (TOP - 1.1) / 2.0, 0.7);
        let middle = Vec3::new(x, half.y, z);
        b.kit.deck(
            "track_post",
            Span::new(middle - half, middle + half),
            tower,
            G::HardPlastic,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helix_ends_in_front_of_the_shelf() {
        let r = route();
        let end = r.last();
        assert!((end.y - TOP).abs() < 0.05, "{end}");
        assert!(
            (end - Vec3::new(-119.0, TOP, -191.0)).length() < 0.5,
            "{end}"
        );
    }
}
