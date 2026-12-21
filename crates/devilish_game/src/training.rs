//! Training mode: the dummy, the recorder and the numbers.
//!
//! This is the one place outside the simulation that changes its state: it refills health and
//! meter between two attacks.

use std::collections::VecDeque;

use bevy::prelude::*;
use devilish_sim::data::MAX_METER;
use devilish_sim::{Action, Ai, Event, InputFrame as I, Level, World as Sim};

use crate::flow::{Drill, Stance};

/// Longest recording: ten seconds.
const TAPE: usize = 600;
/// Remembered inputs.
pub const HISTORY: usize = 14;

/// State of the recorder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tape {
    /// Nothing happens.
    #[default]
    Off,
    /// Player one controls the dummy.
    Recording,
    /// The dummy repeats the recording, over and over.
    Playing(usize),
}

/// Everything training mode remembers.
#[derive(Resource, Default)]
pub struct Training {
    /// Recorder.
    pub state: Tape,
    /// Recorded inputs, relative to the facing of the dummy.
    tape: Vec<I>,
    /// Last move of player one.
    pub last_move: Option<usize>,
    /// Who can act first after the last contact: positive means player one.
    pub advantage: Option<i32>,
    measuring: Option<i32>,
    /// Different inputs of player one and for how many frames they were held, newest last.
    pub history: VecDeque<(I, u32)>,
    /// Frames for which the dummy keeps blocking.
    wary: u32,
}

impl Training {
    /// Starts or ends a recording.
    pub fn record(&mut self) {
        self.state = if self.state == Tape::Recording {
            Tape::Off
        } else {
            self.tape.clear();
            Tape::Recording
        };
    }

    /// Starts or ends the playback.
    pub fn play(&mut self) {
        self.state = match self.state {
            Tape::Playing(_) => Tape::Off,
            _ if self.tape.is_empty() => Tape::Off,
            _ => Tape::Playing(0),
        };
    }

    /// Inputs for the next step. `live` is what player one holds.
    pub fn inputs(&mut self, sim: &Sim, drill: &Drill, live: I, ai: &mut Ai) -> [I; 2] {
        let facing = sim.state.fighters[1].facing;
        let turned = |input: I| if facing > 0 { input } else { input.mirrored() };
        match self.state {
            Tape::Recording => {
                self.tape.push(turned(live));
                if self.tape.len() >= TAPE {
                    self.state = Tape::Off;
                }
                return [I::NONE, live];
            }
            Tape::Playing(at) => {
                self.state = Tape::Playing((at + 1) % self.tape.len().max(1));
                return [
                    live,
                    self.tape.get(at).map_or(I::NONE, |input| turned(*input)),
                ];
            }
            Tape::Off => {}
        }
        self.wary = self.wary.saturating_sub(1);
        let dummy = match drill.stance {
            Stance::Stand => I::NONE,
            Stance::Crouch => I(I::DOWN),
            Stance::Jump => I(I::UP),
            Stance::Guard => guard(sim),
            Stance::Recover if self.wary > 0 => guard(sim),
            Stance::Recover => I::NONE,
            Stance::Fight => ai.next(sim, 1),
        };
        [live, dummy]
    }

    /// Looks at the step that just happened and prepares the next attack.
    pub fn after_step(&mut self, sim: &mut Sim, drill: &Drill, live: I, events: &[Event]) {
        match self.history.back_mut() {
            Some((input, frames)) if *input == live => *frames = (*frames + 1).min(99),
            _ => {
                self.history.push_back((live, 1));
                if self.history.len() > HISTORY {
                    self.history.pop_front();
                }
            }
        }
        for event in events {
            match *event {
                Event::MoveStart { who: 0, index } | Event::Enhanced { who: 0, index } => {
                    self.last_move = Some(index);
                }
                Event::Hit { attacker: 0, .. } | Event::Blocked { attacker: 0, .. } => {
                    self.measuring = Some(0);
                    self.advantage = None;
                    self.wary = 90;
                }
                _ => {}
            }
        }
        let free = [0, 1].map(|who| sim.state.fighters[who].neutral());
        if let Some(lead) = self.measuring.filter(|_| sim.state.hit_stop == 0) {
            self.measuring = match free {
                [true, true] => {
                    self.advantage = Some(lead);
                    None
                }
                [true, false] => Some(lead + 1),
                [false, true] => Some(lead - 1),
                _ => Some(lead),
            };
        }
        for who in 0..2 {
            let full = sim.defs[who].health;
            let fighter = &mut sim.state.fighters[who];
            if free[who] {
                fighter.health = full;
            }
            if drill.meter && !matches!(fighter.action, Action::Attack(_)) {
                fighter.meter = MAX_METER;
            }
        }
    }
}

/// Blocks at the right height. Only a dummy may look this closely.
pub fn guard(sim: &Sim) -> I {
    let attacker = &sim.state.fighters[0];
    let strike = match attacker.action {
        Action::Attack(index) => sim.defs[0].moves[index]
            .hits
            .iter()
            .find(|hit| attacker.frame <= hit.to)
            .map(|hit| hit.level),
        _ => None,
    };
    let shots = sim.state.projectiles.iter().filter(|p| p.owner == 0);
    let shot = shots
        .filter_map(|p| sim.projectile_def(p))
        .map(|shot| shot.hit.level)
        .next();
    let low = strike.or(shot) == Some(Level::Low);
    I(I::BLOCK | if low { I::DOWN } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use devilish_sim::{FighterDef, Phase, Rules};

    fn sim() -> Sim {
        let def = FighterDef::from_ron(include_str!("../../../assets/fighters/lucifer.ron"));
        let def = Arc::new(def.unwrap());
        let mut sim = Sim::new([def.clone(), def], Rules::default());
        while sim.state.phase != Phase::Fight {
            sim.step([I::NONE; 2]);
        }
        sim.state.fighters[0].x = -450;
        sim.state.fighters[1].x = 450;
        sim
    }

    fn play(stance: Stance, button: u16) -> (Training, Sim, bool) {
        let (mut training, mut sim) = (Training::default(), sim());
        let mut ai = Ai::new(50, 1);
        let drill = Drill {
            stance,
            ..Drill::default()
        };
        let mut blocked = false;
        for frame in 0..120 {
            let live = I(if frame < 3 { button } else { 0 });
            let inputs = training.inputs(&sim, &drill, live, &mut ai);
            let events = sim.step(inputs);
            blocked |= events.iter().any(|e| matches!(e, Event::Blocked { .. }));
            training.after_step(&mut sim, &drill, live, &events);
        }
        (training, sim, blocked)
    }

    #[test]
    fn advantage_is_measured_and_health_returns() {
        let (training, sim, blocked) = play(Stance::Stand, I::LP);
        assert!(!blocked);
        assert!(training.last_move.is_some());
        let expected = {
            let index = training.last_move.unwrap();
            let mv = &sim.defs[0].moves[index];
            let hit = &mv.hits[0];
            i32::from(hit.hit_stun) - (i32::from(mv.total) - i32::from(hit.from))
        };
        let measured = training.advantage.unwrap();
        assert!((measured - expected).abs() <= 1, "{measured} {expected}");
        assert_eq!(sim.state.fighters[1].health, sim.defs[1].health);
    }

    #[test]
    fn a_guarding_dummy_blocks_high_and_low() {
        assert!(play(Stance::Guard, I::LP).2);
        assert!(play(Stance::Guard, I::DOWN | I::LK).2);
    }

    #[test]
    fn a_recording_is_repeated() {
        let (mut training, sim) = (Training::default(), sim());
        let mut ai = Ai::new(50, 1);
        let drill = Drill::default();
        training.record();
        let tape = [I(I::DOWN), I(I::DOWN | I::LEFT), I(I::HP)];
        for live in tape {
            let inputs = training.inputs(&sim, &drill, live, &mut ai);
            assert_eq!(inputs, [I::NONE, live]);
        }
        training.record();
        training.play();
        for expected in tape.iter().chain(&tape) {
            let inputs = training.inputs(&sim, &drill, I::NONE, &mut ai);
            assert_eq!(inputs[1], *expected);
        }
    }
}
