//! Handwriting: letters as single pen strokes, with the wobble of somebody who is seven.

use super::canvas::Canvas;
use super::canvas::shape::{circle, curve, line};
use super::noise::Rng;

/// Letters on a grid 4 wide and 6 high. Every pair of digits is a point (x to the right, y down),
/// spaces separate strokes, and a single point is a dot.
const LETTERS: [(char, &str); 51] = [
    ('A', "062046 1434"),
    ('B', "0006 003041423303 3344453606"),
    ('C', "4130100105163645"),
    ('D', "0006 002042442606"),
    ('E', "40000646 0333"),
    ('F', "400006 0333"),
    ('G', "41301001051636454323"),
    ('H', "0006 4046 0343"),
    ('I', "2026"),
    ('J', "4045361605"),
    ('K', "0006 400346"),
    ('L', "000646"),
    ('M', "0600234046"),
    ('N', "06004640"),
    ('O', "103041453616050110"),
    ('P', "06003041423303"),
    ('Q', "103041453616050110 2446"),
    ('R', "06003041423303 2346"),
    ('S', "413010010213334445361605"),
    ('T', "0040 2026"),
    ('U', "000516364540"),
    ('V', "002640"),
    ('W', "0016233640"),
    ('X', "0046 4006"),
    ('Y', "002340 2326"),
    ('Z', "00400646"),
    ('0', "103041453616050110"),
    ('1', "112026"),
    ('2', "01103041420646"),
    ('3', "0040224445361605"),
    ('4', "36300444"),
    ('5', "400003324345361605"),
    ('6', "40120405163645443304"),
    ('7', "004016"),
    ('8', "13020110304142331304051636454433"),
    ('9', "42331302011030414236"),
    ('.', "26"),
    (',', "2517"),
    ('!', "2024 26"),
    ('?', "01103041422324 26"),
    (':', "22 25"),
    ('-', "1333"),
    ('+', "1333 2224"),
    ('=', "1232 1434"),
    ('/', "3016"),
    ('(', "30222436"),
    (')', "10222416"),
    ('\'', "2021"),
    ('%', "4006 11 35"),
    ('*', "1335 3315"),
    ('#', "1016 3036 0242 0444"),
];

/// Distance from one letter to the next, in heights of a capital.
const ADVANCE: f32 = 0.92;
const NARROW: f32 = 0.5;

/// What it is written with, and by whom.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    /// Height of a capital in centimetres.
    pub height: f32,
    /// Width of the line in centimetres.
    pub pen: f32,
    pub rgb: u32,
    /// 0 is a careful adult, 1 a child in a hurry.
    pub wobble: f32,
}

fn is_narrow(letter: char) -> bool {
    "I1.,!:'()".contains(letter)
}

/// Width of a line of writing.
pub fn width(text: &str, height: f32) -> f32 {
    text.chars()
        .map(|c| if is_narrow(c) { NARROW } else { ADVANCE } * height)
        .sum()
}

/// Writes one line; `at` is the left end of the baseline. Letters without a shape leave a gap.
pub fn write(c: &mut Canvas, text: &str, at: [f32; 2], hand: Hand) {
    let mut rng = Rng::new(
        text.bytes()
            .fold(0x5c2a_31d7, |h: u32, b| h.wrapping_mul(31) ^ u32::from(b)),
    );
    let unit = hand.height / 6.0;
    let mut x = at[0];
    for letter in text.chars() {
        let step = if is_narrow(letter) { NARROW } else { ADVANCE } * hand.height;
        let upper = letter.to_ascii_uppercase();
        if let Some((_, strokes)) = LETTERS.iter().find(|(l, _)| *l == upper) {
            // Narrow letters are drawn around the middle of the grid.
            let shift = if is_narrow(letter) { -1.0 } else { 0.0 };
            let lift = 0.5 * hand.wobble * rng.gauss();
            let size = 1.0 + 0.09 * hand.wobble * rng.gauss();
            let lean = 0.10 * hand.wobble * rng.gauss();
            for stroke in strokes.split(' ') {
                let digits: Vec<f32> = stroke.bytes().map(|b| f32::from(b - b'0')).collect();
                let points: Vec<[f32; 2]> = digits
                    .chunks(2)
                    .map(|p| {
                        let up = 6.0 - p[1];
                        let px =
                            (p[0] + shift + lean * up) * size + 0.24 * hand.wobble * rng.gauss();
                        let py = -up * size + lift + 0.24 * hand.wobble * rng.gauss();
                        [x + px * unit, at[1] + py * unit]
                    })
                    .collect();
                match points.len() {
                    0 => {}
                    1 => c.fill(
                        &circle(points[0][0], points[0][1], 0.75 * hand.pen),
                        hand.rgb,
                    ),
                    2 | 3 => c.stroke(&line(&points), hand.pen, hand.rgb),
                    _ => c.stroke(&curve(&points, false), hand.pen, hand.rgb),
                }
            }
        }
        x += step;
    }
}

/// Writes a line around its middle.
pub fn write_centred(c: &mut Canvas, text: &str, at: [f32; 2], hand: Hand) {
    write(
        c,
        text,
        [at[0] - 0.5 * width(text, hand.height), at[1]],
        hand,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_stay_on_their_grid() {
        for (letter, strokes) in LETTERS {
            for stroke in strokes.split(' ') {
                assert!(
                    stroke.len().is_multiple_of(2) && !stroke.is_empty(),
                    "{letter}"
                );
                for p in stroke.as_bytes().chunks(2) {
                    assert!(
                        (b'0'..=b'4').contains(&p[0]) && (b'0'..=b'7').contains(&p[1]),
                        "{letter}"
                    );
                }
            }
        }
    }

    #[test]
    fn writing_leaves_ink_where_it_says() {
        let mut c = Canvas::new([10.0, 3.0], 20.0);
        let hand = Hand {
            height: 1.0,
            pen: 0.1,
            rgb: 0x000000,
            wobble: 0.5,
        };
        write(&mut c, "HELLO 64", [0.5, 2.0], hand);
        let [w, h] = c.pixels();
        let inked = |x0: usize, x1: usize| (0..h).any(|y| (x0..x1).any(|x| c.ink(x, y)[3] > 0.5));
        let end = ((0.5 + width("HELLO 64", 1.0)) * 20.0) as usize;
        assert!(inked(10, 40) && inked(end - 30, end) && !inked(end + 4, w));
    }
}
