//! A small utility scorer. An option multiplies a handful of considerations, each between 0 and 1,
//! and the option with the highest total wins. The current choice gets a head start, so bots finish
//! what they began unless something clearly better turns up.

/// Turns a raw number (distance, health share, seconds) into 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// 0 at `from`, 1 at `to`, straight in between. `from` may be the larger one: then it falls.
    Line { from: f32, to: f32 },
    /// The same with soft ends.
    Soft { from: f32, to: f32 },
    /// A line bent by an exponent: above 1 it stays low for long, below 1 it rises at once.
    Bent { from: f32, to: f32, power: f32 },
    /// 1 at `peak`, falling to 0 at `width` to either side.
    Bell { peak: f32, width: f32 },
}

impl Curve {
    pub fn at(self, x: f32) -> f32 {
        let line = |from: f32, to: f32| {
            if (to - from).abs() < 1e-6 {
                return if x >= to { 1.0 } else { 0.0 };
            }
            ((x - from) / (to - from)).clamp(0.0, 1.0)
        };
        // Bad input must not poison a whole decision.
        if !x.is_finite() {
            return 0.0;
        }
        match self {
            Self::Line { from, to } => line(from, to),
            Self::Soft { from, to } => {
                let t = line(from, to);
                t * t * (3.0 - 2.0 * t)
            }
            Self::Bent { from, to, power } => line(from, to).powf(power),
            Self::Bell { peak, width } => {
                let t = ((x - peak) / width.max(1e-6)).abs().min(1.0);
                1.0 - t * t * (3.0 - 2.0 * t)
            }
        }
    }
}

/// The running total of one option.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    weight: f32,
    product: f32,
    count: u32,
}

impl Score {
    /// `weight` is what the option is worth when every consideration is perfect.
    pub fn new(weight: f32) -> Self {
        Self {
            weight,
            product: 1.0,
            count: 0,
        }
    }

    /// Multiplies in one consideration.
    pub fn when(self, x: f32, curve: Curve) -> Self {
        self.times(curve.at(x))
    }

    /// Multiplies in a consideration that is already between 0 and 1.
    pub fn times(mut self, share: f32) -> Self {
        self.product *= if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.count += 1;
        self
    }

    /// Scales what the option is worth: class and temper preferences. May exceed 1.
    pub fn favour(mut self, factor: f32) -> Self {
        self.weight *= factor.max(0.0);
        self
    }

    /// Rules the option out unless `needed` holds.
    pub fn only_if(self, needed: bool) -> Self {
        if needed { self } else { self.favour(0.0) }
    }

    /// Multiplying many shares drags a good option down just because it has more considerations
    /// than another. This gives part of that loss back.
    pub fn total(self) -> f32 {
        if self.count == 0 {
            return self.weight;
        }
        let make_up = (1.0 - self.product) * (1.0 - 1.0 / self.count as f32);
        self.weight * self.product * (1.0 + make_up)
    }
}

/// How strongly a bot sticks to its current choice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Momentum {
    /// Share added to the score of the current choice right after it was made.
    pub bonus: f32,
    /// Seconds until that head start has halved.
    pub half_life: f32,
}

impl Momentum {
    pub fn factor(self, age: f32) -> f32 {
        1.0 + self.bonus * 0.5_f32.powf(age / self.half_life.max(0.05))
    }
}

/// Index of the best option. `current` is the index of the running choice and its age in seconds.
/// Nothing is chosen when no option is worth more than zero.
pub fn choose(scores: &[f32], current: Option<(usize, f32)>, momentum: Momentum) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, &score) in scores.iter().enumerate() {
        let score = match current {
            Some((running, age)) if running == index => score * momentum.factor(age),
            _ => score,
        };
        if score > 0.0 && best.is_none_or(|(_, top)| score > top) {
            best = Some((index, score));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_stay_between_zero_and_one() {
        let curves = [
            Curve::Line { from: 2.0, to: 8.0 },
            Curve::Line { from: 8.0, to: 2.0 },
            Curve::Soft {
                from: 0.0,
                to: 10.0,
            },
            Curve::Bent {
                from: 0.0,
                to: 10.0,
                power: 2.0,
            },
            Curve::Bell {
                peak: 5.0,
                width: 3.0,
            },
            Curve::Line { from: 3.0, to: 3.0 },
        ];
        for curve in curves {
            for step in -20..40 {
                let y = curve.at(step as f32 * 0.5);
                assert!((0.0..=1.0).contains(&y), "{curve:?} gives {y}");
            }
            assert_eq!(curve.at(f32::NAN), 0.0);
        }
    }

    #[test]
    fn curves_go_the_way_they_say() {
        assert_eq!(Curve::Line { from: 0.0, to: 4.0 }.at(1.0), 0.25);
        assert_eq!(Curve::Line { from: 4.0, to: 0.0 }.at(1.0), 0.75);
        let bell = Curve::Bell {
            peak: 5.0,
            width: 2.0,
        };
        assert_eq!(bell.at(5.0), 1.0);
        assert_eq!(bell.at(7.5), 0.0);
        let late = Curve::Bent {
            from: 0.0,
            to: 1.0,
            power: 3.0,
        };
        assert!(late.at(0.5) < 0.2);
    }

    #[test]
    fn one_zero_rules_an_option_out() {
        let score = Score::new(5.0).times(0.9).times(0.0).times(1.0);
        assert_eq!(score.total(), 0.0);
        assert_eq!(Score::new(5.0).only_if(false).times(1.0).total(), 0.0);
    }

    #[test]
    fn more_considerations_are_not_a_handicap() {
        let short = Score::new(1.0).times(0.8).total();
        let long = Score::new(1.0)
            .times(0.8)
            .times(0.95)
            .times(0.95)
            .times(0.95)
            .total();
        assert!(long > short * 0.95, "{long} against {short}");
        assert!(long <= 1.0);
    }

    #[test]
    fn momentum_prevents_dithering_but_not_a_change_of_mind() {
        let momentum = Momentum {
            bonus: 0.3,
            half_life: 2.0,
        };
        assert_eq!(choose(&[1.0, 1.1], Some((0, 0.0)), momentum), Some(0));
        assert_eq!(choose(&[1.0, 1.1], Some((0, 20.0)), momentum), Some(1));
        assert_eq!(choose(&[1.0, 2.0], Some((0, 0.0)), momentum), Some(1));
        assert_eq!(choose(&[0.0, 0.0], None, momentum), None);
        assert_eq!(choose(&[], None, momentum), None);
    }
}
