"""Weapons: `weapon/<weapon>_<event>`."""

from .model import (
    BLAST,
    CANNON,
    CRASH,
    ENDLESS_PUNCH,
    GUN,
    HIT,
    LOOP,
    RISE,
    SIGNAL,
    SNAP,
    SOFT,
    TAP,
    TICK,
    WHOLE,
    sound,
)

SOUNDS = [
    # ---- nail gatling ----
    sound(
        "weapon/gatling_shot", HIT, 6,
        "Single heavy autocannon round, razor-sharp crack, overdriven low punch, steel bolt clack, dry, very "
        "short",
        takes=["dYvEtEHujy9ZWQ6ooSUr", "ZSHTpMbn8wAqD0nWYIEI", "DheEJTl3LO0e5Bf009Di"], only=True, longest=0.22,
        single=True, punch=GUN,
    ),
    sound(
        "weapon/gatling_up", RISE, 2,
        "Minigun barrels spinning up fast, heavy electric motor howl rising, steel barrels whirring, menacing",
        level=-6, takes=["SZ1xsq5F4CYZkrBpiyTE", "saLjcf0283vEcBL0aaGr"], longest=0.8,
    ),
    sound(
        "weapon/gatling_spin", LOOP, 1,
        "Rotary cannon barrels spinning flat out, heavy low metallic whirr, gear growl, constant, no shots",
        level=-8, takes=["CMIw1ixKvLZbzTrbuCEo"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    # The whir of an older loop running down: no take that was made for it sounds as heavy.
    sound("weapon/gatling_down", RISE, 2, takes=["8yCZblS8yhekegJJM0Np", "eEoLwd2xuXyEznEv4jR0"], level=-6, spin=[(0, 1.0), (0.3, 0.62), (0.7, 0.3), (1.2, 0.08)]),
    sound(
        "weapon/casing", WHOLE, 6,
        "One heavy bullet casing dropping on metal, crisp tinkling bounce",
        level=-14, takes=["rGkkAdKK5WW6nI0IZWsE"], only=True, longest=0.7, punch=TAP,
    ),
    sound(
        "weapon/nail_hard", HIT, 6,
        "Steel spike shot into hardwood at high speed, sharp cracking thunk, vibrating metal twang, loud",
        level=-4, takes=["qOYPGWPDFJhghZJBCanZ", "AaN1taQGkRgtrUHNSJuO"], only=True, longest=0.35, single=True,
        punch=SNAP, plain=["AaN1taQGkRgtrUHNSJuO"],
    ),
    sound(
        "weapon/nail_vehicle", HIT, 6,
        "Steel dart slamming into sheet metal, short, saturated, single hit",
        level=-3, takes=["96rYvEJeYKvxc1e07DdL", "L0XJ3aBKB98IKxbdCY5Z"], only=True, longest=0.25, punch=TAP,
    ),
    sound(
        "weapon/nail_plastic", HIT, 5,
        "Steel spike punching through hard plastic at high speed, sharp brittle crack, loud",
        "Bullet hitting a plastic shell, saturated, tight snapping transient, splitting crunch",
        level=-4, takes=["AfWj3FRzatrs1ErdO7X5", "BkT4TFaMY1eq97X4bY74", "UoWOmUN5o7R6BZqhZOWp"], only=True,
        longest=0.3, single=True, punch=SNAP, plain=["AfWj3FRzatrs1ErdO7X5", "UoWOmUN5o7R6BZqhZOWp"],
    ),
    sound(
        "weapon/nail_soft", HIT, 4,
        "Arrow thudding into a thick carpet at high speed, sharp thwack, deep muffled punch",
        "Bullet hitting a sandbag, saturated, tight snapping transient, dull thump",
        level=-7, takes=["1PgrITxpxsKmosopVCf0", "wkjSu7kEzUAIutjFmHvv"], only=True, longest=0.3, punch=SNAP,
    ),
    sound(
        "hit/ricochet", HIT, 4,
        "Bullet ricochet off steel, vicious cracking spark, fast screaming zing away, loud",
        level=-6, takes=["ojrVu35PYrz4jCcyvySk", "lLtZZeuJCyqlzd71DI4E"], only=True, longest=0.8, several=True,
        punch=TICK,
    ),
    # ---- cannon ----
    sound(
        "weapon/cannon_shot", HIT, 5,
        "Massive tank cannon shot, razor-sharp crack, overdriven bass punch, metallic breech ring, extremely "
        "loud",
        level=5, takes=["VkqbQgS2l9ApmpiZ0qrW", "ivHRQP9J0URjpw1qEfAG"], only=True, longest=1.1, fall=(0.14, 30),
        punch=CANNON,
    ),
    sound(
        "weapon/cannon_tail", RISE, 3,
        "Distant artillery echo rolling through a large hall, deep rumbling thunder tail, long",
        level=-2, takes=["CzK1bfrJGdJNjcyiw4sJ", "rHr3Fcidfo4lmvoL20LB"], only=True, longest=2.4, punch=SOFT,
    ),
    sound(
        "weapon/shell_whistle", LOOP, 1,
        "Heavy artillery shell passing overhead, dark tearing air, low howl, no whistle, constant",
        level=-6, takes=["aR2LHjGL2jfDROeJn6CM"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/cannon_reload", WHOLE, 2,
        "Artillery reload, saturated, tight metal clanks, heavy bolt locking",
        level=-5, takes=["jClPFS2wUzrvJk5QnSa0"], only=True, longest=0.9,
    ),
    # ---- rail zapper ----
    # Played faster the fuller the coil is.
    sound("weapon/rail_charge", LOOP, 1, "High voltage transformer humming under load, steady electric buzz with fine crackle, constant", level=-6),
    sound(
        "weapon/rail_hold", LOOP, 1,
        "Tesla coil humming at maximum power, snapping electricity, saturated bass buzz, constant",
        level=-6, takes=["a9ckEYk8KW2fwzWOmp1g"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/rail_shot", HIT, 5,
        "Railgun shot, ear-splitting electric crack, overdriven magnetic bass slam, sizzling plasma tail, "
        "extremely loud",
        level=4, takes=["PKHohg48Mn1Hv5YmmWc3", "glzsayhw3COCs4CZmc8i"], only=True, longest=1.3, fall=(0.12, 28),
        punch=CANNON, plain=["glzsayhw3COCs4CZmc8i"],
    ),
    sound(
        "weapon/rail_fizzle", RISE, 3,
        "Overloaded capacitor failing, harsh sputtering arcs, falling distorted buzz, dull metal thud",
        level=-6, takes=["pkTi6kSOHPH4vPro3dfl"], only=True, longest=1, punch=SOFT,
    ),
    sound(
        "weapon/rail_arc", HIT, 5,
        "Arc welder strike, saturated, tight snapping transient, buzzing electric sizzle",
        level=-2, takes=["NkDyWAJyBI7C0Pa9ItEb", "wpuZWFXWt5OZeWtZwB07"], only=True, longest=0.6, punch=TICK,
        plain=["NkDyWAJyBI7C0Pa9ItEb"],
    ),
    sound(
        "weapon/rail_impact", HIT, 5,
        "Lightning hitting a metal car, saturated and compressed, tight snapping transient, sizzling arcs",
        level=-1, takes=["vs72CExJx9GjZxqWWHFj", "LdT74BMrFGBsQry9WdpU"], only=True, longest=0.9, punch=BLAST,
        plain=["vs72CExJx9GjZxqWWHFj"],
    ),
    # ---- torch ----
    sound(
        "weapon/torch_start", HIT, 3,
        "Flamethrower igniting, hard metallic click, explosive fuel whoomp, roaring flame burst, extremely "
        "loud",
        "Fuel jet catching fire, saturated and compressed, tight snapping transient, deep fiery blast",
        level=-2, takes=["ehXUGDXugMtKPjjGkYr5", "6teQG010Ch8WausAXx48", "TvECFdoE6NgHmvNsGjk3"], longest=0.8,
        punch=BLAST, plain=["ehXUGDXugMtKPjjGkYr5"],
    ),
    sound(
        "weapon/torch_loop", LOOP, 1,
        "Flamethrower at full blast, deep ripping fire roar, heavy low end, constant",
        level=-1, takes=["ckF3mGYuUBOizQdvdIxn"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/torch_end", RISE, 3,
        "Flamethrower shutting off, heavy valve clunk, last burst of flame choking out, gas hiss",
        level=-6, takes=["EqQKuGgd33PxqjfQWtm3", "ZptG6QrNGM8zzRQ9U22O"], only=True, longest=0.8, punch=SOFT,
    ),
    sound(
        "weapon/torch_sizzle", RISE, 4,
        "Paint burning off hot steel, vicious crackling sizzle, bubbling, popping",
        level=-7, takes=["ikaaMVNdNX82OKnSE1wS", "FR4TAaSnhWYNwENA2zS1"], only=True, longest=0.6, punch=TICK,
    ),
    # ---- saw launcher ----
    sound(
        "weapon/saw_shot", HIT, 5,
        "Sawblade launcher firing, massive mechanical thwack, screaming spinning steel flying away, extremely"
        " loud",
        level=1, takes=["WyLZ0iGmaXGS8jWN9bir"], only=True, longest=0.8, punch=SNAP,
    ),
    sound("weapon/saw_loop", LOOP, 1, "Steel saw blade spinning very fast in the air, singing metallic ring, constant, no motor", level=-5),
    sound(
        "weapon/saw_bounce", HIT, 6,
        "Spinning circular saw blade ricochets off steel, violent screeching clang, sparks, whirring away",
        level=-2, takes=["OoPCy6XIKzz8zvIpsqeV", "Iwx8fvIf51rvTdTuA38x"], only=True, longest=0.8, several=True,
        punch=SNAP,
    ),
    sound(
        "weapon/saw_bite", HIT, 5,
        "Circular saw blade ripping into steel armor, violent screaming grind, showers of sparks, extremely "
        "loud",
        takes=["gc46wxeE4yK7UgFPhpcA", "vghKkVaNus6uP5YUOxAR", "3WD4xtwFfJOxXKxkpFvK"], only=True, longest=0.7,
        several=True, punch=SNAP, plain=["gc46wxeE4yK7UgFPhpcA"],
    ),
    # ---- missiles ----
    sound(
        "weapon/missile_seek", HIT, 1,
        "One dry distorted synth tick, cockpit radar, very short",
        level=-10, takes=["Wg0uxl9WEtw88V4EI0bU"], longest=0.12,
    ),
    sound(
        "weapon/missile_lock", WHOLE, 1,
        "Fighter jet cockpit missile lock tone, fast gritty pulsing alarm that turns solid, aggressive, "
        "analog",
        level=-6, takes=["YzWfA3ylIORWgKXgQwpr"], longest=0.8, punch=SIGNAL,
    ),
    sound(
        "weapon/missile_warning", LOOP, 1,
        "Missile alarm in a fighter jet, fast low gritty pulse, constant",
        level=-6, takes=["Re0yPMDQYFOBQl0soS33"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/missile_launch", HIT, 5,
        "Missile launching from a truck, explosive ignition crack, roaring rocket blast tearing away, "
        "extremely loud",
        "Rocket launcher firing, saturated and compressed, tight snapping transient, heavy whoosh, burning "
        "exhaust roar",
        level=1, takes=["uwkI4XEINRL6eApY7ETu", "jBaJpOl7amB1S3ZajD7M"], only=True, longest=1.3,
    ),
    sound(
        "weapon/missile_loop", LOOP, 1,
        "Missile engine burning in flight, roaring rocket jet, gritty crackle, constant",
        level=-3, takes=["8Cjwx8CgyMAcU27oVGvG"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "weapon/missile_bang", HIT, 5,
        "Rocket warhead explosion, saturated and compressed, tight snapping transient, heavy falling sub "
        "drop, gritty burning tail",
        level=5, takes=["3Cz7PlAzEspkbPFYBsBw", "IDX3HAd36BwWwQdIf5Cr"], only=True, longest=1.5, fall=(0.14, 28),
        punch=BLAST, plain=["IDX3HAd36BwWwQdIf5Cr"],
    ),
    # ---- cap mines ----
    sound(
        "weapon/mine_drop", WHOLE, 4,
        "Steel hatch opening and a heavy metal mine dropping out, punchy mechanical clank",
        level=-6, takes=["BuhIud4myC9a19888qsl", "nf97w69hGpXh56yYgAS0"], only=True, longest=0.6, punch=SNAP,
        plain=["BuhIud4myC9a19888qsl"],
    ),
    sound(
        "weapon/mine_arm", WHOLE, 2,
        "Bomb armed, chunky metal switch clunk, two quick gritty beeps, tense",
        level=-7, takes=["HNBvw7h9AY1S8DJZHVT5", "q1X2ChBHUjjSSdILK6NC"], longest=0.6, punch=SNAP,
        plain=["HNBvw7h9AY1S8DJZHVT5"],
    ),
    # A mine beeps every 0.4 s: a whole second of tone was one endless beep.
    sound(
        "weapon/mine_beep", HIT, 1,
        "One distorted sonar ping, tight and punchy, dark, very short",
        level=-6, takes=["E4NwT9kV5cnYwfXBbwC5"], longest=0.14, punch=TICK,
    ),
    sound(
        "weapon/mine_bang", HIT, 5,
        "Buried charge exploding, saturated and compressed, tight snapping transient, dirt blast, clanging "
        "steel fragments",
        level=5, takes=["NxElg0AjYWj1uq4QFG6Z", "zS2NxgPBtZ00HqAuVsQi"], only=True, longest=1.4, fall=(0.14, 28),
        punch=BLAST,
    ),
    # ---- glue and oil ----
    sound(
        "weapon/glue_shot", HIT, 4,
        "Slime cannon firing, punchy pneumatic thump, thick wet gooey burst, loud",
        "Thick sludge blasted from a hose, saturated, tight popping transient, gloopy splatter",
        level=-3, takes=["KBZIbkA0vO3rLT0KBCnI", "UAcVXE83DGkYg7QAEzT0"], only=True, longest=0.7, punch=SNAP,
    ),
    sound(
        "weapon/glue_splat", HIT, 5,
        "Huge blob of slime hitting a wall, heavy wet slap, gooey squelch, stringy drips, loud",
        level=-2, takes=["NC63alB7EbXfU3CXxAVk", "OOK2mg4Z7qi8p67lzr0Z", "ACZmnK2tF4XeVl8seU45"], only=True,
        longest=0.8,
    ),
    sound(
        "weapon/oil_shot", HIT, 4,
        "Hydraulic line bursting, saturated, tight snapping transient, thick greasy spurt",
        level=-3, takes=["nXIPRbqMmveX9278Vd1K"], only=True, longest=0.7, punch=SNAP,
    ),
    sound(
        "weapon/oil_splat", HIT, 5,
        "Thick oil hitting concrete, saturated, tight smacking transient, greasy splash",
        level=-3, takes=["3173iwbm8eRmLpLD2F4R", "N1Jnpgs5wzzXaBRk2cuM"], only=True, longest=0.8, punch=SNAP,
    ),
    sound(
        "weapon/oil_ignite", HIT, 4,
        "Pool of fuel exploding into flames, deep fireball blast, overdriven low end, roaring fire, extremely"
        " loud",
        level=2, takes=["MhmrobrBl3IoH7haxOKK", "1TJAl3mDKS7StR2BJPC7", "KaB9giKBo1CstNvd0mea"], only=True,
        longest=1.2, fall=(0.2, 22), punch=BLAST,
    ),
    # ---- EMP ----
    sound(
        "weapon/emp_charge", RISE, 2,
        "Giant capacitor bank charging up, electric whine climbing fast to a scream, crackling arcs, deep hum"
        " swelling, tense",
        "Tesla coil powering up, distorted buzz rising in pitch and volume, sparks getting faster",
        level=-4, takes=["t3Sw6xtfGTTV5yWU4Ghl", "oFM7FuUItKZ8BAfXUevr"], longest=1.4, punch=SOFT,
    ),
    sound(
        "weapon/emp_pulse", HIT, 4,
        "Shockwave of electricity, saturated and compressed, tight snapping transient, giant falling sub "
        "drop, sizzling discharge tail",
        level=5, takes=["g0eoW0JJPikVyfoBC0VJ", "DKwAx3xOAgDHoTeK4DOt"], only=True, longest=1.6, fall=(0.2, 22),
        vary="copies", punch=BLAST,
    ),
    sound(
        "weapon/emp_spark", HIT, 5,
        "Short circuit sparks bursting from a machine, vicious electric snaps, crackling, loud",
        level=-2, takes=["8tAaaT5znjzDg0WiWvzs", "JsvLkoThfLi2RmFpZvXD"], only=True, longest=0.5, several=True,
    ),
    sound(
        "weapon/emp_fizzle", LOOP, 1,
        "Electronics short-circuiting, stuttering distorted buzz, violent sparks, constant",
        level=-6, takes=["hVvOciDP5Y99dicekDM8"], only=True,
    ),
    # ---- plough ----
    sound(
        "weapon/plow_thrust", HIT, 4,
        "Massive hydraulic ram firing forward, explosive air blast, heavy steel slam at the end, extremely "
        "loud",
        level=1, takes=["QZq4oS1iQ1xxVwJrMwCz", "jb0C7FGSWniqqhrnuHFE", "GDtQbXSgNiAnS6S14CZE"], only=True,
        longest=0.8, punch=CRASH, plain=["QZq4oS1iQ1xxVwJrMwCz", "jb0C7FGSWniqqhrnuHFE"],
    ),
    sound(
        "weapon/plow_slam", HIT, 5,
        "Wrecking ball hitting a steel truck, saturated and compressed, tight crack, massive clanging boom",
        level=5, takes=["990cGwbP41veekgfwhQq", "lNJ19uF0s1lPvyv8DmOv", "iB0dmqA249BWXz6dVFXa"], only=True,
        longest=1.2, punch=CRASH, plain=["iB0dmqA249BWXz6dVFXa"],
    ),
    sound(
        "weapon/plow_scrape", LOOP, 1,
        "Steel blade dragged hard over the floor, saturated harsh scraping, constant",
        level=-6, takes=["gwuZu9Pdh1hjoy0eyzUc"], only=True, punch=ENDLESS_PUNCH,
    ),
    # ---- sentry trailer ----
    sound(
        "weapon/sentry_unfold", WHOLE, 2,
        "Military gun turret deploying fast, steel legs slamming out, servo snarl, heavy lock clunk, loud",
        "Robot weapon unfolding in half a second, saturated, rapid metal clacks, hydraulic punch, final latch",
        level=-1, takes=["uFjwhg1RjbhwBskdjmUg", "LTiyCkSSCb3XevktTjEL"], longest=1.4, punch=SNAP,
    ),
    sound(
        "weapon/sentry_servo", LOOP, 1,
        "Robot arm turning at one speed, saturated servo motor whirr, crisp little gears, constant",
        level=-10, takes=["q0EEZSjN1OXLFymLOUgd"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "weapon/sentry_alert", WHOLE, 2,
        "Military robot alert, distorted double beep, rifle bolt clack, aggressive",
        level=-7, takes=["CAQaNkNtsWtjcnsXIlF1", "eWUTsZgrrhMn4Klcl5li"], longest=0.5, punch=SIGNAL,
    ),
    sound("weapon/sentry_shot", HIT, 6, "Single small automatic gun shot, tight dry snap with a metallic click, close-mic", level=-2, single=True, longest=0.45, fade=0.25, low=70, join=0.3, reject=["H9T5ZuU2bP5zRzV4C7Vu"]),
    sound(
        "weapon/sentry_expire", WHOLE, 2,
        "Robot shutting down, distorted servo groan falling in pitch, heavy steel slump, last spark",
        level=-4, takes=["j07b3qFpUZy1uZOEPJmT"], only=True, longest=1.4, punch=SNAP,
    ),
    # ---- shared by all ----
    sound(
        "weapon/empty", HIT, 3,
        "Jammed machine gun trigger, dry heavy clunk, short",
        level=-10, takes=["g3yJWMeQob6feaTt4JN4"], only=True, longest=0.25, punch=TAP,
    ),
    sound(
        "weapon/overheat", WHOLE, 2,
        "Gun barrel overheating, violent steam burst, red hot metal sizzling, valve popping, loud",
        level=-3, takes=["OZAS2FO0T5fgn1qkDKAh", "OcyhSuByadvbjkM2hoUR"], longest=1.5, punch=SNAP,
        plain=["OcyhSuByadvbjkM2hoUR"],
    ),
    sound("weapon/ready", WHOLE, 2, "Rifle bolt cocking, crisp mechanical clack-clack, close-mic, dry", level=-8, lead=6),
    sound(
        "weapon/turret", LOOP, 1,
        "Tank turret rotating, heavy geared motor growl, steel ring grinding, constant",
        level=-10, takes=["tQzOVVPbNxnEuWeqM15B"], only=True, punch=ENDLESS_PUNCH,
    ),
]
