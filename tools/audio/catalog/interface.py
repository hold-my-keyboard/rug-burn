"""Menus and the workbench of the garage."""

from .model import HIT, LOOP, WHOLE, sound

SOUNDS = [
    sound("ui/hover", HIT, 3, "Tiny soft plastic tick, fingertip on a small plastic brick, very short, close-mic, dry", level=-12, vary="copies"),
    sound("ui/click", HIT, 3, "Chunky plastic toy button pressed, short satisfying click, close-mic, dry", level=-3, vary="copies"),
    sound("ui/back", HIT, 2, "Chunky plastic toy button released, short low dull click, close-mic, dry", level=-5),
    sound("ui/confirm", WHOLE, 2, "Two plastic bricks snapping firmly together, short crisp double click, close-mic, dry"),
    sound("ui/error", WHOLE, 2, "Toy buzzer, one short dull rejecting buzz, close-mic, dry", level=-4),
    sound("ui/toggle_on", HIT, 1, "Small toggle switch flipped up, bright firm click, close-mic, dry", level=-5),
    sound("ui/toggle_off", HIT, 1, "Small toggle switch flipped down, dark soft click, close-mic, dry", level=-6),
    sound("ui/slide", HIT, 3, "One tiny ratchet notch, small plastic dial click, close-mic, dry", level=-12, vary="copies"),
    sound("ui/tab", HIT, 2, "Thick cardboard card flipped over once, short papery flick, close-mic, dry", level=-6),
    sound("ui/open", WHOLE, 2, "Cardboard box lid opened quickly, soft papery slide, close-mic, dry", level=-5),
    sound("ui/close", WHOLE, 2, "Cardboard box lid closed, soft papery pat, close-mic, dry", level=-6),
    sound("ui/toast", WHOLE, 2, "One soft wooden xylophone note, gentle, dry", level=-6),
    sound("ui/type", HIT, 4, "One key press on an old toy typewriter, light clack, close-mic, dry", level=-9, vary="copies"),
    sound("ui/curtain_close", WHOLE, 2, "Heavy cloth curtain pulled shut fast on metal rings, close-mic, dry", level=-3),
    sound("ui/curtain_open", WHOLE, 2, "Heavy cloth curtain swept open fast on metal rings, close-mic, dry", level=-3),
    # ---- garage ----
    sound("ui/part_off", WHOLE, 3, "Small part unscrewed and lifted off, quick ratchet clicks, close-mic, dry", level=-3, vary="copies"),
    sound("ui/part_on", WHOLE, 4, "Small metal and plastic part snapped into place, solid click and clunk, close-mic, dry", vary="pairs"),
    sound("ui/part_drop", HIT, 4, "Small heavy metal part dropped on a wooden workbench, short thud with a rattle, close-mic, dry", level=-1, vary="pairs"),
    sound("ui/ratchet", WHOLE, 4, "Small ratchet wrench turned quickly a few clicks, close-mic, dry", level=-3, vary="copies"),
    sound("ui/reject", WHOLE, 2, "Plastic part refusing to fit, dull double knock and a springy twang, close-mic, dry", level=-2),
    sound("ui/spray", WHOLE, 4, "Spray paint can sprayed in one short burst, airy hiss, close-mic, dry", level=-3, vary="pairs"),
    sound("ui/shake", WHOLE, 2, "Spray paint can shaken, small ball rattling inside metal, close-mic, dry", level=-3),
    sound("ui/sticker", WHOLE, 3, "Sticker peeled from paper and rubbed on flat, close-mic, dry", level=-5, vary="copies"),
    sound("ui/turntable", LOOP, 1, "Small wooden turntable turning slowly on ball bearings, quiet steady rumble, constant, close-mic, dry", level=-10),
    sound("ui/save", WHOLE, 2, "Old mechanical cash register, lever, drawer sliding open and a bright bell, close-mic, dry"),
    sound("ui/delete", WHOLE, 2, "Paper crumpled into a ball and tossed into a bin, close-mic, dry", level=-3),
]
