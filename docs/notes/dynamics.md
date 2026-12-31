# Driving

Files: `crates/core_sim/src/vehicle/`, `lanes.rs`, `feel.rs`, `stats.rs`, `surface.rs`, the numbers in
`shells.rs` and `vehicle/handling.rs`, `tests/all/{driving,planted,hazards,loaders}.rs`, `tests/all/track/`,
`examples/{driving_table,hands_table,trace}.rs`.

## What it should feel like

Heavy full-size cars that somebody shrank, not toys flicked across the floor. The first version was honest about
the scale: 80 to 105 units/s, every edge a jump, every crash a tumble. That was right and no fun, because nobody could
line up with a track. Since December 2026 everything runs at about 60 % of that pace (light cars 50 to 60 units/s,
crawlers 40, rigs 45, tanks 28), cars stay on the ground, and a key always means the same turn.

* **They go where they are pointed.** The steering asks for a turn that the tyres can hold, the body follows it, and
  only the handbrake lets the tail go. What tells the classes apart is weight, momentum and how long the steering
  takes, not how hard they are to keep on the road.
* **Bumps are not jumps, crashes are not explosions.** Whoever wants to fly takes a ramp at speed.
* **Judge it with hands.** Bots steer sixty times a second by any amount and get along with cars that no person can
  drive. `examples/hands_table.rs` has a driver who is a fifth of a second late and has keys that are down or up.

## How a tick works

`SimSet::Control`, in this order:

1. `trample::set_crash_boxes`: cars that are flat or on a fork stop bumping into others.
2. `jets::jump`, `recover::self_right`: jump jets and dodges; back onto the wheels.
3. `tools::work_tools`: Forkful's fork and Skiff's claw.
4. `controller::drive`: reads the ground, then the driver, then pushes.
   * `footing.rs`, `find_ground`: every wheel looks down with a fan of 1 to 7 rays and rests like a circle
     on whatever holds it highest, edges between two rays included (`suspension::probe`). A corner that is
     about to hit a step gets the upward speed that takes it over in time (`suspension::hoist`). What
     counts as a step is said by `is_step`: nothing that rolls, and nothing made of `PlasticTrack`. Ground
     steeper than 70 degrees (`SHEER`) carries no wheel, except on `PlasticTrack`; the ray looks past it for the
     floor beside it.
   * `car.rs`, `Car::legs` and `Car::outside`: motor, brakes, steering, helpers.
   * `solve::tick`: eight small steps on springs and tyres, so the car stays quiet at 60 ticks. The mean
     push goes to the physics engine, the opposite one to whatever carries the wheels.
5. `turret::turn_turrets`.

After the physics step: `absorb.rs` takes back most of what the crash did (see below), then
(`SimPostSet::Impacts`, authority) weight on a roof raises `Status::squash`.

Nothing lives outside of components and `ArenaClock`; the same inputs give the same drive (tested). All
maths that touches the state goes through `bevy::math::ops`.

## Ideas worth knowing

* **Springs**: 0 is the rest position. A wheel moves up by its `travel` and hangs down by 55 % of it
  (`WheelSpec::droop`), that is about where its spring has nothing left to push with. The picture follows
  `WheelState::compression` and needs no limit of its own.
* **Tyres** (`tyre.rs`): the rubber is dragged from where it gripped (`WheelState.bite`), 1 is the best push,
  more slides. Because the drag is remembered, a parked car stays where it is on a slope, without creeping.
* **Weight**: grip grows less than load (`load_exponent`), so weight moving outwards costs grip. Lean and squat are
  turned down to a share of the truth, and a car that leans out of the ground is turned back to it
  (`Car::upright`). Only one that creeps over an edge tips.
* **Steering** (`assist::turn_rate`): full stick asks for the turn of the class at this speed (`Handling::turn`), as
  long as the lock gets there and the tyres hold it with a fifth to spare. The stick itself is slow (`steer_rate`):
  quick up to half, slower from there, so a tapped key is a correction and a held one a turn. `assist::follow` makes
  the body do it, and keeps a car straight that somebody ran into.
* **The handbrake** is the only way to slide. The tail comes round at `Drift.tight` rad/s until it is `Drift.angle` out;
  meanwhile the tyres have no say in the turning (`Outside::steady`), or it would come all the way round.
  `Drift.glide` gives back speed the slide costs. Going straight the motor cannot spin the wheels (`Car::wheelspin`).
* **Without steering wheels** (`assist::pivot_rate`): tracks, rollers and the hover shell turn at their own rate, also
  on the spot. What the tracks scrub sideways is taken out while somebody steers (`PIVOT_FREE`). Without that a tank
  turns ten times slower than it should, because friction eats a gentle turn whole.
* **Pressed down** (`assist::press`): up to 0.8 g more at top speed. The springs know about it, so the ride height
  stays.
* **Sticking to the ground** (`assist::stick`): a car whose wheels have just left the ground is pulled back with up to
  2.2 g, as long as it is lower than 1.6 to 4.2 units and rises slower than 9.5 to 13 units/s. A bump, a book or a seam
  does not make it fly, a ramp at speed does. A hop and a car on somebody's tool are let go.
* **Crashes** (`absorb.rs`): the physics engine is right that a toy car hops and tumbles when it hits a block. 30 % of
  the speed upwards and of the tumbling is left, half of the turning, each with a limit. Loose toys get out of the way
  and give back 65 % of the speed they cost. An edge that is only a little higher than the wheels climb is
  driven over instead of run into.
* **Walls**: whoever stays on the gas with the nose against a wall comes round and drives on along it
  (`Car::comes_round`), the way the stick says or else the shorter one.
* **Lane help** (`lanes.rs`): for people only. Within 52 units of a track, a ramp or a bridge, and on it, the steering
  is pulled toward its middle if the car is clearly going there. It is a hand on the wheel, not a rail: it lets go of
  whoever steers against it for a tenth of a second. The level tells where the lanes are (`ArenaInfo::lanes`).
* **The sliders** (`feel.rs`, Settings, Driving): multipliers on speed, grip, steering, weight and bounce for all cars of
  the match, bots included. 1 is the game as it is meant to be. Online everybody drives by the same rules, so there
  they do nothing.
* **Air**: the car turns its wheels to the ground below. The brake lifts the nose, the stick turns it, the handbrake
  gives the stick and the throttle to stunts.
* **Two bodies per car**: the hull (`Layer::Vehicle`) meets room, props and shots. Its lower edges are cut (`chin`)
  and its bumpers end at hub height, so what the wheels can climb passes below. The crash box
  (`Layer::CrashBox`, a child) meets other cars. It has upright faces down to the floor, so nobody drives up a nose.
* **Driving over cars**: tanks and crawlers lift their nose over cars 2.5 times lighter that they meet at 12 units/s or
  more. Slower they push. Who is flat and what it costs is decided by combat.
* **A flat car** (`Status::squash` from 0.6 on) has no motor and a crash box of 28 % of its height, but it stays on
  its wheels. The client presses the picture down around the feet of the wheels. If the body sank as well, small cars
  would vanish in the floor.
* **Rails** hold a car, nobody is helped over them. Up to the first test the climbing help took them for steps and
  lifted light cars out of the curves. Track pieces must therefore begin flush with the ground or with a ramp.
* **Back on the wheels** (`recover.rs`): a car on its side is nudged, then jumps, then is set down. The `flip` key also
  frees a slow car on its wheels. If some of them hang over an edge the jump goes to the side of those that stand
  (`to_firm_ground`): a tank that lies on an edge with its belly cannot drive away.
* **Crests**: a car leaves the ground where the road bends down faster than it can fall, above about
  `sqrt(GRAVITY * length / change of grade)`. A climb of 0.46 that ends within 12 units throws everything over 32 units/s;
  a gentler one is caught by the pull to the ground.
* **Marbles and pencils** cost grip under the wheel and leave the tyres skating for 0.32 s, the rear more than the
  front. While a light car skates or is oiled nobody catches its slide. Tracks and wheels over 1 unit feel a third.
* **Boost** lifts a car by at most 0.6 g, except on `PlasticTrack`. Otherwise light cars fly up walls. For the same
  reason tyres lose their grip on anything steeper than 60 to 78 degrees that is not stunt track.
* **On a tool** (`tools::Held`): a car on a fork or a line hangs more than it stands. A quarter of its grip is left and
  nothing presses it down. The cargo follows only the turning of the loader and not its nodding, or both shake.
* **Rays can fail.** parry3d 0.31.1 gives up with a panic when a long ray grazes a small convex body just so. Everything
  goes through `space.rs`, which asks again from a hair beside. Never use Avian's `SpatialQuery` directly.

## Jumping and flying

`jets.rs`, numbers per class in `handling.rs` (`hop`, `Air::lift`, `rocket`, `turn`). `VehicleState::leap` is what a car
remembers between a jump and the landing; it is part of `NetPose`, so that a prediction that runs again jumps in the same tick.

* `Leap::flying` is set by a jump. After 0.3 s in the air it is also set for a person, and for whoever lifts the nose. Until
  then, and for bots, the air is what it was: the car turns its wheels to the ground and the boost lifts no more than 0.6 g.
* **A person steers by looking** (`DriveInput::guide`, `heading_yaw`, `heading_pitch`, `jets::track`). The client sends the view,
  and in flight the camera no longer follows the car but the hands (`CameraRig::fly`). The handbrake lets go of the nose; after
  that the view returns to the nose first, or the car would turn to whatever was shot at last (`CameraRig::free`).
* `AIR_GRIP`: a boosting car loses the speed that does not go along its nose. Without it cars drift sideways and hardly climb,
  however strong the rocket is.
* The push of the boost in flight is counted in weights of the car. The tank does not refill before the wheels are down.
* Falling without boost, below 9 units, the wheels turn to the ground whatever the view does.
* `tools/game test core_sim flight:: --no-capture` prints what one tank does for a car that looks 43 degrees up: tanks get 78
  to 92 high, everybody else from 148 up to the ceiling at 250.
* `places::fuel` lays the small bottles: first where a jump of the road graph begins, then evenly, 56 apart. `TRAILS` hang
  between the furniture.
* Bots do not fly. They leave the pickups in the air and the small bottles alone, but take what they drive over; buggies and
  muscle cars still hop over mines.
* A race needs every gate in order. A flight saves the road between two gates, not the gates.
* **The powerslide** (`assist::powerslide`, `Car::slide`): `DriveInput::strafe` on tyres, from 10 units/s on and on the gas. The
  body swings out to the class's drift angle and then turns only as fast as its path bends; the steering changes the angle by
  half. Tracks turn hard with the same keys, rollers swing the tail out (`side_keys` in `input/mod.rs`), and `Car::power_turn`
  whips whoever goes sideways and steers on the gas around, hovercraft too.

## The class action

| Class | `action` |
| --- | --- |
| Forkful | tap: scoop up a prop or a car up to 95 % of its own weight; tap again: throw. A car gets free after 2.6 s, sooner with its boost |
| Skiff | hold: the claw flies 62 units to the point the driver looks at and reels in. Drags what is lighter, swings around the rest, jumps over the edge it bit into |
| Rig | drops the sentry trailer (combat) |

`VehicleState.tool` says what is held (`cargo`), where it is (`hook`) and how long the line is. `FxCue::Tool` tells the
moments. The line is drawn by `client_vfx/src/cable.rs`, and `NetMotion` sends the hook of other people's loaders.

## Numbers

Print them again with `cargo run --profile play -p core_sim --example driving_table [name]` (a minute). Units are
centimetres and seconds. "Circle" and "drift" show speed > radius (degrees of slide, of lean). "Steps" show the speed
kept over an edge of 1, 2, 3 and 4 units and how far the car flew above it; "-" means it did not get up.

```text
build               mass 0-90%  top brake |  rug | circle: speed>radius (slide, lean) | drift          | % speed kept ^ hop, steps 1-4   | ramp      | jump                 | slope 15
Dustmite knobby       32  1.18   49    16 |   49 | 17>8 (7,1) 30>13 (2,2) 44>21 (0,3) |  9±1   32 >0  | 101^0.0 103^0.0   -        -      |  85% ok   |  44u 1.02s   1° ok  | 0.00 0.00
Dustmite slick        32  1.22   54    21 |   45 | 19>8 (7,1) 33>15 (2,2) 49>24 (0,3) |  9±1   37 >0  | 100^0.0   -        -        -      |  84% ok   |  53u 1.10s   1° ok  | 0.00 0.00
Zipline slick         36  1.22   57    23 |   48 | 20>9 (8,2) 35>15 (2,2) 51>25 (0,4) |  4±1   43 >0  | 100^0.0   -        -        -      |  84% ok   |  57u 1.12s   0° ok  | 0.00 0.00
Zipline knobby        37  1.17   51    18 |   51 | 18>8 (9,1) 31>14 (3,2) 46>23 (1,3) |  7±1   37 >0  | 101^0.0 103^0.0   -        -      |  85% ok   |  48u 1.05s   2° ok  | 0.00 0.00
Brickhouse slick      63  1.83   59    30 |   48 | 21>11 (10,1) 36>20 (4,2) 53>31 (1,2) | 38±4   39 >0  | 100^0.0   -        -        -      |  86% ok   |  57u 1.08s   0° ok  | 0.00 0.00
Brickhouse knobby     64  1.80   53    24 |   53 | 19>10 (12,1) 32>18 (5,1) 48>29 (2,2) | 39±5   31 >0  | 101^0.0 102^0.0   -        -      |  87% ok   |  49u 1.03s   1° ok  | 0.00 0.00
Brickhouse treads     66  1.73   43    16 |   43 | 16>7 (3,1) 26>14 (3,1) 39>22 (3,2) |  0±0    1 >0  | 101^0.0 102^0.0   -        -      |  87% ok   |  36u 0.93s   0° ok  | 0.00 0.00
Nightshift slick      53  1.77   61    32 |   50 | 22>11 (9,1) 37>21 (3,1) 55>33 (1,2) | 37±5   44 >0  | 100^0.1   -        -        -      |  85% ok   |  61u 1.12s   0° ok  | 0.00 0.00
Nightshift knobby     54  1.73   55    25 |   55 | 19>10 (11,1) 33>19 (4,1) 49>30 (1,1) | 37±5   37 >0  | 101^0.0 100^0.0   -        -      |  85% ok   |  50u 1.03s   2° ok  | 0.00 0.00
Big Gulch knobby     112  1.88   40    16 |   40 | 15>8 (6,2) 25>13 (1,4) 36>20 (1,5) |  1±1   23 >0  |  99^0.0 102^0.0 104^0.4 101^0.3 |  81% ok   |  29u 0.87s   0° ok  | 0.00 0.00
Big Gulch slick      111  1.92   45    20 |   34 | 16>9 (5,2) 27>14 (1,4) 40>22 (1,6) |  2±2   27 >0  | 100^0.0 102^0.0 103^0.7   -      |  82% ok   |  35u 0.93s   1° ok  | 0.00 0.00
Big Gulch treads     115  1.87   34    11 |   34 | 12>6 (2,2) 21>12 (3,3) 30>19 (3,4) |  0±0    1 >0  | 100^0.0 101^0.0 103^0.3 100^0.1 |  85% ok   |  22u 0.82s   5° ok  | 0.00 0.00
Ridgeback knobby      92  1.37   38    14 |   38 | 14>7 (2,2) 23>12 (1,4) 34>19 (2,5) |  3±0   26 >0  | 100^0.0 102^0.0 104^0.5 100^0.5 |  81% ok   |  29u 0.88s   0° ok  | 0.00 0.00
Ridgeback slick       91  1.43   42    18 |   36 | 15>8 (1,2) 26>13 (1,4) 38>21 (2,6) |  3±0   30 >0  | 100^0.0 101^0.0 104^0.7   -      |  82% ok   |  35u 0.93s   0° ok  | 0.00 0.00
Ridgeback treads      98  1.35   31     9 |   31 | 11>6 (2,2) 19>10 (3,3) 28>17 (3,4) |  0±0    1 >0  | 100^0.0 101^0.0 103^0.1  99^0.0 |  87% ok   |  21u 0.80s   6° ok  | 0.00 0.00
Longhaul slick       201  3.52   48    51 |   36 | 17>13 (13,1) 29>21 (7,1) 43>34 (3,1) |  3±2   24 >0  | 100^0.0  95^0.0   -        -      |  62% ok   |  33u 0.87s   1° ok  | 0.00 0.00
Longhaul knobby      202  3.47   43    39 |   43 | 16>13 (13,0) 26>19 (8,1) 39>31 (4,1) |  2±1   20 >0  | 100^0.0 101^0.0   -        -      |  64% ok   |  28u 0.82s   1° ok  | 0.00 0.00
Longhaul treads      204  3.27   35    26 |   35 | 13>8 (2,1) 22>15 (3,1) 32>23 (3,1) |  1±1    4 >0  | 100^0.0 100^0.1   -        -      |  49% ok   |  20u 0.75s   1° ok  | 0.00 0.00
Slabside slick       182  3.07   45    43 |   34 | 16>11 (14,1) 27>20 (6,1) 40>32 (3,1) |  8±3   26 >0  | 100^0.0 101^0.0   -        -      |  66% ok   |  30u 0.85s   1° ok  | 0.00 0.00
Slabside knobby      183  3.02   40    33 |   40 | 14>10 (15,1) 24>18 (7,1) 36>28 (3,1) | 11±2   21 >0  | 100^0.0 101^0.0   -        -      |  69% ok   |  24u 0.80s   1° ok  | 0.00 0.00
Slabside treads      188  2.93   34    23 |   34 | 12>8 (2,1) 21>14 (2,1) 30>22 (3,1) |  1±1    3 >0  | 100^0.0 100^0.0   -        -      |  57% ok   |  19u 0.77s   1° ok  | 0.00 0.00
Thimble treads       281  1.80   29     8 |   30 | 11>7 (2,0) 18>12 (2,1) 27>19 (3,1) |  0±0    0 >0  | 101^0.0 103^0.0   -        -      |  82% ok   |  18u 0.75s   3° ok  | 0.00 0.00
Bulwark treads       335  1.95   27     7 |   27 | 10>7 (1,0) 17>13 (2,0) 24>22 (2,1) |  0±0    0 >0  | 100^0.0 102^0.0   -        -      |  77% ok   |  15u 0.75s   0° ok  | 0.00 0.00
Forkful slick         75  1.62   42    16 |   33 | 15>7 (2,1) 26>14 (3,1) 38>22 (3,1) |  0±0    1 >0  | 100^0.0   -        -        -      |  81% ok   |  32u 0.92s   1° ok  | 0.00 0.00
Forkful knobby        76  1.58   38    13 |   38 | 14>7 (2,1) 23>12 (3,1) 34>20 (3,1) |  0±0    0 >0  |  98^0.0 100^0.1   -        -      |  78% ok   |  27u 0.88s   2° ok  | 0.00 0.00
Skiff hover           65  1.63   48    18 |   48 | 17>8 (4,2) 29>14 (5,3) 42>23 (6,3) |  0±0    1 >0  | 100^0.0  99^0.0   -        -      |  84% ok   |  40u 0.97s   2° ok  | 0.00 0.00
```

```text
speed after 3 s forwards / backwards
build               Hardwoo  Carpet  Fabric Plastic Cardboa   Paper   Metal HardPla   Glass  Rubber    Soda     Oil    Glue
Dustmite knobby      49/27   49/27   49/27   49/27   49/27   49/27   49/27   49/27   49/27   49/27   39/21   49/27   21/9
Dustmite slick       54/30   45/24   48/26   54/30   54/30   54/30   54/30   54/30   54/30   54/30   38/20   54/30   23/10
Zipline slick        57/31   48/26   51/28   57/31   57/31   57/31   57/31   57/31   57/31   57/31   41/21   57/31   25/12
Zipline knobby       51/28   51/28   51/28   51/28   51/28   51/28   51/28   51/28   51/28   51/28   42/22   51/28   23/10
Brickhouse slick     59/33   42/25   49/28   59/33   59/33   59/33   59/33   59/32   59/32   59/33   12/20   32/29   11/9
Brickhouse knobby    53/30   53/29   53/29   53/29   53/29   53/29   53/30   53/29   53/30   53/29   40/22   52/29   11/8
Brickhouse treads    43/24   43/24   43/24   43/24   43/24   43/24   43/24   43/24   43/24   43/24   38/21   43/24   25/12
Nightshift slick     61/34   45/27   51/29   61/34   61/34   61/34   61/34   61/34   61/34   61/34   38/21   58/33   12/10
Nightshift knobby    55/30   55/31   55/31   55/30   55/30   55/30   55/30   55/30   55/30   55/30   42/23   55/30   11/9
Big Gulch knobby     40/22   40/22   40/22   40/22   40/22   40/22   40/22   40/22   40/22   40/22   29/16   40/22   17/10
Big Gulch slick      45/25   33/18   36/20   45/25   44/24   44/24   45/25   45/25   45/25   44/24   28/16   44/25   18/11
Big Gulch treads     33/18   34/18   34/18   34/18   33/18   33/18   34/18   33/18   34/18   33/18   28/15   34/19   19/11
Ridgeback knobby     38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   31/17   38/21   17/7
Ridgeback slick      42/23   35/19   38/21   42/23   42/23   42/23   42/23   42/23   42/23   42/23   30/16   42/23   19/8
Ridgeback treads     31/17   31/17   31/17   31/17   31/17   31/17   31/17   31/17   31/17   31/17   28/15   31/17   20/10
Longhaul slick       41/25   30/18   32/20   41/25   40/25   40/25   41/25   41/25   41/25   40/24   25/16   20/19   19/11
Longhaul knobby      37/22   38/23   38/23   38/23   38/23   38/23   37/22   38/23   37/22   38/23   27/16   32/22   17/10
Longhaul treads      31/18   32/19   32/19   32/19   31/18   31/18   31/19   31/18   31/19   31/18   25/15   31/19   18/11
Slabside slick       40/24   29/18   32/19   41/24   40/24   40/24   40/24   40/24   40/24   39/23   25/15   18/17   18/10
Slabside knobby      37/21   37/22   37/22   37/22   37/22   37/22   37/21   37/22   37/21   37/22   26/15   31/21   16/9
Slabside treads      31/18   31/18   31/18   31/18   31/18   31/18   31/18   31/18   31/18   30/18   25/14   31/18   18/10
Thimble treads       29/16   30/16   30/16   30/16   29/16   29/16   29/16   29/16   29/16   29/16   25/13   30/16   18/10
Bulwark treads       26/15   27/15   27/15   27/15   26/14   26/14   27/15   26/15   27/15   26/14   22/12   27/15   16/9
Forkful slick        42/23   32/17   35/19   42/23   42/23   42/23   42/23   42/23   42/23   42/23   27/15   42/23   18/10
Forkful knobby       38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   38/21   28/15   38/21   16/9
Skiff hover          48/26   48/26   48/26   48/26   48/26   48/26   48/26   48/26   48/26   48/26   48/26   48/26   46/26
```

"Boost" is how far the car gets in 3 s with the boost on, "tank" and "refill" are the seconds it lasts and needs, "ramp" is
its speed 3 s after a standing start on a slope of 25 degrees, "tow" the push from a standstill in weights of the car,
"ram" the factor on its rams, "cooling" what the motor leaves for the guns at full throttle.

```text
power cores (same car, stock tyres)
shell        core      mass 0-30u 0-90%  top | boost  tank refill | ramp   tow  ram | cooling
Dustmite     brushless   31  1.03  0.90   51 |   179  2.2s   8.7s |   50  2.17 1.00 |     62%
Dustmite     twin        34  1.35  1.68   49 |   169  2.2s   8.4s |   42  2.69 1.22 |     86%  (over budget)
Dustmite     nitro       32  1.20  1.18   49 |   195  3.0s   8.1s |   46  1.71 1.00 |     78%
Zipline      brushless   35  0.97  0.93   60 |   211  2.2s   7.7s |   59  2.35 1.00 |     59%
Zipline      twin        38  1.25  1.67   58 |   198  2.2s   7.4s |   49  2.93 1.22 |     85%  (over budget)
Zipline      nitro       36  1.12  1.22   57 |   227  3.0s   7.1s |   54  1.85 1.00 |     77%
Brickhouse   brushless   63  1.30  1.83   59 |   187  2.2s   8.2s |   50  1.51 1.00 |     62%
Brickhouse   twin        67  1.55  2.77   57 |   177  2.2s   8.0s |   35  1.94 1.22 |     86%
Brickhouse   nitro       65  1.47  2.23   56 |   208  3.0s   7.8s |   39  1.21 1.00 |     78%
Nightshift   brushless   53  1.25  1.77   61 |   195  2.2s   8.6s |   54  1.62 1.00 |     60%
Nightshift   twin        57  1.50  2.70   59 |   184  2.2s   8.3s |   38  2.08 1.22 |     85%
Nightshift   nitro       55  1.42  2.17   58 |   216  3.0s   8.1s |   43  1.29 1.00 |     77%
Big Gulch    brushless  107  1.28  1.13   41 |   141  2.2s   8.0s |   39  1.57 1.20 |     67%
Big Gulch    twin       112  1.60  1.88   40 |   134  2.2s   7.8s |   30  2.06 1.46 |     87%
Big Gulch    nitro      109  1.47  1.42   39 |   155  3.0s   7.5s |   34  1.27 1.20 |     81%
Ridgeback    brushless   90  1.30  1.08   40 |   136  2.2s   8.8s |   38  1.57 1.00 |     60%
Ridgeback    twin        95  1.62  1.83   39 |   130  2.2s   8.6s |   29  2.04 1.22 |     85%
Ridgeback    nitro       92  1.47  1.37   38 |   150  3.0s   8.3s |   33  1.26 1.00 |     77%
Longhaul     brushless  195  1.60  2.30   49 |   148  2.2s   8.3s |   27  0.85 1.00 |     61%
Longhaul     twin       201  1.85  3.52   48 |   138  2.2s   8.1s |   20  1.13 1.22 |     86%
Longhaul     nitro      197  1.82  2.85   47 |   166  3.0s   7.8s |   17  0.69 1.00 |     78%
Slabside     brushless  176  1.55  1.98   46 |   143  2.2s   7.0s |   29  0.93 1.20 |     61%
Slabside     twin       182  1.83  3.07   45 |   134  2.2s   6.8s |   20  1.23 1.46 |     86%
Slabside     nitro      179  1.77  2.47   44 |   159  3.0s   6.5s |   20  0.75 1.20 |     78%
Thimble      brushless  274  1.52  1.07   31 |   105  2.2s   8.3s |   27  1.25 1.00 |     59%
Thimble      twin       281  1.85  1.80   29 |   100  2.2s   8.1s |   19  1.66 1.22 |     85%
Thimble      nitro      277  1.72  1.33   29 |   116  3.0s   7.9s |   22  1.01 1.00 |     77%
Bulwark      brushless  327  1.68  1.17   28 |    94  2.2s   8.8s |   22  1.01 1.00 |     58%
Bulwark      twin       335  2.03  1.95   27 |    90  2.2s   8.6s |   15  1.35 1.22 |     84%
Bulwark      nitro      330  1.88  1.47   26 |   104  3.0s   8.4s |   16  0.82 1.00 |     76%
Forkful      brushless   71  1.17  0.93   43 |   152  2.2s   8.0s |   41  1.71 1.00 |     65%
Forkful      twin        75  1.48  1.62   42 |   144  2.2s   7.8s |   33  2.22 1.22 |     87%
Forkful      nitro       73  1.33  1.20   41 |   164  3.0s   7.5s |   37  1.37 1.00 |     80%
Skiff        brushless   63  1.23  1.28   50 |   169  2.2s   9.0s |   46  1.25 1.00 |     60%  (over budget)
Skiff        twin        67  1.52  2.13   49 |   159  2.2s   9.0s |   32  1.61 1.22 |     85%
Skiff        nitro       65  1.40  1.63   48 |   184  3.0s   8.8s |   36  1.00 1.00 |     77%
```

No core wins everywhere: brushless is the quickest, but at full throttle its motor eats 33 to 42 % of the cooling that the
guns need (twin 13 to 16 %, nitro 19 to 24 %); the twin motor rams 22 % harder and pushes a quarter to a third more from a
standstill; nitro goes 8 to 12 % further with the boost on. Slicks gain 11 % of speed on hard floors and lose 5 to 16 %
on the rug; knobby tyres climb and do not mind the rug; treads stop and turn best and are the slowest.

## What a person can do with it

The tables above say what a car can do, not whether anybody can use it. `examples/hands_table.rs` drives the way a person
with a keyboard does: it sees everything a fifth of a second late, decides ten times a second, has keys that are down or up,
and never lets go of the gas. All twelve cars, the old game against this one:

|                                                  |        old |        now |
|--------------------------------------------------|-----------:|-----------:|
| Into a track from the side, 96 tries: clean      |      **2** |     **83** |
| ... touched a rail on the way                    |         52 |         13 |
| ... missed it                                    |         42 |          0 |
| Time spent rubbing along a rail, bend of 60      |       58 % |        0 % |
| The same on a bend of 36                         |       56 % |       12 % |
| Flat out over a floor full of books: in the air  |       17 % |        8 % |
| Jolts on the way (g of a real car of that size)  |        4.2 |        3.1 |

Two thirds of the first line come from the cars, the rest from wider tracks and the steering help: on a narrow track without
any help it is 57 of 96. The Skiff is the only one that still touches a rail on every try, because a hovercraft drifts.

## Decisions

* The Skiff got a claw and not a push wave, because its model has one. The `action` key works every tool.
* Fork and claw do a little damage (3 for a bite, 6 for a throw), so that whoever throws a car off a shelf gets the kill.
  Crushing belongs to combat (`hold_flat`), the driving model only presses the car down.
* A wedged car that is set down 2 units higher sends no `FxCue::PutBack`: a camera cut for that would be worse.
  Real relocations are in `modes/rescue.rs`.
* Front tyres of the crawlers rub at the fender at full lock and full compression. Accepted, nobody sees it.
* The blind driver of `nobody_gets_lost_in_a_messy_room` must cover 150 units in a minute, not 250: he pushes against
  walls. `ROOMS=20 tools/game test core_sim driving::messy` tries many rooms.
* Tanks cannot take a loop: at no speed and no radius we tried (10 pairs). Their long flat belly scrapes along the
  inside. The room has no loop, and `tests/track_drive.rs` of `asset_gen` leaves them out.
* Loose things bounce by the speed at which they hit now (`bounce.rs`), not by that of their first impact, or balls would hop
  for ever. Cars are left out, their crashes have rules of their own.
* `examples/trace.rs` prints what one car does, tick by tick (`bumps`, `wall`, `turn`, `bend`, `oil`, `pivot` and more).
  When a number of the table looks wrong, begin there.
