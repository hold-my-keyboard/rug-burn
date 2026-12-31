"""What the rules of the game say: pickups, pads, shields, countdown, zones, laps, hits."""

from .model import BLAST, CRASH, ENDLESS_PUNCH, HIT, LOOP, SIGNAL, SNAP, TICK, WHOLE, sound

SOUNDS = [
    # ---- pickups, `game/pickup/<core_sim::pickups::PickupKind>` ----
    sound(
        "game/pickup_repair", WHOLE, 2,
        "Impact wrench hammering bolts tight, fast metal bursts, rising power-up surge, punchy",
        takes=["Gej7XTbNan6T5Hc0mRkA", "ea9gXTkddetsGMfyzDo9"], longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/pickup_ammo", WHOLE, 2,
        "Heavy machine gun belt slammed in, magazine lock, bolt racked hard, punchy and loud",
        takes=["6r23mC8BUirg7hrMJeIz"], only=True, longest=0.8, punch=SNAP,
    ),
    sound(
        "game/pickup_boost", WHOLE, 2,
        "Arcade power-up, quick rising distorted synth sweep with a gas burst and a kick drum hit, half a "
        "second",
        takes=["GCTIbvqj63f9t7PAfXHE"], only=True, longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/pickup_overcharge", WHOLE, 2,
        "Overcharge activated, fast rising electric whine slamming into a distorted power chord, one second",
        level=2, takes=["kkFdpr8C7F0RIBoV8TrH"], only=True, longest=1.1,
    ),
    sound(
        "game/pickup_shield", WHOLE, 2,
        "Force field slamming on, heavy electric thump, shimmering energy crackle, powerful",
        "Energy barrier powering up, saturated, tight snapping transient, deep humming swell",
        takes=["mn79rJksqdJ9ALyX6Ew8", "YzYxwEt2HqwDkShItnbH"], longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/pad_ready", WHOLE, 2,
        "Arcade machine releasing a heavy steel ball, chunky clunk with a warm ring, short",
        level=-8, takes=["KvbYawWr3mwEoZ3L95Q5", "4RtP1OOdW9O7pPqjlt6c"], only=True, longest=0.6, punch=SIGNAL,
        plain=["KvbYawWr3mwEoZ3L95Q5"],
    ),
    sound(
        "game/pad_hum", LOOP, 1,
        "Power transformer throbbing, warm saturated hum, constant",
        level=-16, takes=["LbL1SEM8nkyaMcY3XOl7"], only=True,
    ),
    # ---- effects on the car ----
    sound(
        "game/shield_loop", LOOP, 1,
        "Electric barrier buzzing, saturated low drone with shimmering arcs, constant",
        level=-10, takes=["WHrX1FUo3Sc1vQwf7mtE"], only=True, low=100, high=1500, calm=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "game/shield_hit", HIT, 5,
        "Bullet deflected by a force field, sharp electric smack, low punch, sizzling ripple",
        level=-1, takes=["eL8B6LiNqJQZMW6MJj7l", "C3upqnMqMrAMGRZEE3wA", "U6imWFIIhEmYSEdqux4M"], only=True,
        longest=0.5, vary="copies", punch=SNAP,
    ),
    sound(
        "game/shield_end", WHOLE, 2,
        "Glass shield bursting with a deep electric punch, short",
        level=-4, takes=["AO6VEu2l0ahWDZjhkQOB", "363gjlfTGC0ZssAXMIWZ"], only=True, longest=0.8,
    ),
    sound(
        "game/overcharge_loop", LOOP, 1,
        "Supercharged generator running wild, deep throbbing buzz, sparks, constant",
        level=-8, takes=["58ZZYEtqljIcn2oVKAS1"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound("game/overcharge_end", WHOLE, 2, "Electric power draining away, buzzing hum falling to silence, dry", level=-4),
    sound(
        "game/booster_pad", HIT, 4,
        "Car shot forward by a launcher, explosive whoosh, screaming spinning rubber wheels, deep punch, "
        "extremely loud",
        "Magnetic catapult launching a car, saturated and compressed, tight cracking transient, jet whoosh",
        level=1, takes=["QphpsbUKq75KkruM8tWR", "S1t3BVv9j5qq9ln89290"], only=True, longest=0.8, vary="pairs",
        punch=BLAST,
    ),
    sound("game/zone_hum", LOOP, 1, "Large energy field humming, deep steady drone with a soft shimmer, constant", level=-10),
    sound(
        "game/booster_hum", LOOP, 1,
        "Industrial turbine idling, heavy rhythmic electric hum, constant",
        level=-10, takes=["lxE4CmnvD9PxlDrWsuah"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "game/spawn", WHOLE, 3,
        "Metal car slammed down on a floor, heavy suspension crunch, electric power-on zap, punchy",
        takes=["BYZDFycMnBJjoFDgJoSk", "8z4tZ6OouLJZIbkLi2jB"], only=True, longest=0.9, punch=CRASH,
    ),
    sound(
        "game/put_back", WHOLE, 2,
        "Crane magnet snatching and dropping a car, electric thunk, steel slam",
        level=-4, takes=["FCBIXoLlSr7Smhcty8kw"], only=True, longest=0.7, punch=SNAP,
    ),  # clicks a whole second after the snatch
    # ---- clock ----
    sound(
        "game/countdown", HIT, 1,
        "Start light relay slamming on, heavy electric clunk with a low thump, single hit",
        level=-2, takes=["OC7KQBJcrMOBDB4SAPjI"], only=True, longest=0.4,
    ),
    sound(
        "game/go", HIT, 1,
        "Massive steel gate slamming open, deep boom, crunchy, short",
        takes=["sS8neOAtNxLETzkaJXVM"], only=True, longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/clock_tick", HIT, 2,
        "One massive clock tick, heavy steel clack with a low thump, tense, very short",
        level=-6, takes=["Kv7MMWEUIzkES8WKLIq6", "5DmisJ2BSLkwHgHMmI3h"], longest=0.15, single=True, punch=TICK,
        plain=["Kv7MMWEUIzkES8WKLIq6"],
    ),
    sound(
        "game/one_minute", WHOLE, 1,
        "Arcade warning stinger, three fast distorted synth brass stabs, rising, urgent, with kick drums",
        takes=["uISKsgbXEKJ2mjnI6NYd"], longest=1, punch=SIGNAL,
    ),
    sound(
        "game/match_end", WHOLE, 1,
        "Final buzzer, huge distorted stadium horn blast with a crash cymbal and sub drop",
        level=1, takes=["4R2z4B2PkuNuIBNHc3yq"], longest=1.6,
    ),
    sound(
        "game/sudden_death", WHOLE, 1,
        "Dark synth siren rising over a heavy industrial drum slam, menacing",
        level=1, takes=["YZHTGdzzwzU1oulA76to"], longest=1.6, punch=SIGNAL,
    ),
    # ---- match ----
    sound(
        "game/lead", WHOLE, 2,
        "Triumphant stinger, two rising distorted guitar power chords, crash cymbal, punchy",
        "Rave synth stab fanfare, two quick rising hits with a breakbeat kick, aggressive",
        takes=["9wzE79uiQBbn9aHV9Odg", "0YykX6uaR6ur608j4ta6"], longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/lead_lost", WHOLE, 2,
        "Falling distorted guitar dive bomb with a hard low drum hit, angry",
        level=-2, takes=["ppnGdQ85WEc7PZpyOHBf", "k2SNkEhugwoZ1rjCdKv5"], longest=0.8, punch=SIGNAL,
        plain=["k2SNkEhugwoZ1rjCdKv5"],
    ),
    sound(
        "game/streak", WHOLE, 2,
        "Killing spree stinger, screaming guitar pinch harmonic over a heavy power chord, huge drum hit",
        level=-1, takes=["c8kCHkogrkHTE08ZDLLJ", "lUKRu6FOrfUPAIZExNjU"], longest=0.9, punch=SIGNAL,
        plain=["lUKRu6FOrfUPAIZExNjU"],
    ),
    # ---- capture zone ----
    sound(
        "game/zone_warn", WHOLE, 1,
        "Military warning buzzer, two distorted low blasts, punchy",
        level=-2, takes=["pjRW29DfNQOWTxtY43do"], longest=0.8,
    ),
    sound(
        "game/zone_move", WHOLE, 1,
        "Machine powering up and jumping away, rising distorted sweep, hard slam",
        level=-2, takes=["YHI2g06bq89pvXubVSUI"], longest=0.9, punch=SIGNAL,
    ),
    sound(
        "game/zone_take", WHOLE, 2,
        "Arcade game bonus stinger, two fast rising distorted synth brass stabs with a hard kick drum, "
        "triumphant, short",
        takes=["1RiOzDTKsI1xaPX1RWfL", "GZiD4eu5UYP6V4hNQ282"], longest=0.8, punch=SIGNAL,
        plain=["1RiOzDTKsI1xaPX1RWfL"],
    ),
    sound(
        "game/zone_lost", WHOLE, 2,
        "Territory lost, falling detuned siren with a hard metal slam, dark",
        level=-2, takes=["1aqBRYVjLurYY6cCTrJa", "tu4TF44h5mmSsGaAnWvo"], longest=0.8, punch=SIGNAL,
    ),
    sound(
        "game/zone_score", HIT, 3,
        "One tight crunchy arcade coin tick, metallic, short",
        "One short punchy cash register clack, saturated",
        level=-10, takes=["53uSlF389b52Il5K5Zij", "cmYUC218GsgAuevHlup1"], only=True, longest=0.2, vary="copies",
    ),
    # ---- race ----
    sound(
        "game/gate", WHOLE, 2,
        "Snare flam with a low whoosh, race checkpoint, punchy, short",
        level=-4, takes=["bLOpIpV17axT1sSqu0O3", "O3OB2DW9SsugGVIgC97i"], only=True, longest=0.5, punch=SIGNAL,
    ),
    sound(
        "game/lap", WHOLE, 1,
        "Race lap done, two big guitar stabs with drums, short",
        takes=["6ejKWsKg3Zh14TavYVyO"], only=True, longest=1, punch=SIGNAL,
    ),
    sound(
        "game/final_lap", WHOLE, 1,
        "Race bell hammered fast with a revving guitar riff hit, urgent, loud",
        level=1, takes=["gZJ4ToUNGzMSlnPhXqKq"], longest=1.1, punch=SIGNAL,
    ),
    sound(
        "game/finish", WHOLE, 1,
        "Checkered flag stinger, roaring crowd, air horn and heavy drum hit",
        level=2, takes=["Ewdf6hIInQLwyzn00qbz"], longest=1.6, punch=SIGNAL,
    ),
    sound(
        "game/wrong_way", WHOLE, 1,
        "Truck reverse klaxon gone mad, two gritty alarm honks, aggressive",
        level=-2, takes=["2TD5ElQ6bFNONHT80goy"], longest=0.7, punch=SIGNAL,
    ),
    # ---- feedback for the player ----
    sound(
        "hit/marker", HIT, 4,
        "Arcade hit confirm, one tight metallic tick with a short low punch, crisp, dry, very short",
        level=-6, takes=["mnfj7cmijrfyR788cflz", "yerM8ppjt5Gx5NnptCgS"], only=True, longest=0.13, single=True,
        low=160, punch=TICK, plain=["mnfj7cmijrfyR788cflz"],
    ),
    sound(
        "hit/marker_heavy", HIT, 3,
        "Arcade heavy hit confirm, double metallic crack with a fat low thump, crunchy, very short",
        level=-3, takes=["PUFwRuNROgmMwRBjcGrb", "ZH6Z8TF1hl1dClUx0O5r"], only=True, longest=0.3, several=True,
        punch=SNAP, plain=["PUFwRuNROgmMwRBjcGrb"],
    ),
    sound(
        "hit/kill", WHOLE, 2,
        "Kill confirmed, brutal metal crunch with a deep sub punch and a short distorted guitar stab",
        level=1, takes=["CNj7BrKWkWq7lY4WrN2B", "Z2ZUtuZthcnMLkfWFVlg"], longest=0.8, several=True, vary=False,
        punch=CRASH, plain=["Z2ZUtuZthcnMLkfWFVlg"],
    ),
    sound(
        "game/assist", WHOLE, 2,
        "Short overdriven synth brass stab, one note, snappy attack, arcade bonus",
        level=-5, takes=["DLnVGnSHnDIU2PG8z7Tm"], only=True, longest=0.5, punch=SIGNAL,
    ),
    sound(
        "game/low_health", LOOP, 1,
        "Submarine alarm pulse, low gritty klaxon beating like a heart, tense, constant",
        level=-8, takes=["a4lhN9yXkED3NDnIiBsd"], only=True, high=1800, punch=ENDLESS_PUNCH,
    ),
    sound(
        "game/heat_warning", WHOLE, 1,
        "Pressure gauge alarm, distorted double pulse rising, tense, short",
        level=-6, takes=["MqBT9a44TI4Ox5ph29uV"], longest=0.6, punch=SIGNAL,
    ),
]
