//! Prints ground heights of one soft item or of the whole level on a grid, for lining things up.
//! `cargo run -p arena_bedroom --example probe -- --soft bedding --x -60,120 --z -110,150 --step 10`

use arena_bedroom::level::{Level, world::StaticWorld};
use argh::FromArgs;
use asset_gen::prelude::Detail;

/// Height grid.
#[derive(FromArgs)]
struct Args {
    /// soft item to look at instead of the room
    #[argh(option)]
    soft: Option<String>,
    /// range in x, "from,to"
    #[argh(option)]
    x: String,
    /// range in z, "from,to"
    #[argh(option)]
    z: String,
    /// distance between samples
    #[argh(option, default = "10.0")]
    step: f32,
    /// look down from this height
    #[argh(option, default = "240.0")]
    top: f32,
}

fn range(text: &str) -> (f32, f32) {
    let mut it = text.split(',').filter_map(|n| n.trim().parse::<f32>().ok());
    (it.next().unwrap_or(0.0), it.next().unwrap_or(0.0))
}

fn main() {
    let args: Args = argh::from_env();
    let solids = match &args.soft {
        Some(name) => asset_gen::soft::piece(name, Detail::SolidsOnly).solids,
        None => Level::build(Detail::SolidsOnly).piece.solids,
    };
    println!("{} solids", solids.len());
    let world = StaticWorld::new(&solids);
    let ((x0, x1), (z0, z1)) = (range(&args.x), range(&args.z));
    print!("  z\\x");
    let columns = ((x1 - x0) / args.step).round() as i32;
    for i in 0..=columns {
        print!("{:6.0}", x0 + i as f32 * args.step);
    }
    println!();
    for j in 0..=((z1 - z0) / args.step).round() as i32 {
        let z = z0 + j as f32 * args.step;
        print!("{z:5.0}");
        for i in 0..=columns {
            match world.ground(x0 + i as f32 * args.step, z, args.top) {
                Some((y, _)) => print!("{y:6.1}"),
                None => print!("     -"),
            }
        }
        println!();
    }
}
