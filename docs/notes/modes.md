# modes: matches

Files: `core_sim/src/modes/`. The code is the truth, this is the map.

| File | What |
|---|---|
| `state.rs`, `config.rs` | Everything the rest of the game sees: match state, seats, scores, rules, messages |
| `flow.rs` | Start, end, clocks, input lock, ranks, who has won |
| `roster.rs`, `names.rs`, `builds.ron` | Seats, teams, bots with hand-made builds, joining and leaving |
| `ground.rs`, `spawn.rs`, `rescue.rs` | Where a car fits; where cars appear; cars that fell, tipped over or got stuck |
| `wrecks.rs`, `king.rs`, `race.rs`, `course.rs` | Points of each mode; `course.rs` is the line of a race along the road map |
| `tracking.rs`, `stats.rs`, `results.rs`, `awards.rs` | Numbers, final ranking, prizes |
| `book.rs` | Private memory of the authority, never replicated |

## Decisions

* A client draws the whole HUD from `MatchState`, `MatchConfig` and the seats (`Combatant`, `Score`,
  `RespawnTimer`, `Loadout`). `MatchResults` is written once at the end, sent as one message, and emptied by
  `EndMatch`.
* `MatchState::advance` runs the clocks, on the authority and on clients between updates, so the state does not
  have to be sent every tick.
* Wrecks, assists and statistics come from the cues `Wrecked`, `Hit`, `Fired`, `PickedUp`.
* A race is won at the line: the finish order is the order of crossing it. Wrecking pays at once (boost, cooling,
  a repair), not with seconds that nobody sees. A wreck or a fall costs the way back from the last gate.
* In a race driving has to pay more than shooting. Weapons and items are locked for the first 8 seconds
  (`MatchState::RACE_TRUCE`, `weapons_locked_for` for the HUD), damage counts half (`MatchConfig::damage_share`, used
  by `combat`), a new car has a shield for 3.5 seconds and one that was put back for 2.
* Cars come back in a race rolling at 18 units/s with their wheels turning, if the next 25 units of the course are
  straight and free (`ground::Start`). Otherwise they stand.
* Who comes to grief on the same leg of a race again gets a longer run-up, and from the third time on continues
  a little beyond where the car had come to, further each time. Without this, bots spent whole races falling off
  the same track.
* Once the first is home, the others have the time of one good lap to finish, 35 to 110 seconds. If only bots
  drive, 14.
* A car is put back when it fell (in a race, half a second far below the course is enough if the way back up is long,
  it does not have to land; outside the room counts at once, and in the other modes that is a wreck), when it lies on its
  side, or after 6 seconds of trying without moving. A car that hangs with half of its wheels in
  the air counts as stuck without anybody pressing a pedal.
* The hint with the key comes after 1.6 seconds of pushing the pedal without moving, or after 6 within 18 units. People rock to
  and fro in a gap, and every time that starts the clock of the automatic help anew. The help itself does not get such a wide
  circle: it would carry people out of the King's zone.
* Start places: the arena lists them finest first. A person begins the first free-for-all of the default seed at the
  very first one, and every other match at one of the first three that are free. Every place is also looked at: seven
  rays from the height of the eyes, and a place that looks at a wall loses against one that does not.
* A finished racer drives on as a `Ghost`, so nobody parks on the finish line.
* Team Demolition pays double in the last minute, and its limit is high enough that most matches get there. A tie
  goes to 60 s of sudden death, then to the finer points of the ranking. The winner is always rank 1.
* King of the Dresser: new cars start a short drive from the zone, whoever holds it. With respawns far from the
  enemy only, the team in the zone kept it (120 to 39 on average, now 107 to 73). For the same reason the team that
  holds the zone waits 5 seconds for a new car, the other one the usual time.
* The zone stays 38 seconds in teams and 50 when everybody plays for themselves. In a match of twelve bots nobody got
  more than 41 of the 60 seconds in six minutes: the zone was contested most of the time.
* People start a race in the middle of the grid. In team matches every car wears its team's colour.
* The match flow has random numbers of its own, so a stray shot does not change who spawns where.

## Tools and tests

* `cargo run --profile play -p bot_ai --example season -- [deathmatch teams king kingteams race] --matches 5` plays
  whole matches with real bots in the real room, many times faster than real time, and prints how they end, how
  close they are, which class and weapon does what, and where cars get stuck. `--tables` adds final tables and
  awards, `--story` tells every wreck, call and rescue.
* `core_sim/tests/all/matches/` plays whole matches in a small arena with simple drivers (`stage.rs`), and checks single
  rules (`rules.rs`). `bot_ai/tests/all/matches.rs` does it with real bots in the real room.
