//! Little pictures that several prints share: rockets, planets, stars, clouds, toy cars. Each is about
//! 2 wide or high around the origin; place and size come from [`Canvas::at`].

use super::canvas::Canvas;
use super::canvas::shape::{arc, circle, curve, ellipse, line, plate, polygon, star};

/// A round-nosed toy rocket flying up. Colours: body, trim, window.
pub fn rocket(c: &mut Canvas, body: u32, trim: u32, window: u32) {
    // Flame first, behind everything.
    c.fill(
        &curve(
            &[
                [-0.17, 0.62],
                [0.17, 0.62],
                [0.14, 0.88],
                [0.0, 1.12],
                [-0.14, 0.88],
            ],
            true,
        ),
        0xe8a02e,
    );
    c.fill(
        &curve(&[[-0.08, 0.62], [0.08, 0.62], [0.0, 0.92]], true),
        0xf6e3a1,
    );
    for side in [-1.0, 1.0] {
        c.fill(
            &polygon(&[
                [0.2 * side, 0.08],
                [0.56 * side, 0.46],
                [0.52 * side, 0.74],
                [0.18 * side, 0.52],
            ]),
            trim,
        );
    }
    let hull = curve(
        &[
            [0.0, -1.0],
            [0.24, -0.62],
            [0.31, -0.1],
            [0.21, 0.58],
            [-0.21, 0.58],
            [-0.31, -0.1],
            [-0.24, -0.62],
        ],
        true,
    );
    c.fill(&hull, body);
    c.inside(&hull, |c| {
        c.fill(&ellipse(0.0, -1.0, 0.5, 0.42), trim);
        c.fill(&plate(0.0, 0.5, 1.0, 0.13, 0.0), trim);
    });
    c.fill(&circle(0.0, -0.16, 0.16), trim);
    c.fill(&circle(0.0, -0.16, 0.11), window);
    c.fill(
        &polygon(&[[-0.05, 0.12], [0.05, 0.12], [0.04, 0.72], [-0.04, 0.72]]),
        trim,
    );
}

/// A planet with a ring, tilted. Colours: ball, its bands, ring.
pub fn planet(c: &mut Canvas, ball: u32, bands: u32, ring: u32) {
    c.at([0.0, 0.0], -18.0, 1.0, |c| {
        c.stroke(&ellipse(0.0, 0.0, 0.95, 0.24), 0.09, ring);
        let disc = circle(0.0, 0.0, 0.58);
        c.fill(&disc, ball);
        c.inside(&disc, |c| {
            c.fill(&plate(0.0, -0.26, 1.4, 0.12, 0.0), bands);
            c.fill(&plate(0.0, 0.3, 1.4, 0.18, 0.0), bands);
        });
        // The near half of the ring passes in front.
        let front: Vec<[f32; 2]> = (0..=12)
            .map(|i| {
                let a = (i as f32 / 12.0 * 180.0).to_radians();
                [0.95 * a.cos(), 0.24 * a.sin()]
            })
            .collect();
        c.stroke(&curve(&front, false), 0.09, ring);
    });
}

/// A crescent moon with a sleepy eye.
pub fn moon(c: &mut Canvas, rgb: u32, line_rgb: u32) {
    c.fill(
        &curve(
            &[
                [0.35, -0.9],
                [-0.35, -0.72],
                [-0.72, 0.0],
                [-0.35, 0.72],
                [0.35, 0.9],
                [-0.02, 0.45],
                [-0.14, 0.12],
                [0.02, 0.02],
                [-0.14, -0.12],
                [-0.02, -0.5],
            ],
            true,
        ),
        rgb,
    );
    c.stroke(&arc(-0.36, -0.16, 0.1, 110.0, 250.0), 0.05, line_rgb);
}

/// A flat-bottomed cloud.
pub fn cloud(c: &mut Canvas, rgb: u32) {
    c.fill(&circle(-0.5, 0.05, 0.3), rgb);
    c.fill(&circle(-0.1, -0.16, 0.42), rgb);
    c.fill(&circle(0.42, 0.0, 0.34), rgb);
    c.fill(&plate(0.0, 0.2, 1.56, 0.32, 0.16), rgb);
}

/// A stubby toy car from the side. Colours: body, windows, tyres.
pub fn car(c: &mut Canvas, body: u32, glass: u32, tyre: u32) {
    c.fill(
        &curve(
            &[
                [-0.95, 0.2],
                [-0.92, -0.1],
                [-0.5, -0.18],
                [-0.3, -0.52],
                [0.28, -0.52],
                [0.52, -0.14],
                [0.92, -0.04],
                [0.97, 0.22],
                [0.6, 0.27],
                [-0.6, 0.27],
            ],
            true,
        ),
        body,
    );
    c.fill(
        &polygon(&[
            [-0.36, -0.18],
            [-0.23, -0.43],
            [-0.03, -0.43],
            [-0.03, -0.18],
        ]),
        glass,
    );
    c.fill(
        &polygon(&[[0.05, -0.18], [0.05, -0.43], [0.24, -0.43], [0.38, -0.18]]),
        glass,
    );
    for x in [-0.52, 0.54] {
        c.fill(&circle(x, 0.26, 0.23), tyre);
        c.fill(&circle(x, 0.26, 0.1), glass);
    }
}

/// A stem with pairs of small leaves.
pub fn sprig(c: &mut Canvas, rgb: u32) {
    c.stroke(
        &curve(&[[0.0, 0.95], [0.06, 0.2], [-0.02, -0.7]], false),
        0.07,
        rgb,
    );
    for (y, size) in [(0.45, 0.34), (0.0, 0.3), (-0.4, 0.24)] {
        for side in [-1.0, 1.0] {
            c.at([0.03, y], 42.0 * side, 1.0, |c| {
                c.fill(&ellipse(0.0, -size, 0.13 * size / 0.3, size), rgb);
            });
        }
    }
    c.fill(&ellipse(-0.02, -0.82, 0.1, 0.2), rgb);
}

/// A five-pointed star with soft corners.
pub fn rounded_star(c: &mut Canvas, rgb: u32) {
    let s = star(0.0, 0.0, 0.8, 0.38, 5);
    c.fill(&s, rgb);
    c.stroke(&s, 0.2, rgb);
}

/// A four-pointed glint.
pub fn sparkle(c: &mut Canvas, rgb: u32) {
    c.fill(&star(0.0, 0.0, 1.0, 0.2, 4), rgb);
}

/// A cat that would rather not be here. One colour, with eyes in the colour of the ground.
pub fn cat(c: &mut Canvas, rgb: u32, eyes: u32) {
    c.fill(
        &curve(
            &[
                [-0.42, 0.95],
                [-0.5, 0.35],
                [-0.2, -0.05],
                [0.2, -0.05],
                [0.5, 0.35],
                [0.42, 0.95],
            ],
            true,
        ),
        rgb,
    );
    c.stroke(
        &curve(
            &[[0.4, 0.86], [0.8, 0.82], [0.82, 0.4], [0.68, 0.24]],
            false,
        ),
        0.14,
        rgb,
    );
    c.fill(&ellipse(0.0, -0.36, 0.44, 0.38), rgb);
    for side in [-1.0, 1.0] {
        c.fill(
            &polygon(&[
                [0.12 * side, -0.62],
                [0.36 * side, -0.98],
                [0.43 * side, -0.4],
            ]),
            rgb,
        );
        c.stroke(
            &line(&[[0.1 * side, -0.4], [0.28 * side, -0.38]]),
            0.05,
            eyes,
        );
    }
}
