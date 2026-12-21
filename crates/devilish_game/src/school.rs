//! First steps and combo trials: tasks for one player and a partner who helps.
//!
//! The rules stay as they are. This module only decides what the partner does, looks at the events
//! of every step, and refills health and meter between two attempts.

use std::collections::VecDeque;
use std::path::Path;

use bevy::prelude::Resource;
use devilish_sim::data::{MAX_METER, Trigger};
use devilish_sim::trials::{Trials, step_inputs};
use devilish_sim::{
    Action, Attempt, Button, Event, FighterDef, InputFrame as I, Performer, Phase, Trial,
    World as Sim,
};

use crate::flow::Mode;
use crate::training::guard;

/// Frames for which a success stays on the screen.
const JOY: u32 = 80;
/// Frames of rest after which a broken attempt starts over.
const REST: u32 = 40;
/// Distance of both fighters in lessons.
const GAP: i32 = 1800;
/// Who learns, and who helps.
pub const PUPIL: &str = "lucifer";
/// The partner in all lessons.
pub const PARTNER: &str = "reaper";

/// What the partner does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Partner {
    Stands,
    Guards,
    /// Walks up and performs these moves, with pauses before them, again and again.
    Attacks(i32, &'static [(u16, &'static str)]),
}

/// What has to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    /// Forward and back.
    Walk,
    /// Jump and crouch.
    UpAndDown,
    Dash,
    /// All four attacks have to hit.
    Attacks,
    Block,
    Throw,
    BreakThrow,
    /// This move has to start.
    Move(&'static str),
    /// These moves have to hit one after the other.
    Combo(&'static [&'static str]),
    Breaker,
    Damnation,
}

/// Something to press, for the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Press {
    Forward,
    Back,
    Up,
    Down,
    Button(Button),
    /// Command of this move of the pupil.
    Move(&'static str),
    /// Command of this Damnation.
    Damnation(&'static str),
}

/// One lesson.
pub struct Lesson {
    /// Heading.
    pub title: &'static str,
    /// Explanation.
    pub text: &'static str,
    /// What to press. The buttons of one line belong together.
    pub press: &'static [&'static [Press]],
    /// How often.
    pub times: u32,
    goal: Goal,
    partner: Partner,
}

use Press::{Back, Button as B, Down, Forward, Up};

/// All lessons in order.
pub const LESSONS: [Lesson; 14] = [
    Lesson {
        title: "Walking",
        text: "Walk towards your opponent and away again. You always face each other.",
        press: &[&[Forward], &[Back]],
        times: 1,
        goal: Goal::Walk,
        partner: Partner::Stands,
    },
    Lesson {
        title: "Up and down",
        text: "Jump, then crouch. High punches miss everyone who crouches.",
        press: &[&[Up], &[Down]],
        times: 1,
        goal: Goal::UpAndDown,
        partner: Partner::Stands,
    },
    Lesson {
        title: "Dash",
        text: "Tap forward twice, quickly. Tapping back twice takes you out of reach.",
        press: &[&[Forward, Forward]],
        times: 2,
        goal: Goal::Dash,
        partner: Partner::Stands,
    },
    Lesson {
        title: "Four attacks",
        text: "Hit once with each button. Light attacks are fast, heavy ones hurt.",
        press: &[
            &[B(Button::LP)],
            &[B(Button::HP)],
            &[B(Button::LK)],
            &[B(Button::HK)],
        ],
        times: 1,
        goal: Goal::Attacks,
        partner: Partner::Stands,
    },
    Lesson {
        title: "Block",
        text: "Hold Block when the attack comes. Standing, you stop everything except low attacks.",
        press: &[&[B(Button::Block)]],
        times: 2,
        goal: Goal::Block,
        partner: Partner::Attacks(1050, &[(0, "hp")]),
    },
    Lesson {
        title: "Block low",
        text: "This sweep goes for your feet. Crouch and block at the same time.",
        press: &[&[Down, B(Button::Block)]],
        times: 2,
        goal: Goal::Block,
        partner: Partner::Attacks(1100, &[(0, "sweep")]),
    },
    Lesson {
        title: "Throw",
        text: "Your opponent blocks everything. Step close and throw: no block stops that.",
        press: &[&[B(Button::Throw)]],
        times: 1,
        goal: Goal::Throw,
        partner: Partner::Guards,
    },
    Lesson {
        title: "Break a throw",
        text: "Now you are grabbed. Press Throw the moment you feel the grip.",
        press: &[&[B(Button::Throw)]],
        times: 1,
        goal: Goal::BreakThrow,
        partner: Partner::Attacks(750, &[(0, "throw")]),
    },
    Lesson {
        title: "Special moves",
        text: "Tap the directions one after another, then the button. The button Special does it for you.",
        press: &[&[Press::Move("morningstar")]],
        times: 2,
        goal: Goal::Move("morningstar"),
        partner: Partner::Stands,
    },
    Lesson {
        title: "Enhanced",
        text: "Press Block right after the command. That costs one seal of Sin and makes the move stronger.",
        press: &[&[Press::Move("morningstar")], &[B(Button::Block)]],
        times: 1,
        goal: Goal::Move("morningstar_ex"),
        partner: Partner::Stands,
    },
    Lesson {
        title: "A combo",
        text: "Press the next button while the attack before it hits. Step close first.",
        press: &[&[B(Button::LP)], &[B(Button::LP)], &[B(Button::HP)]],
        times: 1,
        goal: Goal::Combo(&["lp", "lp2", "lp3"]),
        partner: Partner::Stands,
    },
    Lesson {
        title: "Breaker",
        text: "Escape while you are being hit: hold forward and press Block. It costs two seals.",
        press: &[&[Forward, B(Button::Block)]],
        times: 1,
        goal: Goal::Breaker,
        partner: Partner::Attacks(1000, &[(0, "lp"), (11, "lp2"), (4, "soul_hook")]),
    },
    Lesson {
        title: "Infernal Wrath",
        text: "Three full seals are worth your strongest attack.",
        press: &[&[Press::Move("wrath")]],
        times: 1,
        goal: Goal::Move("wrath"),
        partner: Partner::Stands,
    },
    Lesson {
        title: "Judgment",
        text: "Your opponent is beaten and sways. Step close and end it before they fall.",
        press: &[&[Press::Damnation("bow")]],
        times: 1,
        goal: Goal::Damnation,
        partner: Partner::Stands,
    },
];

impl Lesson {
    fn judged(&self) -> bool {
        self.goal == Goal::Damnation
    }
}

/// The command of a move or Damnation.
pub fn command_of<'a>(def: &'a FighterDef, press: &Press) -> Option<&'a Trigger> {
    match press {
        Press::Move(id) => def.moves[def.find(id)?].trigger.as_ref(),
        Press::Damnation(id) => {
            let scene = def.damnations.iter().find(|scene| scene.id == *id);
            scene.map(|scene| &scene.trigger)
        }
        _ => None,
    }
}

/// How the fight has to be set up for a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Both fighters stand this far apart.
    Gap(i32),
    /// The partner is beaten and awaits judgment.
    Judgment,
}

/// The current task and how far it is done.
#[derive(Resource, Default)]
pub struct School {
    /// All combos.
    pub trials: Trials,
    /// What the trial of the moment has achieved.
    pub attempt: Attempt,
    /// How often the lesson was done right.
    pub count: u32,
    /// Parts of the lesson that are done, one bit each.
    pub parts: u32,
    /// The game performs the combo.
    pub show: Option<Performer>,
    /// Frames since the task was finished.
    joy: Option<u32>,
    /// The success was not heard yet.
    news: bool,
    /// Something was tried since the last start.
    tried: bool,
    /// Frames in which nothing happened.
    rest: u32,
    /// Inputs of the partner.
    queue: VecDeque<I>,
}

impl School {
    /// Reads the combos.
    pub fn load(assets: &Path) -> Result<Self, String> {
        let path = assets.join("trials.ron");
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let trials = ron::from_str(&text).map_err(|error| format!("trials.ron: {error}"))?;
        Ok(Self {
            trials,
            ..Self::default()
        })
    }

    /// A combo of a fighter.
    pub fn trial(&self, fighter: &str, task: usize) -> Option<&Trial> {
        self.trials.get(fighter)?.get(task)
    }

    /// The set-up of a task.
    pub fn stage(&self, mode: Mode, fighter: &str, task: usize) -> Stage {
        match mode {
            Mode::Trials => Stage::Gap(self.trial(fighter, task).map_or(GAP, |trial| trial.gap)),
            _ if LESSONS.get(task).is_some_and(Lesson::judged) => Stage::Judgment,
            _ => Stage::Gap(GAP),
        }
    }

    /// Forgets everything about the last task.
    pub fn begin(&mut self) {
        *self = Self {
            trials: std::mem::take(&mut self.trials),
            ..Self::default()
        };
    }

    /// Starts over within the task: what was counted stays.
    fn again(&mut self) {
        self.attempt = Attempt::default();
        self.show = None;
        self.tried = false;
        self.rest = 0;
        self.queue.clear();
    }

    /// The task is done.
    pub fn finish(&mut self) {
        self.joy = Some(0);
        self.news = true;
    }

    /// True once when a task has just been finished.
    pub fn news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }

    /// True while a success is shown.
    pub fn cheering(&self) -> bool {
        self.joy.is_some()
    }

    /// True once after the success was shown long enough.
    pub fn passed(&mut self) -> bool {
        let over = self.joy.is_some_and(|age| age >= JOY);
        if over {
            self.joy = None;
        }
        over
    }

    /// Inputs of both for the next step. `live` is what the player holds.
    pub fn inputs(&mut self, sim: &Sim, mode: Mode, task: usize, live: I) -> [I; 2] {
        if mode == Mode::Trials {
            let trial = self
                .trials
                .get(&sim.defs[0].id)
                .and_then(|all| all.get(task));
            if let (Some(performer), Some(trial)) = (&mut self.show, trial) {
                // Whoever presses something wants to do it alone.
                if live.0 & !0xf == 0 {
                    return [performer.next(sim, trial).unwrap_or(I::NONE), I::NONE];
                }
                self.show = None;
            }
            return [live, I::NONE];
        }
        let partner = LESSONS.get(task).map_or(Partner::Stands, |l| l.partner);
        let other = match partner {
            _ if self.cheering() => I::NONE,
            Partner::Stands => I::NONE,
            Partner::Guards => guard(sim),
            Partner::Attacks(reach, moves) => self.attack(sim, reach, moves),
        };
        [live, other]
    }

    /// Walks into reach, waits a moment and attacks.
    fn attack(&mut self, sim: &Sim, reach: i32, moves: &[(u16, &str)]) -> I {
        let [pupil, partner] = &sim.state.fighters;
        if partner.stunned() {
            self.queue.clear();
        }
        if let Some(input) = self.queue.pop_front() {
            return input;
        }
        if !partner.neutral() || !pupil.neutral() && !pupil.airborne() {
            return I::NONE;
        }
        let right = partner.facing > 0;
        let turned = |input: I| if right { input } else { input.mirrored() };
        if (pupil.x - partner.x).abs() > reach {
            return turned(I(I::RIGHT));
        }
        // Time to get ready.
        self.queue.extend([I::NONE; 45]);
        for (wait, id) in moves {
            self.queue.extend(vec![I::NONE; usize::from(*wait)]);
            let inputs = step_inputs(&sim.defs[1], id).unwrap_or_default();
            self.queue.extend(inputs.into_iter().map(turned));
        }
        I::NONE
    }

    /// Looks at the step that just happened. `Some` if the fight has to be set up again.
    pub fn after_step(
        &mut self,
        sim: &mut Sim,
        mode: Mode,
        task: usize,
        live: I,
        events: &[Event],
    ) -> Option<Stage> {
        let fighter = sim.defs[0].id.clone();
        if let Some(age) = &mut self.joy {
            // The scene of a Damnation is shown to its end.
            let scene = matches!(sim.state.fighters[0].action, Action::Damning(_))
                || sim.state.hit_stop > 0;
            *age += u32::from(!scene);
            return None;
        }
        let done = match mode {
            Mode::Trials => {
                let trial = self.trials.get(&fighter)?.get(task)?;
                let done = self.attempt.observe(&sim.defs[0], trial, events);
                done && self.show.is_none()
            }
            _ => LESSONS.get(task).is_some_and(|lesson| {
                self.count += u32::from(self.achieved(sim, lesson.goal, events));
                self.count >= lesson.times
            }),
        };
        if done {
            self.finish();
            return None;
        }
        self.tried |= events.iter().any(|event| {
            matches!(
                event,
                Event::Hit { .. } | Event::ThrowTech | Event::Breaker { .. }
            )
        });
        self.refresh(sim);
        let stage = self.stage(mode, &fighter, task);
        if stage == Stage::Judgment {
            // Too late or too hard: the partner gets up for another try.
            let over = matches!(sim.state.phase, Phase::MatchOver(_));
            if over && sim.state.phase_frame > REST {
                self.again();
                return Some(stage);
            }
            return None;
        }
        let calm = sim.state.fighters.iter().all(|f| f.neutral()) && self.queue.is_empty();
        self.rest = if calm && self.tried && live == I::NONE {
            self.rest + 1
        } else {
            0
        };
        let far = sim.state.fighters.iter().any(|f| f.x.abs() > 3200);
        let trying = mode == Mode::Trials || far;
        if self.rest > REST && trying {
            self.again();
            return Some(stage);
        }
        None
    }

    /// Health and meter return between two attempts.
    fn refresh(&self, sim: &mut Sim) {
        if !sim.state.fighters.iter().all(|f| f.neutral()) {
            return;
        }
        for who in 0..2 {
            sim.state.fighters[who].health = sim.defs[who].health;
            sim.state.fighters[who].meter = MAX_METER;
        }
    }

    /// True if the goal was reached once more in this step.
    fn achieved(&mut self, sim: &Sim, goal: Goal, events: &[Event]) -> bool {
        let def = &sim.defs[0];
        let pupil = &sim.state.fighters[0];
        let begun = |id: &str| {
            events.iter().any(|event| {
                matches!(event, Event::MoveStart { who: 0, index } | Event::Enhanced { who: 0, index }
                    if def.moves[*index].id == id)
            })
        };
        // Collects parts, and is reached when there are `all` of them.
        let mut collect = |bits: u32, all: u32| {
            let before = self.parts;
            self.parts |= bits;
            self.parts == all && before != all
        };
        match goal {
            Goal::Walk => {
                let ahead = pupil.action == Action::Walk(1);
                let away = pupil.action == Action::Walk(-1);
                collect(u32::from(ahead) | u32::from(away) << 1, 3)
            }
            Goal::UpAndDown => {
                let jumped = events.iter().any(|e| matches!(e, Event::Jump { who: 0 }));
                let low = pupil.action == Action::Crouch;
                collect(u32::from(jumped) | u32::from(low) << 1, 3)
            }
            Goal::Dash => {
                let dashing = matches!(pupil.action, Action::Dash(_));
                let new = dashing && self.parts == 0;
                self.parts = dashing.into();
                new
            }
            Goal::Attacks => {
                let mut bits = 0;
                for event in events {
                    if let Event::Hit {
                        attacker: 0, index, ..
                    } = event
                        && let Some(trigger) = &def.moves[*index].trigger
                    {
                        bits |= 1 << trigger.button as u32;
                    }
                }
                collect(bits & 0xf, 0xf)
            }
            Goal::Block => events
                .iter()
                .any(|e| matches!(e, Event::Blocked { attacker: 1, .. })),
            Goal::Throw => events
                .iter()
                .any(|e| matches!(e, Event::ThrowStart { attacker: 0 })),
            Goal::BreakThrow => events.contains(&Event::ThrowTech),
            Goal::Move(id) => begun(id),
            Goal::Combo(ids) => {
                let steps = ids.iter().map(|id| (0, (*id).to_string())).collect();
                let trial = Trial { gap: GAP, steps };
                let done = self.attempt.observe(def, &trial, events);
                self.parts = (1 << self.attempt.done) - 1;
                done
            }
            Goal::Breaker => events.contains(&Event::Breaker { who: 0 }),
            Goal::Damnation => events
                .iter()
                .any(|e| matches!(e, Event::DamnationStart { winner: 0, .. })),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use devilish_sim::Rules;
    use devilish_sim::trials::{command, ring};

    use super::*;

    fn assets() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    fn start(stage: Stage) -> Sim {
        let load = |id: &str| {
            let text = std::fs::read_to_string(assets().join(format!("fighters/{id}.ron")));
            Arc::new(FighterDef::from_ron(&text.unwrap()).unwrap())
        };
        let defs = [load(PUPIL), load(PARTNER)];
        let rules = Rules {
            round_seconds: 0,
            ..Rules::default()
        };
        match stage {
            Stage::Gap(gap) => ring(defs, rules, gap),
            Stage::Judgment => Sim::judgment(defs, rules, 0),
        }
    }

    /// Plays a lesson with inputs chosen by `play`. Returns the frames it took.
    fn learn(title: &str, mut play: impl FnMut(&Sim, u32) -> Vec<I>) -> Option<u32> {
        let task = LESSONS.iter().position(|l| l.title == title).unwrap();
        let mut school = School::load(&assets()).unwrap();
        let mut sim = start(school.stage(Mode::Lessons, PUPIL, task));
        let mut queue = VecDeque::new();
        for frame in 0..1500 {
            if queue.is_empty() {
                queue.extend(play(&sim, frame));
            }
            let live = queue.pop_front().unwrap_or(I::NONE);
            let inputs = school.inputs(&sim, Mode::Lessons, task, live);
            let events = sim.step(inputs);
            let next = school.after_step(&mut sim, Mode::Lessons, task, live, &events);
            if let Some(stage) = next {
                sim = start(stage);
                queue.clear();
            }
            if school.cheering() {
                // It also has to go on afterwards.
                let over = (0..900).any(|_| {
                    let inputs = school.inputs(&sim, Mode::Lessons, task, I::NONE);
                    let events = sim.step(inputs);
                    school.after_step(&mut sim, Mode::Lessons, task, I::NONE, &events);
                    school.passed()
                });
                return over.then_some(frame);
            }
        }
        None
    }

    /// Walks up to the opponent, then performs the inputs.
    fn close(sim: &Sim, reach: i32, inputs: Vec<I>) -> Vec<I> {
        let [a, b] = &sim.state.fighters;
        if (a.x - b.x).abs() > reach {
            vec![I(if a.facing > 0 { I::RIGHT } else { I::LEFT })]
        } else if a.facing > 0 {
            inputs
        } else {
            inputs.into_iter().map(I::mirrored).collect()
        }
    }

    #[test]
    fn every_lesson_can_be_done() {
        let tap = |bits: u16| vec![I::NONE, I(bits), I(bits), I::NONE];
        let special = |id: &'static str, more: Vec<I>| {
            move |sim: &Sim, _: u32| {
                let trigger = command_of(&sim.defs[0], &Press::Move(id)).unwrap();
                let mut inputs = command(trigger, 0);
                inputs.extend(more.clone());
                inputs.extend([I::NONE; 70]);
                close(sim, 1100, inputs)
            }
        };
        let done = [
            learn("Walking", |_, f| {
                vec![I(if f < 20 { I::RIGHT } else { I::LEFT })]
            }),
            learn("Up and down", |_, f| {
                vec![I(if f < 9 { I::UP } else { I::DOWN })]
            }),
            learn("Dash", |_, _| {
                [tap(I::RIGHT), tap(I::RIGHT), vec![I::NONE; 40]].concat()
            }),
            learn("Four attacks", |sim, f| {
                let button = [I::LP, I::HP, I::LK, I::HK][f as usize / 60 % 4];
                close(sim, 900, [tap(button), vec![I::NONE; 56]].concat())
            }),
            learn("Block", |_, _| vec![I(I::BLOCK)]),
            learn("Block low", |_, _| vec![I(I::BLOCK | I::DOWN)]),
            learn("Throw", |sim, _| {
                close(sim, 700, [tap(I::THROW), vec![I::NONE; 50]].concat())
            }),
            learn("Break a throw", |sim, _| {
                let held = sim.state.fighters[0].action == Action::Held;
                tap(if held { I::THROW } else { 0 })
            }),
            learn("Special moves", special("morningstar", vec![])),
            learn(
                "Enhanced",
                special("morningstar", vec![I::NONE, I(I::BLOCK)]),
            ),
            learn("A combo", |sim, _| {
                let inputs = [
                    tap(I::LP),
                    vec![I::NONE; 9],
                    tap(I::LP),
                    vec![I::NONE; 4],
                    tap(I::HP),
                    vec![I::NONE; 70],
                ];
                close(sim, 900, inputs.concat())
            }),
            learn("Breaker", |sim, _| {
                let hit = sim.state.fighters[0].stunned();
                let forward = if sim.state.fighters[0].facing > 0 {
                    I::RIGHT
                } else {
                    I::LEFT
                };
                tap(if hit { forward | I::BLOCK } else { 0 })
            }),
            learn("Infernal Wrath", special("wrath", vec![])),
            learn("Judgment", |sim, _| {
                let trigger = command_of(&sim.defs[0], &Press::Damnation("bow")).unwrap();
                close(sim, 1000, command(trigger, 0))
            }),
        ];
        let missing: Vec<_> = done
            .iter()
            .zip(&LESSONS)
            .filter(|(done, _)| done.is_none())
            .map(|(_, lesson)| lesson.title)
            .collect();
        assert!(missing.is_empty(), "{missing:?} {done:?}");
    }

    #[test]
    fn doing_nothing_teaches_nothing() {
        for lesson in &LESSONS {
            assert_eq!(
                learn(lesson.title, |_, _| vec![I::NONE]),
                None,
                "{}",
                lesson.title
            );
        }
    }

    #[test]
    fn a_shown_combo_does_not_count() {
        let mut school = School::load(&assets()).unwrap();
        let mut sim = start(school.stage(Mode::Trials, PUPIL, 0));
        school.show = Some(Performer::default());
        for _ in 0..90 {
            let inputs = school.inputs(&sim, Mode::Trials, 0, I::NONE);
            let events = sim.step(inputs);
            school.after_step(&mut sim, Mode::Trials, 0, I::NONE, &events);
        }
        assert_eq!(school.attempt.done, 2);
        assert!(!school.cheering());
        // Then the start again, and the player's turn.
        let next = (0..200).find_map(|_| {
            let inputs = school.inputs(&sim, Mode::Trials, 0, I::NONE);
            let events = sim.step(inputs);
            school.after_step(&mut sim, Mode::Trials, 0, I::NONE, &events)
        });
        assert_eq!(next, Some(Stage::Gap(1000)));
        assert!(school.show.is_none());
    }
}
