//! Wallpaper for somebody who wants to be an astronaut: rockets, planets, stars and one cat that was
//! not asked. Printed in five flat colours on textured paper, hung in strips.

use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::{arc, circle, curve};
use crate::textures::color::scale;
use crate::textures::ink::Ink;
use crate::textures::maps::{Maps, Texel};
use crate::textures::motifs::{cat, moon, planet, rocket, rounded_star, sparkle};
use crate::textures::noise::{sat, smooth};
use crate::textures::recipe::Ctx;
use crate::textures::wear;

const CREAM: u32 = 0xe6dfcc;
const MUSTARD: u32 = 0xd3a14a;
const CORAL: u32 = 0xbf6650;
const NAVY: u32 = 0x3f5170;
const MIST: u32 = 0x9db1c2;

/// Little stars: place, size, colour. Placed by hand between the big motifs.
const STARS: [([f32; 2], f32, u32); 30] = [
    ([3.0, 6.0], 0.55, CREAM),
    ([23.5, 3.5], 0.45, MUSTARD),
    ([26.5, 15.0], 0.7, CREAM),
    ([30.0, 24.5], 0.42, MUSTARD),
    ([51.0, 5.0], 0.5, CREAM),
    ([60.0, 11.5], 0.75, MUSTARD),
    ([55.5, 18.5], 0.4, CREAM),
    ([43.5, 22.0], 0.6, CREAM),
    ([35.0, 31.0], 0.5, MUSTARD),
    ([3.5, 27.0], 0.75, MUSTARD),
    ([12.5, 31.5], 0.42, CREAM),
    ([21.5, 36.0], 0.6, CREAM),
    ([30.5, 40.5], 0.72, MUSTARD),
    ([61.0, 42.0], 0.5, CREAM),
    ([53.0, 38.5], 0.42, MUSTARD),
    ([57.5, 51.0], 0.68, CREAM),
    ([33.0, 52.5], 0.42, CREAM),
    ([26.0, 56.0], 0.55, MUSTARD),
    ([2.5, 41.5], 0.5, CREAM),
    ([4.0, 55.5], 0.6, MUSTARD),
    ([12.0, 60.5], 0.48, CREAM),
    ([37.5, 61.0], 0.72, CREAM),
    ([60.5, 60.0], 0.45, MUSTARD),
    ([48.0, 60.0], 0.4, CREAM),
    ([19.0, 24.0], 0.38, MUSTARD),
    ([40.0, 2.0], 0.36, CREAM),
    ([62.0, 24.5], 0.4, CREAM),
    ([31.5, 9.0], 0.36, CREAM),
    ([7.5, 17.5], 0.36, CREAM),
    ([42.0, 34.5], 0.4, CREAM),
];

/// Single dots that fill the sky between the stars.
const DOTS: [[f32; 2]; 22] = [
    [6.0, 1.5],
    [18.0, 9.0],
    [28.0, 20.0],
    [34.5, 4.0],
    [47.0, 14.5],
    [57.0, 3.0],
    [63.0, 17.0],
    [50.0, 26.5],
    [37.0, 26.0],
    [24.5, 30.0],
    [9.0, 36.0],
    [16.5, 34.0],
    [1.0, 48.5],
    [27.5, 47.0],
    [39.5, 38.0],
    [62.5, 35.0],
    [54.5, 57.0],
    [31.0, 60.0],
    [20.0, 62.0],
    [8.0, 51.0],
    [43.0, 63.0],
    [59.0, 29.0],
];

fn sheet(tile: f32, density: f32) -> Canvas {
    let mut c = Canvas::new([tile, tile], density).wrapping();
    // The ways the rockets came, as dashes.
    let trail_a = curve(
        &[[9.2, 18.8], [6.5, 26.0], [10.0, 40.0], [2.0, 47.0]],
        false,
    );
    let trail_b = curve(
        &[[46.0, 51.4], [49.5, 58.0], [58.0, 63.0], [66.0, 70.0]],
        false,
    );
    for trail in [&trail_a, &trail_b] {
        c.dashes(trail, 0.22, 0.75, 0.8, MIST);
    }
    c.at([12.0, 12.0], 22.0, 5.2, |c| rocket(c, CREAM, CORAL, NAVY));
    c.at([43.6, 45.2], -21.0, 5.2, |c| {
        rocket(c, CREAM, NAVY, MUSTARD)
    });
    c.at([42.0, 11.0], 0.0, 4.9, |c| planet(c, MUSTARD, CORAL, CREAM));
    c.at([15.0, 46.0], 34.0, 3.9, |c| {
        planet(c, CORAL, CREAM, MUSTARD)
    });
    c.at([54.0, 30.2], 14.0, 3.7, |c| moon(c, CREAM, NAVY));
    // The cat in its bubble.
    c.at([25.5, 25.6], -12.0, 1.0, |c| {
        c.at([0.0, 0.25], 0.0, 1.55, |c| cat(c, NAVY, CREAM));
        c.stroke(&circle(0.0, 0.0, 2.55), 0.16, CREAM);
        c.stroke(&arc(0.0, 0.0, 2.05, 200.0, 245.0), 0.16, CREAM);
    });
    for (at, size, rgb) in STARS {
        let turn = (at[0] * 37.0 + at[1] * 11.0) % 72.0;
        if size > 0.45 {
            c.at(at, turn, size, |c| rounded_star(c, rgb));
        } else {
            c.at(at, 0.0, 1.9 * size, |c| sparkle(c, rgb));
        }
    }
    for at in DOTS {
        c.fill(&circle(at[0], at[1], 0.14), MIST);
    }
    c
}

pub fn rockets(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let sheet = sheet(ctx.tile, ctx.n as f32 / ctx.tile);
    let bubbles = wear::specks(ctx, 5, (0.4, 1.1), 1.0, 1);
    let grit = wear::specks(ctx, 40, (0.02, 0.07), 0.9, 2);
    let greasy = wear::patches(ctx, 15.0, 0.18, 3);
    let ink = Ink {
        rough: 0.7,
        metal: 0.0,
        thick: 0.0035,
        sheer: 0.0,
    };
    let mut maps = ctx.maps();
    let n = ctx.n;
    let half = 0.5 * ctx.tile;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        // Embossed like coarse linen, with long fibres pressed into it.
        let threads = ctx.streaks(u, v, 0.07, 1.1, 2, 4);
        let slubs = ctx.streaks(u, v, 0.16, 3.4, 2, 5);
        let grain = threads + 0.7 * slubs;
        let plaster = ctx.fbm(u, v, 13.0, 3, 6);
        // Two strips meet at the edge of the tile: a hair-thin gap between slightly raised edges.
        let from_seam = half - (u - half).abs();
        let gap = smooth(0.03, 0.008, from_seam);
        let lifted = smooth(0.9, 0.0, from_seam);
        let old = greasy(u, v);
        let mut t = Texel {
            albedo: scale(base, 1.0 + 0.035 * grain + 0.02 * plaster),
            mask: 1.0,
            height: 0.0,
            rough: 0.84,
            ..Texel::default()
        };
        // Ink misses the deepest valleys of the paper.
        let cover = 1.0 - 0.55 * smooth(-0.25, -0.75, grain);
        ink.print(&mut t, &sheet, p.x, p.y, cover);
        t.albedo = scale(
            t.albedo,
            (1.0 + 0.025 * grain) * (1.0 - 0.05 * old) * (1.0 - 0.28 * gap),
        );
        t.height +=
            0.007 * grain + 0.05 * plaster + 0.028 * bubbles[i] + 0.02 * grit[i] + 0.006 * lifted
                - 0.012 * gap;
        t.rough = sat(t.rough - 0.1 * old);
        t
    });
    maps.cavities = vec![(0.08, 0.3)];
    maps.match_average(base);
    maps
}
