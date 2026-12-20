//! Shared helpers.
#![allow(dead_code)]

use std::sync::Arc;

use devilish_sim::input::InputFrame as I;
use devilish_sim::rng::Rng;
use devilish_sim::{Event, FighterDef, Phase, Rules, World};

pub fn load(id: &str) -> Arc<FighterDef> {
    let path = format!(
        "{}/../../assets/fighters/{id}.ron",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Arc::new(FighterDef::from_ron(&text).unwrap_or_else(|e| panic!("{path}: {e}")))
}

pub fn match_of(a: &str, b: &str) -> World {
    World::new([load(a), load(b)], Rules::default())
}

/// A match in which the round has started and both fighters stand `gap` millimetres apart.
pub fn duel(a: &str, b: &str, gap: i32) -> World {
    let mut world = match_of(a, b);
    while world.state.phase != Phase::Fight {
        world.step([I::NONE; 2]);
    }
    world.state.fighters[0].x = -gap / 2;
    world.state.fighters[1].x = gap / 2;
    world
}

/// Plays a script for player one: each entry is held for the given number of frames.
pub fn play(world: &mut World, script: &[(u32, u16)], p2: u16) -> Vec<Event> {
    let mut events = Vec::new();
    for (frames, bits) in script {
        for _ in 0..*frames {
            events.extend(world.step([I(*bits), I(p2)]));
        }
    }
    events
}

/// Random but plausible button mashing: holds each random input for a few frames.
pub struct Masher {
    rng: Rng,
    input: I,
    left: u32,
}

impl Masher {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            input: I::NONE,
            left: 0,
        }
    }

    pub fn next(&mut self) -> I {
        if self.left == 0 {
            self.left = 1 + self.rng.below(9);
            let dirs = [
                0,
                I::LEFT,
                I::RIGHT,
                I::DOWN,
                I::UP,
                I::LEFT | I::DOWN,
                I::RIGHT | I::DOWN,
            ];
            let mut bits = dirs[self.rng.below(dirs.len() as u32) as usize];
            if self.rng.chance(60) {
                bits |= 1 << (4 + self.rng.below(6));
            }
            self.input = I(bits);
        }
        self.left -= 1;
        self.input
    }
}

/// The shortest input script that performs `trigger` for a fighter facing right.
pub fn script_for(mv: &devilish_sim::MoveDef) -> Option<Vec<u16>> {
    use devilish_sim::data::{Dir, Kind, Stance};
    let trigger = mv.trigger.as_ref()?;
    let bits = |dir| match dir {
        Dir::Up => I::UP,
        Dir::Down => I::DOWN,
        Dir::Forward => I::RIGHT,
        Dir::Back => I::LEFT,
    };
    let button = 1 << (4 + trigger.button as u16);
    let mut held = trigger.hold.map_or(0, bits);
    if mv.stance == Stance::Crouch && mv.kind == Kind::Normal {
        held |= I::DOWN;
    }
    let mut script = vec![0];
    script.extend(trigger.motion.iter().map(|dir| bits(*dir)));
    script.push(held | button);
    Some(script)
}
