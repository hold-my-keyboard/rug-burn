"""Hits, props, wreckage, explosions and fire.

`hit/<material>_<light|heavy>` for two bodies meeting, `prop/<kind>_break` with the names of
core_sim::arena::PropKind in snake case.
"""

from .model import HIT, LOOP, WHOLE, sound

SOUNDS = [
    # ---- vehicles against vehicles and scenery ----
    sound("hit/metal_light", HIT, 6, "Two small die-cast metal toy cars knocking together, short dense metal clack, close-mic, dry", level=-3, single=True),
    # A shot that does nothing: metal knocks without their ring.
    sound(
        "hit/armor", HIT, 5, takes=["4Jn3HzUCVx2aSFONIqw6", "xDkYSjFMJVgFwjzsRPWJ", "H6AhE738esiLDIdpKvGt", "gYatl6ijxnih7f3S7bp4"],
        level=-3, speed=0.8, high=1100, tilt=[(200, 4)], longest=0.24, fade=0.23,
    ),
    sound("hit/metal_heavy", HIT, 6, "Heavy metal car body crash, crunching sheet metal with a deep thud, single hit, close-mic, dry", level=4),
    sound("hit/plastic_light", HIT, 6, "Two hard plastic toys knocking together, short hollow clack, close-mic, dry", level=-4, single=True),
    sound("hit/plastic_heavy", HIT, 5, "Big hollow plastic toy smashed hard against a table, loud cracking clatter, single hit, close-mic, dry", level=3),
    sound("hit/wood_light", HIT, 5, "Small metal toy bumping into solid wooden furniture, short woody knock, close-mic, dry", level=-4, single=True),
    sound("hit/wood_heavy", HIT, 5, "Heavy metal object slamming into a big hollow wooden cabinet, deep booming knock, single hit, close-mic, dry", level=3),
    sound("hit/fabric_light", HIT, 4, "Small object bumping into a pillow, soft short fabric thud, close-mic, dry", level=-8),
    sound("hit/fabric_heavy", HIT, 4, "Heavy object thrown into thick bedding, deep soft fabric whump, single hit, close-mic, dry", level=-1),
    # ---- props ----
    sound("hit/block_light", HIT, 6, "Solid wooden toy block knocked over on a wooden floor, one clean hollow wood clack, close-mic, dry", level=-3, single=True),
    sound("prop/letter_block_break", WHOLE, 4, "Wooden toy block splitting apart, sharp wood crack and splinters falling, close-mic, dry", level=1),
    sound("prop/blocks_tumble", WHOLE, 4, "Stack of wooden toy blocks tumbling down on a wooden floor, hollow clacking clatter, close-mic, dry"),
    sound("hit/brick_light", HIT, 6, "Single plastic building brick dropped on a hard floor, light bright plastic click, close-mic, dry", level=-6, single=True),
    sound("hit/brick_heavy", HIT, 5, "Toy car crashing into a stack of plastic building bricks, sharp plastic crack, single hit, close-mic, dry", level=1),
    sound("prop/brick_break", WHOLE, 4, "Plastic building bricks snapping apart and scattering, bright clicking clatter, close-mic, dry"),
    sound("prop/bricks_tumble", WHOLE, 4, "Big wall of plastic building bricks collapsing, long bright plastic avalanche clatter, close-mic, dry", level=2),
    # Marbles click several times in a tenth of a second: one click alone is a tick of 60 ms that nobody takes for glass.
    sound("hit/glass_light", HIT, 6, "Two big glass marbles clicking together once, hard bright glass clack, close-mic, dry", level=-4, several=True, low=150),
    sound("hit/glass_heavy", HIT, 5, "Big heavy glass marble smashing into thick glass, loud hard glassy crack, single hit, close-mic, dry", level=1, several=True, low=60, clean=20),
    sound("prop/marble_break", WHOLE, 3, "Thick glass marble cracking apart, sharp glass crunch and small shards, close-mic, dry"),
    sound("prop/marble_roll", LOOP, 1, "Heavy glass marble rolling on a wooden floor, smooth low steady rolling rumble, constant, close-mic, dry", level=-3),
    sound("hit/pencil_light", HIT, 5, "Wooden pencil dropped on a table, light woody rattle tick, close-mic, dry", level=-7, single=True),
    sound("prop/pencil_break", HIT, 4, "Wooden pencil snapping in half, crisp dry wood snap, close-mic", level=-2),
    sound("prop/pencil_roll", LOOP, 1, "Six-sided wooden pencil rolling across a wooden desk, steady light rattling ticks, constant, close-mic, dry", level=-8),
    sound("hit/book_heavy", HIT, 4, "Heavy hardcover book dropped flat on a wooden floor, dull papery thump, single hit, close-mic, dry"),
    sound("hit/book_light", HIT, 4, "Small toy bumping into the cover of a hardcover book, short papery tap, close-mic, dry", level=-6),
    sound("prop/book_break", WHOLE, 3, "Hardcover book torn open, pages ripping and fluttering, close-mic, dry"),
    sound("hit/tin_light", HIT, 6, "Empty aluminium soda can knocked over, short hollow tinny clank, close-mic, dry", level=-3, single=True),
    sound("hit/tin_heavy", HIT, 5, "Empty metal can crushed by one hard blow, loud hollow tin crunch, close-mic, dry", level=2),
    sound("prop/soda_can_break", WHOLE, 4, "Soda can bursting open, sharp metallic pop and a pressurized fizzing spray, close-mic, dry", level=3),
    sound("hit/domino_light", HIT, 6, "Single domino tile falling over on a table, small hard clack, close-mic, dry", level=-6, single=True, reject=["KsHUqN4ttFU4A3r002Fj#2"]),
    sound("prop/domino_break", WHOLE, 3, "Handful of domino tiles scattering on a wooden table, quick hard clicking, close-mic, dry", level=-2),
    sound("prop/domino_run", WHOLE, 3, "Long row of dominoes toppling one after another, fast even clicking run, close-mic, dry", level=-3),
    sound("hit/cardboard_light", HIT, 5, "Empty cardboard box struck once, hollow papery thump, close-mic, dry", level=-4),
    sound("hit/cardboard_heavy", HIT, 4, "Heavy object punching into a big cardboard box, deep hollow papery boom, single hit, close-mic, dry", level=1),
    sound("prop/cardboard_break", WHOLE, 4, "Cardboard box punched through and torn, rough ripping crunch, close-mic, dry"),
    sound("hit/ball_light", HIT, 5, "Hollow rubber ball bouncing once on a wooden floor, round springy boing thud, close-mic, dry", level=-3, single=True, vary="copies"),
    sound("prop/ball_break", HIT, 3, "Inflated rubber ball popping, sudden dull burst and air rushing out, close-mic, dry", level=1),
    # ---- wreckage ----
    sound("scrape/metal", LOOP, 2, "Metal car body scraping along a hard floor, harsh continuous metallic grinding, constant, close-mic, dry", level=-3, texture=True),
    sound("scrape/plastic", LOOP, 2, "Hard plastic shell scraping along a wooden floor, rough hollow scratching, constant, close-mic, dry", level=-5, texture=True),
    sound("wreck/part_tear", WHOLE, 5, "Car bumper torn off, wrenching metal creak and a snapping bracket, close-mic, dry"),
    sound("wreck/hubcap", WHOLE, 4, "Metal hubcap dropped on a wooden floor, spinning and wobbling faster until it rests, close-mic, dry", level=-5),
    sound("wreck/screws", WHOLE, 5, "A few small metal screws scattering on a wooden floor, light bright tinkling, close-mic, dry", level=-9, reject=["ruoHFcbqC540qBpfVYwd"]),
    sound("wreck/part_bounce", WHOLE, 5, "Thin sheet metal panel falling on a wooden floor, rattling tinny clatter, close-mic, dry", level=-3),
    sound("wreck/glass", WHOLE, 4, "Small car window shattering, bright glass burst and falling crumbs, close-mic, dry", level=-3),
    # Its takes only crackle. The can gives the crunch, the landing the weight that comes down on it.
    sound("wreck/crush", WHOLE, 5, "Tin toy car crushed flat under a heavy weight, crunching crumpling metal, close-mic, dry", level=4,
          add=[("hit/tin_heavy", 0.0, 0, 0.72), ("land/heavy", 0.0, -2, 0.85), ("hit/metal_heavy", 0.09, -5, 0.8)]),
    sound("wreck/tire_pop", HIT, 4, "Rubber tire bursting, sharp loud pop and air rushing out, close-mic, dry", level=2),
    sound("wreck/big", HIT, 5, "Car exploding, massive low boom with tearing metal and falling debris, close-mic, dry", level=7,
          fall=(0.15, 26), borrow=[("MN4CG339pkxaOWk79XAK", 1.12)]),
    # ---- explosions ----
    # The game lays the falling pieces and the low thump over the medium and large ones: they only have to bang.
    sound("explosion/small", HIT, 5, "Small explosion, tight punchy bang with a short low thump, close-mic, dry", level=3,
          borrow=[("6KxqqwfDqjp08xBD3SRK", 0.9), ("VJCTprAWwRQcGnA0xqZ1", 0.92), ("ykVJufFN29eGB9GE5L2S", 1.3)]),
    sound("explosion/medium", HIT, 5, "Medium explosion, deep punchy boom with crackling fire and debris, close-mic, dry", level=6,
          fall=(0.1, 34), borrow=[("9V3HmS55gUlqFIwDn9oQ", 1.2), ("38rRevHM6jYEJ36304yN", 0.7)]),
    sound("explosion/large", HIT, 4, "Huge explosion, enormous deep boom, rumbling low end and heavy falling debris, close-mic", level=8,
          fall=(0.15, 26), borrow=[("j77twmTgJxoqrMWYIjiN", 0.85)]),
    sound("explosion/sub", HIT, 2, "Deep sub bass boom, one low soft thump falling in pitch, no crack, no debris", level=4),
    # Its takes are a hiss with ticks in it. Now they are only the dust between single things that fall.
    sound("explosion/debris", WHOLE, 5, "Small bits of plastic, metal and wood raining down on a wooden floor, scattered clatter, close-mic, dry", level=-5,
          rain={"seconds": 1.7, "drops": 30, "bed": -11, "things": [
              ("hit/plastic_light", 5, -3), ("hit/brick_light", 4, -5), ("hit/block_light", 3, -4), ("hit/pencil_light", 3, -5),
              ("hit/metal_light", 2, -7), ("hit/domino_light", 2, -7), ("hit/tin_light", 1, -9),
          ]}),
    # ---- fire ----
    sound("fire/ignite", HIT, 4, "Fuel catching fire, quick soft whoosh of flame, close-mic, dry", fall=(0.12, 30)),
    sound("fire/burn", LOOP, 1, "Small fierce fire burning, steady flames and crackling plastic, constant, close-mic, dry", level=-5),
    sound("weapon/fire_loop", LOOP, 1, "Large pool of burning oil, deep steady roaring flames, constant, close-mic", level=-2),
    sound("fire/out", HIT, 3, "Flames smothered, short steamy hiss dying away, close-mic, dry", level=-5),
]
