"""Weapons: `weapon/<weapon>_<event>`."""

from .model import HIT, LOOP, RISE, WHOLE, sound

SOUNDS = [
    # ---- nail gatling ----
    # Fifteen of them a second: only short ones of the same kind, or it rattles like a box of tools.
    sound(
        "weapon/gatling_shot", HIT, 6, "Single nail gun shot, sharp pneumatic crack with a heavy metallic snap, close-mic, dry",
        takes=["oAhRQWnznDd5WuEO02Oi", "MgriCi8AqcC93Es5EVRX", "MgriCi8AqcC93Es5EVRX#2"],
        reject=["aguP2ejcRscHTl5cTYZq#2", "RIGphejsxBiNnuElqboO", "oAhRQWnznDd5WuEO02Oi#2", "oAhRQWnznDd5WuEO02Oi#3"], single=True, longest=0.3,
    ),
    # The takes made for these two only clicked and hissed. The whir of the loop itself, faster and slower, fits it best.
    sound("weapon/gatling_up", RISE, 2, takes=["eEoLwd2xuXyEznEv4jR0", "8yCZblS8yhekegJJM0Np"], level=-6, spin=[(0, 0.12), (0.12, 0.3), (0.55, 1.0), (0.75, 1.0)], fade=0.2),
    sound("weapon/gatling_spin", LOOP, 1, "Rotary gun barrels spinning at full speed, steady electric motor whir with light metal rattle, constant, no shots", level=-8),
    sound("weapon/gatling_down", RISE, 2, takes=["8yCZblS8yhekegJJM0Np", "eEoLwd2xuXyEznEv4jR0"], level=-6, spin=[(0, 1.0), (0.3, 0.62), (0.7, 0.3), (1.2, 0.08)]),
    sound("weapon/casing", WHOLE, 6, "One small brass casing bouncing on a wooden floor, tiny bright tinkles, close-mic, dry", level=-14),
    sound("weapon/nail_hard", HIT, 6, "Single steel nail slamming into hard oak wood, tight woody thunk with a bright tick, close-mic, dry", level=-4, single=True),
    sound("weapon/nail_vehicle", HIT, 6, "Single steel nail punching through thin sheet metal, sharp tinny clank with a short ring, close-mic, dry", level=-3, single=True,
          borrow=[("H6AhE738esiLDIdpKvGt", 1.45), ("gYatl6ijxnih7f3S7bp4", 1.45)]),
    sound("weapon/nail_plastic", HIT, 5, "Single steel pellet hitting a hard plastic shell, sharp brittle clack, close-mic, dry", level=-4, single=True),
    sound("weapon/nail_soft", HIT, 4, "Single nail thudding into thick carpet, soft muffled thup, close-mic, dry", level=-7),
    sound("hit/ricochet", HIT, 4, "Single bullet ricochet off a metal plate, bright ping and a fast falling whine, dry", level=-6),
    # ---- cannon ----
    sound("weapon/cannon_shot", HIT, 5, "Single heavy cannon shot, huge punchy low boom with a hard metallic crack, close-mic, dry, no echo", level=5),
    sound("weapon/cannon_tail", RISE, 3, "Echo of a distant boom rolling away in a large empty wooden room, soft low rumbling tail", level=-2),
    sound("weapon/shell_whistle", LOOP, 1, "Artillery shell whistling through the air, steady airy whistle at one constant pitch", level=-6, note=700, wide=1.0),
    sound("weapon/cannon_reload", WHOLE, 2, "Heavy shell sliding into a metal tube and a steel breech clanking shut, close-mic, dry", level=-5),
    # ---- rail zapper ----
    sound("weapon/rail_hold", LOOP, 1, "High voltage capacitor fully charged, steady tense electric hum with fine static crackle, constant", level=-6),
    sound("weapon/rail_shot", HIT, 5, "Single railgun shot, violent electric crack with a deep magnetic thump, close-mic, dry", level=4, fall=(0.12, 30)),
    # The takes buzz evenly and stop. Played as a motor that stumbles and dies, after a last small arc, they fail.
    sound(
        "weapon/rail_fizzle", RISE, 3, "Electric discharge failing, short weak buzz sputtering out, close-mic, dry",
        takes=["9WPraoqsVqv37Rrsovqv", "BBdofbKsSx5bg8MFnMbE", "FDz7PwtXhnkHWbl0Mo93"], level=-6, fade=0.25,
        spin=[(0, 1.0), (0.08, 1.05), (0.17, 0.4), (0.27, 0.95), (0.36, 0.85), (0.45, 0.25), (0.56, 0.7), (0.66, 0.15), (0.78, 0.45), (0.9, 0.1), (1.0, 0.2), (1.15, 0.03)],
        add=[("weapon/rail_arc", 0.0, -4, 0.9)],
    ),
    sound("weapon/rail_arc", HIT, 5, "Short electric arc zap, sharp crackling spark, close-mic, dry", level=-2),
    sound("weapon/rail_impact", HIT, 5, "Electric bolt hitting metal, sizzling snap with hot sparks spitting, close-mic, dry", level=-1),
    # ---- torch ----
    sound("weapon/torch_start", HIT, 3, "Gas torch igniting, one click and a sudden whoomp of flame, close-mic, dry", level=-2),
    sound("weapon/torch_loop", LOOP, 2, "Flamethrower burning steadily, roaring pressurized gas flame, constant, close-mic", level=-1),
    # The flame of the loop, running out of gas.
    sound("weapon/torch_end", RISE, 3, takes=["Qiy59IXBS9kMeCG2DxtQ", "u8EPdSaWnQeFQB1taHbk"], level=-6, spin=[(0, 1.0), (0.12, 0.8), (0.35, 0.4), (0.7, 0.12)], fade=0.3),
    # No take of its own yet: the hiss of overheated metal is the same kind of sound.
    sound("weapon/torch_sizzle", RISE, 4, "Fire licking painted plastic, short sizzling hiss and crackle, close-mic, dry", takes=["LzJgvuZQAha4qsnDJQq5", "y0c6FNlo0qRTTza2l53Y", "yhDktYfzG4ov8RdvxMsy"], level=-7, low=900, longest=0.45, fade=0.25),
    # ---- saw launcher ----
    sound("weapon/saw_shot", HIT, 5, "Spring launcher firing a steel disc, heavy mechanical thwack with a ringing blade, close-mic, dry", level=1),
    sound("weapon/saw_loop", LOOP, 1, "Steel saw blade spinning very fast in the air, singing metallic ring, constant, no motor", level=-5),
    sound("weapon/saw_bounce", HIT, 6, "Spinning steel saw blade glancing off a hard surface, bright metallic zing, close-mic, dry", level=-2, single=True),
    sound("weapon/saw_bite", HIT, 5, "Saw blade biting into metal and plastic, short harsh grinding cut, close-mic, dry"),
    # ---- missiles ----
    sound("weapon/missile_seek", HIT, 1, "One short clean radar blip, small cheap speaker, dry", level=-10, longest=0.09, fade=0.03),
    sound("weapon/missile_lock", WHOLE, 1, "Three fast urgent high electronic beeps, target locked signal, small speaker, dry", level=-6, speed=0.75),
    sound("weapon/missile_warning", LOOP, 1, "Urgent two-tone electronic missile warning alarm, fast beeping, small cheap speaker, dry", level=-6, speed=0.75),
    sound("weapon/missile_launch", HIT, 5, "Small rocket launching, sharp ignition pop and a fast fiery whoosh, close-mic, dry", level=1),
    sound("weapon/missile_loop", LOOP, 1, "Small rocket motor burning in flight, steady hissing roar, constant", level=-3),
    sound("weapon/missile_bang", HIT, 5, "Small rocket explosion, sharp punchy bang with crackling debris, close-mic, dry", level=5),
    # ---- cap mines ----
    sound("weapon/mine_drop", WHOLE, 4, "Metal bottle cap dropping on a wooden floor, short wobbling clink, close-mic, dry", level=-6),
    sound("weapon/mine_arm", WHOLE, 2, "Small mechanism arming, crisp double click with a rising electronic chirp, close-mic, dry", level=-7),
    # A mine beeps every 0.4 s: a whole second of tone was one endless beep.
    sound("weapon/mine_beep", HIT, 1, "One short high electronic warning beep, tiny piezo buzzer, dry", level=-6, longest=0.14, fade=0.03),
    sound("weapon/mine_bang", HIT, 5, "Gunpowder cap exploding, hard sharp bang with a low thump and tinkling metal shrapnel, close-mic, dry", level=5),
    # ---- glue and oil ----
    sound("weapon/glue_shot", HIT, 4, "Thick glue squirting from a nozzle, wet rubbery spurt, close-mic, dry", level=-3),
    sound("weapon/glue_splat", HIT, 5, "Big blob of thick glue splatting on a wooden floor, wet heavy slap, close-mic, dry", level=-2),
    sound("weapon/oil_shot", HIT, 4, "Oil squirting from a pump nozzle, wet pressurized spray, close-mic, dry", level=-3),
    sound("weapon/oil_splat", HIT, 5, "Thin oil splashing onto a wooden floor, wet slick splash, close-mic, dry", level=-3),
    # What lights a fire, deeper: the takes made for this one were too faint.
    sound(
        "weapon/oil_ignite", HIT, 4, takes=["RMeVSbYucq5ukQsEstKi", "hJgPdtI9jyJQvzAqwDyg"],
        level=2, speed=0.68, tilt=[(160, 4)], several=True, fall=(0.15, 26),
    ),
    # ---- EMP ----
    sound("weapon/emp_charge", RISE, 2, "Static electricity building up, crackling buzz rising in pitch and level, dry", level=-4),
    # Two of its takes are nothing but hum. The others have the pulse, one of them late; the arc gives the crack, the
    # blast the weight.
    sound("weapon/emp_pulse", HIT, 4, "Electromagnetic pulse blast, deep electric thump with a sweeping static discharge, close-mic, dry", level=5,
          takes=["Lu75NBQgCW3cayJ3GvRM", "pTyf9QPqCKivBRVC2JWN"], reject=["j9UB2PdztTwESHKFDMjo", "jtv4GZII10eJojga4DjQ"], stretches={"pTyf9QPqCKivBRVC2JWN": [(1.1, 2.7)]},
          vary="copies", low=45, tilt=[(110, -6)], fall=(0.1, 28), longest=1.1, fade=0.95,
          add=[("weapon/rail_arc", 0.0, 2, 0.7), ("explosion/small", 0.0, -5, 0.8)]),
    # Arcs of the rail zapper, smaller and faster.
    sound(
        "weapon/emp_spark", HIT, 5, level=-2, speed=1.35, low=350, longest=0.5, fade=0.3, several=True,
        takes=["RqttgEZg8GCGeacD8ip4", "nClcoWpNeBrO1JARsACL", "QETHT7VvatYqS4t1mgrp", "XdkfrjhHYZWgf8ZKVMPr"],
    ),
    sound("weapon/emp_fizzle", LOOP, 1, "Damaged electronics crackling and buzzing, small sparks, constant, close-mic", level=-6),
    # ---- plough ----
    sound("weapon/plow_thrust", HIT, 4, "Heavy pneumatic ram thrusting forward, fast air hiss and a steel clunk at the end, close-mic, dry", level=1),
    sound("weapon/plow_slam", HIT, 5, "Steel plow blade slamming into a metal body, massive crunching clang, close-mic, dry", level=5),
    sound("weapon/plow_scrape", LOOP, 1, "Steel blade scraping along a wooden floor, harsh steady grinding, constant, close-mic", level=-6, texture=True),
    # ---- sentry trailer ----
    sound("weapon/sentry_unfold", WHOLE, 2, "Mechanical gun turret unfolding, metal legs clacking out, servo whir and a locking clunk, close-mic, dry", level=-1),
    sound("weapon/sentry_servo", LOOP, 1, "Small servo motor turning steadily, light electric whir, constant, close-mic, dry", level=-10),
    sound("weapon/sentry_alert", WHOLE, 2, "Small robot chirp, two quick friendly electronic beeps, tiny speaker, dry", level=-7),
    sound("weapon/sentry_shot", HIT, 6, "Single small automatic gun shot, tight dry snap with a metallic click, close-mic", level=-2, single=True, longest=0.45, fade=0.25, low=70, join=0.3, reject=["H9T5ZuU2bP5zRzV4C7Vu"]),
    sound("weapon/sentry_expire", WHOLE, 2, "Small machine powering down, falling electric whine and a last click, close-mic, dry", level=-4),
    # ---- shared by all ----
    sound("weapon/empty", HIT, 3, "Empty trigger click, small mechanical tick, close-mic, dry", level=-10),
    sound("weapon/overheat", WHOLE, 2, "Overheated metal venting steam, sharp hiss and ticking hot metal, close-mic, dry", level=-3),
    sound("weapon/ready", WHOLE, 2, "Rifle bolt cocking, crisp mechanical clack-clack, close-mic, dry", level=-8, lead=6),
    sound("weapon/turret", LOOP, 1, "Heavy turret ring rotating, low geared electric motor whir, constant, close-mic, dry", level=-10),
]
