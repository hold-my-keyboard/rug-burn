//! Where to go: a mark over the capture zone and the next race gate, with the distance. Off the
//! screen it waits at the edge and points the way. When the announcer has something to say, it moves
//! out from behind the words and points to where it belongs.

use super::announcer::Announcer;
use super::eye::{Eye, compass};
use super::ink::{Align, Face, Icon, Paint};
use super::match_bar::zone_state;
use super::roster::Roster;
use super::stage::Canvas;
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Marks stay inside this share of the window's middle. An ellipse, so they never cover the corners
/// where the instruments are.
const REACH: Vec2 = Vec2::new(0.36, 0.3);
/// How high above the ground the mark floats.
const LIFT: f32 = 14.0;
/// This close to a gate or inside the zone nobody needs a mark.
const NEAR: f32 = 25.0;
/// Half the size of the mark with its distance, and how far below the words of the announcer its
/// middle goes, in design pixels. There is room for an arrow between them.
const HALF: Vec2 = Vec2::new(46.0, 44.0);
const BELOW: f32 = 64.0;
/// How fast it moves there and back.
const ASIDE_RATE: f32 = 14.0;

pub fn draw(
    mut canvas: Canvas,
    eye: Res<Eye>,
    roster: Res<Roster>,
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    arena: Res<ArenaInfo>,
    announcer: Res<Announcer>,
    cars: Query<&GlobalTransform, With<LocalVehicle>>,
    mut moved: Local<f32>,
) {
    let (Ok(car), Some(me)) = (cars.single(), roster.my_seat()) else {
        return;
    };
    if !matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live) {
        return;
    }
    let car = car.translation();
    let goal = match config.mode {
        GameMode::KingOfTheDresser => arena.zones.get(usize::from(state.zone)).map(|zone| {
            let (_, color) = zone_state(&state, &roster);
            (Icon::Crown, zone.position, zone.radius, color)
        }),
        GameMode::RaceToKill if me.score.finish == 0 => arena
            .checkpoints
            .get(usize::from(me.score.gate))
            .map(|gate| (Icon::Flag, gate.position, NEAR, ORANGE_LIT)),
        _ => None,
    };
    let Some((icon, position, near, color)) = goal else {
        return;
    };
    let distance = position.distance(car);
    if distance < near {
        return;
    }
    let (at, outside) = pin(&eye, car, position + Vec3::Y * LIFT);
    let scale = canvas.stage.scale;
    let words = announcer.covers(&mut canvas);
    let way = aside(words, at, scale);
    *moved += (way - *moved) * (1.0 - (-canvas.stage.dt * ASIDE_RATE).exp());
    let at = at + Vec2::Y * *moved;
    let displaced = !outside && *moved > 0.5 * BELOW * scale;
    let mut pen = canvas.spot(at);
    let alpha = ((distance - near) / 20.0).clamp(0.0, 1.0);
    let mut pen = pen.faded(alpha * if outside { 1.0 } else { 0.9 });
    pen.icon(icon, Vec2::ZERO, 40.0, 0.0, Paint::sticker(color, 4.0));
    let mut text_side = 1.0;
    if outside {
        let from_middle = at - eye.center();
        let turn = from_middle.x.atan2(-from_middle.y).to_degrees();
        let toward = compass(turn);
        let paint = Paint::sticker(color, 4.0);
        pen.icon(Icon::Chevron, toward * 40.0, 26.0, turn, paint);
        // The chevron needs the lower side for itself when it points down.
        if toward.y > 0.3 {
            text_side = -1.0;
        }
    } else if displaced {
        let paint = Paint::sticker(color, 4.0);
        pen.icon(Icon::Chevron, Vec2::new(0.0, -36.0), 26.0, 0.0, paint);
    }
    let text = format!("{distance:.0} cm");
    let paint = Paint::flat(WHITE).rim(4.0);
    pen.text(
        &text,
        Vec2::new(0.0, 36.0 * text_side),
        22.0,
        Face::Display,
        Align::Center,
        paint,
    );
}

/// Where a place shows on the screen, held inside the ellipse. The flag says that it was moved.
fn pin(eye: &Eye, car: Vec3, place: Vec3) -> (Vec2, bool) {
    let reach = eye.size * REACH;
    let middle = eye.center();
    if let Some(at) = eye.project(place)
        && ((at - middle) / reach).length() <= 1.0
    {
        return (at, false);
    }
    // Beside or behind the camera only the direction over the ground makes sense.
    let toward = compass(eye.bearing(car, place));
    (middle + toward * reach, true)
}

/// How far down a mark has to go, in pixels, to come out from behind the words of the announcer.
fn aside(words: Option<Rect>, at: Vec2, scale: f32) -> f32 {
    let Some(words) = words else {
        return 0.0;
    };
    let near = Rect::from_corners(words.min - HALF * scale, words.max + HALF * scale);
    if near.contains(at) {
        words.max.y + BELOW * scale - at.y
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_comes_out_from_behind_the_words() {
        let words = Rect::new(700.0, 150.0, 1200.0, 260.0);
        assert_eq!(aside(None, words.center(), 1.0), 0.0);
        for scale in [0.7, 1.0, 1.5] {
            for at in [words.center(), Vec2::new(690.0, 270.0)] {
                let there = at.y + aside(Some(words), at, scale);
                assert!(there - HALF.y * scale > words.max.y, "{at}: at {there}");
            }
            // Beside them and far below them it stays where it is.
            for at in [Vec2::new(1400.0, 200.0), Vec2::new(900.0, 500.0)] {
                assert_eq!(aside(Some(words), at, scale), 0.0, "{at}");
            }
        }
    }

    #[test]
    fn a_goal_behind_the_car_is_pinned_to_the_lower_edge() {
        let car = Vec3::ZERO;
        let eye = Eye::looking(Vec3::new(-10.0, 5.0, 0.0), Vec3::X);
        let (at, outside) = pin(&eye, car, Vec3::new(200.0, 5.0, 0.0));
        assert!(!outside && at.distance(eye.center()) < 5.0, "{at}");
        let (at, outside) = pin(&eye, car, Vec3::new(-200.0, 5.0, 0.0));
        assert!(outside && at.y > eye.center().y + 200.0, "{at}");
        let (at, outside) = pin(&eye, car, Vec3::new(0.0, 5.0, 200.0));
        assert!(outside && at.x > eye.center().x + 500.0, "{at}");
    }
}
