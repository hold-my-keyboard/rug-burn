"""What the rules of the game say: pickups, pads, shields, countdown, zones, laps, hits."""

from .model import HIT, LOOP, WHOLE, sound

SOUNDS = [
    # ---- pickups, `game/pickup/<core_sim::pickups::PickupKind>` ----
    sound("game/pickup_repair", WHOLE, 2, "Quick ratchet wrench turns ending in a bright metal ping, close-mic, dry", tilt=[(5000, -9)]),
    sound("game/pickup_ammo", WHOLE, 2, "Handful of metal rounds poured in and a magazine clicking shut, close-mic, dry"),
    sound("game/pickup_boost", WHOLE, 2, "Fizzy pressurized gas canister filling fast, rising whoosh and a snap, close-mic, dry"),
    sound("game/pickup_overcharge", WHOLE, 2, "Heavy electric power surge, deep buzzing swell with crackling sparks, close-mic, dry", level=2, low=130),
    sound("game/pickup_shield", WHOLE, 2, "Glass bubble forming, rising shimmering ringing tone with a soft pop, close-mic, dry"),
    sound("game/pad_ready", WHOLE, 2, "Small metal spring lid popping open with a tiny toy bell ding, close-mic, dry", level=-8, speed=0.6),
    sound("game/pad_hum", LOOP, 1, "Tiny music box shimmer, very soft steady glassy hum, constant, dry", level=-16),
    # ---- effects on the car ----
    # Its own takes are bare tones of 56 Hz, a boom in headphones and nothing on small speakers.
    sound("game/shield_loop", LOOP, 1, takes=["C3sw9QTk3OLu3oiovwW5"], level=-10, speed=1.5, low=100, high=1500, calm=2),
    sound("game/shield_hit", HIT, 5, "Projectile bouncing off a thick glass dome, short ringing glassy bonk, close-mic, dry", level=-1, vary="copies",
          borrow=[("CdBRzQnorQM50oDOSQtE", 0.8), ("z2iqbWmmMFwxYZMBij4F", 0.85)]),
    sound("game/shield_end", WHOLE, 2, "Glass bubble deflating, falling shimmering tone and a soft pop, dry", level=-4),
    sound("game/overcharge_loop", LOOP, 1, "Overloaded electric transformer, angry pulsing buzz with small sparks, constant, close-mic, dry", level=-8),
    sound("game/overcharge_end", WHOLE, 2, "Electric power draining away, buzzing hum falling to silence, dry", level=-4),
    sound("game/booster_pad", HIT, 4, "Spinning rubber launcher wheels grabbing and shooting something forward, quick zipping whoosh, close-mic, dry", level=1, vary="pairs"),
    sound("game/booster_hum", LOOP, 1, "Two rubber launcher wheels spinning, steady small electric motor buzz, constant, close-mic, dry", level=-10),
    sound("game/spawn", WHOLE, 3, "Toy car dropped onto a wooden floor, springy bounce and a bright tiny bell sparkle, close-mic, dry"),
    sound("game/put_back", WHOLE, 2, "Quick finger snatch whoosh and a toy set down with a small plastic click, close-mic, dry", level=-4,
          reject=["BRcLDjQRipyIUYGirBT4"]),  # clicks a whole second after the snatch
    # ---- clock ----
    # Whatever was asked for, beeps come back at 4 kHz, where ears hurt most: slowed down. "Go" is a fifth above.
    sound("game/countdown", HIT, 1, "One short medium-pitched starting light beep, small speaker, dry", level=-2, speed=0.5, longest=0.3, fade=0.04),
    sound("game/go", HIT, 1, "One long high-pitched starting signal beep, bright, small speaker, dry", speed=0.75, longest=0.8, fade=0.15),
    sound("game/clock_tick", HIT, 2, "One loud mechanical kitchen timer tick, close-mic, dry", level=-6, single=True),
    sound("game/one_minute", WHOLE, 1, "Small mechanical alarm bell ringing briefly, tinny hammer bell, close-mic, dry"),
    sound("game/match_end", WHOLE, 1, "Kitchen timer going off, long rattling mechanical ring, close-mic, dry", level=1),
    sound("game/sudden_death", WHOLE, 1, "Low threatening toy siren winding up, hand-cranked, close-mic, dry", level=1),
    # ---- match ----
    sound("game/lead", WHOLE, 2, "Short rising two-note toy trumpet call, cheerful and proud, dry"),
    sound("game/lead_lost", WHOLE, 2, "Short falling two-note toy trombone slide, disappointed, dry", level=-2),
    sound("game/streak", WHOLE, 2, "Quick rising glockenspiel run of four notes, bright, dry", level=-1),
    # ---- capture zone ----
    sound("game/zone_warn", WHOLE, 1, "Bicycle bell rung twice quickly, bright, close-mic, dry", level=-2),
    sound("game/zone_move", WHOLE, 1, "Party horn unrolling, one short funny toot, close-mic, dry", level=-2),
    sound("game/zone_take", WHOLE, 2, "Small flag planted, wood knock and a bright rising three-note toy piano chime, dry"),
    sound("game/zone_lost", WHOLE, 2, "Dull falling three-note toy piano chime, muted, dry", level=-2),
    sound("game/zone_score", HIT, 3, "One soft wooden abacus bead click, close-mic, dry", level=-10, speed=0.6, vary="copies", reject=["DoezoMxaPIsF985IUmIq#2"]),
    # ---- race ----
    sound("game/gate", WHOLE, 2, "Short bright double glockenspiel ding, dry", level=-4),
    sound("game/lap", WHOLE, 1, "Mechanical lap counter flipping over with a bright bell ding, close-mic, dry"),
    sound("game/final_lap", WHOLE, 1, "Hand bell rung hard several times, last lap race bell, close-mic, dry", level=1),
    sound("game/finish", WHOLE, 1, "Toy air horn and a burst of party crackers, short, dry", level=2),
    sound("game/wrong_way", WHOLE, 1, "Two short low rejecting buzzer beeps, small speaker, dry", level=-2),
    # ---- feedback for the player ----
    sound("hit/marker", HIT, 4, "One tiny crisp tick, small wooden stick on hard plastic, close-mic, dry", level=-6, single=True, join=0.06, low=180, longest=0.12, fade=0.06),
    sound("hit/marker_heavy", HIT, 3, "One crisp double tick, small metal hammer on hard plastic, close-mic, dry", level=-3),
    sound("hit/kill", WHOLE, 2, "Desk bell struck once with a crunchy crushed can underneath, close-mic, dry", level=1, vary=False, speed=0.8, reject=["1gmtBX1FwmaekY5PnemT"]),
    sound("game/assist", WHOLE, 2, "Single soft muted glockenspiel note, dry", level=-5),
    # The missile warning, half as fast and dull, so that nobody takes one for the other.
    sound("game/low_health", LOOP, 1, takes=["7inEq0AkTCpc7vk6C2eL"], level=-8, speed=0.5, high=1800),
    sound("game/heat_warning", WHOLE, 1, "Three quick worried rising beeps, small cheap toy speaker, dry", level=-6, speed=0.75),
]
