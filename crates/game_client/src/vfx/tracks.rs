//! What wheels leave on the ground: rubber, pressed pile, wet and oily trails, scratches of bare rims.

use super::cars::CarItem;
use super::palette::*;
use super::wheels;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::shells::{DriveKind, WheelSpec};
use render_rt::prelude::*;

/// A strip gets a new piece after this distance, or when it has turned this far (radians).
const PIECE: f32 = 5.0;
const BEND: f32 = 0.45;
/// A wheel that turns back on itself starts a new strip.
const TURN_BACK: f32 = 1.2;
/// Shorter than this there is nothing to see yet.
const SHORTEST: f32 = 0.15;
/// Movement in one frame below which the direction is only noise.
const STILL: f32 = 0.01;
/// A wheel that jumped further than this in one frame was put somewhere else.
const JUMP: f32 = 25.0;
/// Units over which a strip comes and goes.
const RUN_OUT: f32 = 1.6;
/// Weaker than this nothing can be seen any more, and the strip ends.
const FAINT: f32 = 0.02;
/// Half the length of the patch where a tyre touches the ground, in wheel radii. A tyre that slides
/// sideways paints with its long side.
const FOOTPRINT: f32 = 0.45;
/// Share of the width of a tyre that is flat enough to touch a hard floor, and share that presses into
/// cloth: the shoulders only stroke it.
const TREAD: f32 = 0.82;
const TREAD_ON_CLOTH: f32 = 0.62;
/// Rubber never covers more than this: the floor shows through the hardest slide.
const MOST_RUBBER: f32 = 0.58;
/// Height of the rug's pile above what the wheels touch.
const PILE: f32 = 0.30;
/// Units a wet tyre rolls until it is dry.
const SODA_CARRY: f32 = 55.0;
const OIL_CARRY: f32 = 70.0;

/// What a wheel is drawing right now.
#[derive(Clone, Copy, Debug)]
struct Pen {
    kind: MarkKind,
    strength: f32,
    /// Half width of the strip.
    half: f32,
    tint: LinearRgba,
    life: f32,
    lift: f32,
    reach: f32,
}

/// The piece at the end of a strip. It grows with the wheel.
#[derive(Clone, Copy, Debug)]
struct Piece {
    /// Not on the ground yet while it is shorter than [`SHORTEST`].
    id: Option<MarkId>,
    mark: Mark,
}

/// The strip of one wheel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Track {
    piece: Option<Piece>,
    /// The piece before that one: it has to run out if the wheel leaves the ground now.
    before: Option<Piece>,
    /// How strongly it draws by now. It follows the pen with a delay.
    strength: f32,
    /// Liquid that still sticks to the tyre, and how much, 0 to 1.
    coat: Option<(GroundSurface, f32)>,
    /// Where the tyre touched the ground in the last frame.
    last: Option<Vec3>,
}

impl Track {
    /// Lets the wheel draw with `pen` on its way from the last place to `at`, or lifts it.
    fn draw(&mut self, marks: &mut Marks, at: Vec3, normal: Vec3, pen: Option<Pen>) {
        let moved = at - self.last.replace(at).unwrap_or(at);
        let length = moved.length();
        let Some(pen) = pen else {
            self.lift(marks);
            return;
        };
        if length < STILL {
            return;
        }
        let side = (moved / length).cross(normal).normalize_or_zero() * pen.half;
        if side == Vec3::ZERO {
            // Straight up or down: that draws no line.
            return;
        }
        let goes_on = self.piece.is_some_and(|piece| {
            piece.mark.kind == pen.kind && piece.mark.sides[0].angle_between(side) < TURN_BACK
        });
        if !goes_on {
            self.lift(marks);
        }
        // Neither rubber nor a wet trail begins or ends with an edge.
        let from = self.strength;
        self.strength = pen.strength + (from - pen.strength) * (-length / RUN_OUT).exp();
        if from.max(pen.strength) <= FAINT {
            self.lift(marks);
            return;
        }

        let start = |at: Vec3, strength: f32, along: f32| Piece {
            id: None,
            mark: Mark {
                kind: pen.kind,
                ends: [at; 2],
                sides: [side; 2],
                strength: [strength; 2],
                along: [along; 2],
                normal,
                lift: pen.lift,
                reach: pen.reach,
                tint: pen.tint,
                life: pen.life,
            },
        };
        let mut piece = self.piece.unwrap_or_else(|| start(at - moved, from, 0.0));
        piece.mark.ends[1] = at;
        piece.mark.sides[1] = side;
        piece.mark.strength[1] = self.strength;
        piece.mark.along[1] += length;
        let long = piece.mark.along[1] - piece.mark.along[0];
        if long >= SHORTEST {
            match piece.id {
                Some(id) if marks.change(id, piece.mark) => {}
                _ => piece.id = Some(marks.add(piece.mark)),
            }
            if long > PIECE || piece.mark.sides[0].angle_between(side) > BEND {
                let along = piece.mark.along[1];
                self.before = Some(piece);
                piece = start(at, self.strength, along);
            }
        }
        self.piece = Some(piece);
    }

    /// Takes the wheel off the ground, or ends the strip: its last piece runs out into nothing.
    fn lift(&mut self, marks: &mut Marks) {
        let drawn = |piece: Option<Piece>| piece.and_then(|piece| Some((piece.id?, piece.mark)));
        if let Some((id, mut mark)) = drawn(self.piece).or(drawn(self.before)) {
            mark.strength[1] = 0.0;
            marks.change(id, mark);
        }
        self.piece = None;
        self.before = None;
        self.strength = 0.0;
    }
}

/// How much of the ground a tyre takes along: rubber, pile, liquid.
pub fn mark(marks: &mut Marks, tracks: &mut [Track], car: &CarItem) {
    let spec = car.vehicle.spec();
    if spec.drive == DriveKind::Hover {
        return;
    }
    let belt = spec.drive == DriveKind::Tracked;
    let ahead = car.direction(Vec3::NEG_Z);
    for (i, (wheel, track)) in spec.wheels.iter().zip(tracks).enumerate() {
        // The wheels in a belt run in one line, and their marks on top of each other would be black:
        // the last one of each side draws for all of them.
        let behind =
            |other: &WheelSpec| other.pos.x * wheel.pos.x > 0.0 && other.pos.z > wheel.pos.z + 0.01;
        if belt && spec.wheels.iter().any(behind) {
            continue;
        }
        let state = &car.wheels.each[i];
        let way = state.point - track.last.unwrap_or(state.point);
        let moved = way.length();
        if !state.contact || moved > JUMP {
            track.lift(marks);
            // In the air there is no last place: no strip bridges a jump.
            track.last = state.contact.then_some(state.point);
            continue;
        }
        track.coat = coat(track.coat, state.surface, car.status, moved);
        // How much of the way goes along the tyre, and how much across it.
        let rolls = way.normalize_or(ahead).dot(ahead).abs().min(1.0);
        let skids = (1.0 - rolls * rolls).sqrt();
        let half = wheel.width * 0.5 * rolls + wheel.radius * FOOTPRINT * skids;
        let pen = pen(
            belt,
            state.surface,
            track.coat,
            wheels::leaves_rubber(state.slip, wheels::rubbing(car, i)) * state.load.min(1.0),
            half,
            car.status.is_popped(i),
        );
        track.draw(marks, state.point, state.normal, pen);
    }
}

fn coat(
    old: Option<(GroundSurface, f32)>,
    ground: GroundSurface,
    status: &Status,
    moved: f32,
) -> Option<(GroundSurface, f32)> {
    if matches!(
        ground,
        GroundSurface::Soda | GroundSurface::Oil | GroundSurface::Glue
    ) {
        return Some((ground, 1.0));
    }
    let (liquid, left) = match old {
        Some(old) => old,
        None if status.oiled > 0.0 => (GroundSurface::Oil, 0.6),
        None => return None,
    };
    let carry = if liquid == GroundSurface::Oil {
        OIL_CARRY
    } else {
        SODA_CARRY
    };
    let left = left - moved / carry;
    (left > 0.0).then_some((liquid, left))
}

fn pen(
    belt: bool,
    ground: GroundSurface,
    coat: Option<(GroundSurface, f32)>,
    slide: f32,
    half: f32,
    popped: bool,
) -> Option<Pen> {
    if matches!(
        ground,
        GroundSurface::Soda | GroundSurface::Oil | GroundSurface::Glue
    ) {
        return None;
    }
    let soft = matches!(ground, GroundSurface::Carpet | GroundSurface::Fabric);
    let (lift, reach) = match ground {
        GroundSurface::Carpet => (PILE, PILE * 1.3),
        GroundSurface::Fabric => (0.08, 0.3),
        _ => (0.02, 0.14),
    };
    let hard = Pen {
        kind: MarkKind::Skid,
        strength: MOST_RUBBER * slide,
        half: half * if soft { TREAD_ON_CLOTH } else { TREAD },
        tint: LinearRgba::rgb(0.20, 0.185, 0.18),
        life: 45.0,
        lift,
        reach,
    };
    if let Some((liquid, left)) = coat {
        // Cloth drinks it up; on a floor it stands.
        let shows = if soft { 0.6 } else { 1.0 };
        return Some(Pen {
            kind: MarkKind::Wet,
            strength: (0.12 + 0.55 * left) * shows,
            tint: match liquid {
                GroundSurface::Oil => LinearRgba::rgb(0.36, 0.31, 0.25),
                GroundSurface::Glue => LinearRgba::rgb(0.82, 0.80, 0.72),
                _ => LinearRgba::rgb(0.55, 0.40, 0.30),
            },
            life: if liquid == GroundSurface::Oil {
                24.0
            } else {
                13.0
            },
            ..hard
        });
    }
    if soft {
        // A belt prints only once, with all the weight of a tank.
        let (kind, strength) = if belt {
            (MarkKind::Cleat, 0.70)
        } else {
            (MarkKind::Press, 0.40)
        };
        return Some(Pen {
            kind,
            strength: strength + 0.30 * slide,
            tint: LinearRgba::rgb(0.74, 0.71, 0.68),
            life: 16.0,
            ..hard
        });
    }
    if popped && is_hard(ground) {
        // The rim cuts a bright line into the varnish.
        return Some(Pen {
            strength: 0.7,
            half: half * 0.3,
            tint: LinearRgba::rgb(1.35, 1.30, 1.22),
            ..hard
        });
    }
    Some(hard)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: f32 = 0.4;

    fn rubber(slide: f32) -> Option<Pen> {
        pen(false, GroundSurface::Hardwood, None, slide, HALF, false)
    }

    /// The pieces a wheel draws along `way`, as they are in the end.
    fn strip(track: &mut Track, way: impl Iterator<Item = (Vec3, Option<Pen>)>) -> Vec<Mark> {
        let mut marks = Marks::default();
        let mut pieces: Vec<Mark> = Vec::new();
        let note = |pieces: &mut Vec<Mark>, piece: Option<Piece>| {
            let Some(piece) = piece.filter(|p| p.id.is_some()) else {
                return;
            };
            let known = |mark: &&mut Mark| mark.ends[0] == piece.mark.ends[0];
            match pieces.iter_mut().rev().find(known) {
                Some(old) => *old = piece.mark,
                None => pieces.push(piece.mark),
            }
        };
        for (at, ink) in way {
            track.draw(&mut marks, at, Vec3::Y, ink);
            note(&mut pieces, track.before);
            note(&mut pieces, track.piece);
        }
        pieces
    }

    #[test]
    fn a_strip_has_no_gaps() {
        let mut track = Track {
            last: Some(Vec3::X * 12.0),
            ..default()
        };
        let circle = (1..200).map(|i| {
            let angle = i as f32 * 0.03;
            let at = Vec3::new(angle.cos(), 0.0, angle.sin()) * 12.0;
            (at, rubber(0.8))
        });
        let pieces = strip(&mut track, circle);
        assert!(pieces.len() > 12);
        for pair in pieces.windows(2) {
            assert!(pair[0].ends[1].distance(pair[1].ends[0]) < 1e-3, "{pair:?}");
            assert!((pair[0].strength[1] - pair[1].strength[0]).abs() < 1e-3);
            assert!((pair[1].sides[0].length() - HALF * TREAD).abs() < 1e-3);
        }
    }

    #[test]
    fn a_strip_comes_and_goes_softly() {
        let mut track = Track {
            last: Some(Vec3::ZERO),
            ..default()
        };
        // Slides for 30 units, then rolls on.
        let way = (1..=60).map(|i| {
            let slide = if i <= 30 { 1.0 } else { 0.0 };
            (Vec3::X * i as f32, rubber(slide))
        });
        let pieces = strip(&mut track, way);
        let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
        assert_eq!(first.strength[0], 0.0);
        assert!(last.strength[1] <= FAINT, "{last:?}");
        assert!(last.ends[1].x > 31.0 && last.ends[1].x < 40.0, "{last:?}");
        let most = pieces.iter().map(|p| p.strength[1]).fold(0.0, f32::max);
        assert!((most - MOST_RUBBER).abs() < 0.01);
        assert!(track.piece.is_none());
    }

    #[test]
    fn a_jump_ends_the_strip_without_an_edge() {
        let mut marks = Marks::default();
        let mut track = Track {
            last: Some(Vec3::ZERO),
            ..default()
        };
        for i in 1..=8 {
            track.draw(&mut marks, Vec3::X * i as f32, Vec3::Y, rubber(1.0));
        }
        assert!(track.strength > 0.5);
        track.lift(&mut marks);
        assert!(track.piece.is_none() && track.before.is_none());
        assert_eq!(track.strength, 0.0);
    }

    #[test]
    fn the_floor_shows_through_and_cloth_takes_less() {
        let wood = rubber(1.0).unwrap();
        assert!(wood.strength < 0.7 && wood.half < HALF);
        assert!(rubber(0.3).unwrap().strength < wood.strength * 0.5);
        assert_eq!(rubber(0.0).unwrap().strength, 0.0);
        for coat in [None, Some((GroundSurface::Oil, 1.0))] {
            let on = |ground| pen(false, ground, coat, 1.0, HALF, false).unwrap();
            let (wood, rug) = (on(GroundSurface::Hardwood), on(GroundSurface::Carpet));
            assert!(rug.half < wood.half * 0.8);
            // How much darker it gets: oil from a puddle was a black ribbon on the rug.
            let shade = |pen: &Pen| pen.strength * (1.0 - pen.tint.red);
            assert!(shade(&rug) < shade(&wood) * 0.7, "{coat:?}");
            assert!(shade(&wood) < 0.5, "{coat:?}");
        }
    }

    #[test]
    fn a_wet_tyre_dries() {
        let status = Status::default();
        let mut wet = coat(None, GroundSurface::Soda, &status, 0.0);
        assert!(wet.is_some());
        for _ in 0..60 {
            wet = coat(wet, GroundSurface::Hardwood, &status, 1.0);
        }
        assert!(wet.is_none());
    }
}
