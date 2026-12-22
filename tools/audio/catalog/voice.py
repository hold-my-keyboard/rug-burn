"""The announcer: the voice of a big, loud, slightly mad arcade cabinet from 1999. Short lines, all of them shouted over
engines, and every one with a grin.

Every name has several wordings; the prompt of a take is the line, with a hint in brackets how to say it. Lines never name
a player, because the game has any number of them.
"""

from .model import VOICE, sound

# How a line is said, and the lines.
_LINES = {
    # ---- start ----
    "title": ("screaming, epic", ["RUG BURN!", "RUG... BURN!"]),
    "countdown_3": ("shouting, hyped", ["Three!"]),
    "countdown_2": ("shouting, hyped", ["Two!"]),
    "countdown_1": ("shouting, hyped", ["One!"]),
    "go": ("screaming", ["GO!", "GO! GO! GO!", "WRECK 'EM!"]),
    "mode_deathmatch": ("shouting, menacing", ["Deathmatch! No friends! No mercy!", "Deathmatch! If it moves, wreck it!"]),
    "mode_teams": ("shouting, hyped", ["Team Demolition! Tear the other side apart!", "Team Demolition! Stick together! Hit hard!"]),
    "mode_king": ("shouting, hyped", ["King of the Dresser! Take it! Hold it!", "King of the Dresser! Get on top and stay there!"]),
    "mode_race": ("shouting, hyped", ["Race to Kill! Weapons hot!", "Race to Kill! First place or the junkyard!"]),
    # ---- wrecks ----
    "first_wreck": ("shouting, gleeful", ["First wreck!", "And the first one's scrap!", "We have a wreck!"]),
    "wreck": (
        "shouting, gleeful",
        ["Wrecked!", "Scrap metal!", "Junkyard!", "Smashed to bits!", "Demolished!", "Send 'em to the scrapyard!"],
    ),
    "own_wreck": (
        "shouting, mocking",
        ["You got wrecked!", "You're scrap!", "Totaled!", "Ooh! That's gonna leave a mark!", "Somebody get a broom!"],
    ),
    "crush": ("shouting, gleeful", ["Flattened!", "Crushed!", "Pancaked!", "Right over the top!"]),
    "streak_2": ("shouting, hyped", ["Double wreck!", "Two down!"]),
    "streak_3": ("shouting, hyped", ["Triple wreck!", "That's three!"]),
    "streak_4": ("screaming, hyped", ["Quad wreck!", "Four! Vicious!"]),
    "streak_5": ("screaming, hyped", ["Five! Total mayhem!", "Five wrecks! Savage!"]),
    "streak_more": (
        "screaming, hyped",
        ["Somebody stop this maniac!", "Another one! Relentless!", "It's a massacre!"],
    ),
    "streak_ended": ("shouting, gleeful", ["Rampage over!", "The streak is dead!", "Party's over!"]),
    # ---- who is winning ----
    "lead_gained": ("shouting, hyped", ["You're in the lead!", "Number one!", "Top of the scrap heap!"]),
    "lead_lost": ("shouting, mocking", ["You lost the lead!", "Knocked off the top!", "They took your lead!"]),
    "lead_changed": ("shouting, hyped", ["New leader!", "We've got a new number one!", "The lead changes hands!"]),
    "lead_marmalade": ("shouting, hyped", ["Marmalade takes the lead!", "Marmalade on top!"]),
    "lead_blueberry": ("shouting, hyped", ["Blueberry takes the lead!", "Blueberry on top!"]),
    # ---- capture zone ----
    "zone_moving": ("shouting, urgent", ["Zone's moving!", "Get ready! Zone's on the move!", "The zone won't last!"]),
    "zone_moved": ("shouting, hyped", ["New zone! Go! Go!", "The zone has moved!", "Fresh ground! Take it!"]),
    "zone_gained": ("shouting, hyped", ["The zone is yours!", "You own it! Dig in!", "Zone captured! Hold it!"]),
    "zone_lost": ("shouting, urgent", ["You lost the zone!", "They took your zone!", "Zone lost! Take it back!"]),
    "zone_captured": ("shouting, hyped", ["The zone is taken!", "Somebody's got the zone!"]),
    "zone_marmalade": ("shouting, hyped", ["Marmalade holds the zone!", "Marmalade owns it!"]),
    "zone_blueberry": ("shouting, hyped", ["Blueberry holds the zone!", "Blueberry owns it!"]),
    # ---- race ----
    "race_lap": ("shouting, hyped", ["Another lap!", "Keep it pinned!", "Round again! Faster!"]),
    "race_final_lap": (
        "screaming, hyped",
        ["Final lap! Floor it!", "Last lap! No brakes!", "Final lap! Everything you've got!"],
    ),
    "race_fastest_lap": ("shouting, hyped", ["Fastest lap!", "That lap was on fire!", "Fastest lap! Blistering!"]),
    "race_overtake": ("shouting, cocky", ["Eat dust!", "See ya!", "Move over!"]),
    "race_wrong_way": ("shouting, urgent", ["Wrong way!", "Turn it around!", "Wrong way, genius!"]),
    "race_finish_1": ("screaming, epic", ["First place! You win!", "Checkered flag! You win!"]),
    "race_finish_2": ("shouting, hyped", ["Second place! So close!", "Second place!"]),
    "race_finish_3": ("shouting, hyped", ["Third place!", "Third! You made the podium!"]),
    "race_finish_other": (
        "shouting, cocky",
        ["You made it! Barely!", "Finished! Still in one piece!", "Over the line! Now go get revenge!"],
    ),
    # ---- clock ----
    "clock_one_minute": ("shouting, urgent", ["One minute left!", "Sixty seconds!", "Final minute! Go wild!"]),
    "clock_double": ("screaming, hyped", ["Double points!", "Final minute! Wrecks count double!"]),
    "clock_sudden_death": (
        "shouting, menacing",
        ["Sudden death!", "Sudden death! Next one wins!", "All tied up! Sudden death!"],
    ),
    # ---- the end ----
    "result_victory": (
        "screaming, epic",
        ["You win!", "Victory!", "Winner! You own this room!", "Absolute domination! You win!"],
    ),
    "result_defeat": (
        "shouting, mocking",
        ["You lose!", "Defeated!", "You got smoked!", "It's over! Come back angry!"],
    ),
    "result_draw": ("shouting, hyped", ["It's a draw!", "A draw! Nobody walks away happy!"]),
    "result_marmalade": ("shouting, epic", ["Marmalade wins!", "Victory for Marmalade!"]),
    "result_blueberry": ("shouting, epic", ["Blueberry wins!", "Victory for Blueberry!"]),
    # ---- small talk ----
    "big_jump": ("shouting, amazed", ["Big air!", "Look at that thing fly!", "Airborne!", "Sky high!"]),
    "low_health": (
        "shouting, urgent",
        ["You're falling apart!", "One more hit and you're scrap!", "Fix it or lose it!"],
    ),
    "joined": ("shouting, cocky", ["Fresh meat!", "New driver on the floor!"]),
    "left": ("shouting, mocking", ["Somebody quit!", "One less to wreck!"]),
    "garage": ("cocky, loud", ["Build something nasty!", "Time to get mean!", "Pick your poison!"]),
}

# The best recording of every line, in the order of the lines. A take holds many lines: @ is where one begins, seconds.
_TAKES = {
    "title": ["y1TpxBj43557e38XfDie@1.84", "1GSXYEF574Qna0uHLdQM@1.84"],
    "countdown_3": ["1GSXYEF574Qna0uHLdQM@4.21"],
    "countdown_2": ["1GSXYEF574Qna0uHLdQM@4.91"],
    "countdown_1": ["Qn6giBEzz7LI00kjKpO4"],
    "go": ["1GSXYEF574Qna0uHLdQM@6.24", "QGmlMBIcJ9SXqwbKSaPp", "8KNVz8uoyCmn2U22rMpH@7.68"],
    "mode_deathmatch": ["CaJ4YtKnVNCYn62m1qZh@0.16", "Lb9kRzjCtzldTzXM7pes"],
    "mode_teams": ["BhShH9G8p5ji1rtwJg2c", "OUFXjfJyJGubYg8DyhO7"],
    "mode_king": ["DEPfljW3JJY2I4adMvbS@12.08", "EcmveZJYGYpfY8HCHAlR"],
    "mode_race": ["6kG09DGms6Euql49Bvk6", "RyDv8NQulEzeyU5L7Kmw@0.16"],
    "first_wreck": ["Hqla0CUi8uXPuJLQZriJ@3.73", "RyDv8NQulEzeyU5L7Kmw@4.56", "Hqla0CUi8uXPuJLQZriJ@6.40"],
    "wreck": [
        "wrStoxgJRbVsOQieRHhf@7.81", "Hqla0CUi8uXPuJLQZriJ@8.59", "Hqla0CUi8uXPuJLQZriJ@9.68", "8vASNKGP65tFnQ6AMGMO",
        "ILZqmsxDRQGaNch9GgZ5", "ElgcoZcEUIxv23jU2Meq@1.60",
    ],
    "own_wreck": [
        "ZQmJ7tMqN5OvnMIbVTU7@3.28", "6dPFdzTcezyZDXFl43oX", "0zZBeehTwOUWIMMaJJI6", "ZQmJ7tMqN5OvnMIbVTU7@6.96",
        "BFfWF8NbuTZQsN38ARJx",
    ],
    "crush": [
        "ZQmJ7tMqN5OvnMIbVTU7@10.48", "dsMNK907Oti0ZRgwgvcD@0.08", "dsMNK907Oti0ZRgwgvcD@1.12",
        "FEBos6HcC9oMqg0fM4EY",
    ],
    "streak_2": ["6cQFpqai7STq5jwRJGHm", "J1eZQb6tUfNKUF1zwOcB"],
    "streak_3": ["Gplx4wQ2ugGULwYEPwWN", "RWB5OBRqBreTaks2jKYf@6.80"],
    "streak_4": ["dsMNK907Oti0ZRgwgvcD@7.92", "PcTnF1S7ulSznTdznwvd@0.40"],
    "streak_5": ["h2fcYD8KilA2c53CL5gd@2.00", "ORo08o67RPXmQjL4E6Fd"],
    "streak_more": ["PcTnF1S7ulSznTdznwvd@6.40", "IVtn9YDBbXd1B5maoqm1", "h2fcYD8KilA2c53CL5gd@10.52"],
    "streak_ended": ["h2fcYD8KilA2c53CL5gd@11.92", "C7x39prJ5nWcIY6HXvGp", "nPsoahnBK5OkRvmuHRym@1.81"],
    "lead_gained": ["Rk6oijidJDqfmiqIpcxs@3.12", "Crr3bbWKnpuy66ORS05g", "hPWtoj336lzGhOhUFWEA@5.52"],
    "lead_lost": ["73CReFLPnxH60otKXBWF", "nPsoahnBK5OkRvmuHRym@7.97", "3bzmBIXioYmpsCzEiNRN"],
    "lead_changed": ["a1WOm3IAML0w8gJMMqIn@0.16", "6K4xUGoVqvTA28pizfq3", "8WV88gVNdn4B80wR8gT9"],
    "lead_marmalade": ["a1WOm3IAML0w8gJMMqIn@4.45", "a1WOm3IAML0w8gJMMqIn@6.05"],
    "lead_blueberry": ["a1WOm3IAML0w8gJMMqIn@7.36", "J1FuJJOevtY5nUZvVHXf"],
    "zone_moving": ["LVMKh45EKf795HggrUw3", "eZcXR8LKuW9eBSdHB91A@0.08", "eZcXR8LKuW9eBSdHB91A@2.21"],
    "zone_moved": ["eZcXR8LKuW9eBSdHB91A@3.68", "4eZnYjFtLJxSuXltQK63", "eZcXR8LKuW9eBSdHB91A@6.96"],
    "zone_gained": ["a2RvkNHtbBhtDL3hdXgC@8.61", "K9PrbgirZIoybJGvTXfT", "eZcXR8LKuW9eBSdHB91A@11.92"],
    "zone_lost": ["4z7hYJck3AbiSSCMStr0@0.08", "c5GqVdOexeh0WDI5C6XO@1.47", "Ga8kI8OW5B3l6CurZ0sD"],
    "zone_captured": ["FEu63WGw46B4QK2dOOHN", "cVPBFM33JKVJaivkDuYR@6.64"],
    "zone_marmalade": ["I2ego6704rFXQwkTujbQ", "6LrrtDbof3go0CakNVNF"],
    "zone_blueberry": ["UxjdH5dunCmg159xwRNc@0.08", "UxjdH5dunCmg159xwRNc@1.84"],
    "race_lap": ["Ide9AVfMDrp1fPA9AkVf@3.39", "UxjdH5dunCmg159xwRNc@4.42", "Ide9AVfMDrp1fPA9AkVf@5.28"],
    "race_final_lap": ["BEz6L69r0wwW5n60Lc6f", "HVhBLpQVcAJUAfLBBl0z", "CKey8Gd8N7JcupviLOna"],
    "race_fastest_lap": ["1NvfwWX69X7nL2FCuCIU", "o0B5NrUuRtBDJlsgrL2C@1.28", "E4ILiO0Y8cS2rkgjeZvI"],
    "race_overtake": ["WXabJHFFJ90HIqwlrHgl@5.68", "WXabJHFFJ90HIqwlrHgl@6.88", "WXabJHFFJ90HIqwlrHgl@7.86"],
    "race_wrong_way": ["Eyg5JQFHgbw7p9nksEyV@8.16", "WXabJHFFJ90HIqwlrHgl@9.88", "N9T0ezSoKE21Z0LS70bF@0.16"],
    "race_finish_1": ["mr81x5nsI07GlrjcnNgs@2.06", "mr81x5nsI07GlrjcnNgs@3.84"],
    "race_finish_2": ["N9T0ezSoKE21Z0LS70bF@6.00", "N9T0ezSoKE21Z0LS70bF@8.16"],
    "race_finish_3": ["7CrVlR6i4HvdCA5TmjDE", "N9T0ezSoKE21Z0LS70bF@10.40"],
    "race_finish_other": ["ejOMiC8eWRD51lc7lpDp@0.22", "93I9Xad6b9Nupn3K1ohv", "ejOMiC8eWRD51lc7lpDp@3.92"],
    "clock_one_minute": ["ejOMiC8eWRD51lc7lpDp@6.48", "POfVjj8s7amURCZedeyS", "ejOMiC8eWRD51lc7lpDp@8.88"],
    "clock_double": ["xyEtBELqtxnUxENlQ4Q0@11.16", "ejOMiC8eWRD51lc7lpDp@11.92"],
    "clock_sudden_death": ["OunBvBnXMQYvQzfSDUqu@0.16", "OunBvBnXMQYvQzfSDUqu@1.44", "qVh8rzhTNLfPSiVlad7n@3.84"],
    "result_victory": [
        "aYLirnjekC773HfdgLps@6.00", "aYLirnjekC773HfdgLps@7.12", "aYLirnjekC773HfdgLps@8.16", "Gs18oCLPDZLtHyphmn4f",
    ],
    "result_defeat": [
        "Q1OlB3DvlDMnjJbLkVdO", "BFj2ZktYvtfA4LrMYfS6", "G3OB4Oy1fs9Cc6bCwgBQ@1.17", "G3OB4Oy1fs9Cc6bCwgBQ@2.51",
    ],
    "result_draw": ["G3OB4Oy1fs9Cc6bCwgBQ@4.64", "5AbXIlH3SpNhsiAAtpEp@5.81"],
    "result_marmalade": ["5AbXIlH3SpNhsiAAtpEp@8.56", "3OBZNDqOEFohzWGcJPy8"],
    "result_blueberry": ["GYwFIY9pkTk7vMbP1CNK", "Zsvc2ylrDjh6RuT09VgX@0.16"],
    "big_jump": [
        "e9uhbbuLs3b9wx2kFou7@2.08", "RcS28gVYknLIEns6R4Lp", "fKNTMbY90pufnK0iYIaW@4.96", "fKNTMbY90pufnK0iYIaW@5.84",
    ],
    "low_health": ["V6fI0nBcoE6cCO2g6a7n", "BCzx7X2Kupv4IDuga6vp", "GuaTTjpqOXkaaS36NhWc@0.16"],
    "joined": ["PefAR8ysYqsXKJPW44KA", "GuaTTjpqOXkaaS36NhWc@3.20"],
    "left": ["9m3MDuJAfsEuaumyKYQR", "GkinE3ttk0aREustXO7T"],
    "garage": ["GuaTTjpqOXkaaS36NhWc@7.92", "GuaTTjpqOXkaaS36NhWc@9.76", "GuaTTjpqOXkaaS36NhWc@11.36"],
}

SOUNDS = [
    sound(f"voice/{name}", VOICE, len(lines), *(f"[{how}] {line}" for line in lines), takes=_TAKES[name])
    for name, (how, lines) in _LINES.items()
]
