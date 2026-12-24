//! What separates a Rookie from a Nightmare. Every number here is about noticing, deciding, aiming
//! and driving; no level gets more health, speed or knowledge than a person would have.

use core_sim::prelude::BotSkill;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillProfile {
    /// Seconds between something coming into view and the bot acting on it.
    pub reaction: f32,
    /// Seconds between two decisions.
    pub think: f32,

    /// Aim error in radians right after picking a target, and once the aim has settled.
    pub aim_first: f32,
    pub aim_rest: f32,
    /// Seconds for the error to shrink to about a third of the way.
    pub aim_settle: f32,
    /// How fast the aim can swing, radians/s.
    pub aim_swing: f32,
    /// Share of the correct lead on a moving target, 1 = leads perfectly. Cars are easy to hit: it
    /// takes a large mistake here to miss one.
    pub lead: f32,
    /// How far off target the trigger is still pulled, in target widths.
    pub trigger_slack: f32,
    /// Heat at which the weapon gets a rest.
    pub heat_limit: f32,
    /// Charge at which a rail shot is let go. The impatient waste half of it.
    pub rail_charge: f32,
    /// Share of the good moments for the tactical item that are used.
    pub tactical: f32,

    /// Half-angle of the view in which things are noticed at once, radians.
    pub view: f32,
    /// Seconds until somebody outside that view is noticed.
    pub flank_sense: f32,
    /// Chance to see a mine, a puddle or a marble in time.
    pub hazard_sense: f32,
    /// Chance to dodge a missile or a shell that is on its way.
    pub dodge: f32,

    /// Share of the top speed used on a clear road.
    pub pace: f32,
    /// Share of the possible speed carried through corners.
    pub cornering: f32,
    /// How well boost is used, 0..1.
    pub boost: f32,

    /// Weight of cover, repairs and running away.
    pub caution: f32,
    /// Weight of picking and pressing fights.
    pub aggression: f32,
    /// Bots that may hunt the same victim before others look for somebody else.
    pub gang: u8,
}

const ROOKIE: SkillProfile = SkillProfile {
    reaction: 0.75,
    think: 0.20,
    aim_first: 0.26,
    aim_rest: 0.085,
    aim_settle: 1.5,
    aim_swing: 2.4,
    lead: 0.0,
    trigger_slack: 2.6,
    heat_limit: 1.1,
    rail_charge: 0.6,
    tactical: 0.25,
    view: 0.95,
    flank_sense: 3.2,
    hazard_sense: 0.25,
    dodge: 0.0,
    pace: 0.72,
    cornering: 0.72,
    boost: 0.15,
    caution: 0.45,
    aggression: 0.7,
    gang: 1,
};

const REGULAR: SkillProfile = SkillProfile {
    reaction: 0.45,
    think: 0.17,
    aim_first: 0.13,
    aim_rest: 0.036,
    aim_settle: 1.0,
    aim_swing: 4.0,
    lead: 0.42,
    trigger_slack: 1.7,
    heat_limit: 0.94,
    rail_charge: 0.85,
    tactical: 0.5,
    view: 1.2,
    flank_sense: 1.8,
    hazard_sense: 0.6,
    dodge: 0.25,
    pace: 0.88,
    cornering: 0.85,
    boost: 0.5,
    caution: 0.75,
    aggression: 0.9,
    gang: 2,
};

const VETERAN: SkillProfile = SkillProfile {
    reaction: 0.28,
    think: 0.13,
    aim_first: 0.075,
    aim_rest: 0.017,
    aim_settle: 0.6,
    aim_swing: 6.5,
    lead: 0.83,
    trigger_slack: 1.25,
    heat_limit: 0.86,
    rail_charge: 0.98,
    tactical: 0.8,
    view: 1.6,
    flank_sense: 0.9,
    hazard_sense: 0.88,
    dodge: 0.6,
    pace: 0.97,
    cornering: 0.95,
    boost: 0.85,
    caution: 1.0,
    aggression: 1.05,
    gang: 3,
};

const NIGHTMARE: SkillProfile = SkillProfile {
    reaction: 0.17,
    think: 0.10,
    aim_first: 0.04,
    aim_rest: 0.008,
    aim_settle: 0.35,
    aim_swing: 10.0,
    lead: 1.0,
    trigger_slack: 1.0,
    heat_limit: 0.82,
    rail_charge: 1.0,
    tactical: 1.0,
    view: 2.1,
    flank_sense: 0.45,
    hazard_sense: 1.0,
    dodge: 0.9,
    pace: 1.0,
    cornering: 1.0,
    boost: 1.0,
    caution: 1.1,
    aggression: 1.2,
    gang: 3,
};

impl SkillProfile {
    pub fn of(skill: BotSkill) -> &'static Self {
        match skill {
            BotSkill::Rookie => &ROOKIE,
            BotSkill::Regular => &REGULAR,
            BotSkill::Veteran => &VETERAN,
            BotSkill::Nightmare => &NIGHTMARE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_sharper_than_the_one_below() {
        for pair in BotSkill::ALL.windows(2) {
            let (low, high) = (SkillProfile::of(pair[0]), SkillProfile::of(pair[1]));
            assert!(high.reaction < low.reaction && high.think < low.think);
            assert!(high.aim_first < low.aim_first && high.aim_rest < low.aim_rest);
            assert!(high.aim_settle < low.aim_settle && high.aim_swing > low.aim_swing);
            assert!(high.lead > low.lead && high.dodge > low.dodge);
            assert!(high.pace > low.pace && high.cornering > low.cornering);
            assert!(high.hazard_sense > low.hazard_sense && high.view > low.view);
        }
    }

    #[test]
    fn even_the_best_needs_human_time() {
        assert!(SkillProfile::of(BotSkill::Nightmare).reaction >= 0.15);
    }
}
