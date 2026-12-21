//! The fight simulation of Devilish.
//!
//! This crate decides everything that matters in a match: movement, hits, blocks, throws, meter,
//! rounds. It knows nothing about Bevy, files, sound or time of day.
//!
//! # Rules of this crate
//!
//! * **Fixed step.** [`World::step`] advances exactly one frame, 1/60 s.
//! * **Integers only.** Distances are millimetres, speeds millimetres per frame. No floats, so
//!   every platform computes the same result.
//! * **Inputs are the only way in.** Players, AI and replays all provide an [`InputFrame`].
//! * **Events are the only way out** besides reading [`State`]: sounds, particles and camera
//!   shake react to the [`Event`]s returned by each step.
//! * **Fair by construction.** Both fighters are evaluated against the same snapshot, so player
//!   one has no hidden advantage. A test mirrors whole matches to prove it.
#![deny(clippy::float_arithmetic)]

pub mod ai;
pub mod campaign;
pub mod collision;
pub mod command;
pub mod data;
pub mod fighter;
pub mod hash;
pub mod input;
pub mod replay;
pub mod rng;
pub mod score;
pub mod trials;
pub mod world;

pub use ai::Ai;
pub use campaign::{Ladder, Level as Difficulty, Progress, ROSTER, Record};
pub use collision::Rect;
pub use data::{DamnationDef, FighterDef, HitDef, Level, MoveDef, STAGE_KILL, Stance};
pub use fighter::{Action, Fighter};
pub use input::{Button, InputFrame};
pub use replay::Replay;
pub use score::Tally;
pub use trials::{Attempt, Performer, Trial};
pub use world::{Event, Phase, Projectile, Rules, State, World};

/// Simulation frames per second.
pub const FPS: u32 = 60;
