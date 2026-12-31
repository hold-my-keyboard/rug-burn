//! Prints how every shell drives on every drivetrain it can carry:
//! `cargo run --release -p core_sim --example driving_table [name filter]`

#[path = "../tests/all/track/mod.rs"]
mod track;

use core_sim::prelude::*;
use track::measure::*;
use track::*;

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default().to_lowercase();
    let builds: Vec<Loadout> = builds()
        .into_iter()
        .filter(|b| title(b).to_lowercase().contains(&filter))
        .collect();
    let sprints = sprint(&builds, GroundSurface::Hardwood, 9.0);
    let rug = sprint(&builds, GroundSurface::Carpet, 9.0);
    let circles = [0.35, 0.6, 0.9].map(|share| circle(&builds, share));
    let slides = drift(&builds);
    let steps = [1.0, 2.0, 3.0, 4.0].map(|height| step(&builds, height, 0.6));
    let ramps = ramp(&builds);
    let jumps = jump(&builds);
    let slopes = slope(&builds);

    println!(
        "{:<19} {:>4} {:>5} {:>4} {:>5} | {:>4} | {:<34} | {:<14} | {:<31} | {:<9} | {:<20} | slope 15",
        "build",
        "mass",
        "0-90%",
        "top",
        "brake",
        "rug",
        "circle: speed>radius (slide, lean)",
        "drift",
        "% speed kept ^ hop, steps 1-4",
        "ramp",
        "jump",
    );
    for (n, build) in builds.iter().enumerate() {
        let s = sprints[n];
        let mass = VehicleStats::from_loadout(build).mass;
        let turn = circles
            .iter()
            .map(|c| {
                format!(
                    "{:.0}>{:.0} ({:.0},{:.0})",
                    c[n].speed, c[n].radius, c[n].slide, c[n].lean
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let climb = steps
            .iter()
            .map(|s| {
                s[n].map_or("  -     ".into(), |v| {
                    format!("{:3.0}^{:<3.1}", v.kept * 100.0, v.hop)
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "{:<19} {:>4.0} {:>5.2} {:>4.0} {:>5.0} | {:>4.0} | {:<34} | {:>2.0}±{:<2.0} {:>3.0} >{:<2.0} | {:<31} | {:>3.0}% {:<4} | {:>3.0}u {:.2}s {:>3.0}° {:<3} | {:.2} {:.2}",
            title(build),
            mass,
            s.to_90,
            s.top,
            s.brake,
            rug[n].top,
            turn,
            slides[n].angle,
            slides[n].wobble,
            slides[n].speed,
            slides[n].after,
            climb,
            ramps[n].up * 100.0,
            if ramps[n].down { "ok" } else { "FAIL" },
            jumps[n].length,
            jumps[n].seconds,
            jumps[n].worst,
            if jumps[n].landed { "ok" } else { "BAD" },
            slopes[n][0],
            slopes[n][1],
        );
    }

    println!("\nspeed after 3 s forwards / backwards");
    print!("{:<19}", "build");
    for ground in GroundSurface::ALL {
        print!(
            " {:>7}",
            format!("{ground:?}").chars().take(7).collect::<String>()
        );
    }
    println!();
    let grounds = GroundSurface::ALL.map(|ground| crawl(&builds, ground));
    for (n, build) in builds.iter().enumerate() {
        print!("{:<19}", title(build));
        for rows in &grounds {
            print!(" {:>3.0}/{:<3.0}", rows[n][0], rows[n][1]);
        }
        println!();
    }

    cores(&builds);
}

/// The three power cores in the same car: nobody wins everywhere.
fn cores(builds: &[Loadout]) {
    println!("\npower cores (same car, stock tyres)");
    println!(
        "{:<12} {:<9} {:>4} {:>5} {:>5} {:>4} | {:>5} {:>5} {:>6} | {:>4} {:>5} {:>4} | {:>7}",
        "shell",
        "core",
        "mass",
        "0-30u",
        "0-90%",
        "top",
        "boost",
        "tank",
        "refill",
        "ramp",
        "tow",
        "ram",
        "cooling",
    );
    let mut cars = Vec::new();
    for build in builds {
        if build.drivetrain != Loadout::stock(build.shell).drivetrain {
            continue;
        }
        cars.extend(PowerCore::ALL.map(|core| Loadout {
            core,
            ..build.clone()
        }));
    }
    let sprints = sprint(&cars, GroundSurface::Hardwood, 9.0);
    let (dashes, hills) = (dash(&cars), hill(&cars));
    for (n, build) in cars.iter().enumerate() {
        let (run, [first, boosted]) = (sprints[n], dashes[n]);
        let s = VehicleStats::from_loadout(build);
        let core = match build.core {
            PowerCore::HighRevBrushless => "brushless",
            PowerCore::TwinMotorTorque => "twin",
            PowerCore::NitroCapacitor => "nitro",
        };
        println!(
            "{:<12} {core:<9} {:>4.0} {first:>5.2} {:>5.2} {:>4.0} | {boosted:>5.0} {:>4.1}s {:>5.1}s | {:>4.0} {:>5.2} {:>4.2} | {:>6.0}%{}",
            build.shell.spec().name,
            s.mass,
            run.to_90,
            run.top,
            s.boost_seconds,
            s.boost_refill,
            hills[n],
            // Push at a standstill in multiples of the car's weight.
            s.drive_force * s.stall_push / (s.mass * core_sim::units::GRAVITY),
            s.ram_power,
            // What the motor leaves of the cooling for the weapons at full throttle.
            100.0 * (1.0 - s.engine_heat / s.cooling),
            if build.is_legal() {
                ""
            } else {
                "  (over budget)"
            },
        );
    }
}
