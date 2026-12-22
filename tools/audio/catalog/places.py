"""Rooms and the things that hum in them. Rooms surround the listener (stereo), everything else has a spot in
the world (mono)."""

from .model import HIT, LOOP, PLACE, WHOLE, sound

SOUNDS = [
    sound("place/room", PLACE, 1, "Quiet bedroom in the afternoon, faint birds and a very distant lawnmower through a closed window, calm room tone", takes=()),
    sound("place/under_bed", PLACE, 1, "Muffled low room tone in a tiny dark hollow space under a wooden bed, very quiet, soft air, distant dull house noise", level=-2),
    # The air under the bed, through wood.
    sound("place/drawer", PLACE, 1, takes=["bEwxHzNPl0xcy7fOsrj5"], level=-4, speed=0.9, high=800),
    sound("place/closet", PLACE, 1, "Inside a closet full of hanging clothes, dull soft dead room tone, very quiet", level=-4),
    sound("place/fan", LOOP, 1, "Electric desk fan running at medium speed, steady motor hum and soft airflow, constant, close-mic", level=-2),
    sound("place/clock", LOOP, 1, "Small bedside alarm clock ticking, steady even mechanical ticks, close-mic, dry", level=-6),
    sound("place/lamp", LOOP, 1, "Old desk lamp transformer buzzing very quietly, thin steady electric hum, constant, close-mic", level=-12, low=170),
    sound("place/garden", LOOP, 1, "Garden birds chirping outside in the afternoon, light breeze in leaves, heard through an open window", level=-3, length=20, without=[(13.4, 16.45)]),
    sound("place/house_creak", WHOLE, 4, "Old wooden house floor creaking once somewhere upstairs, distant, indoors", level=-6, vary="copies"),
    sound("place/house_door", WHOLE, 2, "Door closing softly in another room of a house, distant, muffled", level=-6),
    sound("place/house_dog", WHOLE, 3, "Dog barking twice far away outside, heard from indoors, muffled", level=-8, vary="copies"),
    # Takes of their own did not fit under the daily limit of the service, see docs/notes/sounds.md. Until then the birds
    # of the garden sing, without its breeze. No pigeon among them.
    sound("place/bird", WHOLE, 4, "Small garden songbird singing one short bright phrase of a few chirps, outdoors, calm, no other sounds",
          "Sparrow chirping three quick notes on a branch, outdoors, calm, no other sounds", level=-6, low=1900, clean=22,
          takes=["6i1jwEBQvEZA541I12dK"], stretches={"6i1jwEBQvEZA541I12dK": [(0.1, 2.05), (6.0, 8.75), (21.2, 23.0), (2.12, 3.75)]}),
    sound("place/pigeon", WHOLE, 3, "Wood pigeon cooing one low soft phrase, outdoors, calm, no other sounds", level=-8, low=150),
    sound("place/house_car", WHOLE, 2, "Car passing slowly on a quiet street, heard from indoors, distant and muffled", level=-8, high=520),
]
