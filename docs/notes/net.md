# net: playing with other people

Files: `crates/net_sync/`. Next door: `crates/core_sim/src/combat/rewind.rs` (hits on moving targets) and
`crates/game_client/src/flow/by_command.rs` (`--host` and `--join`).

## How it works

* **Server** (`server/`): the ordinary simulation as `SimRole::Authority`. Every car, seat, projectile, puddle
  and sentry gets a *mirror*, a network entity with compact components (`protocol/`), filled at the end of
  each tick. The match entities themselves are never replicated, so nobody has to think of the network
  when adding a component. `rug_burn_server` and hosting use the same code; the host has a seat but no
  connection, and their car is driven like an offline one.
* **Client** (`client/`): turns the mirrors back into `Vehicle`, `Health`, `Combatant`, `MatchState`, `Projectile`
  and so on, in `Update`. `SimRole::Client` keeps the rules off.
* **Own car**: simulated at once (no input delay). `NetPose` is compared with the server; if it is wrong, the
  body is put back and the ticks since then run again (`PreUpdate`). The pose carries the boost tank and the state of the
  jump and the flight (`Leap`), or a replayed tick would jump or fly differently.
* **Everybody else**: bodies of their real mass that only the server moves, shown a little in the past,
  between two updates. When an update is late, the car drives on by its speed.
* **Picture** (`client/picture.rs`): what is drawn is the body plus an offset. Whenever a body is put somewhere
  else, the offset takes up the difference and halves every 50 ms, so nobody sees a jump.
* **Toys** (`client/props.rs`, `client/toy.rs`): what our car touches flies off at once in *our* time and is
  compared with the server afterwards, like the car. All others follow the *server's* time. Everybody begins
  with every toy whole and at its `PropHome`; the server tells the difference, also to whoever comes late.
  `PropHome::returns_in > 0` on the server means gone, and the clients set theirs.
* **Clocks**: `MatchState` and `ArenaClock` are worked out for every tick from the last `NetMatch`, so the
  green light and moving parts of the arena need no messages.
* **Effects**: `FxCue`s travel with their tick and wait until the picture gets there. What the own car's
  simulation has shown already is dropped.
* **Shots**: `core_sim::combat::ShotSpace` looks at the cars where the shooter saw them, up to 200 ms back.
* **Trailers** (sentries) can be pushed. Clients have a body of the real mass for them that only the server moves;
  the news about a push comes in `NetFlight`, and the trailer glides there.
* **Tools**: `NetMotion` says where the claw or fork of another loader holds something, and which car it is. A toy on
  our own fork lives in our time and carries `Simulated`, which is what `work_tools` moves.
* **Who drives** (`presence` in `server/mirror.rs`): the mirror of a car says who predicts it and whose input counts. When
  a driver leaves, the same mirror goes to the bot, so nobody sees a hole in the race. Only a new driver who has the
  car on the screen already gets a new mirror, because their game has built it as somebody else's.
* **Silence**: half a second without input and a car rolls out, ten seconds and a bot takes the wheel. A computer
  that stands still while it loads the room is not thrown out.
* **Late inputs**: the client's clock runs ahead by half the round trip, twice the jitter and `INPUT_MARGIN`, so that an
  input is there before its tick. When it is not, the server goes on with the last one and counts that.
* **The limit** (`traffic.rs`): a line carries at most about 256 kbit/s in any second. When it is full, the wheels of the
  others and moving toys wait for the next message; places of cars, toys at rest and effects never do.
* **A broken line** (`commands.rs`): a client that was in and lost the server knocks again up to three times, every 6 s,
  also when the name of the server cannot be looked up in the meantime. `NetStatus` is `Connecting` until then, so the
  lobby shows its page with the way out. When the server said goodbye, or never let us in, there is no second try. A
  match on `rug_burn_server` that nobody plays any more goes on for 20 s, because everybody is gone at once when the line of
  the server itself breaks.
* **The way back** (`server/lobby.rs`): the welcome brings a secret ticket along, and the game shows it when it comes to
  the same address again. In the same match that gives the own seat back, with its car and score, unless somebody
  else sits there now. The seat is given back in `server/seats.rs`; for `core_sim` only its driver changes.
* **Wishes for the lobby** are collected for a quarter of a second, the newest of each kind counts: a dragged slider
  would otherwise run into the server's limit for messages. Starting does not wait.
* **Who leads**: the host, or on `rug_burn_server` whoever came first; they bring the rules of their own profile. With
  `rug_burn_server --autostart N` nobody leads and the rules of the command line stay.

## Numbers

`netlab`, measured before the limit for the line and with 1.5 ticks less lead for the inputs: the bedroom, 2 players who drive wildly, 10 bots, 48 loose blocks, 30 s.
Both players in one row; hops are jumps on screen that a car's speed does not explain, in units (a car is
5 to 7 long).

| line | ping | others shown | rollbacks/s (worst second) | corrections: half / 95 % / largest | own hops: mean of the worst per second / largest | others' hops | received (worst second) | sent |
|---|---|---|---|---|---|---|---|---|
| direct | 13 ms | 118 ms ago | 2.8 to 4.4 (19) | 0.07 / 0.31 / 1.3 | 0.17 / 1.2 | 0.14 / 0.5 | 223 (278) kbit/s | 59 |
| +60 ms, 5 ms jitter, 2 % loss | 81 ms | 152 ms ago | 1.8 (6) | 0.17 / 2.5 / 7.8 | 0.39 / 3.5 | 0.23 / 0.7 | 245 (292) | 57 |
| +150 ms, 10 ms jitter, 2 % loss | 204 ms | 253 ms ago | 1.9 to 2.6 (8) | 0.34 / 5.1 / 8.7 | 0.85 / 5.0 | 1.6 / 9.1 | 238 (335) | 43 |

The large corrections are crashes: the others are where they were a moment ago, so a crash happens a moment
earlier or later on the server than on the screen. Three more runs of the last line with the heavy cars: half
below 0.2 to 0.4, 95 % below 1.2 to 2.8, the largest of each player 3.5 to 5.0 and once 11.6, the others shown 0.23 s ago.

## Decisions

* Avian's own components stay off the network: the replicated pose is 33 bytes (`NetPose::BYTES`), far less than they
  would be.
* Motor and wheels of the others go out 15 times a second in messages that may get lost, not in
  components: those are repeated until they have arrived, and that cost a third of the bandwidth.
* The clock stays with the server. A client never decides a hit, a pickup or a score.
* The clocks leave room for twice the measured jitter, not four times: everybody else is shown closer to
  the present, and a late packet costs little.
* While a replay runs (`net_sync::replaying`), cues are thrown away; systems with side effects outside of the
  car need `run_if(not(net_sync::replaying))`.
* WebTransport servers sign their own certificate, so the address carries its fingerprint:
  `wt://host:port#fingerprint`. The server prints it.

## Trying it out

* `cargo run --profile play -p net_sync --bin rug_burn_server -- --bind 127.0.0.1 --autostart 2 --report 5`. Ctrl+C or
  SIGTERM ends it, and the players hear it. A shell that starts it in the background switches Ctrl+C off for it.
* `tools/game hidden --join 127.0.0.1 --name Ann --autoplay` (or `--host 6464 --autostart 2` instead of a server)
* `GAME_NET_CONDITIONS=150,10,2` in the environment of both sides: 150 ms more round trip, 10 ms jitter, 2 % loss.
* Numbers: `cargo run --profile play -p net_sync --example netlab -- --rtt 60 --jitter 5 --loss 2`
* `tools/game online FOLDER` (`tools/online_look.py`): builds and starts a server and two real games on invisible desktops,
  driven by bots, one over UDP from the start, one over WebTransport into the running match. Both screens in one
  picture every few seconds, the numbers of both in `online.txt`. Then the server stands still for 12 s, and in the end
  it closes.
* `RUST_LOG=info tools/game test net_sync session:: --no-capture` shows what the peers say.
* `rug_burn_server` and `netlab` need fewer of Bevy's features than the game. A plain `cargo build -p net_sync` compiles Bevy once
  more for them; `tools/game` uses one engine for everything (`feature-unification` in `tools/quick.toml`).
