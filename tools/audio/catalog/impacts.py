"""Hits, props, wreckage, explosions and fire.

`hit/<material>_<light|heavy>` for two bodies meeting, `prop/<kind>_break` with the names of
core_sim::arena::PropKind in snake case.
"""

from .model import BIG_BLAST, BLAST, CRASH, ENDLESS_PUNCH, HIT, LOOP, SNAP, SOFT, TAP, TEAR, WHOLE, sound

SOUNDS = [
    # ---- vehicles against vehicles and scenery ----
    sound(
        "hit/metal_light", HIT, 6,
        "Two die-cast metal cars clack together hard, sharp steel tick, short dense ring, punchy and loud",
        level=-3, takes=["LUBDYVXy3ojrcXd4lijS", "BDMldvP1CEMy3a94Zvk4"], only=True, longest=0.45, single=True,
    ),
    sound(
        "hit/armor", HIT, 5,
        "Sledgehammer on a car hood, short crunchy dent, single hit",
        level=-3, takes=["fF7PTPSDP241RpdlQbQd", "IrLexSlnQVn8IndA1aNN", "wHX9FU95GhFtLuB0xqNz", "wXB7PLOxHJLh9rNs5tew"], only=True,
        longest=0.35, punch=SNAP, plain=["IrLexSlnQVn8IndA1aNN", "wHX9FU95GhFtLuB0xqNz", "wXB7PLOxHJLh9rNs5tew"],
    ),
    sound(
        "hit/metal_heavy", HIT, 6,
        "Violent car crash impact, thick steel crunch, overdriven low-end slam, ringing twisted metal, "
        "extremely loud and punchy",
        level=4, takes=["GKP2exF3avTziVfqb90d", "zS4doQ9UQLOOK3j1RgA7", "yBbLEnfmQsMnZVWnJvhz"], only=True,
        longest=1.1, punch=CRASH, plain=["GKP2exF3avTziVfqb90d", "yBbLEnfmQsMnZVWnJvhz"],
    ),
    sound(
        "hit/plastic_light", HIT, 6,
        "Hard plastic shell smacked once, sharp cracking snap, hollow punch, loud and tight",
        level=-4, takes=["8TGG7c8nk28KfIxVMLJq"], only=True, longest=0.4, single=True, punch=TAP,
    ),
    sound(
        "hit/plastic_heavy", HIT, 5,
        "Large hard plastic crate smashed by a truck, vicious cracking burst, hollow low slam, extremely loud",
        level=3, takes=["v8HlxuW5AIKFEMZVSWWW", "KQ2xirOACyehwLVuiHBI"], only=True, longest=1, punch=CRASH,
        plain=["v8HlxuW5AIKFEMZVSWWW"],
    ),
    sound(
        "hit/wood_light", HIT, 5,
        "Hammer hit on a wooden floor, saturated, tight snapping transient, dry woody knock",
        level=-4, takes=["dxfx7iSdk1ihneu41oWT", "xCAtsT5hVcik1kNBNg1F"], only=True, longest=0.4, single=True,
        punch=TAP, plain=["dxfx7iSdk1ihneu41oWT"],
    ),
    sound(
        "hit/wood_heavy", HIT, 5,
        "Battering ram hitting an oak door, saturated and compressed, splitting crack, booming thud",
        level=3, takes=["6UyDJqQFQGMJgOYpaFX5", "zHQVuaPcLz82wyiLMvDv"], only=True, longest=1, punch=CRASH,
        plain=["6UyDJqQFQGMJgOYpaFX5"],
    ),
    sound(
        "hit/fabric_light", HIT, 4,
        "Heavy cloth slapped once, saturated, snappy transient, short dull thump",
        level=-8, takes=["LjVvg8ockM5carg1CBi2"], only=True, longest=0.4,
    ),
    sound(
        "hit/fabric_heavy", HIT, 4,
        "Heavy punching bag hit by a truck, saturated and compressed, tight slap, deep soft boom",
        level=-1, takes=["RDqaQzLpd5Eh39zKezRO", "r2gDNmdkQt3oD9a1j9YL"], only=True, longest=0.9, punch=CRASH,
    ),
    # ---- props ----
    sound("hit/block_light", HIT, 6, "Solid wooden toy block knocked over on a wooden floor, one clean hollow wood clack, close-mic, dry", level=-3, single=True),
    sound(
        "prop/letter_block_break", WHOLE, 4,
        "Wooden crate smashed by a sledgehammer, saturated, tight snapping transient, splintering planks "
        "clattering",
        level=1, takes=["RHXpNt9IIB3cplxuNYLK", "wjHlY0gUpcoRbloKgikv"], only=True, longest=1.2, punch=SNAP,
    ),
    sound(
        "prop/blocks_tumble", WHOLE, 4,
        "Stack of lumber collapsing on a wooden floor, saturated, hard knocking tumble",
        takes=["l2J6B3yu6owF2oAi4a5o", "F5VOyIrwz2pfnlzrmdSG", "V7p6EwvRAOsnbEoh2Qz0"], only=True, longest=2.2,
        punch=TAP,
    ),
    sound("hit/brick_light", HIT, 6, "Single plastic building brick dropped on a hard floor, light bright plastic click, close-mic, dry", level=-6, single=True),
    sound("hit/brick_heavy", HIT, 5, "Toy car crashing into a stack of plastic building bricks, sharp plastic crack, single hit, close-mic, dry", level=1),
    sound(
        "prop/brick_break", WHOLE, 4,
        "Plastic blocks shattering apart, saturated, tight snapping transient, rattling shower of pieces",
        takes=["i9LCO7cWzaxKCXl40LNp", "VnH43OLsCffQ3zzBDAcV"], only=True, longest=1.4, punch=SNAP,
    ),
    sound("prop/bricks_tumble", WHOLE, 4, "Big wall of plastic building bricks collapsing, long bright plastic avalanche clatter, close-mic, dry", level=2),
    # Marbles click several times in a tenth of a second: one click alone is a tick of 60 ms that nobody takes for glass.
    sound(
        "hit/glass_light", HIT, 6,
        "Thick glass struck by steel once, hard bright clack, short ringing edge, loud",
        level=-4, takes=["Tzpmsre6WboYE5ltatTi"], only=True, longest=0.5, several=True, punch=TAP,
    ),
    sound(
        "hit/glass_heavy", HIT, 5,
        "Steel ball smashing into thick glass, explosive glassy crack, heavy low punch, sharp shards, "
        "extremely loud",
        level=1, takes=["a9ydDw7YwTzzz0se9e3z", "p77gm9Rjyok4455fFcYh"], only=True, longest=1, several=True,
        punch=CRASH, plain=["p77gm9Rjyok4455fFcYh"],
    ),
    sound(
        "prop/marble_break", WHOLE, 3,
        "Solid glass ball shattering, explosive crystal crack, heavy shards bouncing, loud",
        takes=["A3LZ2Whitqi5cGiYNrAg", "lbAZlnIkSZD3Vy9FYUlQ"], only=True, longest=1, punch=TAP,
    ),
    sound("prop/marble_roll", LOOP, 1, "Heavy glass marble rolling on a wooden floor, smooth low steady rolling rumble, constant, close-mic, dry", level=-3),
    sound("prop/can_roll", LOOP, 1, "Empty aluminum can rolling on a wooden floor, light tinny rattle, constant", level=-3),
    sound("prop/ball_roll", LOOP, 1, "Rubber ball rolling on a wooden floor, soft hollow rumble, constant", level=-5),
    sound(
        "hit/pencil_light", HIT, 5,
        "Pencil snapped against wood, saturated, tight snapping transient, dry tick",
        level=-7, takes=["R1sOeC2BkpPGzV6ccLhQ", "LyhxNOAXZJONlVqSt6Kv", "mYe5MbiFoLNP5mgQRVuX"], only=True,
        longest=0.4, single=True, punch=TAP, plain=["mYe5MbiFoLNP5mgQRVuX"],
    ),
    sound(
        "prop/pencil_break", HIT, 4,
        "Broom handle broken over a knee, saturated, tight snapping transient, dry wood split",
        level=-2, takes=["K4ZtaRS2jIhxYPrQ6k0R"], only=True, longest=0.4,
    ),
    sound("prop/pencil_roll", LOOP, 1, "Six-sided wooden pencil rolling across a wooden desk, steady light rattling ticks, constant, close-mic, dry", level=-8),
    sound(
        "hit/book_heavy", HIT, 4,
        "Stack of heavy books hit by a car, saturated, tight slap, heavy thud, fluttering pages",
        takes=["ARkucanxrup19CTQ6dij", "j3Qn10MLYb7wssHuIzLI", "e0jsstuMLUzeo0O2fJcT"], only=True, longest=0.9,
        punch=CRASH, plain=["ARkucanxrup19CTQ6dij", "j3Qn10MLYb7wssHuIzLI"],
    ),
    sound(
        "hit/book_light", HIT, 4,
        "Hardcover book slapped hard once, crisp cover crack, papery thump, loud",
        level=-6, takes=["RWNOmCCiAsbfOZhFzQMr", "wefjaew2GcKeoJFwUNHw"], only=True, longest=0.4, punch=TAP,
    ),
    sound(
        "prop/book_break", WHOLE, 3,
        "Thick book ripped in half, violent tearing crack of the spine, heavy thump, pages bursting out, loud",
        takes=["kdZ7Q8RagR76iqrxKXzb", "oBW0HnVjeJVMbqMcDU4r"], only=True, longest=1.4, punch=SNAP,
        plain=["kdZ7Q8RagR76iqrxKXzb"],
    ),
    sound(
        "hit/tin_light", HIT, 6,
        "Empty tin can kicked once, sharp hollow clang, rattling rim, loud and punchy",
        level=-3, takes=["j1RXvVSNbgH3sT1lyU14", "8c9ruLw0M3qzMDGpCRyC"], only=True, longest=0.5, single=True,
        punch=TAP, plain=["j1RXvVSNbgH3sT1lyU14"],
    ),
    sound(
        "hit/tin_heavy", HIT, 5,
        "Aluminum soda can crushed flat by one violent stomp, loud crisp metallic crunch, tight and punchy, "
        "compressed",
        level=2, takes=["s8WAzDvcKyQwbDKSsges"], only=True, longest=0.9, punch=CRASH,
    ),
    sound(
        "prop/soda_can_break", WHOLE, 4,
        "Shaken beer can exploding, wet blast, crumpling aluminum, short",
        "Soda can bursting, fizzy blast with metal crunch, short",
        level=3, takes=["wD013rpRQGH1pDPAVaM8", "F8gFza3J1wzNgoXyMNmJ", "GQqPLWJ8yGHlGSiRatx7"], only=True,
        longest=1.6, punch=CRASH,
    ),
    sound(
        "hit/domino_light", HIT, 6,
        "Domino tile slapped on a table, heavy short clack, single hit",
        level=-6, takes=["fPScgQCTlL3XT4MGObMJ", "KedXQKDZA1dHYKhvqDeH"], only=True, longest=0.2, punch=TAP,
        plain=["fPScgQCTlL3XT4MGObMJ"],
    ),
    sound(
        "prop/domino_break", WHOLE, 3,
        "Handful of dominoes blasted across a table, saturated, hard clacking burst",
        level=-2, takes=["nCTN4DlQM7k5T9kr5HSB", "uMWNG80tzPY7kB38n4Xs"], only=True, longest=1.2, punch=TAP,
    ),
    sound(
        "prop/domino_run", WHOLE, 3,
        "Long row of wooden dominoes falling fast, rattling run, heavy last hit",
        level=-3, takes=["pQqiyuOaAelcJlLtq71a"], only=True, longest=2.2,
    ),
    sound(
        "hit/cardboard_light", HIT, 5,
        "Cardboard box punched once, sharp papery slap, hollow thump, loud and tight",
        "Thick cardboard struck hard, saturated, tight snapping transient, dry boxy thwack",
        level=-4, takes=["3681uRBgaPcmGOr1n3lH", "enrrc23ixr2g8810RnWK", "jygGUpjQvhpWM964kdQq"], only=True,
        longest=0.4, punch=TAP,
    ),
    sound(
        "hit/cardboard_heavy", HIT, 4,
        "Car smashing through a huge cardboard box, explosive papery crunch, deep hollow boom, extremely loud",
        level=1, takes=["UpVdNs58YXPcyiQVagOC", "oEvF2UjzNbyVePEBcQYY", "2fv4LG7Q1w1MoR3mhuYf"], only=True,
        longest=0.9, punch=CRASH,
    ),
    sound(
        "prop/cardboard_break", WHOLE, 4,
        "Truck ripping through cardboard boxes, saturated, tight crunching transient, tearing and crumpling",
        takes=["JBol6KyUvZjrqhj88NwV", "UTnsg4xrxpXayebJceXd", "fVU0DYtGhtld7QUwgkWT"], only=True, longest=1.2,
        punch=SNAP, plain=["fVU0DYtGhtld7QUwgkWT"],
    ),
    sound(
        "hit/ball_light", HIT, 5,
        "Dodgeball slamming off a wall, saturated, tight snapping transient, rubbery boing",
        level=-3, takes=["kXNbMwvdcgHT1Xck97bT", "85OhcC8s1kHN62cZrIZW", "5vj2CziFLsnQUsg88kKs"], only=True,
        longest=0.5, single=True, vary="copies", punch=TAP, plain=["kXNbMwvdcgHT1Xck97bT"],
    ),
    sound(
        "prop/ball_break", HIT, 3,
        "Huge rubber ball exploding, gunshot-like pop, deep air burst, flapping rubber, extremely loud",
        level=1, takes=["46E5ZoxeSWGMgPr5cfXV", "UeIU4b5NetAvNV22Em2H"], only=True, longest=1, punch=BLAST,
    ),
    # ---- wreckage ----
    sound(
        "scrape/metal", LOOP, 1,
        "Heavy steel panel dragged on concrete, saturated metallic scraping, constant",
        level=-3, takes=["HGVbbLuToynxjo3XmWPs"], only=True, texture=True, length=10,
    ),
    sound(
        "scrape/plastic", LOOP, 1,
        "Hard plastic crate sliding fast over concrete, crunchy even scraping, one steady level, constant",
        level=-5, takes=["qjCcwRYIb9W9MoGFDeok"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "wreck/part_tear", WHOLE, 5,
        "Steel bumper ripped off a car, violent tearing metal shriek, snapping bolts, heavy clanging panel, "
        "extremely loud",
        "Car door torn off its hinges, screeching metal rip, bolt snapping like a gunshot, heavy clank, "
        "extremely loud",
        takes=["69sntTk4aylzrXy1RR0G", "pRHacbY95Rn2DRdo20MB"], only=True, longest=1.2, punch=TEAR,
    ),
    sound(
        "wreck/hubcap", WHOLE, 4,
        "Steel wheel rim dropping and spinning to a stop, loud metallic wobble",
        level=-5, takes=["DkFKbEGZyPoaB3pMgaZv"], only=True, longest=1.8, punch=TAP,
    ),
    sound(
        "wreck/screws", WHOLE, 5,
        "Handful of steel nuts flung on wood, crisp clattering scatter, short",
        level=-9, takes=["BvtjwU9cm3WiRTTIgMjo"], only=True, longest=1, punch=TAP,
    ),
    sound(
        "wreck/part_bounce", WHOLE, 5,
        "Engine hood slammed onto the ground, saturated, sharp metal clang, two hard bounces, rattling",
        level=-3, takes=["A0nFBkfhHeQKDQSjWsu3"], only=True, longest=1.6, punch=TAP,
    ),
    sound(
        "wreck/glass", WHOLE, 4,
        "Windshield exploding, violent glass burst with a hard low punch, thick shards spraying, extremely "
        "loud",
        "Car window smashed with a bat, saturated, tight snapping transient, crunching safety glass tail",
        level=-3, takes=["o4QLRPSbDFbwDivOZLlZ", "kYY1S6qvXaWnbXv6F9xr"], only=True, longest=1.4, punch=TAP,
    ),
    # Its takes only crackle. The can gives the crunch, the landing the weight that comes down on it.
    sound("wreck/crush", WHOLE, 5, "Tin toy car crushed flat under a heavy weight, crunching crumpling metal, close-mic, dry", level=4,
          add=[("hit/tin_heavy", 0.0, 0, 0.72), ("land/heavy", 0.0, -2, 0.85), ("hit/metal_heavy", 0.09, -5, 0.8)]),
    sound(
        "wreck/tire_pop", HIT, 4,
        "Tire exploding, saturated and compressed, tight snapping transient, flapping rubber, hissing air",
        level=2, takes=["G9LqjQmjRmQRju564VuX"], only=True, longest=0.8,
    ),
    sound(
        "wreck/big", HIT, 5,
        "Car blown to pieces, razor-sharp explosion crack, shredding steel, overdriven bass slam, wheels and "
        "panels crashing down, extremely loud",
        "Muscle car exploding, saturated and compressed, violent metal burst, heavy sub drop, clanging "
        "wreckage tail",
        level=7,
        takes=["cCZSUDY8yuLOrSZyfl3f", "hXe9SyVOUwRLG7z2q4v2", "KJRYJobplRIAplRXFdZ0", "6zYHzSjM1f38evYAURT5"],
        only=True, longest=2.6, fall=(0.25, 18), punch=BIG_BLAST,
        plain=["hXe9SyVOUwRLG7z2q4v2", "KJRYJobplRIAplRXFdZ0", "6zYHzSjM1f38evYAURT5"],
    ),
    # ---- explosions ----
    # The game lays the falling pieces and the low thump over the medium and large ones: they only have to bang.
    sound(
        "explosion/small", HIT, 5,
        "Hand grenade blast, saturated and compressed, tight snapping transient, short falling sub drop, "
        "gritty crackle",
        level=3, takes=["QFjnuQfmpIPrtEoCkTqv", "lqI9Z4sGcCEsOvDiimWY"], only=True, longest=1.3, fall=(0.12, 30),
        punch=BLAST, plain=["QFjnuQfmpIPrtEoCkTqv"],
    ),
    sound(
        "explosion/medium", HIT, 5,
        "Massive explosion, razor-sharp crack, overdriven bass blast, sizzling metal shrapnel tail, extremely"
        " loud and punchy",
        "Car bomb explosion, vicious shockwave crack, overdriven low-end slam, raining metal fragments, "
        "extremely loud and punchy",
        level=6,
        takes=["JaDxnKAeixUxI1WbXFA4", "WIssEuxhDFYZlgOhVNQB", "9cIUYZaD7EjlypqnKJeB", "KMpnE6qrOD7c5Fph6vI5"],
        only=True, longest=1.7, fall=(0.14, 26), punch=BLAST, plain=["JaDxnKAeixUxI1WbXFA4"],
    ),
    sound(
        "explosion/large", HIT, 4,
        "Colossal explosion, ear-splitting shockwave crack, overdriven bass blast, roaring fireball, metal "
        "wreckage raining down, extremely loud",
        level=8, takes=["9LMGqrmHwGZ2qfiSBVXs", "zH287QraN0nkuLQI79Hk"], only=True, longest=3, fall=(0.25, 18),
        punch=BIG_BLAST,
    ),
    sound(
        "explosion/sub", HIT, 2,
        "Deep sub bass drop, one huge falling 808 boom, overdriven, very low, no crack",
        "Massive cinematic sub impact, one low punch diving in pitch, saturated bass, no noise",
        level=4, takes=["IEqL0QWZYeTkruNEIrni", "SGpdYo7nldeTx1ffVCIx"], longest=1,
    ),
    sound(
        "explosion/debris", WHOLE, 5,
        "Shower of steel shrapnel and screws crashing onto wood, sharp bouncing clanks, loud",
        level=-5, takes=["wpoMoFyQpamlf6aeWd2N"], only=True, longest=2.2, punch=TAP,
    ),
    # ---- fire ----
    sound(
        "fire/ignite", HIT, 4,
        "Fireball igniting, saturated, tight snapping transient, deep flaming whoosh",
        takes=["mymO0OVPWRKwV67FhYM0", "j7pl3gD2CxH2RUlplg22"], only=True, longest=0.9, fall=(0.2, 26), punch=BLAST,
    ),
    sound(
        "fire/burn", LOOP, 1,
        "Gasoline fire in a steel barrel, deep fluttering roar, crackles, constant",
        level=-5, takes=["dr05GsMX3pvvgk1TCelH"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/fire_loop", LOOP, 1,
        "Gasoline fire in a steel barrel, deep fluttering roar, crackles, constant",
        level=-2, takes=["o17gr3nqq56qzow028Ti"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "fire/out", HIT, 3,
        "Fire extinguisher blast killing flames, hard pressurized burst, steam sizzle, short",
        level=-5, takes=["y5EMFySVx6AlYz8DH95M", "h1d0fVS1wqSqxkVbvnGC"], only=True, longest=0.9, punch=SOFT,
    ),
]
