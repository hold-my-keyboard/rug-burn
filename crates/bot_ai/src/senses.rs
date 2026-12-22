//! What one bot has noticed. Everybody is on the radar roughly, like on a person's HUD; to shoot at
//! somebody a bot has to see them, and that takes a line of sight and a moment to react.

use crate::field::{Car, Event, Field};
use crate::skill::SkillProfile;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;

/// Farther away nobody can be made out.
const SIGHT_RANGE: f32 = 320.0;
/// Heard at this distance even without looking.
const EARSHOT: f32 = 22.0;
/// Seconds between two radar sweeps.
const RADAR_SWEEP: f32 = 1.0;
/// How far off a radar blip may be.
const RADAR_BLUR: f32 = 9.0;
/// Seconds until somebody out of sight counts as lost.
const FORGET: f32 = 5.0;
/// Seconds until a wound no longer matters for whom to be angry with: per second share kept.
const SULK_FADE: f32 = 0.93;

/// What a bot knows about one other seat.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contact {
    /// Best guess of where they are: exact while seen, blurred from the radar otherwise.
    pub position: Vec3,
    pub velocity: Vec3,
    /// Line of sight at the last check.
    pub clear: bool,
    /// Seconds they have been in view without a break. Compared to the reaction time.
    pub in_view: f32,
    /// Seconds since they were last seen.
    pub unseen: f32,
    /// Damage they did to this bot lately; fades.
    pub harm: f32,
    /// They wrecked this bot; fades slowly and survives the respawn.
    pub grudge: f32,
    known: bool,
}

impl Contact {
    /// Seen and reacted to.
    pub fn noticed(&self, skill: &SkillProfile) -> bool {
        self.known && self.clear && self.in_view >= skill.reaction
    }

    /// Seen a moment ago, perhaps behind a chair leg right now.
    pub fn fresh(&self) -> bool {
        self.known && self.unseen < FORGET
    }

    /// Anything known at all.
    pub fn on_radar(&self) -> bool {
        self.known
    }
}

#[derive(Clone, Debug)]
pub struct Senses {
    pub contacts: [Contact; MAX_SLOTS],
    /// Slot to check next.
    turn: usize,
    radar: f32,
    /// Seconds since this bot was last hurt.
    pub since_hurt: f32,
}

impl Default for Senses {
    fn default() -> Self {
        Self {
            contacts: [Contact::default(); MAX_SLOTS],
            turn: 0,
            radar: 0.0,
            since_hurt: 60.0,
        }
    }
}

impl Senses {
    pub fn of(&self, slot: SlotId) -> &Contact {
        &self.contacts[slot.0 as usize % MAX_SLOTS]
    }

    /// A new car knows nothing, but remembers whom it is angry with.
    pub fn forget(&mut self) {
        for contact in &mut self.contacts {
            *contact = Contact {
                grudge: contact.grudge,
                ..default()
            };
        }
        self.radar = 0.0;
        self.since_hurt = 60.0;
    }

    pub fn update(
        &mut self,
        me: &Car,
        aim: Vec3,
        focus: Option<SlotId>,
        skill: &SkillProfile,
        field: &Field,
        space: &SpatialQuery,
        rng: &mut SimRng,
    ) {
        self.since_hurt += TICK;
        self.feel(me, field);

        for (slot, contact) in self.contacts.iter_mut().enumerate() {
            contact.harm *= 1.0 - (1.0 - SULK_FADE) * TICK * 4.0;
            contact.grudge = (contact.grudge - TICK / 60.0).max(0.0);
            contact.unseen += TICK;
            if contact.clear {
                contact.in_view += TICK;
                contact.unseen = 0.0;
            }
            if field.car(SlotId(slot as u8)).is_none() {
                contact.known = false;
                contact.clear = false;
                contact.in_view = 0.0;
            }
        }

        // Two sight checks per tick: one in turn, one for whoever matters most.
        let others: Vec<&Car> = field.cars.iter().filter(|c| c.slot != me.slot).collect();
        if !others.is_empty() {
            self.turn = (self.turn + 1) % others.len();
            self.look(me, others[self.turn], aim, skill, space);
        }
        if let Some(car) = focus.and_then(|slot| field.car(slot))
            && field.tick.is_multiple_of(3)
        {
            self.look(me, car, aim, skill, space);
        }

        // While in view, a contact is where it really is; how late the bot sees that is part of
        // aiming.
        for car in &others {
            let contact = &mut self.contacts[car.slot.0 as usize % MAX_SLOTS];
            if contact.clear {
                contact.position = car.position;
                contact.velocity = car.velocity;
            }
        }
        self.radar -= TICK;
        if self.radar <= 0.0 {
            self.radar = RADAR_SWEEP * rng.range(0.8, 1.2);
            for car in &others {
                let contact = &mut self.contacts[car.slot.0 as usize % MAX_SLOTS];
                if !contact.clear {
                    let blur = rng.disc() * RADAR_BLUR;
                    contact.position = car.position + Vec3::new(blur.x, 0.0, blur.y);
                    contact.velocity = car.velocity;
                    contact.known = true;
                }
            }
        }
    }

    /// Being hit tells where the shooter is, whichever way one was looking.
    fn feel(&mut self, me: &Car, field: &Field) {
        for event in &field.events {
            match *event {
                Event::Hit { victim, by, amount } if victim == me.slot && by != me.slot => {
                    self.since_hurt = 0.0;
                    let contact = &mut self.contacts[by.0 as usize % MAX_SLOTS];
                    contact.harm += amount;
                    if let Some(car) = field.car(by) {
                        contact.position = car.position;
                        contact.velocity = car.velocity;
                        contact.known = true;
                        contact.unseen = contact.unseen.min(1.0);
                    }
                }
                Event::Wrecked {
                    victim,
                    by: Some(by),
                } if victim == me.slot && by != me.slot => {
                    self.contacts[by.0 as usize % MAX_SLOTS].grudge = 1.0;
                }
                // Revenge is settled.
                Event::Wrecked {
                    victim,
                    by: Some(by),
                } if by == me.slot => {
                    self.contacts[victim.0 as usize % MAX_SLOTS].grudge = 0.0;
                }
                _ => {}
            }
        }
    }

    fn look(
        &mut self,
        me: &Car,
        other: &Car,
        aim: Vec3,
        skill: &SkillProfile,
        space: &SpatialQuery,
    ) {
        let contact = &mut self.contacts[other.slot.0 as usize % MAX_SLOTS];
        // The camera floats behind and above the car, so it looks over low things.
        let eye = me.position + Vec3::Y * (me.shell.spec().size.y + 1.5);
        let there = other.middle();
        let offset = there - eye;
        let distance = offset.length();
        let Ok(direction) = Dir3::new(offset) else {
            return;
        };
        let clear = distance < SIGHT_RANGE
            && space
                .cast_ray(eye, direction, distance - 0.5, true, &sight_filter())
                .is_none();
        if !clear {
            contact.clear = false;
            contact.in_view = 0.0;
            return;
        }
        if !contact.clear {
            // Coming into view from the side takes longer to notice than from the front.
            let ahead = aim.angle_between(offset) < skill.view;
            let told = contact.harm > 0.5 && contact.unseen < 2.0;
            let late = if ahead || told || distance < EARSHOT {
                0.0
            } else {
                skill.flank_sense
            };
            contact.in_view = -late;
        }
        contact.clear = true;
        contact.known = true;
    }
}
