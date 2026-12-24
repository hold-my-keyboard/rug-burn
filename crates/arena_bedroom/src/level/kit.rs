//! What the level itself is made of: roads along a [`Route`], decks (axis aligned boards) and
//! invisible blockers. Furniture and toys come as finished pieces from `asset_gen`.
//!
//! Every shape gives the eye and the physics the same surface, so what a car drives on is what the
//! picture shows. Solids are the same with or without [`Detail::Full`].

use super::data::VolumeDef;
use super::route::{Route, Station};
use super::world::StaticWorld;
use crate::plan::Span;
use asset_gen::prelude::*;
use asset_gen::sweep::bend;
use asset_gen::toys::track::{self, Clamp, End, Feature, FeatureKind, Style, Waypoint};
use asset_gen::toys::{books, cardboard, stationery};
use bevy::prelude::*;
use core_sim::arena::{Volume, VolumeEffect};
use core_sim::surface::GroundSurface;

/// Collects the static pieces of the room.
#[derive(Default)]
pub struct Kit {
    pub piece: Piece,
    pub detail: Detail,
    /// Every road built so far, to check that nothing stands in it.
    pub lanes: Vec<Lane>,
    /// Boosters of the tracks.
    pub volumes: Vec<VolumeDef>,
    /// Ground that the towers of the tracks leave free, because cars need it.
    pub keep_free: Vec<Span>,
    /// Everything solid so far, for posts that look for the ground.
    world: StaticWorld,
}

/// A road as the wheels know it.
#[derive(Clone, Debug)]
pub struct Lane {
    pub name: &'static str,
    pub route: Route,
    pub half: f32,
}

impl Lane {
    /// Its middle, for the steering help.
    pub fn middle(&self) -> core_sim::lanes::Lane {
        let length = self.route.length();
        let count = (length / MIDDLE_STEP).ceil().max(1.0) as usize;
        core_sim::lanes::Lane {
            name: self.name,
            points: (0..=count)
                .map(|i| self.route.at(length * i as f32 / count as f32).pos)
                .collect(),
            half: self.half,
        }
    }
}

/// How far a track's driving surface lies above whatever the track lies on.
pub const DECK: f32 = track::DECK;
/// Half the length of a booster pad.
const PAD: f32 = track::BOOSTER_LENGTH / 2.0;

/// The two sides of a road, as the driver sees them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl From<Side> for track::Side {
    fn from(side: Side) -> Self {
        match side {
            Side::Left => Self::Left,
            Side::Right => Self::Right,
        }
    }
}

/// Makes the straight thing that is bent into a road, from its width, thickness and length.
type Maker = fn(Vec3, Detail) -> Piece;

/// What a road is made of.
#[derive(Clone, Debug)]
enum Make {
    /// Orange stunt track with rails, towers and clamps.
    Track {
        ends: [End; 2],
        clamps: Vec<(f32, f32, bool)>,
        boosters: Vec<(f32, f32)>,
        /// Stretches without a guard rail: side, from, to.
        open: Vec<(Side, f32, f32)>,
        towers: bool,
    },
    /// One long thing that gives way a little where it leans on an edge.
    Bent(Maker),
}

/// How a road along a route is built.
#[derive(Clone, Debug)]
pub struct Road {
    pub name: &'static str,
    /// Drivable width, without rails.
    pub width: f32,
    pub thickness: f32,
    pub ground: GroundSurface,
    /// How a track opens toward an end that cars drive onto: this much wider at the very end, and back to
    /// its own width after this much way.
    opening: (f32, f32),
    make: Make,
    /// Filled down to this height for the physics; whatever stands below hides the emptiness.
    base: Option<f32>,
}

impl Road {
    /// Orange stunt track with rails on both sides. Its route runs [`DECK`] above what it lies on.
    pub fn track(name: &'static str) -> Self {
        Self {
            name,
            width: track::DEFAULT_LANE,
            thickness: DECK,
            ground: GroundSurface::PlasticTrack,
            opening: OPENING,
            make: Make::Track {
                ends: [End::Open; 2],
                clamps: Vec::new(),
                boosters: Vec::new(),
                open: Vec::new(),
                towers: true,
            },
            base: None,
        }
    }

    /// A wooden ruler.
    pub fn ruler(name: &'static str, width: f32) -> Self {
        Self {
            name,
            width,
            thickness: 1.2,
            ground: GroundSurface::Hardwood,
            opening: OPENING,
            make: Make::Bent(|size, detail| stationery::ruler(size, detail).piece),
            base: None,
        }
    }

    /// A thin steel ruler. It bridges gaps without a step at its ends.
    pub fn steel(name: &'static str, width: f32) -> Self {
        Self {
            thickness: 0.3,
            ground: GroundSurface::Metal,
            make: Make::Bent(|size, detail| {
                let mut piece = stationery::ruler(size, detail).piece;
                for part in &mut piece.parts {
                    if part.surface.kind == SurfaceKind::PineRaw {
                        part.surface = SurfaceKind::BrushedSteel.into();
                    }
                }
                piece
            }),
            ..Self::ruler(name, width)
        }
    }

    /// A paper notebook that sags over an edge.
    pub fn notebook(name: &'static str, width: f32) -> Self {
        Self {
            thickness: 1.0,
            ground: GroundSurface::Paper,
            make: Make::Bent(|size, detail| {
                let seed = (size.x + size.z) as u32;
                books::notebook(size, seed, detail).piece
            }),
            ..Self::ruler(name, width)
        }
    }

    /// A sheet of corrugated cardboard.
    pub fn cardboard(name: &'static str, width: f32) -> Self {
        Self {
            thickness: 0.9,
            ground: GroundSurface::Cardboard,
            make: Make::Bent(|size, detail| {
                let seed = (size.z * 8.0) as u32;
                cardboard::cardboard_sheet(size, seed, detail).piece
            }),
            ..Self::ruler(name, width)
        }
    }

    /// No rail on one side between two distances: another road joins, or cars may fall off.
    pub fn open(mut self, side: Side, from: f32, to: f32) -> Self {
        if let Make::Track { open, .. } = &mut self.make {
            open.push((side, from, to));
        }
        self
    }

    /// Another width than usual.
    pub fn wide(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A longer or wider funnel than usual where cars drive onto it: how much wider, over how much way.
    pub fn opens(mut self, wider: f32, within: f32) -> Self {
        self.opening = (wider, within);
        self
    }

    /// How the two ends of a track are finished.
    pub fn ends(mut self, start: End, end: End) -> Self {
        if let Make::Track { ends, .. } = &mut self.make {
            *ends = [start, end];
        }
        self
    }

    /// Screws a track to the edge of a board: where, how thick the board is, and whether the board
    /// begins there (`ahead`) or ends.
    pub fn clamped(mut self, at: f32, board: f32, ahead: bool) -> Self {
        if let Make::Track { clamps, .. } = &mut self.make {
            clamps.push((at, board, ahead));
        }
        self
    }

    /// A pad around this distance that pushes cars on to at least this speed.
    pub fn booster(mut self, at: f32, speed: f32) -> Self {
        if let Make::Track { boosters, .. } = &mut self.make {
            boosters.push((at, speed));
        }
        self
    }

    /// Drivable width at a distance from the start of a road of this length. Tracks open toward an end that
    /// cars drive onto.
    fn width_at(&self, at: f32, length: f32) -> f32 {
        let Make::Track { ends, .. } = &self.make else {
            return self.width;
        };
        let (wider, within) = self.opening;
        let open = |end: End, far: f32| {
            let near = (1.0 - far / within).clamp(0.0, 1.0);
            if end == End::Apron {
                near * near * (3.0 - 2.0 * near)
            } else {
                0.0
            }
        };
        self.width + wider * open(ends[0], at).max(open(ends[1], length - at))
    }

    /// Closed below, down to this height: nobody gets stuck under the low end of a ramp.
    pub fn filled_to(mut self, base: f32) -> Self {
        self.base = Some(base);
        self
    }
}

/// The boards of a road's mouth: thickness, height and length, and the angle by which they open.
const MOUTH: Vec3 = Vec3::new(0.8, 2.2, 8.0);
const FLARE: f32 = 0.6;
/// A track opens like a funnel where cars drive onto it: this much wider at its very end, and back to its
/// own width after this much way.
const OPENING: (f32, f32) = (5.0, 15.0);
/// Distance between two points of a lane's middle, for the steering help.
const MIDDLE_STEP: f32 = 3.0;
/// How far behind the edge of a filled road the cardboard stands that closes the space below. Books and
/// boxes under the road reach a little further out and stay in sight.
const SKIRT: f32 = 1.4;
/// Lower than this a wall is not worth building, and it would come through the road.
const LOW: f32 = 0.3;

/// Walls of cardboard from the underside of a filled road down to its base, around all of it, so that
/// everybody sees why there is no way through below it.
fn skirt(route: &Route, road: &Road, base: f32) -> MeshData {
    let half = road.width / 2.0 - SKIRT;
    let mut mesh = MeshData::default();
    let top =
        |s: &Station, side: f32| s.pos + s.right() * side * half - s.up * road.thickness / 2.0;
    // From `a` on the left to `b` on the right, as one sees the wall from outside.
    let mut wall = |a: Vec3, b: Vec3, along: f32| {
        // On a ramp it begins where the road is high enough.
        let low = base + LOW;
        let cut = |p: Vec3, other: Vec3| {
            if p.y < low && other.y > low {
                p.lerp(other, (low - p.y) / (other.y - p.y))
            } else {
                p
            }
        };
        let (a, b) = (cut(a, b), cut(b, a));
        let wide = a.with_y(0.0).distance(b.with_y(0.0));
        if a.y.min(b.y) < low - 1e-3 || wide < 0.05 {
            return;
        }
        let corners = [a.with_y(base), b.with_y(base), b, a];
        let uvs = [
            Vec2::new(along, base),
            Vec2::new(along + wide, base),
            Vec2::new(along + wide, b.y),
            Vec2::new(along, a.y),
        ];
        mesh.quad(corners, uvs);
    };
    for pair in route.stations.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        wall(top(from, 1.0), top(to, 1.0), from.s);
        wall(top(to, -1.0), top(from, -1.0), -to.s);
    }
    if let (Some(first), Some(last)) = (route.stations.first(), route.stations.last()) {
        wall(top(first, -1.0), top(first, 1.0), 0.0);
        wall(top(last, 1.0), top(last, -1.0), 0.0);
    }
    mesh
}

impl Kit {
    pub fn new(detail: Detail) -> Self {
        Self {
            detail,
            ..Self::default()
        }
    }

    /// Everything solid that was built so far.
    pub fn world(&mut self) -> &StaticWorld {
        self.world.catch_up(&self.piece.solids);
        &self.world
    }

    pub fn into_parts(mut self) -> (Piece, StaticWorld) {
        self.world.catch_up(&self.piece.solids);
        (self.piece, self.world)
    }

    /// A board with rounded edges for the eye and a plain box for the physics.
    pub fn deck(
        &mut self,
        name: &'static str,
        s: Span,
        look: impl Into<Surface>,
        ground: GroundSurface,
    ) {
        self.piece
            .add_board(self.detail, name, s.center(), s.size() / 2.0, look, ground);
    }

    /// A box that only the physics knows: invisible walls and gaps closed for good.
    pub fn blocker(&mut self, s: Span, ground: GroundSurface) {
        self.piece.add_box(s.center(), s.size() / 2.0, ground);
    }

    /// Seen but not felt.
    pub fn show(&mut self, name: &'static str, mesh: MeshData, look: impl Into<Surface>) {
        if self.detail.visuals() {
            self.piece.add_part(name, mesh, look, Transform::IDENTITY);
        }
    }

    /// Adds a finished piece, looks and solids.
    pub fn place(&mut self, piece: Piece, at: Transform) {
        self.piece.place(piece, at);
    }

    /// Adds a finished piece that nobody can touch.
    pub fn decorate(&mut self, mut piece: Piece, at: Transform) {
        piece.solids.clear();
        self.piece.place(piece, at);
    }

    /// The smallest solid around some points. Only for the physics.
    pub fn hull(&mut self, points: Vec<Vec3>, ground: GroundSurface) {
        self.piece.solids.push(Solid {
            shape: SolidShape::Hull { points },
            transform: Transform::IDENTITY,
            ground,
        });
    }

    /// A road along a route.
    pub fn road(&mut self, route: &Route, road: &Road) {
        let mut lane = Lane {
            name: road.name,
            route: route.clone(),
            half: road.width / 2.0,
        };
        match &road.make {
            Make::Track {
                ends,
                clamps,
                boosters,
                open,
                towers,
            } => {
                let points: Vec<Waypoint> = route
                    .fine
                    .iter()
                    .map(|s| Waypoint {
                        pos: s.pos,
                        forward: s.along,
                        up: s.up,
                        width: road.width_at(s.s, route.length()),
                    })
                    .collect();
                let mut run = track::Route::from_waypoints(&points).with_ends(ends[0], ends[1]);
                for &(side, from, to) in open {
                    run = run.open_rail(0, side.into(), route.driven(from), route.driven(to));
                }
                for &(at, speed) in boosters {
                    let middle = route.driven(at);
                    run.runs[0].features.push(Feature {
                        kind: FeatureKind::Booster { speed },
                        s0: middle - PAD,
                        s1: middle + PAD,
                    });
                }
                let style = Style {
                    towers: *towers,
                    clamps: clamps
                        .iter()
                        .map(|&(at, thickness, table_ahead)| Clamp {
                            run: 0,
                            s: route.driven(at),
                            thickness,
                            table_ahead,
                        })
                        .collect(),
                    ..Style::default()
                };
                let built = self.track(run, &style);
                lane.route = route.at_heights(|s| built.at(s).pos.y);
            }
            Make::Bent(make) => self.bent(route, road, *make),
        }
        self.lanes.push(lane);
    }

    /// What lies beside a road and makes it wider. The road itself stays the lane: nobody is led along this.
    pub fn verge(&mut self, route: &Route, road: &Road) {
        if let Make::Bent(make) = &road.make {
            self.bent(route, road, *make);
        }
    }

    /// Boards on the ground in front of a track, flared like the mouth of a funnel, for a track that one has
    /// to hit at speed. Their inner ends stand where the rails begin.
    pub fn mouth(&mut self, route: &Route, road: &Road, sides: &[Side]) {
        let start = route.at(0.0);
        let (ahead, right) = (
            start.along.with_y(0.0).normalize_or(Vec3::NEG_Z),
            start.right(),
        );
        let half = MOUTH / 2.0;
        for side in sides {
            let side = if *side == Side::Left { -1.0 } else { 1.0 };
            let edge = road.width_at(0.0, route.length()) / 2.0;
            let rail = start.pos - Vec3::Y * DECK + right * side * (edge + half.x);
            let out = right * side * FLARE.sin() - ahead * FLARE.cos();
            let mut board = Piece::default();
            board.add_board(
                self.detail,
                "mouth",
                Vec3::Y * half.y,
                half,
                SurfaceKind::TrackPlastic,
                GroundSurface::PlasticTrack,
            );
            let at = Transform::from_translation(rail + out * half.z).looking_to(out, Vec3::Y);
            self.piece.place(board, at);
        }
    }

    /// Builds a track and returns its run. It lies a little higher than planned where it would
    /// sink into the ground.
    fn track(&mut self, run: track::Route, style: &Style) -> track::Run {
        self.world.catch_up(&self.piece.solids);
        let world = &self.world;
        let taken = |p: Vec3| self.keep_free.iter().any(|s| s.contains(p));
        // Posts stand on furniture and floor, never on another road or in the way of the cars.
        let below = |p: Vec3| {
            if taken(p) {
                return None;
            }
            world
                .ground(p.x, p.z, p.y + 2.5)
                .filter(|(_, g)| *g != GroundSurface::PlasticTrack)
                .map(|(y, _)| y)
        };
        let mut run = run.resting_on(&below);
        let made = track::build(&run, style, &below, self.detail);
        self.piece.place(made.piece, Transform::IDENTITY);
        for pad in made.boosters {
            self.volumes.push(VolumeDef {
                name: "booster",
                transform: pad.transform,
                volume: Volume {
                    half: pad.half,
                    effect: VolumeEffect::Booster { speed: pad.speed },
                },
            });
        }
        run.runs.swap_remove(0)
    }

    fn bent(&mut self, route: &Route, road: &Road, make: Maker) {
        let half = road.width / 2.0;
        let bottom = |p: Vec3, up: Vec3| match road.base {
            Some(y) => p.with_y(y.min(p.y - 0.2)),
            None => p - up * road.thickness,
        };
        for pair in route.stations.windows(2) {
            // A hair of overlap, so that no wheel finds the joint.
            let (a, b) = (pair[0], pair[1]);
            let (pa, pb) = (a.pos - a.along * 0.03, b.pos + b.along * 0.03);
            let mut points = Vec::with_capacity(8);
            for (p, s) in [(pa, a), (pb, b)] {
                for side in [-half, half] {
                    let top = p + s.right() * side;
                    points.extend([top, bottom(top, s.up)]);
                }
            }
            self.hull(points, road.ground);
        }
        if !self.detail.visuals() {
            return;
        }
        if let Some(base) = road.base {
            self.show("skirt", skirt(route, road, base), SurfaceKind::Cardboard);
        }
        let length = route.driven(route.length());
        let straight = make(Vec3::new(road.width, road.thickness, length), self.detail);
        let line = |s: f32| route.driven_at(s).section();
        for part in straight.parts {
            let flat = part.mesh.transformed(part.transform);
            let mesh = bend(&flat, length, road.thickness, &line);
            self.show(part.name, mesh, part.surface);
        }
    }
}

/// A sudden step in a road that a low car notices, and what may stick out where two roads join in a
/// wedge. The height that must stay free over a road.
const LIP: f32 = 0.18;
const WEDGE: f32 = 0.8;
const HEADROOM: f32 = 6.2;
/// Distance between two samples along a road.
const PACE: f32 = 1.0;

impl Lane {
    /// Places where something sticks out of this road or hangs too low over it, at most one line
    /// for each kind. `give` says how much the ground may differ from the plan (cloth).
    pub fn faults(&self, world: &StaticWorld, give: impl Fn(Vec3) -> f32) -> Vec<String> {
        let (mut lip, mut low) = ((0.0, Vec3::ZERO), None);
        for side in [-1.0, 0.0, 1.0] {
            // The first step onto the road is somebody else's: it may join another one there.
            let mut before = None;
            for i in 0..=(self.route.length() / PACE) as usize {
                let here = self.route.at(i as f32 * PACE);
                let p = here.pos + here.right() * side * (self.half - 1.3);
                if give(p) > 3.0 {
                    continue;
                }
                let over = world.ground(p.x, p.z, p.y + 3.0).map_or(0.0, |g| g.0 - p.y);
                let bad = over - before.unwrap_or(over) > LIP || over > WEDGE;
                if bad && over > lip.0 {
                    lip = (over, p);
                }
                before = Some(over);
                let start = p + Vec3::Y * (over.max(0.0) + 0.5);
                if world.cast(start, Vec3::Y, HEADROOM).is_some() {
                    low = Some(p);
                }
            }
        }
        let mut out = Vec::new();
        if lip.0 > 0.0 {
            out.push(format!(
                "{}: something sticks out by {:.2} at {:.1}",
                self.name, lip.0, lip.1
            ));
        }
        if let Some(p) = low {
            out.push(format!("{}: not enough headroom at {p:.1}", self.name));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::route::{Draft, NORTH};
    use super::*;

    /// The space below a filled road is closed for cars, so there have to be walls to be seen: along both
    /// sides and at the high end, each facing whoever stands in front of it.
    #[test]
    fn a_filled_road_shows_its_walls() {
        let route = Draft::new(Vec3::new(0.0, 0.05, 0.0), NORTH)
            .go(4.0, 0.0)
            .go(20.0, 8.0)
            .go(6.0, 0.0)
            .finish();
        let road = Road::cardboard("ramp", 12.0).filled_to(0.0);
        let mesh = skirt(&route, &road, 0.0);
        let seen_from = |side: Vec3| mesh.normals.iter().filter(|n| n.dot(side) > 0.9).count();
        assert!(seen_from(Vec3::X) >= 4 && seen_from(Vec3::NEG_X) >= 4);
        assert_eq!(seen_from(Vec3::NEG_Z), 4, "the end wall");
        assert_eq!(seen_from(Vec3::Z), 0, "the road begins on the floor");
        for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
            // The road's middle line is `x = 0`, the end wall is 30 units north.
            let outward = if n.x.abs() > 0.5 {
                p.x * n.x
            } else {
                -p.z - 29.9
            };
            assert!(outward > 0.0, "{p} looks to {n}");
            assert!((0.0..8.0).contains(&p.y), "{p}");
        }
    }
}
