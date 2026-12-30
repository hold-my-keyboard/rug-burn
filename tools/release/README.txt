RUG BURN @VERSION@
==============

Toy cars with real weapons in a child's bedroom.

START

    ./rug_burn

Keep the folder together: the game needs `assets` and `cache` beside it. It may lie anywhere, also where nobody may write.

You need Linux on a 64-bit PC and a graphics card with a current Vulkan driver. A card with ray tracing shows the game as
it is meant to be; others get a simpler light. The very first start takes a little longer, because the graphics driver
prepares the shaders.

IF IT DOES NOT START

    ./rug_burn --tier baseline       less work for the graphics card (even less: --tier raster)
    ./rug_burn --gpu 3090            another graphics card, by a part of its name
    ./rug_burn --help                everything else

It says in the terminal what is wrong. After a crash the details are in ~/.local/state/rug-burn/crash.txt

KEYS                             Keyboard and mouse        Gamepad

    Drive, brake                 W, S                      right and left trigger
    Steer                        A, D                      left stick
    Aim                          mouse                     right stick
    Main weapon                  left button               right shoulder button
    Tactical item                right button              left shoulder button
    Boost                        left Shift                A
    Handbrake                    Space                     X
    Special move                 F                         Y
    Back onto the wheels         R                         D-pad up
    Pause                        Esc                       Menu

    All of them, and how to change them: Settings, Controls.

PLAYING TOGETHER

    One player chooses Multiplayer, Host. The others choose Join and type the address of that computer. Everybody needs
    this same version. Through the internet the router of the host has to pass UDP port 6464 on.

    A server without a player, also on a computer without a graphics card:

    ./rug_burn_server --name "Friday evening"

    Ctrl+C ends it, and the players are told.

WHERE THINGS LIE

    Settings    ~/.config/rug-burn/settings.ron
    Your cars   ~/.local/share/rug-burn

LICENCES

    LICENCES.md and the folder `licences`. If this game was built with other sounds than its own, those in
    assets/audio.pack may not be passed on without the game.
