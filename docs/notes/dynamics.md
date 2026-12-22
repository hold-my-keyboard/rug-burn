# Driving

Files: `crates/core_sim/src/vehicle/`, `stats.rs`, `surface.rs`, the numbers in
`shells.rs`, `tests/{driving,hazards,loaders}.rs`, `tests/track/`, `examples/driving_table.rs`.

## How a tick works

`SimSet::Control`, in this order:

1. `trample::set_crash_boxes`: cars that are flat or on a fork stop bumping into others.
2. `recover::hop`, `recover::self_right`: the class action of light cars; back onto the wheels.
3. `tools::work_tools`: Forkful's fork and Skiff's claw.
4. `controller::drive`: reads the ground, then the driver, then pushes.
   * `footing.rs`, `find_ground`: every wheel looks down with a fan of 1 to 7 rays and rests like a circle
     on whatever holds it highest, edges between two rays included (`suspension::probe`). A corner that is
     about to hit a step gets the upward speed that takes it over in time (`suspension::hoist`). What
     counts as a step is said by `is_step`: nothing that rolls, and nothing made of `PlasticTrack`.
   * `car.rs`, `Car::legs` and `Car::outside`: motor, brakes, steering, helpers.
   * `solve::tick`: eight small steps on springs and tyres, so the car stays quiet at 60 ticks. The mean
     push goes to the physics engine, the opposite one to whatever carries the wheels.
5. `turret::turn_turrets`.

After the physics step (`SimPostSet::Impacts`, authority): weight on a roof raises `Status::squash`.

Nothing lives outside of components and `ArenaClock`; the same inputs give the same drive (tested). All
maths that touches the state goes through `bevy::math::ops`.

## Ideas worth knowing

* **Springs**: 0 is the rest position. A wheel moves up by its `travel` and hangs down by 55 % of it
  (`WheelSpec::droop`), that is about where its spring has nothing left to push with. The picture follows
  `WheelState::compression` and needs no limit of its own.
* **Tyres** (`tyre.rs`): the rubber is dragged from where it gripped (`WheelState.bite`), 1 is the best push,
  more slides. Because the drag is remembered, a parked car stays where it is on a slope, without creeping.
* **Weight**: grip grows less than load (`load_exponent`), so weight moving outwards costs grip. Lean and squat
  are turned down to a share of the truth; at 2.5 g toy cars would fall over.
* **Drift**: the rear axle of the muscle cars is locked and lets go early. `assist::slide_helper` holds the angle the
  stick asks for, the front wheels steer against it by themselves, `Drift.glide` gives back the speed a slide costs.
  Going straight the motor cannot spin the wheels (`Car::wheelspin`); in a slide it may.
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
  `sqrt(GRAVITY * length / change of grade)`. A climb of 0.46 that ends within 12 units throws everything over 38 units/s.
* **Marbles and pencils** cost grip under the wheel and leave the tyres skating for 0.32 s, the rear more than the
  front. While a light car skates or is oiled nobody catches its slide. Tracks and wheels over 1 unit feel a third.
* **Boost** lifts a car by at most 0.6 g, except on `PlasticTrack`. Otherwise light cars fly up walls. For the same
  reason tyres lose their grip on anything steeper than 60 to 78 degrees that is not stunt track.

## The class action

| Class | `action` |
| --- | --- |
| Buggy, muscle | hop, 24 and 13 units/s up, every 1.1 s |
| Forkful | tap: scoop up a prop or a car up to 95 % of its own weight; tap again: throw. A car gets free after 2.6 s, sooner with its boost |
| Skiff | hold: the claw flies 62 units to the point the driver looks at and reels in. Drags what is lighter, swings around the rest, jumps over the edge it bit into |
| Rig | drops the sentry trailer (combat) |

`VehicleState.tool` says what is held (`cargo`), where it is (`hook`) and how long the line is. `FxCue::Tool` tells the
moments. The line is drawn by `vfx/cable.rs`, and `NetMotion` sends the hook of other people's loaders.

## Numbers

Print them again with `cargo run -p core_sim --example driving_table [name]` (1 to 2 minutes). Later changes
moved jumps and high steps a little. Units are
centimetres and seconds. "Circle" and "drift" show speed > radius (degrees of slide, of lean). "Steps" show the speed
kept over an edge of 1, 2, 3 and 4 units and how far the car flew above it; "-" means it did not get up.

```text
build               mass 0-90%  top brake |  rug | circle: speed>radius (slide, lean) | drift          | % speed kept ^ hop, steps 1-4   | ramp      | jump                 | slope 15
Dustmite knobby       32  1.22   79    26 |   79 | 28>7 (4,2) 47>16 (3,3) 70>31 (5,3) |  5±1   75 >0  | 100^0.0  98^2.6   -        -      |  86% ok   |  94u 1.32s   1° ok  | 0.00 0.00
Dustmite slick        32  1.25   88    33 |   70 | 31>7 (3,3) 52>17 (3,3) 78>33 (5,4) |  5±0   84 >0  | 100^0.1 100^0.5   -        -      |  85% ok   | 115u 1.45s   0° ok  | 0.00 0.00
Zipline slick         36  1.18   92    36 |   75 | 32>7 (5,4) 55>18 (3,4) 82>34 (5,4) |  5±0   89 >0  | 100^0.0 102^0.6   -        -      |  86% ok   | 127u 1.52s  10° ok  | 0.00 0.00
Zipline knobby        37  1.15   83    28 |   83 | 29>7 (6,3) 49>17 (2,3) 74>33 (5,3) |  5±0   80 >0  | 101^0.0  95^2.7   -        -      |  86% ok   | 103u 1.38s   1° ok  | 0.00 0.00
Brickhouse slick      63  2.07  101    54 |   70 | 35>15 (4,1) 60>31 (3,2) 89>67 (46,2) | 50±0   83 >0  | 100^0.0   -        -        -      |  86% ok   | 117u 1.30s   2° ok  | 0.00 0.00
Brickhouse knobby     64  2.05   91    42 |   91 | 32>14 (4,1) 54>30 (2,2) 80>64 (48,2) | 50±0   70 >0  | 101^0.0  79^0.1   -        -      |  87% ok   |  94u 1.17s   8° ok  | 0.00 0.00
Brickhouse treads     66  1.95   74    28 |   74 | 26>13 (3,1) 44>16 (9,2) 66>31 (10,2) |  4±0   70 >0  | 100^0.0  89^0.0   -        -      |  86% ok   |  67u 1.05s   3° ok  | 0.00 0.00
Nightshift slick      53  2.00  105    59 |   77 | 37>15 (4,1) 63>31 (3,1) 93>67 (42,1) | 47±0   93 >0  | 100^0.2  73^0.0   -        -      |  86% ok   | 123u 1.32s   1° ok  | 0.00 0.00
Nightshift knobby     54  1.97   94    46 |   95 | 33>14 (4,1) 57>30 (2,1) 84>64 (42,1) | 47±0   81 >0  | 101^0.0  80^0.0   -        -      |  86% ok   | 103u 1.25s   1° ok  | 0.00 0.00
Big Gulch knobby     112  2.13   64    26 |   64 | 23>7 (1,5) 38>17 (9,6) 57>33 (11,7) |  9±0   49 >0  | 101^0.0 102^0.1 106^1.9 102^1.8 |  83% ok   |  52u 0.95s   0° ok  | 0.00 0.00
Big Gulch slick      111  2.15   72    34 |   50 | 25>7 (0,6) 42>18 (10,7) 63>35 (11,8) |  9±0   54 >0  | 101^0.0 101^0.2  96^3.4 102^0.7 |  79% ok   |  65u 1.05s   1° ok  | 0.00 0.00
Big Gulch treads     115  2.12   54    18 |   54 | 19>12 (2,2) 33>18 (4,4) 48>26 (6,6) |  4±0   47 >0  | 100^0.0  99^0.0 102^2.2 101^2.8 |  80% ok   |  39u 0.87s   0° ok  | 0.00 0.00
Ridgeback knobby      92  1.52   59    23 |   59 | 20>5 (8,6) 35>13 (17,7) 52>26 (17,8) | 14±0   51 >0  | 100^0.0 100^0.1 103^2.2 102^2.0 |  83% ok   |  49u 0.93s   0° ok  | 0.00 0.00
Ridgeback slick       91  1.58   66    29 |   53 | 23>5 (9,8) 38>13 (17,9) 58>26 (17,10) | 14±1   54 >0  | 100^0.0 101^0.1  79^4.5  99^0.3 |  84% ok   |  58u 1.00s   1° ok  | 0.00 0.00
Ridgeback treads      98  1.50   48    15 |   48 | 18>11 (2,2) 29>16 (3,4) 43>23 (5,6) |  4±0   46 >0  | 100^0.0 101^0.0 103^2.3 101^0.1 |  85% ok   |  35u 0.83s   2° ok  | 0.00 0.00
Longhaul slick       201  4.33   82   100 |   54 | 28>19 (10,1) 48>31 (1,1) 68>56 (2,2) |  1±1   50 >0  | 100^0.0  72^0.0   -        -      |  69% ok   |  66u 0.97s   3° ok  | 0.00 0.00
Longhaul knobby      202  4.33   73    77 |   74 | 26>19 (10,1) 44>29 (2,1) 62>53 (2,1) |  2±3   44 >0  | 100^0.0 102^1.1   -        -      |  69% ok   |  55u 0.90s   2° ok  | 0.00 0.00
Longhaul treads      204  4.05   59    51 |   60 | 22>17 (2,1) 36>25 (4,1) 53>35 (6,2) |  4±0   49 >0  | 100^0.0 101^0.7   -        -      |  61% ok   |  41u 0.83s   2° ok  | 0.00 0.00
Slabside slick       182  3.78   75    84 |   51 | 26>17 (10,1) 44>27 (2,1) 62>46 (2,2) |  2±2   46 >0  | 100^0.0  79^0.0   -        -      |  65% ok   |  56u 0.88s   4° ok  | 0.00 0.00
Slabside knobby      183  3.77   67    65 |   68 | 23>18 (10,1) 40>26 (2,1) 56>44 (1,1) |  5±5   38 >0  | 100^0.0 101^1.3   -        -      |  66% ok   |  48u 0.85s   5° ok  | 0.00 0.00
Slabside treads      188  3.63   56    45 |   57 | 21>15 (2,1) 35>22 (4,1) 50>32 (6,2) |  4±0   48 >0  | 101^0.0 101^0.9   -        -      |  60% ok   |  37u 0.80s   2° ok  | 0.00 0.00
Thimble treads       281  1.92   43    12 |   43 | 16>10 (2,0) 27>16 (3,1) 39>23 (5,1) |  3±0   38 >0  | 103^0.2 102^0.4   -        -      |  77% ok   |  26u 0.73s  15° ok  | 0.00 0.00
Bulwark treads       335  2.02   37     9 |   38 | 14>11 (1,0) 23>17 (2,0) 34>24 (3,1) |  2±0   32 >0  | 101^0.1 102^0.2   -        -      |  69% ok   |  20u 0.70s   1° ok  | 0.00 0.00
Forkful slick         75  1.67   64    24 |   46 | 23>11 (2,1) 39>17 (4,1) 57>24 (7,2) |  5±0   60 >0  | 101^0.2 101^0.3   -        -      |  67% ok   |  45u 0.95s   1° ok  | 0.00 0.00
Forkful knobby        76  1.65   57    19 |   57 | 20>10 (3,1) 35>15 (5,1) 51>22 (8,2) |  5±0   52 >0  |  99^0.2 101^2.0   -        -      |  74% ok   |  33u 0.77s   9° ok  | 0.00 0.00
Skiff hover           65  1.87   78    32 |   78 | 27>10 (21,4) 45>20 (35,5) 68>45 (34,4) | 27±1   68 >0  |  99^0.0   -        -        -      |  84% ok   |  76u 1.12s   1° ok  | 0.00 0.00
```

```text
speed after 3 s forwards / backwards
build               Hardwoo  Carpet  Fabric Plastic Cardboa   Paper   Metal HardPla   Glass  Rubber    Soda     Oil    Glue
Dustmite knobby      79/43   79/44   79/44   79/44   79/44   79/44   79/44   79/44   79/44   79/44   60/32   79/44   37/16
Dustmite slick       88/48   70/38   77/42   88/48   88/48   88/48   88/48   88/48   88/48   88/48   55/28   72/48   41/18
Zipline slick        92/50   75/41   81/45   92/51   92/50   92/50   92/51   92/51   92/51   92/50   60/31   75/51   45/22
Zipline knobby       82/45   83/46   83/46   83/46   83/46   83/46   83/46   83/46   83/46   83/46   65/35   83/46   41/19
Brickhouse slick    101/56   49/34   62/43  101/56  100/56  100/56  101/56  101/55  101/56  100/55   15/12   28/27   19/13
Brickhouse knobby    90/50   91/50   91/50   91/50   91/50   91/50   90/50   91/50   89/50   91/50   23/31   48/47    9/11
Brickhouse treads    74/41   74/41   74/41   74/41   74/41   74/41   74/41   74/41   74/41   74/41   55/32   74/41   39/19
Nightshift slick    105/58   71/40   78/47  105/58  105/58  105/58  105/58  105/58  105/58  105/58   46/27   67/57   19/16
Nightshift knobby    94/52   95/52   95/52   95/52   95/52   95/52   95/52   95/52   94/52   95/52   61/34   93/52   16/14
Big Gulch knobby     63/35   64/35   64/35   64/35   64/35   64/35   63/35   64/35   63/35   64/35   41/23   64/35   26/14
Big Gulch slick      71/39   47/27   53/30   71/39   70/39   70/39   71/39   71/39   71/39   69/39   36/21   63/39   28/16
Big Gulch treads     53/29   53/30   53/30   53/30   53/29   53/29   53/29   53/29   53/29   52/29   41/22   54/30   29/16
Ridgeback knobby     59/33   59/33   59/33   59/33   59/33   59/33   59/33   59/33   59/33   59/33   44/23   59/33   25/9
Ridgeback slick      66/36   51/27   56/31   66/36   66/36   66/36   66/36   66/36   66/36   66/36   39/19   65/36   27/10
Ridgeback treads     48/27   48/27   48/27   48/27   48/27   48/27   48/27   48/27   48/27   48/26   42/22   49/27   30/14
Longhaul slick       62/39   42/27   46/30   63/40   61/39   61/39   62/40   62/39   62/39   61/38   33/21   21/20   29/16
Longhaul knobby      57/36   58/36   58/36   58/36   58/36   58/36   57/36   58/36   56/36   58/36   38/24   37/32   27/15
Longhaul treads      49/30   49/30   49/30   49/30   48/29   48/29   49/30   49/30   49/30   47/29   37/23   46/30   28/17
Slabside slick       62/38   40/26   45/29   62/39   61/38   61/38   62/38   62/38   61/38   60/37   29/20   20/19   28/16
Slabside knobby      56/34   57/35   57/35   57/35   57/35   57/35   56/34   57/35   55/34   57/35   37/23   34/30   25/14
Slabside treads      48/29   49/29   49/29   49/29   48/29   48/29   48/29   48/29   48/29   47/28   37/22   45/29   28/17
Thimble treads       43/24   43/24   43/24   43/24   43/24   43/24   43/24   43/24   43/24   42/23   34/18   44/24   25/14
Bulwark treads       37/20   37/21   37/21   37/21   37/20   37/20   37/21   37/20   37/21   37/20   30/16   38/21   23/12
Forkful slick        64/35   45/25   50/27   64/35   63/35   63/35   64/35   64/35   64/35   63/35   34/19   60/35   26/15
Forkful knobby       57/31   57/31   57/31   57/31   57/31   57/31   57/31   57/31   57/31   57/31   39/21   57/32   24/13
Skiff hover          78/43   78/43   78/43   78/43   78/43   78/43   78/43   78/43   78/43   78/43   78/43   78/43   75/41
```

"Boost" is how far the car gets in 3 s with the boost on, "tank" and "refill" are the seconds it lasts and needs, "ramp" is
its speed 3 s after a standing start on a slope of 25 degrees, "tow" the push from a standstill in weights of the car,
"ram" the factor on its rams, "cooling" what the motor leaves for the guns at full throttle.

```text
power cores (same car, stock tyres)
shell        core      mass 0-30u 0-90%  top | boost  tank refill | ramp   tow  ram | cooling
Dustmite     brushless   31  0.78  0.92   83 |   288  1.6s   8.7s |   82  2.55 1.00 |     62%
Dustmite     twin        34  1.05  1.72   80 |   271  1.6s   8.4s |   70  3.15 1.22 |     86%  (over budget)
Dustmite     nitro       32  0.92  1.22   79 |   315  2.2s   8.1s |   75  2.00 1.00 |     78%
Zipline      brushless   35  0.75  0.93   97 |   339  1.6s   7.7s |   95  2.85 1.00 |     59%
Zipline      twin        38  0.97  1.63   94 |   319  1.6s   7.4s |   83  3.55 1.22 |     85%  (over budget)
Zipline      nitro       36  0.85  1.18   92 |   367  2.2s   7.1s |   88  2.25 1.00 |     77%
Brickhouse   brushless   63  1.03  2.07  101 |   302  1.6s   8.2s |   82  1.65 1.00 |     62%
Brickhouse   twin        67  1.22  3.13   98 |   282  1.6s   8.0s |   59  2.12 1.22 |     86%
Brickhouse   nitro       65  1.17  2.52   96 |   345  2.2s   7.8s |   65  1.32 1.00 |     78%
Nightshift   brushless   53  0.98  2.00  105 |   317  1.6s   8.6s |   90  1.77 1.00 |     60%
Nightshift   twin        57  1.18  3.05  102 |   296  1.6s   8.3s |   65  2.26 1.22 |     85%
Nightshift   nitro       55  1.12  2.45  100 |   361  2.2s   8.1s |   72  1.41 1.00 |     77%
Big Gulch    brushless  107  1.05  1.28   66 |   217  1.6s   8.0s |   63  1.63 1.20 |     67%
Big Gulch    twin       112  1.28  2.13   64 |   206  1.6s   7.8s |   48  2.13 1.46 |     87%
Big Gulch    nitro      109  1.18  1.62   63 |   242  2.2s   7.5s |   53  1.31 1.20 |     81%
Ridgeback    brushless   90  1.05  1.20   62 |   208  1.6s   8.8s |   59  1.63 1.00 |     60%
Ridgeback    twin        95  1.30  2.02   60 |   198  1.6s   8.6s |   46  2.13 1.22 |     85%
Ridgeback    nitro       92  1.20  1.52   59 |   231  2.2s   8.3s |   51  1.31 1.00 |     77%
Longhaul     brushless  195  1.33  2.87   84 |   223  1.6s   8.3s |   40  0.85 1.00 |     61%
Longhaul     twin       201  1.53  4.33   82 |   202  1.6s   8.1s |   31  1.12 1.22 |     86%
Longhaul     nitro      197  1.52  3.55   80 |   265  2.2s   7.8s |   25  0.69 1.00 |     78%
Slabside     brushless  176  1.30  2.48   77 |   219  1.6s   7.0s |   35  0.92 1.20 |     61%
Slabside     twin       182  1.50  3.78   75 |   201  1.6s   6.8s |   31  1.21 1.46 |     86%
Slabside     nitro      179  1.47  3.07   74 |   255  2.2s   6.5s |   28  0.74 1.20 |     78%
Thimble      brushless  274  1.23  1.13   45 |   151  1.6s   8.3s |   39  1.26 1.00 |     59%
Thimble      twin       281  1.53  1.92   43 |   144  1.6s   8.1s |   28  1.67 1.22 |     85%
Thimble      nitro      277  1.40  1.43   42 |   168  2.2s   7.9s |   32  1.02 1.00 |     77%
Bulwark      brushless  327  1.38  1.22   39 |   131  1.6s   8.8s |   31  0.99 1.00 |     58%
Bulwark      twin       335  1.70  2.02   37 |   125  1.6s   8.6s |   20  1.32 1.22 |     84%
Bulwark      nitro      330  1.57  1.53   37 |   145  2.2s   8.4s |   22  0.81 1.00 |     76%
Forkful      brushless   71  0.95  0.98   65 |   227  1.6s   8.0s |   62  1.82 1.00 |     65%
Forkful      twin        75  1.20  1.67   64 |   214  1.6s   7.8s |   50  2.36 1.22 |     87%
Forkful      nitro       73  1.08  1.25   62 |   247  2.2s   7.5s |   56  1.46 1.00 |     80%
Skiff        brushless   63  1.00  1.47   82 |   266  1.6s   9.0s |   74  1.30 1.00 |     60%  (over budget)
Skiff        twin        67  1.23  2.40   80 |   248  1.6s   9.0s |   51  1.67 1.22 |     85%
Skiff        nitro       65  1.15  1.87   78 |   294  2.2s   8.8s |   58  1.04 1.00 |     77%
```

No core wins everywhere: brushless is the quickest, but at full throttle its motor eats 33 to 42 % of the cooling that the
guns need (twin 13 to 16 %, nitro 19 to 24 %); the twin motor rams 22 % harder and pushes a quarter to a third more from a
standstill; nitro goes 8 to 19 % further with the boost on. Slicks gain 10 % of speed on hard floors and lose 10 to 30 %
on the rug; knobby tyres climb and do not mind the rug; treads stop and turn best and are the slowest.

## Decisions

* The Skiff got a claw and not a push wave, because its model has one. The `action` key works every tool.
* Fork and claw do a little damage (3 for a bite, 6 for a throw), so that whoever throws a car off a shelf gets the kill.
  Crushing belongs to combat (`hold_flat`), the driving model only presses the car down.
* A wedged car that is set down 2 units higher sends no `FxCue::PutBack`: a camera cut for that would be worse.
  Real relocations are in `modes/rescue.rs`.
* Front tyres of the crawlers rub at the fender at full lock and full compression. Accepted, nobody sees it.
* The blind driver of `nobody_gets_lost_in_a_messy_room` must cover 150 units in a minute, not 250: he pushes against
  walls. `ROOMS=20 cargo test -p core_sim --test driving messy` tries many rooms.
