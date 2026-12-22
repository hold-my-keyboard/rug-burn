//! Looks at the generated textures without the game.
//!
//! ```text
//! cargo run --profile play -p asset_gen --example texture_sheet -- [options] [KIND ...]
//!   --size 1024       size the game would ask for (some kinds are made finer)
//!   --out DIR         where the pictures go (default captures/textures)
//!   --seed N          variant
//!   --tint RRGGBB     tint colour applied where the mask says so (default: a red for kinds that
//!                     are white by themselves)
//!   --light 0.7       height of the light, 0 is raking
//!   --eye 6           height of the camera of the ground view in cm
//!   --all             every kind
//!   --sheet           one contact sheet of everything asked for, instead of detail pictures: per kind
//!                     the whole tile and, right of it, a piece at one texel per pixel
//!   --decals          the sticker atlas, drawn as the game does
//!   --time            make, compress, store and load everything, and print how long it takes
//! ```
//!
//! Per kind it writes `KIND_tile.png` (repeated 2 x 2, to see seams), `KIND_close.png` (every texel is
//! one pixel, with a centimetre bar), `KIND_view.png` (from the height of a toy car) and
//! `KIND_maps.png` (albedo, normal, occlusion/roughness/metallic, height).

use asset_gen::surface::{Surface, SurfaceKind};
use asset_gen::textures::{self, maps, mips, preview, recipe};
use std::path::PathBuf;
use std::time::Instant;

/// Edge of a picture on the contact sheet.
const CELL: usize = 400;

struct Options {
    size: u32,
    out: PathBuf,
    seed: u8,
    tint: Option<[f32; 3]>,
    light: f32,
    eye: f32,
    all: bool,
    sheet: bool,
    decals: bool,
    time: bool,
    names: Vec<String>,
}

fn parse() -> Options {
    let mut o = Options {
        size: 1024,
        out: PathBuf::from("captures/textures"),
        seed: 0,
        tint: None,
        light: 0.7,
        eye: 6.0,
        all: false,
        sheet: false,
        decals: false,
        time: false,
        names: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut number = |default: f32| {
            args.next()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(default)
        };
        match a.as_str() {
            "--size" => o.size = number(1024.0) as u32,
            "--seed" => o.seed = number(0.0) as u8,
            "--light" => o.light = number(0.7),
            "--eye" => o.eye = number(6.0),
            "--out" => o.out = PathBuf::from(args.next().unwrap_or_default()),
            "--tint" => {
                if let Ok(v) = u32::from_str_radix(&args.next().unwrap_or_default(), 16) {
                    o.tint = Some(textures::color::hex(v));
                }
            }
            "--all" => o.all = true,
            "--sheet" => o.sheet = true,
            "--decals" => o.decals = true,
            "--time" => o.time = true,
            other => o.names.push(other.to_lowercase()),
        }
    }
    o
}

/// Times the first start and the second one, the way the game loads.
fn time_everything(size: u32) {
    let t = Instant::now();
    textures::preload(size, &|done, total| {
        if done == total {
            println!("{total} sets");
        }
    });
    println!("all sets ready after {:.1} s", t.elapsed().as_secs_f32());
    let t = Instant::now();
    let all = textures::required_surfaces();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bytes = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(s) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    if let Some(set) = textures::texture_set(*s, size) {
                        let sum: usize = [Some(&set.albedo), Some(&set.normal), Some(&set.orm)]
                            .into_iter()
                            .chain([set.height.as_ref()])
                            .flatten()
                            .filter_map(|i| i.data.as_ref().map(Vec::len))
                            .sum();
                        bytes.fetch_add(sum, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
    });
    println!(
        "loaded again in {:.2} s, {} MB",
        t.elapsed().as_secs_f32(),
        bytes.into_inner() >> 20
    );
}

fn main() {
    let o = parse();
    if o.time {
        time_everything(o.size);
        return;
    }
    std::fs::create_dir_all(&o.out).expect("output folder");
    if o.decals {
        let picture = preview::decals();
        picture.save(&o.out.join("decals.png")).expect("save");
        return;
    }
    let kinds: Vec<SurfaceKind> = SurfaceKind::ALL
        .iter()
        .copied()
        .filter(|k| o.all || o.names.contains(&k.name().to_lowercase()))
        .collect();
    if kinds.is_empty() {
        println!("no kind asked for; names are:");
        for k in SurfaceKind::ALL {
            print!("{} ", k.name());
        }
        println!();
        return;
    }
    let mut thumbs = Vec::new();
    let started = Instant::now();
    for kind in kinds {
        let size = recipe::scaled_size(kind, o.size);
        let t = Instant::now();
        let Some(m) = textures::generate_maps(kind, o.seed, size) else {
            println!("{:<14} no texture", kind.name());
            continue;
        };
        let made = t.elapsed();
        let tile = m.tile;
        let f = maps::finish(m);
        let a = preview::averages(&f.level);
        let look = asset_gen::look::look(Surface::new(kind));
        println!(
            "{:<14} {size:>4} px {:>5.0} ms   albedo {:.3} {:.3} {:.3} (look {:.3} {:.3} {:.3})  rough {:.2} ({:.2})  metal {:.2} ({:.2})  mask {:.2}  depth {:.3} cm",
            kind.name(),
            made.as_secs_f32() * 1000.0,
            a.albedo[0],
            a.albedo[1],
            a.albedo[2],
            look.color.red,
            look.color.green,
            look.color.blue,
            a.roughness,
            look.roughness,
            a.metallic,
            look.metallic,
            a.mask,
            f.depth
        );
        let white = look.color.red > 0.99 && look.color.blue > 0.99;
        let tint = o
            .tint
            .unwrap_or(if white { [0.62, 0.03, 0.02] } else { [1.0; 3] });
        let lit = preview::lit(&f, tile, tint, o.light);
        if o.sheet {
            let n = lit.width;
            thumbs.push((kind, lit.shrunk_to(512)));
            thumbs.push((kind, lit.crop(n / 3, n / 3, CELL, CELL)));
            continue;
        }
        let name = if o.seed == 0 {
            kind.name().to_owned()
        } else {
            format!("{}{}", kind.name(), o.seed)
        };
        let save = |picture: &preview::Picture, what: &str| {
            let path = o.out.join(format!("{name}_{what}.png"));
            picture.save(&path).expect("save");
        };
        let n = f.level.n;
        save(&lit.shrunk_to(700).tiled(2, 2), "tile");
        let c = n.min(1024);
        let per_cm = n as f32 / tile;
        save(
            &lit.crop((n - c) / 2, (n - c) / 2, c, c).with_ruler(per_cm),
            "close",
        );
        let half = n.min(1024) / 2;
        let mut mosaic = preview::Picture::new(2 * half, 2 * half);
        mosaic.blit(&preview::albedo(&f.level, tint).shrunk_to(half), 0, 0);
        mosaic.blit(&preview::normals(&f.level).shrunk_to(half), half, 0);
        mosaic.blit(&preview::orm(&f.level).shrunk_to(half), 0, half);
        mosaic.blit(&preview::height(&f.level).shrunk_to(half), half, half);
        save(&mosaic, "maps");
        let depth = f.depth;
        let view = preview::ground_view(
            &mips::chain(f.level, &f.threads),
            depth,
            tile,
            tint,
            o.light,
            preview::Eye {
                height: o.eye,
                pitch: 0.42,
                fov: 0.8,
            },
            (1280, 720),
        );
        save(&view, "view");
    }
    if o.sheet && !thumbs.is_empty() {
        let cols = 4;
        let rows = thumbs.len().div_ceil(cols);
        let mut sheet = preview::Picture::new(cols * CELL, rows * CELL);
        for (i, (_, picture)) in thumbs.iter().enumerate() {
            let piece = picture.crop(0, 0, CELL, CELL);
            sheet.blit(&piece, i % cols * CELL, i / cols * CELL);
        }
        sheet.save(&o.out.join("sheet.png")).expect("save");
        let names: Vec<_> = thumbs.iter().step_by(2).map(|(k, _)| k.name()).collect();
        println!("sheet.png, left to right: {}", names.join(" "));
    }
    println!("total {:.1} s", started.elapsed().as_secs_f32());
}
