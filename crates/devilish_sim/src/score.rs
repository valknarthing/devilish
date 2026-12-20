//! Points of one player.

use crate::FPS;
use crate::world::{Event, World};

/// What a player did in a match, in points before the difficulty bonus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Ten points per point of damage.
    pub damage: u32,
    /// Combos of three hits and more.
    pub combos: u32,
    /// First hit of a round.
    pub first_blood: u32,
    /// Rounds won without a scratch.
    pub untouched: u32,
    /// Seconds left in won rounds.
    pub time: u32,
    /// Damnations.
    pub damnation: u32,
    /// The match itself.
    pub victory: u32,
    opened: bool,
}

impl Tally {
    /// Counts the events of one step for player `who`. `world` is the state after that step.
    pub fn observe(&mut self, who: usize, world: &World, events: &[Event]) {
        for event in events {
            match *event {
                Event::RoundStart { .. } => self.opened = false,
                Event::Hit {
                    attacker,
                    damage,
                    combo,
                    ..
                } => {
                    if attacker == who {
                        self.damage += 10 * damage.unsigned_abs();
                        if combo >= 3 {
                            self.combos += 60 * u32::from(combo);
                        }
                        if !self.opened {
                            self.first_blood += 500;
                        }
                    }
                    self.opened = true;
                }
                Event::RoundEnd {
                    winner, perfect, ..
                } if winner == Some(who) => {
                    self.time += 50 * (world.state.clock / FPS);
                    if perfect {
                        self.untouched += 5000;
                    }
                }
                Event::DamnationStart { winner, .. } if winner == who => self.damnation += 5000,
                Event::MatchEnd { winner } if winner == Some(who) => self.victory += 2000,
                _ => {}
            }
        }
    }

    /// Names and points of everything that counted.
    pub fn lines(&self) -> impl Iterator<Item = (&'static str, u32)> {
        [
            ("Damage", self.damage),
            ("Combos", self.combos),
            ("First blood", self.first_blood),
            ("Untouched", self.untouched),
            ("Time", self.time),
            ("Damnation", self.damnation),
            ("Victory", self.victory),
        ]
        .into_iter()
        .filter(|line| line.1 > 0)
    }

    /// Sum, with the bonus of the difficulty in percent.
    pub fn total(&self, percent: u32) -> u32 {
        self.lines().map(|line| line.1).sum::<u32>() * percent / 100
    }
}
