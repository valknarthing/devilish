//! Combo trials: what to do, who has done it, and how to show it.
//!
//! A trial lists its steps with the time between them, so the game can perform it, and a test proves
//! that it works. Players are free in their timing: only the hits have to follow each other.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::data::{Dir, FighterDef, Kind, MAX_METER, MoveDef, Stance, Trigger};
use crate::input::InputFrame as I;
use crate::world::{Event, Phase, Rules, World};

/// Step that is no attack: a jump towards the opponent.
pub const JUMP: &str = "jump";

/// Combos of all fighters by ID, from easy to hard.
pub type Trials = BTreeMap<String, Vec<Trial>>;

/// One combo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trial {
    /// Distance between both fighters at the start.
    pub gap: i32,
    /// Frames to wait and the move to perform, or [`JUMP`].
    pub steps: Vec<(u16, String)>,
}

/// A fight that has begun, with both fighters `gap` apart and a full Sin meter.
pub fn ring(defs: [Arc<FighterDef>; 2], rules: Rules, gap: i32) -> World {
    let mut world = World::new(defs, rules);
    while world.state.phase != Phase::Fight {
        world.step([I::NONE; 2]);
    }
    for (fighter, x) in world.state.fighters.iter_mut().zip([-gap / 2, gap / 2]) {
        fighter.x = x;
        fighter.meter = MAX_METER;
    }
    world
}

fn direction(dir: Dir) -> u16 {
    match dir {
        Dir::Up => I::UP,
        Dir::Down => I::DOWN,
        Dir::Forward => I::RIGHT,
        Dir::Back => I::LEFT,
    }
}

/// Inputs for a command, facing right. `held` is added to its last part.
pub fn command(trigger: &Trigger, held: u16) -> Vec<I> {
    let mut script = Vec::new();
    for &dir in &trigger.motion {
        let bits = direction(dir);
        script.extend([I::NONE, I(bits), I(bits)]);
    }
    let held = held | trigger.hold.map_or(0, direction);
    script.extend([I(held), I(held).with(trigger.button.bit())]);
    script
}

/// The move that becomes `id` when Block is pressed.
pub fn plain<'a>(def: &'a FighterDef, id: &str) -> Option<&'a MoveDef> {
    def.moves
        .iter()
        .find(|mv| mv.enhanced.as_deref() == Some(id))
}

/// Inputs for a step, facing right. `None` if the fighter has no such move.
pub fn step_inputs(def: &FighterDef, id: &str) -> Option<Vec<I>> {
    if id == JUMP {
        return Some(vec![I(I::UP | I::RIGHT); 2]);
    }
    if let Some(base) = plain(def, id) {
        let mut script = step_inputs(def, &base.id)?;
        script.extend([I::NONE, I(I::BLOCK)]);
        return Some(script);
    }
    let mv = &def.moves[def.find(id)?];
    let crouching = mv.stance == Stance::Crouch && mv.kind == Kind::Normal;
    let held = if crouching { I::DOWN } else { 0 };
    Some(command(mv.trigger.as_ref()?, held))
}

/// Performs a trial.
#[derive(Clone, Debug, Default)]
pub struct Performer {
    step: usize,
    waited: u16,
    queue: VecDeque<I>,
}

impl Performer {
    /// Input of player one for the next frame, `None` at the end.
    pub fn next(&mut self, world: &World, trial: &Trial) -> Option<I> {
        if self.queue.is_empty() {
            let (wait, id) = trial.steps.get(self.step)?;
            if self.waited < *wait {
                self.waited += 1;
                return Some(I::NONE);
            }
            self.waited = 0;
            self.step += 1;
            let right = world.state.fighters[0].facing > 0;
            let turned = |input: I| if right { input } else { input.mirrored() };
            let inputs = step_inputs(&world.defs[0], id)?;
            self.queue = inputs.into_iter().map(turned).collect();
        }
        self.queue.pop_front()
    }
}

/// How far player one has come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attempt {
    /// Finished steps.
    pub done: usize,
    /// Hits so far.
    combo: u16,
}

impl Attempt {
    /// Counts the events of a frame. True if the last step has just been finished.
    pub fn observe(&mut self, def: &FighterDef, trial: &Trial, events: &[Event]) -> bool {
        let before = self.done;
        for event in events {
            match *event {
                Event::Jump { who: 0 } if self.combo == 0 => {
                    self.done = usize::from(trial.steps[0].1 == JUMP);
                }
                Event::Land { who: 0 } if self.combo == 0 => self.done = 0,
                Event::MoveStart { who: 0, index } | Event::Enhanced { who: 0, index } => {
                    // Moves that cannot hit count when they begin.
                    let mv = &def.moves[index];
                    let harmless =
                        mv.hits.is_empty() && mv.projectile.is_none() && mv.throw.is_none();
                    if harmless && self.expects(def, trial, index) {
                        self.done += 1;
                    }
                }
                Event::Hit {
                    attacker: 0,
                    index,
                    combo,
                    ..
                } => self.hit(def, trial, index, combo),
                _ => {}
            }
        }
        self.done > before && self.done == trial.steps.len()
    }

    fn expects(&self, def: &FighterDef, trial: &Trial, index: usize) -> bool {
        let next = trial.steps.get(self.done);
        next.is_some_and(|(_, id)| *id == def.moves[index].id)
    }

    fn hit(&mut self, def: &FighterDef, trial: &Trial, index: usize, combo: u16) {
        if self.done >= trial.steps.len() {
            return;
        }
        // The opponent had recovered in between.
        if combo <= self.combo {
            *self = Self::default();
        }
        let first = trial.steps[..self.done].iter().all(|(_, id)| id == JUMP);
        let same = self
            .done
            .checked_sub(1)
            .is_some_and(|last| trial.steps[last].1 == def.moves[index].id);
        if self.expects(def, trial, index) && (combo == 1 || !first) {
            self.done += 1;
            self.combo = combo;
        } else if same {
            // Another strike of the same move.
            self.combo = combo;
        } else {
            *self = Self::default();
            if combo == 1 && self.expects(def, trial, index) {
                self.done = 1;
            }
            self.combo = combo;
        }
    }
}
