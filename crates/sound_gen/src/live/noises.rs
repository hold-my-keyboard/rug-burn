//! What hisses, hums, burns and rolls is made of: one table row for every texture.

use super::texture::{Grains, Hiss, TextureSpec, Tone};

const fn hiss(hz: f32, q: f32, gain: f32, follow: f32, power: f32) -> Hiss {
    Hiss {
        hz,
        q,
        gain,
        follow,
        power,
    }
}

const fn tone(hz: f32, gain: f32, follow: f32, power: f32, spin: (f32, f32)) -> Tone {
    Tone {
        hz,
        gain,
        follow,
        power,
        spin,
    }
}

const QUIET: TextureSpec = TextureSpec {
    hiss: &[],
    tones: &[],
    grains: None,
    flutter: (3.0, 0.0),
    lag: 0.04,
    grit: 0.0,
    width: 0.0,
    level: 1.0,
};

pub(super) static TORCH: TextureSpec = TextureSpec {
    hiss: &[
        hiss(190.0, 0.8, 1.7, 0.2, 1.0),
        hiss(620.0, 0.7, 1.0, 0.4, 1.0),
        hiss(1900.0, 0.6, 0.45, 0.4, 1.2),
        hiss(6500.0, 0.6, 0.22, 0.2, 1.3),
    ],
    flutter: (14.0, 0.42),
    lag: 0.03,
    grit: 1.4,
    width: 0.35,
    level: 0.33,
    ..QUIET
};

pub(super) static FIRE: TextureSpec = TextureSpec {
    hiss: &[
        hiss(150.0, 0.8, 1.2, 0.2, 1.0),
        hiss(480.0, 0.6, 0.55, 0.2, 1.0),
        hiss(3800.0, 0.6, 0.14, 0.0, 1.0),
    ],
    grains: Some(Grains {
        rate: 17.0,
        regular: false,
        gain: 0.9,
        modes: [
            (1700.0, 0.0022, 0.8),
            (3300.0, 0.0014, 0.7),
            (760.0, 0.0040, 0.5),
        ],
    }),
    flutter: (7.0, 0.5),
    lag: 0.15,
    width: 0.25,
    level: 0.36,
    ..QUIET
};

pub(super) static BARREL_SPIN: TextureSpec = TextureSpec {
    hiss: &[hiss(1500.0, 1.0, 0.18, 0.7, 1.0)],
    tones: &[
        tone(210.0, 0.30, 1.0, 1.0, (13.0, 0.3)),
        tone(630.0, 0.24, 1.0, 1.0, (13.0, 0.4)),
        tone(1470.0, 0.13, 1.0, 1.2, (78.0, 0.5)),
        tone(2310.0, 0.05, 1.0, 1.2, (78.0, 0.5)),
    ],
    grains: Some(Grains {
        rate: 78.0,
        regular: true,
        gain: 0.42,
        modes: [
            (1150.0, 0.0035, 0.9),
            (2450.0, 0.0024, 0.6),
            (430.0, 0.0060, 0.5),
        ],
    }),
    flutter: (6.0, 0.08),
    lag: 0.05,
    level: 0.30,
    ..QUIET
};

pub(super) static COIL_CHARGE: TextureSpec = TextureSpec {
    hiss: &[hiss(5200.0, 1.2, 0.16, 0.5, 2.0)],
    tones: &[
        tone(118.0, 0.45, 0.35, 0.7, (59.0, 0.5)),
        tone(236.0, 0.32, 1.0, 1.0, (31.0, 0.3)),
        tone(355.5, 0.26, 1.0, 1.2, (31.0, 0.3)),
        tone(711.0, 0.18, 1.0, 1.5, (17.0, 0.4)),
        tone(1425.0, 0.10, 1.0, 2.0, (17.0, 0.4)),
        tone(2853.0, 0.05, 1.0, 2.5, (23.0, 0.5)),
    ],
    grains: Some(Grains {
        rate: 26.0,
        regular: false,
        gain: 0.7,
        modes: [
            (3900.0, 0.0012, 0.9),
            (6100.0, 0.0009, 0.7),
            (2100.0, 0.0018, 0.5),
        ],
    }),
    flutter: (22.0, 0.10),
    lag: 0.02,
    grit: 1.2,
    level: 0.32,
    ..QUIET
};

pub(super) static SAW_FLIGHT: TextureSpec = TextureSpec {
    hiss: &[
        hiss(3100.0, 2.2, 0.30, 0.6, 1.0),
        hiss(900.0, 0.8, 0.22, 0.5, 1.0),
    ],
    tones: &[
        tone(1180.0, 0.24, 1.0, 1.0, (41.0, 0.6)),
        tone(1963.0, 0.22, 1.0, 1.0, (41.0, 0.7)),
        tone(3127.0, 0.16, 1.0, 1.0, (82.0, 0.6)),
        tone(4870.0, 0.09, 1.0, 1.0, (82.0, 0.7)),
    ],
    flutter: (11.0, 0.12),
    lag: 0.02,
    level: 0.34,
    ..QUIET
};

pub(super) static MISSILE_FLIGHT: TextureSpec = TextureSpec {
    hiss: &[
        hiss(330.0, 0.8, 1.1, 0.4, 1.0),
        hiss(1250.0, 0.7, 0.8, 0.5, 1.0),
        hiss(5200.0, 0.6, 0.30, 0.3, 1.0),
    ],
    tones: &[tone(2350.0, 0.035, 1.0, 1.0, (9.0, 0.3))],
    flutter: (26.0, 0.35),
    lag: 0.03,
    grit: 1.5,
    level: 0.32,
    ..QUIET
};

pub(super) static SHELL_FLIGHT: TextureSpec = TextureSpec {
    hiss: &[
        hiss(520.0, 1.6, 0.9, 0.8, 1.0),
        hiss(1400.0, 1.2, 0.4, 0.8, 1.0),
    ],
    tones: &[tone(930.0, 0.10, 1.0, 1.0, (27.0, 0.6))],
    flutter: (18.0, 0.3),
    lag: 0.03,
    level: 0.34,
    ..QUIET
};

pub(super) static BOOST: TextureSpec = TextureSpec {
    hiss: &[
        hiss(150.0, 0.9, 1.6, 0.4, 1.0),
        hiss(560.0, 0.7, 0.9, 0.7, 1.0),
        hiss(2600.0, 0.6, 0.38, 0.6, 1.2),
        hiss(7600.0, 0.6, 0.16, 0.2, 1.4),
    ],
    tones: &[tone(410.0, 0.05, 1.0, 1.0, (0.0, 0.0))],
    flutter: (19.0, 0.22),
    lag: 0.07,
    grit: 1.8,
    width: 0.5,
    level: 0.30,
    ..QUIET
};

pub(super) static SHORT_CIRCUIT: TextureSpec = TextureSpec {
    hiss: &[hiss(4300.0, 1.0, 0.10, 0.0, 1.0)],
    tones: &[
        tone(120.0, 0.35, 0.0, 1.0, (7.0, 0.8)),
        tone(240.0, 0.22, 0.0, 1.0, (7.0, 0.8)),
        tone(600.0, 0.12, 0.0, 1.0, (11.0, 0.9)),
        tone(1320.0, 0.06, 0.0, 1.0, (13.0, 0.9)),
    ],
    grains: Some(Grains {
        rate: 48.0,
        regular: false,
        gain: 1.2,
        modes: [
            (5200.0, 0.0008, 1.0),
            (3100.0, 0.0012, 0.8),
            (7700.0, 0.0006, 0.6),
        ],
    }),
    flutter: (17.0, 0.6),
    lag: 0.03,
    grit: 1.6,
    level: 0.26,
    ..QUIET
};

pub(super) static DESK_FAN: TextureSpec = TextureSpec {
    hiss: &[
        hiss(310.0, 0.7, 0.9, 0.5, 1.0),
        hiss(1100.0, 0.6, 0.35, 0.5, 1.0),
    ],
    tones: &[
        tone(74.0, 0.22, 1.0, 1.0, (0.7, 0.15)),
        tone(120.0, 0.12, 0.0, 1.0, (0.0, 0.0)),
        tone(222.0, 0.07, 1.0, 1.0, (0.7, 0.15)),
    ],
    flutter: (1.3, 0.15),
    lag: 0.3,
    level: 0.34,
    ..QUIET
};

pub(super) static ROOM_TONE: TextureSpec = TextureSpec {
    hiss: &[
        hiss(110.0, 0.5, 1.0, 0.0, 1.0),
        hiss(420.0, 0.5, 0.22, 0.0, 1.0),
    ],
    tones: &[tone(60.0, 0.03, 0.0, 1.0, (0.1, 0.4))],
    flutter: (0.25, 0.25),
    lag: 0.5,
    width: 0.9,
    level: 0.30,
    ..QUIET
};

pub(super) static GARDEN: TextureSpec = TextureSpec {
    // Leaves in a light wind, and a road somewhere far away.
    hiss: &[
        hiss(240.0, 0.5, 0.55, 0.0, 1.0),
        hiss(3400.0, 0.5, 0.20, 0.0, 1.0),
        hiss(1300.0, 0.6, 0.16, 0.0, 1.0),
    ],
    flutter: (0.45, 0.55),
    lag: 0.5,
    width: 0.8,
    level: 0.30,
    ..QUIET
};

pub(super) static MARBLE_ROLL: TextureSpec = TextureSpec {
    // A glass ball on boards: a hard, dense rumble with the click of every joint.
    hiss: &[
        hiss(520.0, 1.4, 0.9, 0.8, 1.0),
        hiss(1650.0, 1.8, 0.55, 0.7, 1.0),
        hiss(4100.0, 2.0, 0.20, 0.4, 1.0),
    ],
    tones: &[tone(150.0, 0.14, 1.0, 1.0, (6.0, 0.6))],
    grains: Some(Grains {
        rate: 9.0,
        regular: false,
        gain: 0.8,
        modes: [
            (3100.0, 0.006, 0.6),
            (5400.0, 0.004, 0.4),
            (260.0, 0.020, 0.6),
        ],
    }),
    flutter: (8.0, 0.25),
    lag: 0.05,
    level: 0.34,
    ..QUIET
};

pub(super) static WOOD_ROLL: TextureSpec = TextureSpec {
    // Pencils and blocks: the edges tap round and round.
    hiss: &[hiss(640.0, 1.0, 0.30, 0.6, 1.0)],
    grains: Some(Grains {
        rate: 34.0,
        regular: true,
        gain: 0.9,
        modes: [
            (720.0, 0.007, 0.9),
            (1850.0, 0.004, 0.6),
            (3300.0, 0.002, 0.3),
        ],
    }),
    flutter: (9.0, 0.35),
    lag: 0.05,
    level: 0.34,
    ..QUIET
};

pub(super) static CAN_ROLL: TextureSpec = TextureSpec {
    hiss: &[
        hiss(980.0, 4.0, 0.55, 0.5, 1.0),
        hiss(2350.0, 5.0, 0.40, 0.3, 1.0),
        hiss(260.0, 1.5, 0.40, 0.6, 1.0),
    ],
    grains: Some(Grains {
        rate: 11.0,
        regular: false,
        gain: 0.6,
        modes: [
            (1230.0, 0.020, 0.7),
            (2710.0, 0.014, 0.6),
            (4350.0, 0.009, 0.3),
        ],
    }),
    flutter: (7.0, 0.35),
    lag: 0.05,
    level: 0.32,
    ..QUIET
};

pub(super) static BALL_ROLL: TextureSpec = TextureSpec {
    hiss: &[
        hiss(140.0, 1.2, 1.2, 0.7, 1.0),
        hiss(420.0, 0.8, 0.4, 0.7, 1.0),
    ],
    flutter: (6.0, 0.3),
    lag: 0.06,
    level: 0.34,
    ..QUIET
};

pub(super) static HYDRAULICS: TextureSpec = TextureSpec {
    hiss: &[hiss(1900.0, 0.9, 0.16, 0.3, 1.0)],
    tones: &[
        tone(265.0, 0.32, 1.0, 1.0, (24.0, 0.25)),
        tone(530.0, 0.26, 1.0, 1.0, (24.0, 0.25)),
        tone(795.0, 0.16, 1.0, 1.0, (24.0, 0.3)),
        tone(1325.0, 0.09, 1.0, 1.0, (24.0, 0.3)),
    ],
    flutter: (8.0, 0.10),
    lag: 0.06,
    grit: 1.0,
    level: 0.26,
    ..QUIET
};

pub(super) static TURRET_MOTOR: TextureSpec = TextureSpec {
    hiss: &[hiss(1300.0, 1.0, 0.14, 0.4, 1.0)],
    tones: &[
        tone(185.0, 0.36, 1.0, 1.0, (15.0, 0.2)),
        tone(555.0, 0.28, 1.0, 1.0, (15.0, 0.25)),
        tone(1110.0, 0.14, 1.0, 1.0, (30.0, 0.3)),
        tone(1665.0, 0.06, 1.0, 1.0, (30.0, 0.3)),
    ],
    flutter: (6.0, 0.08),
    lag: 0.05,
    grit: 0.8,
    level: 0.24,
    ..QUIET
};

pub(super) static STEAM: TextureSpec = TextureSpec {
    hiss: &[
        hiss(4600.0, 0.7, 0.8, 0.0, 1.0),
        hiss(8200.0, 0.7, 0.5, 0.0, 1.0),
        hiss(1500.0, 0.8, 0.25, 0.0, 1.0),
    ],
    flutter: (12.0, 0.3),
    lag: 0.12,
    level: 0.22,
    ..QUIET
};

pub(super) static WIND: TextureSpec = TextureSpec {
    hiss: &[
        hiss(340.0, 0.7, 1.0, 0.9, 1.6),
        hiss(1050.0, 0.6, 0.45, 0.9, 1.8),
        hiss(3300.0, 0.6, 0.12, 0.5, 2.0),
    ],
    flutter: (4.0, 0.3),
    lag: 0.12,
    width: 0.7,
    level: 0.26,
    ..QUIET
};

pub(super) static SCRAPE: TextureSpec = TextureSpec {
    hiss: &[
        hiss(1150.0, 5.0, 0.55, 0.6, 1.0),
        hiss(2700.0, 6.0, 0.50, 0.5, 1.0),
        hiss(4600.0, 3.0, 0.30, 0.3, 1.2),
        hiss(420.0, 1.5, 0.50, 0.6, 1.0),
    ],
    grains: Some(Grains {
        rate: 95.0,
        regular: false,
        gain: 0.6,
        modes: [
            (985.0, 0.010, 0.7),
            (2610.0, 0.006, 0.6),
            (5200.0, 0.003, 0.4),
        ],
    }),
    flutter: (13.0, 0.45),
    lag: 0.03,
    grit: 1.4,
    level: 0.32,
    ..QUIET
};

pub(super) static COIL_HOLD: TextureSpec = TextureSpec {
    hiss: &[hiss(5200.0, 2.0, 0.10, 0.6, 1.0)],
    tones: &[
        tone(100.0, 0.50, 1.0, 1.0, (0.0, 0.0)),
        tone(200.0, 0.42, 1.0, 1.0, (0.0, 0.0)),
        tone(400.0, 0.30, 1.0, 1.0, (0.0, 0.0)),
        tone(1210.0, 0.20, 1.0, 1.0, (17.0, 0.6)),
        tone(3630.0, 0.10, 1.0, 1.0, (23.0, 0.7)),
    ],
    flutter: (11.0, 0.2),
    lag: 0.03,
    grit: 1.6,
    level: 0.12,
    ..QUIET
};

pub(super) static OVERCHARGE_HUM: TextureSpec = TextureSpec {
    hiss: &[hiss(3100.0, 1.5, 0.22, 0.5, 1.0)],
    tones: &[
        tone(100.0, 0.55, 1.0, 1.0, (4.0, 0.45)),
        tone(150.0, 0.30, 1.0, 1.0, (4.0, 0.45)),
        tone(300.0, 0.30, 1.0, 1.0, (4.0, 0.6)),
        tone(900.0, 0.14, 1.0, 1.0, (8.0, 0.8)),
    ],
    grains: Some(Grains {
        rate: 9.0,
        regular: false,
        gain: 0.8,
        modes: [
            (2400.0, 0.003, 0.7),
            (4900.0, 0.002, 0.6),
            (7800.0, 0.001, 0.4),
        ],
    }),
    flutter: (6.0, 0.2),
    lag: 0.05,
    grit: 2.0,
    level: 0.12,
    ..QUIET
};

pub(super) static MISSILE_WARNING: TextureSpec = TextureSpec {
    tones: &[
        tone(1180.0, 0.45, 1.0, 1.0, (8.0, 1.0)),
        tone(2360.0, 0.18, 1.0, 1.0, (8.0, 1.0)),
        tone(3540.0, 0.08, 1.0, 1.0, (8.0, 1.0)),
    ],
    lag: 0.02,
    grit: 1.2,
    level: 0.10,
    ..QUIET
};

pub(super) static ZONE_HUM: TextureSpec = TextureSpec {
    tones: &[
        tone(220.0, 0.20, 1.0, 1.0, (0.7, 0.5)),
        tone(330.0, 0.16, 1.0, 1.0, (0.9, 0.5)),
        tone(440.7, 0.12, 1.0, 1.0, (1.1, 0.5)),
        tone(660.0, 0.07, 1.0, 1.0, (1.3, 0.6)),
        tone(1320.0, 0.025, 1.0, 1.0, (2.3, 0.7)),
    ],
    lag: 0.25,
    level: 0.40,
    ..QUIET
};

pub(super) static SHIELD_HUM: TextureSpec = TextureSpec {
    hiss: &[hiss(2600.0, 3.0, 0.10, 0.5, 1.0)],
    tones: &[
        tone(174.0, 0.18, 1.0, 1.0, (4.0, 0.3)),
        tone(349.0, 0.16, 1.0, 1.0, (5.0, 0.4)),
        tone(523.5, 0.12, 1.0, 1.0, (6.0, 0.5)),
        tone(1047.0, 0.05, 1.0, 1.0, (7.0, 0.6)),
        tone(2094.0, 0.02, 1.0, 1.0, (9.0, 0.7)),
    ],
    lag: 0.10,
    level: 0.32,
    ..QUIET
};

pub(super) static BOX_TONE: TextureSpec = TextureSpec {
    // A small closed space: no air moves, only the house comes through the wood.
    hiss: &[
        hiss(75.0, 0.8, 1.0, 0.0, 1.0),
        hiss(190.0, 1.2, 0.35, 0.0, 1.0),
    ],
    tones: &[tone(50.0, 0.05, 0.0, 1.0, (0.07, 0.5))],
    flutter: (0.2, 0.3),
    lag: 0.5,
    width: 0.5,
    level: 0.30,
    ..QUIET
};

pub(super) static CLOCK: TextureSpec = TextureSpec {
    grains: Some(Grains {
        rate: 2.0,
        regular: true,
        gain: 1.0,
        modes: [
            (2350.0, 0.0035, 0.9),
            (4100.0, 0.0022, 0.8),
            (960.0, 0.0060, 0.4),
        ],
    }),
    lag: 0.2,
    level: 0.55,
    ..QUIET
};

pub(super) static LAMP: TextureSpec = TextureSpec {
    // The mains, heard at twice its frequency, and the thin metal shade that shakes with it.
    tones: &[
        tone(120.0, 0.30, 0.0, 1.0, (0.4, 0.15)),
        tone(240.0, 0.16, 0.0, 1.0, (0.7, 0.20)),
        tone(360.0, 0.10, 0.0, 1.0, (0.9, 0.20)),
        tone(600.0, 0.05, 0.0, 1.0, (1.3, 0.30)),
    ],
    lag: 0.2,
    level: 0.032,
    ..QUIET
};

pub(super) static PAD_HUM: TextureSpec = TextureSpec {
    hiss: &[hiss(5200.0, 3.0, 0.05, 0.3, 1.0)],
    tones: &[
        tone(392.0, 0.20, 1.0, 1.0, (0.8, 0.5)),
        tone(588.0, 0.13, 1.0, 1.0, (1.1, 0.6)),
        tone(1176.5, 0.06, 1.0, 1.0, (1.7, 0.7)),
    ],
    lag: 0.2,
    level: 0.30,
    ..QUIET
};

pub(super) static BOOSTER_HUM: TextureSpec = TextureSpec {
    // Air drawn along the arrows.
    hiss: &[
        hiss(620.0, 1.6, 0.6, 0.6, 1.0),
        hiss(2100.0, 1.4, 0.25, 0.4, 1.0),
    ],
    tones: &[
        tone(110.0, 0.30, 1.0, 1.0, (2.2, 0.6)),
        tone(220.6, 0.14, 1.0, 1.0, (2.2, 0.6)),
    ],
    flutter: (2.2, 0.45),
    lag: 0.2,
    level: 0.28,
    ..QUIET
};

pub(super) static TURNTABLE: TextureSpec = TextureSpec {
    // A plastic disc on ball bearings.
    hiss: &[
        hiss(310.0, 1.2, 0.7, 0.7, 1.0),
        hiss(1500.0, 1.5, 0.22, 0.5, 1.0),
    ],
    grains: Some(Grains {
        rate: 14.0,
        regular: true,
        gain: 0.35,
        modes: [
            (1900.0, 0.0030, 0.7),
            (3400.0, 0.0018, 0.5),
            (800.0, 0.0050, 0.4),
        ],
    }),
    flutter: (3.0, 0.2),
    lag: 0.10,
    level: 0.34,
    ..QUIET
};
