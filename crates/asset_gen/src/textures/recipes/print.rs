//! Printed and hand-made sheets: posters, school papers, book covers, a board game. Every sheet is one
//! texture (seed 0 to 3 of [`SurfaceKind::Print`]) with several pictures on it.
//!
//! ```
//! use asset_gen::textures::prints;
//! let picture = prints::poster(2);
//! // The surface to use, and where the corners of a flat piece of paper look on it.
//! let surface = picture.surface();
//! let upper_left = picture.uv(0.0, 0.0);
//! let lower_right = picture.uv(1.0, 1.0);
//! assert!(lower_right.x > upper_left.x && lower_right.y > upper_left.y);
//! # let _ = surface;
//! ```

mod covers;
mod crumbs;
mod games;
mod homework;
mod papers;
mod posters;
mod small;

use crate::surface::{Surface, SurfaceKind};
use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::rect;
use crate::textures::color::{hex, scale};
use crate::textures::ink::Ink;
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{mix3, sat, smooth};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use bevy::math::Vec2;

/// Edge of every sheet in centimetres: the tile of [`SurfaceKind::Print`].
pub const SHEET: f32 = 64.0;
pub const SHEETS: u8 = 4;

const POSTERS: u8 = 0;
const PAPERS: u8 = 1;
const COVERS: u8 = 2;
const GAMES: u8 = 3;

/// One picture and its place on a sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    pub sheet: u8,
    /// Upper left corner in centimetres.
    pub at: Vec2,
    /// Width and height in centimetres. A piece of paper of this size shows the picture at its natural
    /// scale; any other size stretches it.
    pub size: Vec2,
}

impl Print {
    const fn new(sheet: u8, at: [f32; 2], size: [f32; 2]) -> Self {
        Self {
            sheet,
            at: Vec2::new(at[0], at[1]),
            size: Vec2::new(size[0], size[1]),
        }
    }

    pub const fn surface(&self) -> Surface {
        Surface::new(SurfaceKind::Print).seeded(self.sheet)
    }

    /// Texture coordinates in centimetres, as meshes store them. `x` runs from 0 at the left edge to 1
    /// at the right one, `y` from 0 at the top to 1 at the bottom. A hair of the edge is left out, so
    /// that far-away versions do not mix with the neighbour.
    pub fn uv(&self, x: f32, y: f32) -> Vec2 {
        const EDGE: f32 = 0.06;
        let inner = self.size - Vec2::splat(2.0 * EDGE);
        self.at + Vec2::splat(EDGE) + inner * Vec2::new(x, y)
    }

    /// Width divided by height.
    pub fn aspect(&self) -> f32 {
        self.size.x / self.size.y
    }
}

/// Posters, made for 50 x 70 cm: the dresser as a travel destination, a field guide to crumbs, the rug
/// grand prix, and a space programme that starts at bedtime.
pub const POSTER_COUNT: usize = 4;

pub fn poster(index: usize) -> Print {
    let [w, h] = posters::POSTER;
    let (i, j) = (index % 2, index / 2 % 2);
    let at = [0.3 + (w + 0.4) * i as f32, 0.3 + (h + 0.4) * j as f32];
    Print::new(POSTERS, at, posters::POSTER)
}

/// Right edge of the posters.
const SIDE: f32 = 46.4;

/// A wall calendar, 17 x 24 cm.
pub const fn calendar() -> Print {
    Print::new(POSTERS, [SIDE, 0.3], small::CALENDAR)
}

/// "Caution, small cars", 17 x 12 cm.
pub const fn sign() -> Print {
    Print::new(POSTERS, [SIDE, 24.8], small::SIGN)
}

/// Greetings from under the bed, 17 x 11.6 cm.
pub const fn postcard() -> Print {
    Print::new(POSTERS, [SIDE, 37.3], small::POSTCARD)
}

/// Good for one push, 17 x 7.4 cm.
pub const fn voucher() -> Print {
    Print::new(POSTERS, [SIDE, 49.4], small::VOUCHER)
}

/// Pages, 21 x 29.7 cm each: a family drawing in crayon, a secret plan, a maths test, an apology, a
/// table of lap times, and a map of the room.
pub const PAPER_COUNT: usize = 6;

pub fn paper(index: usize) -> Print {
    let [w, h] = papers::SIZE;
    let (i, j) = (index % 3, index / 3 % 2);
    let at = [0.2 + (w + 0.2) * i as f32, 1.0 + (h + 1.0) * j as f32];
    Print::new(PAPERS, at, papers::SIZE)
}

/// Book covers, 15.6 x 20.8 cm each. Fronts only.
pub const COVER_COUNT: usize = covers::COUNT;

pub fn cover(index: usize) -> Print {
    let [w, h] = covers::COVER;
    let (i, j) = (index % 4, index / 4 % 3);
    let at = [0.2 + (w + 0.35) * i as f32, 0.3 + (h + 0.35) * j as f32];
    Print::new(COVERS, at, covers::COVER)
}

/// The board of "Detour", 40 x 40 cm.
pub const fn board() -> Print {
    Print::new(GAMES, [0.4, 0.4], games::BOARD)
}

/// Cards that belong to the board, 6.2 x 9.2 cm. Index 0 is the back.
pub const CARD_COUNT: usize = games::CARDS;

pub fn card(index: usize) -> Print {
    let [w, h] = games::CARD;
    let index = index % CARD_COUNT;
    let at = [
        0.6 + (w + 0.8) * (index % 6) as f32,
        41.6 + (h + 0.8) * (index / 6) as f32,
    ];
    Print::new(GAMES, at, games::CARD)
}

/// A sheet of stickers, some of them gone, 21 x 27 cm.
pub const fn stickers() -> Print {
    Print::new(GAMES, [42.0, 0.4], games::STICKERS)
}

/// The layers of one sheet. Each is made of something else.
pub struct Sheet {
    /// Offset print: flat, opaque.
    pub ink: Canvas,
    /// Ballpoint and felt pen: sinks in a little.
    pub marker: Canvas,
    /// Shiny grey, breaks up on the grain.
    pub pencil: Canvas,
    /// Wax on top of the grain.
    pub crayon: Canvas,
}

impl Sheet {
    fn new(ctx: &Ctx) -> Self {
        let density = ctx.n as f32 / ctx.tile;
        let layer = |used: bool| {
            // A layer nobody draws on is a single empty pixel.
            let density = if used { density } else { 1.0 / ctx.tile };
            Canvas::new([ctx.tile, ctx.tile], density)
        };
        let by_hand = ctx.seed == u32::from(PAPERS);
        Self {
            ink: layer(true),
            marker: layer(by_hand),
            pencil: layer(by_hand),
            crayon: layer(by_hand),
        }
    }

    /// Draws a picture at its place, and nothing outside of it.
    fn put(&mut self, print: Print, draw: impl FnOnce(&mut Self)) {
        // All layers move together; each one clips for itself while it is drawn on.
        let at = [print.at.x, print.at.y];
        let frame = rect(0.0, 0.0, print.size.x, print.size.y);
        let [ink, marker, pencil, crayon] = [
            &mut self.ink,
            &mut self.marker,
            &mut self.pencil,
            &mut self.crayon,
        ];
        for layer in [ink, marker, pencil, crayon] {
            layer.enter(at, &frame);
        }
        draw(self);
        for layer in [
            &mut self.ink,
            &mut self.marker,
            &mut self.pencil,
            &mut self.crayon,
        ] {
            layer.leave();
        }
    }
}

fn draw(ctx: &Ctx) -> Sheet {
    let mut s = Sheet::new(ctx);
    match ctx.seed as u8 {
        POSTERS => {
            for i in 0..POSTER_COUNT {
                s.put(poster(i), |s| posters::draw(s, i));
            }
            for (i, print) in [calendar(), sign(), postcard(), voucher()]
                .into_iter()
                .enumerate()
            {
                s.put(print, |s| small::draw(s, i));
            }
        }
        PAPERS => {
            for i in 0..PAPER_COUNT {
                s.put(paper(i), |s| papers::draw(s, i));
            }
        }
        COVERS => {
            for i in 0..COVER_COUNT {
                s.put(cover(i), |s| covers::draw(s, i));
            }
        }
        _ => {
            s.put(board(), games::board);
            s.put(stickers(), games::stickers);
            for i in 0..CARD_COUNT {
                s.put(card(i), |s| games::card(s, i));
            }
        }
    }
    s
}

/// What the picture is printed on.
struct Stock {
    white: [f32; 3],
    rough: f32,
    /// How rough printed areas are.
    ink: f32,
    /// Strength of the paper's own structure.
    grain: f32,
}

const fn stock(sheet: u8) -> Stock {
    match sheet {
        POSTERS => Stock {
            white: [0.86, 0.85, 0.81],
            rough: 0.5,
            ink: 0.38,
            grain: 0.5,
        },
        PAPERS => Stock {
            white: [0.88, 0.86, 0.79],
            rough: 0.88,
            ink: 0.8,
            grain: 1.0,
        },
        COVERS => Stock {
            white: [0.86, 0.85, 0.82],
            rough: 0.3,
            ink: 0.27,
            grain: 0.35,
        },
        _ => Stock {
            white: [0.86, 0.85, 0.81],
            rough: 0.46,
            ink: 0.42,
            grain: 0.7,
        },
    }
}

pub fn sheet(ctx: &Ctx) -> Maps {
    let layers = draw(ctx);
    let stock = stock(ctx.seed as u8);
    let papers = ctx.seed == u32::from(PAPERS);
    let flat = |rough, sheer| Ink {
        rough,
        metal: 0.0,
        thick: 0.0002,
        sheer,
    };
    let (ink, pen) = (flat(stock.ink, 0.0), flat(0.62, 0.25));
    let wax = Ink {
        rough: 0.42,
        metal: 0.0,
        thick: 0.0022,
        sheer: 0.0,
    };
    let graphite = Ink {
        rough: 0.5,
        metal: 0.2,
        thick: 0.0,
        sheer: 0.35,
    };
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 900,
            length: (0.3, 7.0),
            width: (0.004, 0.012),
            strength: (0.05, 0.6),
            bend: 0.5,
            ..Scratches::default()
        },
        1,
    );
    let creases = wear::scratches(
        ctx,
        &Scratches {
            count: 46,
            length: (0.8, 6.0),
            width: (0.012, 0.045),
            strength: (0.2, 0.8),
            bend: 0.4,
            ..Scratches::default()
        },
        2,
    );
    let prints = wear::fingerprints(ctx, 26, 3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let felt = ctx.fbm(u, v, 0.06, 2, 4);
        let grain = ctx.fbm(u, v, 0.035, 2, 5);
        let wave = ctx.fbm(u, v, 7.0, 2, 6);
        let mut t = Texel {
            albedo: scale(
                stock.white,
                1.0 + stock.grain * (0.012 * felt + 0.01 * grain),
            ),
            mask: 0.0,
            height: stock.grain * (0.0012 * felt + 0.0008 * grain) + 0.02 * wave,
            rough: stock.rough,
            ..Texel::default()
        };
        ink.print(&mut t, &layers.ink, p.x, p.y, 1.0);
        if papers {
            // Pens skip a little, graphite sits on the hills, wax only on the highest ones.
            pen.print(&mut t, &layers.marker, p.x, p.y, 0.95 + 0.12 * grain);
            let hills = smooth(-0.35, 0.3, grain + 0.4 * felt);
            graphite.print(&mut t, &layers.pencil, p.x, p.y, 0.55 + 0.45 * hills);
            let tops = smooth(-0.32, 0.05, 0.75 * felt + 0.6 * grain);
            wax.print(&mut t, &layers.crayon, p.x, p.y, 0.12 + 0.85 * tops);
        }
        // Creases break the ink and show the white below.
        t.albedo = mix3(t.albedo, hex(0xe9e4d8), 0.5 * creases[i] + 0.06 * marks[i]);
        t.height -= 0.004 * creases[i] + 0.0004 * marks[i];
        t.rough =
            sat(t.rough + 0.22 * creases[i] + 0.1 * marks[i] + 0.1 * prints[i] * (1.0 - t.rough));
        // Prints are always white, see [`Print::surface`], so the mask changes nothing. A full one is
        // compressed better and faster than an empty one.
        t.mask = 1.0;
        t
    });
    maps.cavities.clear();
    maps.faint = true;
    maps
}
