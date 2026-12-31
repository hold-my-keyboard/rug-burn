# Bots

What the crate does, station by station, is described at the top of `crates/bot_ai/src/lib.rs`.
This page keeps decisions and measurements.

## How they behave

- Ramming (`mind/ram.rs`) is worth what the crash really does: `worth` puts the run-up through
  `core_sim::combat::ram_damage`, the formula of the collision itself, and compares the damage with
  what the other has left. Rigs, crawlers and tanks like it most, everybody with a plow does it, and
  muscle cars finish off whoever has less than a third left. Runs start from up to 80 units, use
  boost, and in the last 20 units nothing makes the driver swerve.
- Tanks (`mind/stand.rs`) shift their position after four seconds, or as soon as they are hit. While
  they are far away they stop for one second only and come closer with every move. They only stand on
  level, open ground, never on a road.
- Vantage points (`places::hold`) are chosen by where enemies came by in the last half minute
  (`Field::traffic`, one note per car every 1.5 s) and whether a ray from the gun gets there. After ten
  quiet seconds, five under fire, or 14 in any case, the bot moves on.
- The zone (`mind/zone.rs`): cars with steered wheels never turn round on the ring, that carried them
  out of it. Rigs and tanks sit in the middle.
- In a race (`options::decide`, `mind/race.rs`) there are only two goals: the next gate, and a pickup that
  costs hardly a detour. Guns shoot only at what is within 50 degrees of the nose. Who went past the
  posts of a gate goes back and through it.
- Narrow roads (`route.rs`) have a speed limit from the free space beside the car, the same for every
  skill. The point being steered at never lies so far behind a corner that the way there would leave
  the road. Narrow roads and ramps are entered straight if there is room to line up. Nobody swerves
  from a shell where there is no room for it.
- A car with half of its wheels over an edge (`pilot/rescue.rs`) backs straight off after two seconds,
  asks for the jump after four, and tries the other way. After six the rules put it back.
- Buggies and muscle cars jump with the jump key, over mines and puddles and out of trouble. The others turn themselves
  over with the flip key. No bot presses the action key.
- Bots do not plan flights: in the air they keep the foot on the gas and turn the nose to where the car is going
  (`pilot::controls::fly`). So fuel bottles are worth nothing to them.

## How it works, in short

- One snapshot per tick (`field`), one memory per seat (`Brain`, on the seat entity, so it survives
  the car). `mind::assign` gives a brain to every seat with `Combatant::bot` or `Autopilot` and takes it
  away when a person takes over. All bots think in parallel, each with its own dice; then `mind::act`
  writes `DriveInput` in seat order. The same seed gives the same match (`tests/all/replay.rs`).
- Roads: `RoadMap` is compiled from `ArenaInfo::nav` whenever it changes. Travel time per car
  (`Mobility`, from its `VehicleStats`) is the cost, plus danger, whims and recent failures.
  Without a graph bots drive by eye, so any test arena works.
- `Mobility` repeats the formulas of the wheels in short form: motor, grip and drag per ground,
  brakes, how fast the steering follows. The tightest bend is the rule of the car itself
  (`core_sim::vehicle::turn_rate`). When the controller changes, this file has to follow; compare it with
  the example `driving_table` of `core_sim`. When somebody moves a slider of Settings, Driving, every road is
  worked out again.
- Goals are scored a few times per second (`mind::options`, `mind::places`), with momentum. `Mood` on
  the seat shows goal, target and road for debugging.
- Skill (`skill.rs`) only changes what a person could have less or more of: reaction, steadiness, how far
  they think ahead, courage in corners. No bot has more health, speed or knowledge.

## Tools

- `cargo run --profile play -p bot_ai --example league -- --mode all --seeds 4` plays matches without
  a window and prints distances, time lost, goals, wrecks, roads and cost. `--mixed` compares the four
  skills in equal cars, `--watch 3` prints what the bot in seat 3 does, `--map captures/x.png` paints all
  tracks.
- `--roads` sends every shell over every ramp, jump, drop and booster, `--all-roads` over plain roads
  too (takes long), `--road "139,141"` over one of them with a trace, `--bumps` lists steps and holes
  along all roads in a minute without driving. Good for checking a level.
- The example `season` belongs to modes: whole matches with their results and rescues.
- `tests/all/course.rs`: every shell over a ramp, a gap, a drop and a booster
  (`WATCH=Skiff tools/game test bot_ai course:: --no-capture` traces one).
  `tests/all/scenes.rs`: short scenes with one question each, on the small arena in `tests/all/playground`.
- `Brain::send(roads)` makes a bot drive given roads and nothing else.

## Decisions

- Bots know where enemies are the way a player does: from sight, from being hit, and from the
  radar sweep about once a second, which is off by some units.
- When a taken pickup comes back is known to Veteran and Nightmare (good players know too), and to anybody who is close
  enough to see it.
- Who waits does it beside the road (`RoadMap::lay_by`) and moves on after about ten seconds without
  something to shoot at. Modes had found tanks standing on roads for minutes. Where the
  way ends (`ARRIVED`) and where the goal is content (`has_come_to`) must never disagree: a long car stood
  on a ramp for ever, almost there. On a slope nobody stops to wait.
- The handbrake is for hairpins that nothing else gets round. Everything else is steered: a bend is driven at the
  speed at which the tightest circle has 90 % of its radius, the rest is there to correct with.
- Next to edges and on narrow roads: no handbrake turns, no casual boost, and out of trouble
  straight back the way the car came.
- The handbrake is never pressed in the air: there it means stunts.
