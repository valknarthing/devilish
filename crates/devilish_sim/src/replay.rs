//! Recorded matches: the inputs of both players, nothing else.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::data::FighterDef;
use crate::hash::stable_hash;
use crate::input::InputFrame;
use crate::world::{Rules, World};

/// Increased whenever the simulation changes in a way that breaks old recordings.
pub const VERSION: u32 = 1;

/// A recorded match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    /// Simulation version.
    pub version: u32,
    /// Fighter IDs.
    pub fighters: [String; 2],
    /// Fingerprint of both definitions, so rebalanced fighters are noticed.
    pub data_hash: u64,
    /// Match settings.
    pub rules: Rules,
    /// Run-length encoded inputs: frames, player one, player two.
    pub inputs: Vec<(u32, InputFrame, InputFrame)>,
    /// State hash after the last input.
    pub final_hash: u64,
}

/// Why a replay cannot be trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// Recorded with another simulation version.
    Version,
    /// The fighters were changed since.
    Data,
    /// The result differs from the recording.
    Desync,
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Version => "the replay comes from another game version",
            Self::Data => "the fighters were changed since this replay was recorded",
            Self::Desync => "the replay does not reproduce the recorded result",
        })
    }
}
impl std::error::Error for ReplayError {}

fn data_hash(defs: &[Arc<FighterDef>; 2]) -> u64 {
    stable_hash(&(&*defs[0], &*defs[1]))
}

impl Replay {
    /// Starts recording the match in `world`, which must not have been stepped yet.
    pub fn new(world: &World) -> Self {
        Self {
            version: VERSION,
            fighters: [world.defs[0].id.clone(), world.defs[1].id.clone()],
            data_hash: data_hash(&world.defs),
            rules: world.rules,
            inputs: Vec::new(),
            final_hash: 0,
        }
    }

    /// Adds one frame.
    pub fn push(&mut self, inputs: [InputFrame; 2]) {
        match self.inputs.last_mut() {
            Some((count, a, b)) if [*a, *b] == inputs => *count += 1,
            _ => self.inputs.push((1, inputs[0], inputs[1])),
        }
    }

    /// All inputs, frame by frame.
    pub fn frames(&self) -> impl Iterator<Item = [InputFrame; 2]> + '_ {
        self.inputs
            .iter()
            .flat_map(|(count, a, b)| (0..*count).map(move |_| [*a, *b]))
    }

    /// Creates the world this replay starts from.
    pub fn world(&self, defs: [Arc<FighterDef>; 2]) -> Result<World, ReplayError> {
        if self.version != VERSION {
            return Err(ReplayError::Version);
        }
        if self.data_hash != data_hash(&defs) {
            return Err(ReplayError::Data);
        }
        Ok(World::new(defs, self.rules))
    }

    /// Plays the recording without graphics and checks the result.
    pub fn verify(&self, defs: [Arc<FighterDef>; 2]) -> Result<World, ReplayError> {
        let mut world = self.world(defs)?;
        for inputs in self.frames() {
            world.step(inputs);
        }
        if world.state_hash() == self.final_hash {
            Ok(world)
        } else {
            Err(ReplayError::Desync)
        }
    }
}
