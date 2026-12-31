//! Finds cloth that comes out on the wrong side of furniture, and takes small pictures without a graphics card.
//! `BEVY_ASSET_ROOT=$PWD cargo run --profile play -p arena_bedroom --example clip`
//! `... --example clip -- --closet`: how far each garment in the closet can swing, for the lists in `clothes.rs`
//! `... --example clip -- --swing 0.3 --picture out.png --camera 196,52,254:160,44,236`
//!
//! Every cloth is cut along the surfaces of all hard things it touches (`tests/common/cloth.rs`). Cloth that goes
//! through a board falls into pieces, and the smaller ones are what one sees on the wrong side. Cloth in one plane with
//! something hard is listed too: there the two come out of each other in wedges. `--far` looks at the simpler meshes
//! that the game shows from that distance.

#[path = "../tests/all/common/cloth.rs"]
mod cloth;

use arena_bedroom::clothes::Clothes;
use arena_bedroom::level::Level;
use argh::FromArgs;
use asset_gen::look;
use asset_gen::prelude::*;
use bevy::prelude::*;
use cloth::{Net, Shape, Solids};

/// Cloth that leans on something sinks into it this far.
const SUNK: f32 = 0.3;

/// Cloth in furniture.
#[derive(FromArgs)]
struct Args {
    /// how far the viewer is away, 0 = everything in full detail
    #[argh(option)]
    far: Vec<f32>,
    /// ignore what sticks out less than this
    #[argh(option, default = "0.05")]
    least: f32,
    /// how many places are printed
    #[argh(option, default = "60")]
    lines: usize,
    /// also list hard edges that come out of cloth
    #[argh(switch)]
    pokes: bool,
    /// only things with this in their name
    #[argh(option, default = "String::new()")]
    only: String,
    /// radians by which the clothes in the closet swing; may be given several times
    #[argh(option)]
    swing: Vec<f32>,
    /// how far every garment in the closet can swing before it touches something
    #[argh(switch)]
    closet: bool,
    /// draw the room into this file instead
    #[argh(option)]
    picture: Option<String>,
    /// from where to where: x,y,z:tx,ty,tz or x,y,z:tx,ty,tz:degrees
    #[argh(option, default = "String::from(\"9,30,0:9,0,-66\")")]
    camera: String,
    /// width of the picture, its height is 5/8 of that
    #[argh(option, default = "960")]
    width: usize,
    /// draw cloth in red
    #[argh(switch)]
    mark: bool,
}

/// All clothes in the closet, swinging this far or as far as they can. Those between boxes have their hems up then.
fn closet(swing: f32, far: f32) -> Vec<Shape> {
    let clothes = Clothes::hung().0;
    let garments = clothes.iter().flat_map(|cloth| {
        let angle = swing.clamp(cloth.reach[0], cloth.reach[1]);
        let lift = if swing == 0.0 { 0.0 } else { cloth.over };
        cloth::garment(cloth, angle, lift, far)
    });
    garments.collect()
}

/// How far every garment could swing: the numbers for the lists in `clothes.rs`.
fn reaches(level: &Level) {
    let solids = Solids::between(level, cloth::CLOSET);
    for cloth in &Clothes::hung().0 {
        let deep = |angle: f32, lift: f32| solids.deepest(&cloth::garment(cloth, angle, lift, 0.0));
        let (rest, _, what) = deep(0.0, 0.0);
        println!(
            "{}: listed {:?}, hem up by {:.1}; hangs {rest:.2} deep in {what}",
            cloth.name, cloth.reach, cloth.over
        );
        for way in [-1.0, 1.0] {
            let mut free = 0.0;
            let mut stop = String::from("nothing");
            for step in 1..=40 {
                let angle = way * step as f32 * 0.01;
                let (depth, at, what) = deep(angle, cloth.over);
                if depth > SUNK {
                    stop = format!("{what}, at {at:.0}");
                    break;
                }
                free = angle;
            }
            println!("    free to {free:+.2}, then {stop}");
        }
    }
}

struct Place {
    out: f32,
    area: f32,
    open: f32,
    line: String,
}

/// Prints every bit of these cloths that comes out of something hard where one can see it.
fn list(title: &str, args: &Args, cloths: &[Shape], room: &[Shape]) {
    let mut places = Vec::new();
    let mut flush = Vec::new();
    let mut hidden = 0;
    for cloth in cloths.iter().filter(|s| s.cloth) {
        let near: Vec<&Shape> = room.iter().filter(|h| !h.cloth && h.meets(cloth)).collect();
        if near.is_empty() {
            continue;
        }
        let net = Net::new(cloth);
        for hard in near {
            let wanted = cloth.name.contains(&args.only) || hard.name.contains(&args.only);
            if !wanted {
                continue;
            }
            let (area, lo, hi) = cloth::flush(cloth, hard, room);
            if area > 0.0 {
                flush.push((
                    area,
                    format!(
                        "{} ({:?}) with {} ({:?}): area {area:.1}, {lo:.1} to {hi:.1}",
                        cloth.name, cloth.surface.kind, hard.name, hard.surface.kind
                    ),
                ));
            }
            for bit in cloth::bits(&net, hard) {
                if bit.out < args.least {
                    continue;
                }
                // The corners furthest out are the ones one sees, if any.
                let mut tips = bit.corners.clone();
                tips.sort_by(|a, b| b.distance(bit.tip).total_cmp(&a.distance(bit.tip)));
                let step = (tips.len() / 12).max(1);
                let open = tips
                    .iter()
                    .rev()
                    .step_by(step)
                    .map(|p| cloth::open(room, *p, 5.0))
                    .fold(0.0, f32::max);
                if open == 0.0 {
                    hidden += 1;
                    continue;
                }
                places.push(Place {
                    out: bit.out,
                    area: bit.area,
                    open,
                    line: format!(
                        "{} ({:?}) through {} ({:?}): out {:.2}, area {:.1}, open {:.0} %, x {:.1}..{:.1} y {:.1}..{:.1} z {:.1}..{:.1}, tip {:.1}",
                        cloth.name,
                        cloth.surface.kind,
                        hard.name,
                        hard.surface.kind,
                        bit.out,
                        bit.area,
                        open * 100.0,
                        bit.lo.x,
                        bit.hi.x,
                        bit.lo.y,
                        bit.hi.y,
                        bit.lo.z,
                        bit.hi.z,
                        bit.tip
                    ),
                });
            }
        }
    }
    places.sort_by(|a, b| (b.out * b.open).total_cmp(&(a.out * a.open)));
    let area: f32 = places.iter().map(|p| p.area).sum();
    println!(
        "\n== {title}: {} bits of cloth on the wrong side, {area:.0} square units, {hidden} more where nobody sees them",
        places.len()
    );
    for p in places.iter().take(args.lines) {
        println!("  {}", p.line);
    }
    flush.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("== flush with something hard: {}", flush.len());
    for (_, line) in flush.iter().take(args.lines) {
        println!("  {line}");
    }
}

/// Hard edges that come out of a cloth into the open.
fn pokes(args: &Args, room: &[Shape]) {
    let mut found: Vec<(usize, String)> = Vec::new();
    for hard in room.iter().filter(|s| !s.cloth) {
        let near: Vec<&Shape> = room.iter().filter(|c| c.cloth && c.meets(hard)).collect();
        if near.is_empty() {
            continue;
        }
        let net = Net::new(hard);
        for cloth in near {
            if !cloth.name.contains(&args.only) && !hard.name.contains(&args.only) {
                continue;
            }
            let (mut lo, mut hi, mut count) = (Vec3::MAX, Vec3::MIN, 0);
            for [a, b] in &net.edges {
                let [a, b] = [a, b].map(|i| net.corners[*i as usize]);
                let way = (b - a).normalize_or_zero();
                for (at, inward) in cloth.crossings(a, b) {
                    let p = a + way * at;
                    let outside = p + way * if inward { -0.15 } else { 0.15 };
                    if cloth::open(room, outside, 4.0) > 0.0 {
                        (lo, hi, count) = (lo.min(p), hi.max(p), count + 1);
                    }
                }
            }
            if count > 0 {
                found.push((
                    count,
                    format!(
                        "{} ({:?}) out of {} ({:?}): {count} edges, x {:.1}..{:.1} y {:.1}..{:.1} z {:.1}..{:.1}",
                        hard.name,
                        hard.surface.kind,
                        cloth.name,
                        cloth.surface.kind,
                        lo.x,
                        hi.x,
                        lo.y,
                        hi.y,
                        lo.z,
                        hi.z
                    ),
                ));
            }
        }
    }
    found.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    println!("\n== hard edges that come out of cloth: {}", found.len());
    for (_, line) in found.iter().take(args.lines) {
        println!("  {line}");
    }
}

fn triple(text: &str) -> Vec3 {
    let v: Vec<f32> = text
        .split(',')
        .map(|n| n.trim().parse().expect("a number"))
        .collect();
    Vec3::new(v[0], v[1], v[2])
}

/// A plain picture: the colours of the surfaces, light from the viewer and from above.
fn picture(args: &Args, file: &str, shapes: &[Shape]) {
    let mut views = args.camera.split(':');
    let eye = triple(views.next().unwrap_or("0,0,0"));
    let goal = triple(views.next().unwrap_or("0,0,-1"));
    let angle: f32 = views.next().map_or(55.0, |a| a.parse().expect("degrees"));
    let camera = Transform::from_translation(eye).looking_at(goal, Vec3::Y);
    let (width, height) = (args.width, args.width * 5 / 8);
    let zoom = (angle.to_radians() / 2.0).tan() / height as f32 * 2.0;
    let sun = Vec3::new(0.3, 0.9, 0.35).normalize();
    let pixel = |x: usize, y: usize| -> [u8; 3] {
        let across = (x as f32 + 0.5 - width as f32 / 2.0) * zoom;
        let up = (height as f32 / 2.0 - y as f32 - 0.5) * zoom;
        let way = (camera.rotation * Vec3::new(across, up, -1.0)).normalize();
        let Some((far, front, shape, normal)) = cloth::look(shapes, eye, way, 900.0) else {
            return [20, 20, 30];
        };
        let tint = look::look(shape.surface).color;
        let mut color = Vec3::new(tint.red, tint.green, tint.blue);
        if args.mark && shape.cloth {
            color = Vec3::new(0.8, 0.05, 0.05);
        }
        let mut light = 0.18 + 0.45 * normal.dot(-way).max(0.0) + 0.55 * normal.dot(sun).max(0.0);
        // Shadows make it plain what lies on what.
        let at = eye + way * far + normal * 0.03;
        if cloth::look(shapes, at, sun, 30.0).is_some() {
            light *= 0.6;
        }
        if !front {
            light *= 0.4;
        }
        let shown = Color::linear_rgb(color.x * light, color.y * light, color.z * light);
        shown.to_srgba().to_u8_array_no_alpha()
    };
    let mut rows = vec![0u8; width * height * 3];
    let next = std::sync::Mutex::new(rows.chunks_mut(width * 3).enumerate());
    std::thread::scope(|scope| {
        for _ in 0..12 {
            scope.spawn(|| {
                while let Some((y, row)) = next.lock().ok().and_then(|mut n| n.next()) {
                    for (x, out) in row.chunks_mut(3).enumerate() {
                        out.copy_from_slice(&pixel(x, y));
                    }
                }
            });
        }
    });
    image::save_buffer(
        file,
        &rows,
        width as u32,
        height as u32,
        image::ColorType::Rgb8,
    )
    .expect("a picture");
    println!("{file}");
}

fn main() {
    let mut args: Args = argh::from_env();
    if args.far.is_empty() {
        args.far.push(0.0);
    }
    if args.swing.is_empty() {
        args.swing.push(0.0);
    }
    let level = Level::build(Detail::Full);
    for problem in &level.problems {
        println!("PROBLEM {problem}");
    }
    if args.closet {
        reaches(&level);
        return;
    }
    for far in args.far.clone() {
        let mut room = cloth::room(&level, far);
        if let Some(file) = &args.picture {
            for prop in &level.props {
                for part in &level.toys[prop.toy].toy.piece.parts {
                    let mut part = part.clone();
                    part.transform = prop.home * part.transform;
                    room.extend(Shape::new(&part, far));
                }
            }
            room.extend(closet(args.swing[0], far));
            picture(&args, file, &room);
            return;
        }
        println!("{} parts, seen from {far}", room.len());
        list(&format!("the room from {far}"), &args, &room, &room);
        for swing in args.swing.clone() {
            let clothes = closet(swing, far);
            list(
                &format!("the closet, swinging by {swing}, from {far}"),
                &args,
                &clothes,
                &room,
            );
        }
        if args.pokes {
            pokes(&args, &room);
        }
    }
}
