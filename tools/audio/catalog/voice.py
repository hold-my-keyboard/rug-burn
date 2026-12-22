"""The commentator: a small, far too excited race announcer who only has a toy megaphone.

Every name has several wordings; the prompt of a take is the spoken line. Lines never name a player, because the
game has any number of them.
"""

from .model import VOICE, sound

LINES = {
    # ---- start ----
    "voice/countdown_3": ["Three!"],
    "voice/countdown_2": ["Two!"],
    "voice/countdown_1": ["One!"],
    "voice/go": ["Go, go, go!", "And they're off!", "Green light! Floor it!"],
    "voice/mode_deathmatch": ["Everybody against everybody! My favourite!", "No teams, no friends, no mercy!"],
    "voice/mode_teams": ["Two teams, one bedroom! Wreck the other lot!", "Team up and tear them up!"],
    "voice/mode_king": ["Hold the zone! And keep holding it!", "One spot, lots of cars! Go and sit on it!"],
    "voice/mode_race": ["It's a race! Weapons are allowed!", "First one round the room wins! Shooting is encouraged!"],
    # ---- wrecks ----
    "voice/first_wreck": ["First wreck of the day!", "And we have our first wreck!", "Oh! That was quick! First wreck!"],
    "voice/wreck": ["Got them!", "Scrap metal!", "Straight back in the toy box!", "Oh, that one's in pieces!", "Boom! Goodbye!"],
    "voice/own_wreck": ["Ooh! You felt that one!", "And you are in pieces!", "Somebody fetch the glue!", "Well, that's you done!", "Ouch! Ouch, ouch, ouch!"],
    "voice/crush": ["Flat as a pancake!", "Squashed!", "Right over the top!", "That used to be a car!"],
    "voice/streak_2": ["Double wreck!", "That's two!"],
    "voice/streak_3": ["Triple wreck!", "Three in a row!"],
    "voice/streak_4": ["Four! Four of them!", "That's four! Goodness me!"],
    "voice/streak_5": ["Five! Unstoppable!", "Five in a row! Is that even allowed?"],
    "voice/streak_more": ["Somebody stop that car!", "Still going! Still going!", "This is getting silly!"],
    "voice/streak_ended": ["The rampage is over!", "And that's the end of that!", "Streak over! Finally!"],
    # ---- who is winning ----
    "voice/lead_gained": ["You're in the lead!", "You take first place!", "Look who's on top! It's you!"],
    "voice/lead_lost": ["You've lost the lead!", "Oh no! You're not first any more!", "There goes your lead!"],
    "voice/lead_changed": ["We have a new leader!", "The lead changes hands!", "Somebody new in front!"],
    "voice/lead_marmalade": ["Team Marmalade takes the lead!", "Marmalade in front!"],
    "voice/lead_blueberry": ["Team Blueberry takes the lead!", "Blueberry in front!"],
    # ---- capture zone ----
    "voice/zone_moving": ["The zone is about to move!", "Pack your bags! The zone is leaving!", "Zone moves in a moment!"],
    "voice/zone_moved": ["New zone! Go and find it!", "The zone has moved!", "There it goes! New place!"],
    "voice/zone_gained": ["The zone is yours!", "You've got the zone! Stay there!", "That's your spot now!"],
    "voice/zone_lost": ["You've lost the zone!", "They took your spot!", "Off you go! Zone lost!"],
    "voice/zone_captured": ["Somebody's got the zone!", "The zone is taken!"],
    "voice/zone_marmalade": ["Marmalade holds the zone!", "The zone turns orange!"],
    "voice/zone_blueberry": ["Blueberry holds the zone!", "The zone turns blue!"],
    # ---- race ----
    "voice/race_lap": ["One lap done!", "Another lap in the bag!", "Round and round we go!"],
    "voice/race_final_lap": ["Final lap!", "Last lap! Give it everything!", "One more time around the room!"],
    "voice/race_fastest_lap": ["Fastest lap!", "That's the quickest one yet!", "Fastest lap of the race!"],
    "voice/race_overtake": ["And you're past!", "Lovely overtake!", "One place up!"],
    "voice/race_wrong_way": ["Wrong way! Wrong way!", "Other way! The other way!", "You're going backwards!"],
    "voice/race_finish_1": ["First over the line! You win!", "And you win the race!"],
    "voice/race_finish_2": ["Second place! So close!", "Second! What a finish!"],
    "voice/race_finish_3": ["Third place! That still counts!", "Third! You're on the podium!"],
    "voice/race_finish_other": ["You made it home!", "Over the line at last!", "Finished! That's what matters!"],
    # ---- clock ----
    "voice/clock_one_minute": ["One minute left!", "Sixty seconds to go!", "Last minute! Hurry up!"],
    "voice/clock_double": ["Last minute! Wrecks count double!", "Double points! Double points!"],
    "voice/clock_sudden_death": ["Sudden death! Next one wins!", "It's a tie! Next point takes it all!", "All square! Sudden death!"],
    # ---- the end ----
    "voice/result_victory": ["You win! You actually win!", "Victory! Get the big trophy!", "Winner! That's a winner!", "You did it! What a drive!"],
    "voice/result_defeat": ["Not this time!", "Oh dear! Better luck next time!", "You lost! But you lost beautifully!", "That's it! Not your day!"],
    "voice/result_draw": ["It's a draw! Nobody's happy!", "All square! It's a draw!"],
    "voice/result_marmalade": ["Team Marmalade wins!", "Marmalade wins it!"],
    "voice/result_blueberry": ["Team Blueberry wins!", "Blueberry wins it!"],
    # ---- small talk ----
    "voice/big_jump": ["Look at that air!", "It's flying! It's actually flying!", "What a jump!", "Woohoo! Up, up, up!"],
    "voice/low_health": ["You're held together by one screw!", "Careful! There's not much left of you!", "Get to a wrench! Quick!"],
    "voice/joined": ["A new car rolls in!", "Somebody new wants to play!"],
    "voice/left": ["Somebody's gone home for dinner!", "One less on the floor!"],
    "voice/garage": ["Welcome to the workbench!", "What are we building today?", "Ooh, shiny!"],
}

SOUNDS = [sound(name, VOICE, len(lines), *lines) for name, lines in LINES.items()]
