//! Lathe work: profiles of spindles, legs and posts, as (radius, height) from the bottom up. A point
//! listed twice makes a hard edge.

use super::shapes::smooth;
use bevy::prelude::*;

/// Scales a drawn profile: radii by `radius`, heights by `length`, and rounds it.
fn scaled(points: &[(f32, f32)], radius: f32, length: f32, per: u32) -> Vec<Vec2> {
    let scaled: Vec<Vec2> = points
        .iter()
        .map(|(r, y)| Vec2::new(r * radius, y * length))
        .collect();
    smooth(&scaled, per)
}

/// A slim spindle with a bead near each end and a swell in the middle.
pub fn spindle(length: f32, radius: f32) -> Vec<Vec2> {
    const POINTS: [(f32, f32); 19] = [
        (0.0, 0.0),
        (0.62, 0.0),
        (0.62, 0.0),
        (0.62, 0.05),
        (0.62, 0.05),
        (0.95, 0.075),
        (0.62, 0.1),
        (0.62, 0.1),
        (0.55, 0.2),
        (0.78, 0.36),
        (1.0, 0.5),
        (0.78, 0.64),
        (0.55, 0.8),
        (0.62, 0.9),
        (0.62, 0.9),
        (0.95, 0.925),
        (0.62, 0.95),
        (0.62, 0.95),
        (0.62, 1.0),
    ];
    let mut out = scaled(&POINTS, radius, length, 2);
    out.push(Vec2::new(0.62 * radius, length));
    out.push(Vec2::new(0.0, length));
    out
}

/// A turned leg for a chair or table: a slim foot, a long swell, rings below the top.
pub fn turned_leg(length: f32, radius: f32) -> Vec<Vec2> {
    const POINTS: [(f32, f32); 24] = [
        (0.0, 0.0),
        (0.46, 0.0),
        (0.5, 0.004),
        (0.56, 0.02),
        (0.62, 0.06),
        (0.56, 0.095),
        (0.5, 0.11),
        (0.5, 0.11),
        (0.5, 0.125),
        (0.5, 0.125),
        (0.66, 0.2),
        (0.84, 0.36),
        (0.9, 0.5),
        (0.78, 0.64),
        (0.62, 0.7),
        (0.62, 0.7),
        (0.92, 0.725),
        (0.62, 0.75),
        (0.62, 0.75),
        (0.74, 0.765),
        (1.0, 0.8),
        (1.0, 0.87),
        (0.84, 0.94),
        (0.8, 1.0),
    ];
    let mut out = scaled(&POINTS, radius, length, 2);
    out.push(Vec2::new(0.8 * radius, length));
    out.push(Vec2::new(0.0, length));
    out
}

/// A chair stretcher: thin ends, a swell and a bead in the middle.
pub fn stretcher(length: f32, radius: f32) -> Vec<Vec2> {
    const POINTS: [(f32, f32); 13] = [
        (0.0, 0.0),
        (0.55, 0.0),
        (0.55, 0.0),
        (0.72, 0.18),
        (0.9, 0.38),
        (0.72, 0.46),
        (0.72, 0.46),
        (1.0, 0.5),
        (0.72, 0.54),
        (0.72, 0.54),
        (0.9, 0.62),
        (0.72, 0.82),
        (0.55, 1.0),
    ];
    let mut out = scaled(&POINTS, radius, length, 2);
    out.push(Vec2::new(0.55 * radius, length));
    out.push(Vec2::new(0.0, length));
    out
}

/// The turned part of a post under its square block: a foot with a waist and rings.
pub fn post_foot(length: f32, radius: f32) -> Vec<Vec2> {
    const POINTS: [(f32, f32); 17] = [
        (0.0, 0.0),
        (0.6, 0.0),
        (0.68, 0.012),
        (0.78, 0.07),
        (0.7, 0.14),
        (0.62, 0.17),
        (0.62, 0.17),
        (0.62, 0.21),
        (0.62, 0.21),
        (0.82, 0.38),
        (0.98, 0.58),
        (0.84, 0.74),
        (0.7, 0.8),
        (0.7, 0.8),
        (1.0, 0.86),
        (0.94, 0.94),
        (0.8, 1.0),
    ];
    let mut out = scaled(&POINTS, radius, length, 3);
    out.push(Vec2::new(0.8 * radius, length));
    out.push(Vec2::new(0.0, length));
    out
}

/// The turned part of a post above its block: a ring, a long vase, rings and a ball on top.
pub fn post_top(length: f32, radius: f32) -> Vec<Vec2> {
    let r = radius;
    let ball = r * 0.92;
    // Heights near the ends follow the radius, so short and tall posts get the same rings.
    let from_top = |y: f32| length - y * r;
    let points = [
        Vec2::new(0.0, 0.0),
        Vec2::new(r * 0.8, 0.0),
        Vec2::new(r * 0.8, 0.0),
        Vec2::new(r * 0.98, r * 0.3),
        Vec2::new(r * 0.78, r * 0.62),
        Vec2::new(r * 0.66, r * 0.7),
        Vec2::new(r * 0.66, r * 0.7),
        Vec2::new(r * 0.66, r * 0.95),
        Vec2::new(r * 0.66, r * 0.95),
        Vec2::new(r * 0.86, r * 1.7),
        Vec2::new(r * 0.82, r * 2.8),
        Vec2::new(r * 0.6, from_top(3.1)),
        Vec2::new(r * 0.56, from_top(2.75)),
        Vec2::new(r * 0.56, from_top(2.75)),
        Vec2::new(r * 0.9, from_top(2.5)),
        Vec2::new(r * 0.56, from_top(2.25)),
        Vec2::new(r * 0.56, from_top(2.25)),
        Vec2::new(r * 0.46, from_top(1.95)),
        Vec2::new(ball * 0.82, from_top(1.52)),
        Vec2::new(ball, from_top(0.95)),
        Vec2::new(ball * 0.82, from_top(0.38)),
        Vec2::new(ball * 0.42, from_top(0.06)),
        Vec2::new(0.0, length),
    ];
    smooth(&points, 3)
}

/// A bun foot under a chest or box.
pub fn bun_foot(height: f32, radius: f32) -> Vec<Vec2> {
    const POINTS: [(f32, f32); 12] = [
        (0.0, 0.0),
        (0.6, 0.0),
        (0.72, 0.03),
        (0.94, 0.2),
        (1.0, 0.38),
        (0.86, 0.6),
        (0.6, 0.72),
        (0.6, 0.72),
        (0.6, 0.78),
        (0.6, 0.78),
        (0.84, 0.88),
        (0.84, 1.0),
    ];
    let mut out = scaled(&POINTS, radius, height, 3);
    out.push(Vec2::new(0.84 * radius, height));
    out.push(Vec2::new(0.0, height));
    out
}
