//! Draws the icon that menus and task bars show for the game: a car from the garage, in the comic style of its cards, on
//! a tile cut out like the logo.
//!
//! ```text
//! cargo run -p asset_gen --example app_icon [FOLDER]      default tools/arch/icons
//! ```

use asset_gen::garage::portrait::{self, Angle, cast};
use bevy::math::Vec2;
use core_sim::loadout::Loadout;
use core_sim::shells::Shell;
use std::f32::consts::TAU;
use std::path::PathBuf;
use tiny_skia::{
    Color, ColorU8, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Point, SpreadMode, Transform,
};

/// Edge of the drawing that all sizes are made from: it can be divided by each of them.
const FINE: u32 = 1536;
const SIZES: [u32; 9] = [16, 24, 32, 48, 64, 96, 128, 256, 512];
/// Up to this size the car goes without weapons and the tile without its paper rim, or both turn to mud.
const TINY: u32 = 32;

const CAR: Shell = Shell::BigGulch;
/// Rays of light behind the car.
const RAYS: u32 = 12;

/// Colours of the interface (`ui::theme` of the game).
const INK: [f32; 4] = [0.106, 0.078, 0.149, 1.0];
const PAPER: [f32; 4] = [1.0, 0.953, 0.82, 1.0];
const YELLOW: [f32; 4] = [1.0, 0.86, 0.24, 1.0];
const ORANGE: [f32; 4] = [1.0, 0.478, 0.102, 1.0];
const RAY: [f32; 4] = [1.0, 0.97, 0.8, 0.26];

/// Measures of an icon on the fine drawing.
struct Cut {
    middle: Vec2,
    /// Half an edge of the coloured face, and how round its corners are.
    half: f32,
    round: f32,
    /// Ink line round it, paper rim round that, and the thickness of the dark edge below.
    line: f32,
    rim: f32,
    depth: f32,
    /// Edge of the square the car is drawn into.
    car: f32,
    armed: bool,
}

const LARGE: Cut = Cut {
    middle: Vec2::new(768.0, 738.0),
    half: 610.0,
    round: 250.0,
    line: 34.0,
    rim: 64.0,
    depth: 64.0,
    car: 1340.0,
    armed: true,
};
const SMALL: Cut = Cut {
    middle: Vec2::new(768.0, 744.0),
    half: 672.0,
    round: 250.0,
    line: 72.0,
    rim: 0.0,
    depth: 48.0,
    car: 1540.0,
    armed: false,
};

fn fade(top: [f32; 4], bottom: [f32; 4], from: f32, to: f32) -> Paint<'static> {
    let [top, bottom] = [top, bottom].map(|[r, g, b, a]| Color::from_rgba(r, g, b, a).unwrap());
    let stops = vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)];
    let (from, to) = (Point::from_xy(0.0, from), Point::from_xy(0.0, to));
    Paint {
        shader: LinearGradient::new(from, to, stops, SpreadMode::Pad, Transform::identity())
            .unwrap(),
        ..Paint::default()
    }
}

fn plain([r, g, b, a]: [f32; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba(r, g, b, a).unwrap());
    paint
}

/// A square with round corners.
fn tile(middle: Vec2, half: f32, round: f32) -> Path {
    // How far from the corner the handles of a curve lie that looks like a quarter circle.
    let near = round * (1.0 - 0.552_284_8);
    let mut path = PathBuilder::new();
    for turn in 0..4 {
        let at = |x: f32, y: f32| {
            middle + Vec2::from_angle(TAU / 4.0 * turn as f32).rotate(Vec2::new(x, y))
        };
        let [start, from, to, end] = [
            at(half - round, -half),
            at(half - near, -half),
            at(half, near - half),
            at(half, round - half),
        ];
        if turn == 0 {
            path.move_to(start.x, start.y);
        } else {
            path.line_to(start.x, start.y);
        }
        path.cubic_to(from.x, from.y, to.x, to.y, end.x, end.y);
    }
    path.close();
    path.finish().unwrap()
}

fn icon(cut: &Cut) -> Pixmap {
    let mut icon = Pixmap::new(FINE, FINE).unwrap();
    let same = Transform::identity();
    let mut fill = |shape: &Path, paint: &Paint, within: Option<&Mask>| {
        icon.fill_path(shape, paint, FillRule::Winding, same, within);
    };
    let grown = |by: f32, down: f32| {
        tile(
            cut.middle + Vec2::new(0.0, down),
            cut.half + by,
            cut.round + by,
        )
    };
    // The edge: the outline pushed down step by step.
    for step in 0..=32 {
        let outline = cut.line * 0.6 * f32::from(cut.rim > 0.0) + cut.line + cut.rim;
        fill(
            &grown(outline, cut.depth * step as f32 / 32.0),
            &plain(INK),
            None,
        );
    }
    if cut.rim > 0.0 {
        fill(&grown(cut.line + cut.rim, 0.0), &plain(PAPER), None);
        fill(&grown(cut.line, 0.0), &plain(INK), None);
    }
    let face = grown(0.0, 0.0);
    let (top, bottom) = (cut.middle.y - cut.half, cut.middle.y + cut.half);
    fill(&face, &fade(YELLOW, ORANGE, top, bottom), None);

    let mut inside = Mask::new(FINE, FINE).unwrap();
    inside.fill_path(&face, FillRule::Winding, true, same);
    let sun = cut.middle + Vec2::new(0.0, 140.0);
    for ray in 0..RAYS {
        let mut path = PathBuilder::new();
        path.move_to(sun.x, sun.y);
        for side in [0.0, 0.5] {
            let far = sun + Vec2::from_angle(TAU * (ray as f32 + side) / RAYS as f32) * FINE as f32;
            path.line_to(far.x, far.y);
        }
        path.close();
        fill(&path.finish().unwrap(), &plain(RAY), Some(&inside));
    }
    // Light from above, as on the logo.
    let glow = |a: f32| [1.0, 1.0, 1.0, a];
    let shine = grown(0.0, -1.16 * cut.half);
    fill(
        &shine,
        &fade(glow(0.34), glow(0.02), top, bottom - 1.16 * cut.half),
        Some(&inside),
    );

    let (car, _) = if cut.armed {
        cast::car(&Loadout::stock(CAR))
    } else {
        cast::shell(CAR)
    };
    let angle = Angle {
        yaw: 0.55,
        pitch: 0.2,
    };
    let edge = cut.car as u32;
    let drawing = portrait::draw(&car, angle, edge as usize, edge as usize);
    let mut car = Pixmap::new(edge, edge).unwrap();
    for (to, &[r, g, b, a]) in car.pixels_mut().iter_mut().zip(drawing.rgba.as_chunks().0) {
        *to = ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    let at = cut.middle + Vec2::new(0.0, 12.0) - cut.car / 2.0;
    // Its shadow must not fall over the rim.
    icon.draw_pixmap(
        at.x as i32,
        at.y as i32,
        car.as_ref(),
        &PixmapPaint::default(),
        same,
        Some(&inside),
    );
    icon
}

/// Every pixel of the smaller picture is the mean of those it covers.
fn shrink(from: &Pixmap, size: u32) -> image::RgbaImage {
    let step = FINE / size;
    image::RgbaImage::from_fn(size, size, |x, y| {
        let mut sum = [0; 4];
        for (dx, dy) in (0..step * step).map(|i| (i % step, i / step)) {
            let p = from.pixel(x * step + dx, y * step + dy).unwrap();
            for (sum, part) in sum
                .iter_mut()
                .zip([p.red(), p.green(), p.blue(), p.alpha()])
            {
                *sum += u32::from(part);
            }
        }
        let [r, g, b, a] = sum;
        let colour = |part: u32| ((part * 255 + a / 2) / a.max(1)) as u8;
        let opacity = (a + step * step / 2) / (step * step);
        image::Rgba([colour(r), colour(g), colour(b), opacity as u8])
    })
}

fn main() {
    let folder = std::env::args().nth(1);
    let folder = PathBuf::from(folder.as_deref().unwrap_or("tools/arch/icons"));
    std::fs::create_dir_all(&folder).expect("a folder for the icons");
    let (large, small) = (icon(&LARGE), icon(&SMALL));
    for size in SIZES {
        let icon = if size > TINY { &large } else { &small };
        let file = folder.join(format!("{size}.png"));
        shrink(icon, size)
            .save(&file)
            .expect("a place for the icon");
    }
}
