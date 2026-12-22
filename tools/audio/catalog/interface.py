"""Menus and the workbench of the garage."""

from .model import ENDLESS_PUNCH, HIT, LOOP, SIGNAL, SNAP, TAP, WHOLE, sound

SOUNDS = [
    sound(
        "ui/hover", HIT, 3,
        "Small rotary switch notch, dry tick with body, single click",
        "Steel ratchet tick, tight, single click",
        level=-12, takes=["bPnoUYEqAPORWCp5A6Uk", "VYQhissbLxQqp5fvphxV"], only=True, longest=0.1, vary="copies",
    ),
    sound(
        "ui/click", HIT, 3,
        "Heavy arcade button pressed, deep plastic clack, single click",
        level=-3, takes=["f0EdltUTZ0ML6C1pNTwT", "IBJIyulmWloUgtECzLW4"], only=True, longest=0.18, vary="copies",
        punch=TAP,
    ),
    sound(
        "ui/back", HIT, 2,
        "Thick mechanical button released, dark solid clack, very short",
        level=-5, takes=["gmBUUcjN0VnCJTxgdNXc", "fwiT36N0VqJZwRZ3VsPW"], longest=0.2, punch=SNAP,
    ),
    sound(
        "ui/confirm", WHOLE, 2,
        "Vault door bolt thrown, heavy steel clunk with a low thump, short",
        takes=["eH3ZJIL4IZ6QNOaUV50F", "6yV5SleyJjvhfEXWP3c1"], only=True, longest=0.7, punch=SNAP,
        plain=["6yV5SleyJjvhfEXWP3c1"],
    ),
    sound(
        "ui/error", WHOLE, 2,
        "Machine jammed, one short gritty buzzer with a metal clunk, punchy",
        level=-4, takes=["VyCa7J0SAUfymWkvjscG", "p3n6jK7ME4WXIcIfbNTG"], longest=0.4, punch=SIGNAL,
        plain=["VyCa7J0SAUfymWkvjscG"],
    ),
    sound(
        "ui/toggle_on", HIT, 1,
        "Heavy lever switch flipped on, bright solid clack, single",
        level=-5, takes=["3Ey9dEx5mMjUoaM0USmD"], only=True, longest=0.2, punch=TAP,
    ),
    sound(
        "ui/toggle_off", HIT, 1,
        "Heavy lever switch flipped off, low dull clack, single",
        level=-6, takes=["CoP3KOGlK0WQo0sfGytZ"], only=True, longest=0.2, punch=TAP,
    ),
    sound(
        "ui/slide", HIT, 3,
        "Small rotary switch notch, dry tick with body, single click",
        "Steel ratchet tick, tight, single click",
        level=-12, takes=["6qFnTwIAkCDwjjcTsqCU", "VYQhissbLxQqp5fvphxV"], only=True, longest=0.08, vary="copies",
    ),
    sound(
        "ui/tab", HIT, 2,
        "Tool drawer moved one notch, crunchy metal click, short",
        level=-6, takes=["czkgj0FNw5TF0IDEs5nN", "xMrLpBUSbwDFAVpFHuQX"], only=True, longest=0.3, punch=TAP,
    ),
    sound(
        "ui/open", WHOLE, 2,
        "Steel toolbox drawer yanked open, fast metallic slide, hard stop, short",
        level=-5, takes=["ZHO3UjqnDT33XMezCKOp", "cqR9NjQHNvHEbeHWXUhu"], longest=0.4, punch=SNAP,
    ),
    sound(
        "ui/close", WHOLE, 2,
        "Steel toolbox drawer slammed shut, tight metal thunk, short",
        level=-6, takes=["kIigm8EOEGYZxVxMGIia", "EW3k6eDfXh4j0CVTxXXq"], longest=0.4, punch=SNAP,
        plain=["kIigm8EOEGYZxVxMGIia"],
    ),
    sound(
        "ui/toast", WHOLE, 2,
        "Short crunchy digital chirp, two rising square wave blips, tight, bright, 16-bit arcade",
        level=-6, takes=["JDzQFQ2gbjc2EWwORJnr", "2FoTGUcUf4Ua4vVlT5WB"], longest=0.4, punch=SIGNAL,
        plain=["2FoTGUcUf4Ua4vVlT5WB"],
    ),
    sound(
        "ui/type", HIT, 4,
        "Mechanical keyboard key, deep thock, single",
        level=-9, takes=["aDrVo6AKHV2rU19qrG2H", "i5tmIdehF3egedJ2aLFV"], only=True, longest=0.15, vary="copies",
        punch=TAP,
    ),
    sound(
        "ui/curtain_close", WHOLE, 2,
        "Steel garage door slammed down, rattling crash, short",
        level=-3, takes=["SWKNRBvd1WcCKKslh2OX", "h0XBG0kLrp87wXD6ddpG"], only=True, longest=1.2,
    ),
    sound(
        "ui/curtain_open", WHOLE, 2,
        "Steel garage door rolling up fast, heavy rattle, ends with a bang",
        level=-3, takes=["5iE6G4IslPONSX6jwnVU"], only=True, vary="copies", longest=1.4,
    ),
    # ---- garage ----
    sound("ui/part_off", WHOLE, 3, "Small part unscrewed and lifted off, quick ratchet clicks, close-mic, dry", level=-3, vary="copies"),
    sound("ui/part_on", WHOLE, 4, "Small metal and plastic part snapped into place, solid click and clunk, close-mic, dry", vary="pairs"),
    sound(
        "ui/part_drop", HIT, 4,
        "Steel bumper falling on concrete, crunchy clang, short",
        level=-1, takes=["b25HAPEnqJgUJVE6L2VR"], only=True, longest=0.6, vary="pairs",
    ),
    sound(
        "ui/ratchet", WHOLE, 4,
        "Socket wrench turned three clicks, crisp heavy steel, short",
        level=-3, takes=["avDPoD4rMdOEFCpuNYq1", "z9yo0hgPodNvOgmBgQXf"], only=True, longest=0.6, vary="copies",
        punch=TAP, plain=["avDPoD4rMdOEFCpuNYq1"],
    ),
    sound(
        "ui/reject", WHOLE, 2,
        "Locked metal bolt hit twice, dull heavy knock, short",
        level=-2, takes=["ql3E6krcdS8f76TmArMJ", "lKvXOWQawzVGaiPzI9PH"], longest=0.4, punch=SNAP,
    ),
    sound(
        "ui/spray", WHOLE, 4,
        "Paint gun pulling one stripe, thick air blast, short",
        level=-3, takes=["J6x0tfhyGJZsGUVKNH2K"], only=True, longest=0.7, vary="pairs", punch=TAP,
    ),
    sound(
        "ui/shake", WHOLE, 2,
        "Spray can shaken twice, heavy steel ball rattle, short",
        level=-3, takes=["OUhQ9UEShW3NPx2ppMTd"], only=True, vary="copies", longest=0.9, punch=TAP,
    ),
    sound(
        "ui/sticker", WHOLE, 3,
        "Duct tape ripped off and slapped on metal, crunchy, short",
        level=-5, takes=["FoWzE0D8jZqrz5FVMHkr", "NDx4jpzbyAqpZn4sIwOt"], only=True, longest=0.6, vary="copies",
        punch=SNAP, plain=["NDx4jpzbyAqpZn4sIwOt"],
    ),
    sound(
        "ui/turntable", LOOP, 1,
        "Heavy car turntable rotating slowly, smooth geared motor, low steel rumble, constant",
        level=-10, takes=["tqn2TQe29WUyDJP3FK7F"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "ui/save", WHOLE, 2,
        "Vault door bolt thrown, heavy steel clunk with a low thump, short",
        takes=["6yV5SleyJjvhfEXWP3c1", "eH3ZJIL4IZ6QNOaUV50F"], only=True, longest=0.7, punch=SNAP,
        plain=["eH3ZJIL4IZ6QNOaUV50F"],
    ),
    sound("ui/delete", WHOLE, 2, "Paper crumpled into a ball and tossed into a bin, close-mic, dry", level=-3),
]
