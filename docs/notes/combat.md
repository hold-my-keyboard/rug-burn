# combat: weapons, damage, pickups

Files: `core_sim/src/combat/`, `pickups.rs`, `fx.rs`, `loadout.rs`. How the pieces fit is described at the top of
`combat/mod.rs`; every number is in `combat/tuning/`. This page keeps decisions and measurements.

## Decisions

* **You hit what you look at.** The turret points at the crosshair and every gun brings its shot there. The cannon
  works out its own arc: lobbed from light cars, flat from tanks. Nobody has to aim above a target.
* **One road for damage**: weapon -> `DealDamage` -> `damage::apply_damage` (class table, armour by side, dents,
  credit) -> `FxCue::Hit`. Explosions are a `Blast`, pushes a `Knock`, fire, glue, oil and EMP an `Afflict`.
* **Firing runs on clients too**, so that the player's own gun answers at once. It only touches heat, cooldown and
  recoil there and writes cues. Scatter comes from seat and shot number, never from `SimRng`.
* **Closing speeds come from before the physics step.** Afterwards the solver has already stopped the cars.
* **Whoever is rammed suffers, whoever rams gets a third of it.** Up to a speed change of 9 units/s nothing happens:
  parking next to somebody and pushing cost nothing. No plate helps against a ram, the whole car is shoved. Cars of
  about the same weight take at most a fifth from each other in one crash.
* **Crushing** needs 2.5 times the mass and a real hit, and then counts 2.6 to 4.4 times. Tanks and crawlers roll over
  what is lower than they are, everything else throws the light car away. Under the wheels a car loses 56 to 135 hit
  points per second, by how much heavier the other one is (`combat/flat.rs`).
* **Friends bump into each other**, but without friendly fire nobody is flattened, pinned or thrown by one.
* **In a race** damage between cars counts by `MatchConfig::damage_share`. Falls and the room hurt as ever.
* **Tanks have a front and a back.** Damage counts half from the front and 1.9 times from behind, where a tank is much
  softer than a muscle car, and the turret turns slowly (35 to 40 degrees per second): circle it.
* **The table of counters** (`tuning::class_factor`) is what makes nails useless against tanks and the rail their
  answer. Hit points are the lever for shells, damage for weapons, the table for who beats whom.
* A dropped trailer is hull and crash box in one (`layers::sentry_layers`), so cars bump into it. Its gun waits while
  its own rig or a friend stands in the line.
* A missile without a lock flies to the spot under the crosshair. One that lost its target does the same.
* A lock is reported once (`FxCue::LockOn`) and again only after it had faded below a half.
* Items refill one round at a time. An empty rack is a pause, not the end.
* Three points of a car are checked against cover before a blast hurts it. A book is real cover.
* Falls hurt from a drop of about 35 units and never take more than a fifth of the hit points. Falling off the desk
  within six seconds after somebody hit, glued, oiled or stunned you is their kill. Your own falls do not start these
  six seconds again.

## Measuring

```text
cargo run --profile play -p core_sim --example balance -- matrix 20    # stock builds against each other
cargo run --profile play -p core_sim --example balance -- builds       # all legal builds, worth of each part
cargo run --profile play -p core_sim --example balance -- search 6     # looks for multipliers that even it out
BALANCE_TWEAKS=file ...                                                # try numbers without compiling
```

The drivers (`tests/support/driver.rs`) fight the way their class is meant to and aim like people: 0.17 s late, a
wandering error that grows with how fast the target crosses the view. `tests/balance.rs` is the quick version in the
regular tests.

## Balance

`cargo run --profile play -p core_sim --example balance -- matrix 6` lets every stock build fight every other one. Wins in %
of the class on the left against the class on top (396 duels):

|         | Buggy | Muscle | Crawler | Rig | Tank | Loader | overall |
|---------|------:|-------:|--------:|----:|-----:|-------:|--------:|
| Buggy   |     - |     62 |      62 |   4 |   46 |     75 |  **50** |
| Muscle  |    38 |      - |      40 |  21 |   38 |     69 |  **41** |
| Crawler |    38 |     60 |       - |  27 |   42 |     29 |  **39** |
| Rig     |    96 |     79 |      73 |   - |   29 |     50 |  **65** |
| Tank    |    54 |     62 |      58 |  71 |    - |     58 |  **61** |
| Loader  |    25 |     31 |      71 |  50 |   42 |      - |  **44** |

A duel takes 14 seconds of contact until one of the two is wrecked. The goal is 40 to 60 % for every class; the test
`no_class_rules_the_room` guards 20 to 80 %.

* `balance search 8` takes random legal builds instead of the stock ones and looks for fairer numbers by itself. With those
  every car wins 44 to 55 %: what is lopsided above comes from the stock guns, not from the cars.
* It found one real outlier, the HE Cannon with 35 %. In a match of twelve it looks stronger than it is, because the blast
  reaches several cars at once; in a duel it was the weakest gun. It does 70 now instead of 50, and the items that won too
  often (missiles, mines, plow, sentry trailer) do less.
* `BALANCE_TWEAKS=FILE` tries numbers without a build: lines like `Dustmite 1.2` (hit points) or `HE Cannon 0.9` (damage).
* The drivers of the duels are a model. How well they aim (`AIM_ERROR`, `AIM_LAG`) is a guess, and it decides how strong
  fast cars and fast-firing guns are. No duel uses the fork and the claw of the loaders.
