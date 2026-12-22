//! Soda cans: drawn aluminium, printed with clear inks that let the metal shine, and with opaque ones.
//! One tile is once around the can; the label reads down from the lid.

use crate::textures::canvas::shape::{all, circle, curve, line, plate, polygon, rect, star};
use crate::textures::canvas::{Canvas, Type};
use crate::textures::color::{hex, scale};
use crate::textures::ink::Ink;
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{mix3, sat};
use crate::textures::recipe::Ctx;
use crate::textures::text::Font;
use crate::textures::wear::{self, Scratches};
use std::f32::consts::TAU;

/// From the lid down to where the wall turns into the bottom.
const TALL: f32 = 11.72;

/// The two passes of the printing press.
struct Label {
    /// Clear ink over bare metal.
    foil: Canvas,
    /// Opaque ink.
    solid: Canvas,
    /// Width of the label: once around.
    wide: f32,
}

impl Label {
    fn new(ctx: &Ctx) -> Self {
        let sheet = || Canvas::new([ctx.tile, ctx.tile], ctx.n as f32 / ctx.tile).wrapping();
        Self {
            foil: sheet(),
            solid: sheet(),
            wide: ctx.tile,
        }
    }

    /// The middles of front and back; the can looks the same from both.
    fn faces(&self) -> [f32; 2] {
        [0.25 * self.wide, 0.75 * self.wide]
    }

    /// What the law wants to see, between the two faces, on a plate of its own colour.
    fn small_print(&mut self, lines: &[&str], rgb: u32, plate_rgb: u32) {
        let c = &mut self.solid;
        let x = 0.5 * self.wide;
        let tall = 0.95 + 0.3 * lines.len() as f32;
        let frame = plate(x, 3.0 + 0.5 * tall, 2.6, tall, 0.12);
        c.fill(&frame, plate_rgb);
        c.stroke(&frame, 0.035, rgb);
        c.text(
            "NUTRITION, ROUGHLY",
            Type::new(Font::Black, 0.13),
            [x, 3.32],
            rgb,
        );
        c.fill(&rect(x - 1.1, 3.43, 2.2, 0.05), rgb);
        for (i, text) in lines.iter().enumerate() {
            let y = 3.78 + 0.3 * i as f32;
            let (left, right) = text.split_once('|').unwrap_or((text, ""));
            c.text(
                left,
                Type::new(Font::Regular, 0.125).left(),
                [x - 1.1, y],
                rgb,
            );
            c.text(
                right,
                Type::new(Font::Bold, 0.125).right(),
                [x + 1.1, y],
                rgb,
            );
            c.fill(&rect(x - 1.1, y + 0.07, 2.2, 0.012), rgb);
        }
        for (i, text) in [
            "Please do not drive over",
            "this can. It has feelings",
            "and a sharp edge.",
        ]
        .iter()
        .enumerate()
        {
            c.text(
                text,
                Type::new(Font::Regular, 0.125),
                [x, 6.35 + 0.24 * i as f32],
                rgb,
            );
        }
    }

    /// Bars that no scanner knows.
    fn bar_code(&mut self, number: &str) {
        let c = &mut self.solid;
        let (x, y) = (0.0, 6.6);
        c.fill(&plate(x, y, 2.5, 2.0, 0.08), 0xf4f2ea);
        let mut at = x - 1.05;
        let mut state = 0x02f6_e2b1_u32;
        while at < x + 1.05 {
            state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            let bar = 0.022 * (1 + (state >> 29) % 3) as f32;
            c.fill(&rect(at, y - 0.85, bar.min(x + 1.05 - at), 1.4), 0x17181a);
            at += bar + 0.022 * (1 + (state >> 25) % 3) as f32;
        }
        c.text(
            number,
            Type::new(Font::Regular, 0.17).spaced(0.12),
            [x, y + 0.84],
            0x17181a,
        );
    }
}

/// A cola with a very small ambition.
fn tuesday(l: &mut Label) {
    const CREAM: u32 = 0xf3e8d2;
    const DARK: u32 = 0x5c1220;
    const GOLD: u32 = 0xe5a53a;
    let wide = l.wide;
    l.foil.fill(&rect(0.0, 0.0, wide, TALL), 0xb3202a);
    // A darker foot with a wave that closes around the can.
    let wave = |height: f32, swing: f32| {
        let mut points: Vec<[f32; 2]> = (0..=96)
            .map(|i| {
                let t = i as f32 / 96.0;
                [t * wide, height + swing * (t * TAU * 2.0).sin()]
            })
            .collect();
        points.extend([[wide, TALL + 1.0], [0.0, TALL + 1.0]]);
        polygon(&points)
    };
    l.solid.fill(&wave(8.5, 0.75), CREAM);
    l.foil.fill(&wave(8.75, 0.75), DARK);
    l.solid.erase(&wave(8.75, 0.75));
    for x in l.faces() {
        // The name climbs up the can.
        l.solid.at([x + 0.72, 5.9], -90.0, 1.0, |c| {
            let name = Type::new(Font::BlackItalic, 1.62).spaced(0.01);
            c.text("Tuesday", name, [0.09, 0.09], DARK);
            c.text("Tuesday", name, [0.0, 0.0], CREAM);
        });
        l.solid.at([x + 1.62, 1.3], -90.0, 1.0, |c| {
            c.text(
                "the cola for tuesdays",
                Type::new(Font::Bold, 0.31).spaced(0.06).right(),
                [0.0, 0.0],
                GOLD,
            );
        });
        l.solid
            .text("330 ml", Type::new(Font::Bold, 0.24), [x, 10.9], CREAM);
        l.solid.text(
            "also works on other days",
            Type::new(Font::Regular, 0.17),
            [x, 11.25],
            CREAM,
        );
        for (dx, dy, r) in [
            (-1.9, 2.0, 0.2),
            (-2.2, 3.1, 0.12),
            (-1.6, 1.3, 0.11),
            (2.4, 7.0, 0.16),
            (2.7, 6.2, 0.1),
        ] {
            l.solid.stroke(&circle(x + dx, dy, r), 0.045, CREAM);
        }
    }
    l.small_print(
        &[
            "Sugar|yes",
            "Bubbles|4 million",
            "Fruit|no",
            "Vitamins|in the photo",
            "Ambition|low",
            "Serves|1, be honest",
        ],
        CREAM,
        0x7d1620,
    );
    l.bar_code("0 64064 77 2");
}

/// Lime soda.
fn limewise(l: &mut Label) {
    const PALE: u32 = 0xf4f6df;
    const DARK: u32 = 0x145032;
    const YELLOW: u32 = 0xf2d440;
    let wide = l.wide;
    l.foil.fill(&rect(0.0, 0.0, wide, TALL), 0x4f9a34);
    // Slanted stripes that meet themselves again.
    for i in 0..12 {
        let x = i as f32 / 12.0 * wide;
        let step = wide / 24.0;
        l.foil.fill(
            &polygon(&[
                [x, 0.0],
                [x + step, 0.0],
                [x + 3.0 * step, TALL],
                [x + 2.0 * step, TALL],
            ]),
            0x3b8430,
        );
    }
    for x in l.faces() {
        let c = &mut l.solid;
        // Half a lime, looking pleased.
        c.fill(&circle(x, 7.7, 2.5), DARK);
        c.fill(&circle(x, 7.7, 2.34), 0xa9d052);
        c.fill(&circle(x, 7.7, 2.08), PALE);
        for k in 0..9 {
            c.at([x, 7.7], k as f32 * 40.0, 1.0, |c| {
                c.fill(
                    &curve(
                        &[[0.0, -0.28], [0.56, -1.62], [0.0, -1.93], [-0.56, -1.62]],
                        true,
                    ),
                    0xbfdc62,
                );
            });
        }
        for side in [-1.0, 1.0] {
            c.fill(&circle(x + 0.62 * side, 7.25, 0.17), DARK);
        }
        c.stroke(
            &curve(&[[x - 0.55, 8.1], [x, 8.45], [x + 0.55, 8.1]], false),
            0.14,
            DARK,
        );
        c.at([x, 3.7], -7.0, 1.0, |c| {
            let name = Type::new(Font::Black, 1.05).spaced(-0.01);
            c.text("limewise", name, [0.07, 0.08], DARK);
            c.text("limewise", name, [0.0, 0.0], YELLOW);
            c.text(
                "tastes green",
                Type::new(Font::Bold, 0.36).spaced(0.08),
                [0.0, 0.72],
                PALE,
            );
        });
        c.text(
            "330 ml of opinion",
            Type::new(Font::Bold, 0.2),
            [x, 11.1],
            PALE,
        );
    }
    l.small_print(
        &[
            "Lime|a photo of one",
            "Green|100 %",
            "Sugar|do not ask",
            "Bubbles|assorted",
            "Wisdom|traces",
            "Best before|lunch",
        ],
        PALE,
        DARK,
    );
    l.bar_code("0 64064 11 0");
}

/// Ginger ale with a warning.
fn mild_peril(l: &mut Label) {
    const SAND: u32 = 0xf5e6c4;
    const NIGHT: u32 = 0x1f2c4c;
    const AMBER: u32 = 0xf09a2a;
    let wide = l.wide;
    l.foil.fill(&rect(0.0, 0.0, wide, TALL), 0x26365e);
    for x in l.faces() {
        l.foil.fill(&star(x, 5.75, 4.05, 3.15, 18), 0xe0861c);
        let c = &mut l.solid;
        c.fill(&star(x, 5.75, 3.5, 2.85, 18), SAND);
        c.text(
            "MILD",
            Type::new(Font::Black, 1.12).spaced(0.02),
            [x, 5.15],
            NIGHT,
        );
        c.text(
            "PERIL",
            Type::new(Font::Black, 1.12).spaced(0.0),
            [x, 6.75],
            0xc0471f,
        );
        c.text(
            "slightly dangerous ginger ale",
            Type::new(Font::Bold, 0.2),
            [x, 7.32],
            NIGHT,
        );
        // The sign.
        c.at([x, 2.95], 0.0, 0.95, |c| {
            let sign = polygon(&[[0.0, -0.85], [0.9, 0.62], [-0.9, 0.62]]);
            c.stroke(&sign, 0.24, NIGHT);
            c.fill(&sign, AMBER);
            c.fill(
                &all(&[
                    polygon(&[[-0.13, -0.42], [0.13, -0.42], [0.07, 0.16], [-0.07, 0.16]]),
                    circle(0.0, 0.37, 0.11),
                ]),
                NIGHT,
            );
        });
        c.text("330 ml", Type::new(Font::Bold, 0.26), [x, 10.7], SAND);
        c.text(
            "open with mild caution",
            Type::new(Font::Regular, 0.18),
            [x, 11.1],
            SAND,
        );
    }
    // Hazard tape at the foot, with a whole number of stripes.
    for i in 0..26 {
        let step = wide / 52.0;
        let x = 2.0 * i as f32 * step;
        l.solid.fill(
            &polygon(&[
                [x, 11.72],
                [x + step, 11.72],
                [x + 2.0 * step, 11.35],
                [x + step, 11.35],
            ]),
            AMBER,
        );
    }
    l.solid
        .stroke(&line(&[[0.0, 11.33], [wide, 11.33]]), 0.04, AMBER);
    l.small_print(
        &[
            "Ginger|some",
            "Danger|3 %",
            "Sugar|97 %",
            "Bubbles|restless",
            "Courage|not included",
            "Shake|please do not",
        ],
        SAND,
        NIGHT,
    );
    l.bar_code("0 64064 13 4");
}

pub fn soda(ctx: &Ctx) -> Maps {
    let mut label = Label::new(ctx);
    match ctx.seed {
        0 => tuesday(&mut label),
        1 => limewise(&mut label),
        _ => mild_peril(&mut label),
    }
    let foil = Ink {
        rough: 0.26,
        metal: 0.85,
        thick: 0.0003,
        sheer: 0.25,
    };
    let solid = Ink {
        rough: 0.3,
        metal: 0.0,
        thick: 0.0006,
        sheer: 0.0,
    };
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 460,
            length: (0.1, 2.6),
            width: (0.002, 0.007),
            strength: (0.1, 0.8),
            bend: 0.4,
            ..Scratches::default()
        },
        1,
    );
    let rubbed = wear::scuffs(ctx, 9, (0.4, 1.6), (0.08, 0.4), 2);
    let chips = wear::specks(ctx, 60, (0.01, 0.05), 0.3, 3);
    let prints = wear::fingerprints(ctx, 5, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let aluminium = hex(0xd7d9db);
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // The wall was drawn from a cup: fine lines along the can.
        let drawn = ctx.streaks(p.u, p.v, 0.02, 5.0, 2, 5);
        let bare = Texel {
            albedo: scale(aluminium, 1.0 + 0.06 * drawn),
            mask: 1.0,
            rough: 0.25 + 0.03 * drawn,
            metal: 1.0,
            ..Texel::default()
        };
        let mut t = bare;
        foil.print(&mut t, &label.foil, p.x, p.y, 1.0);
        solid.print(&mut t, &label.solid, p.x, p.y, 1.0);
        // Worn through to the metal.
        let gone = sat(1.3 * chips[i] + 0.75 * rubbed[i] * marks[i]);
        t.albedo = mix3(t.albedo, bare.albedo, gone);
        t.metal = t.metal + (1.0 - t.metal) * gone;
        t.mask = 1.0;
        t.height += 0.0003 * drawn - 0.0008 * marks[i] - 0.0006 * gone;
        t.rough = sat(t.rough + 0.16 * marks[i] + 0.2 * rubbed[i] + 0.14 * prints[i]);
        t
    });
    maps.cavities.clear();
    maps
}
