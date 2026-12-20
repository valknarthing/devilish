//! Runs the simulation and hands its results to the rest of the game.

use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Captured, Screenshot, save_to_disk};
use devilish_sim::rng::Rng;
use devilish_sim::{Event, FPS, FighterDef, InputFrame, Phase, Replay, Rules, World as Sim};

use crate::cli::Options;
use crate::input::Players;

/// Millimetres per metre.
const MM: f32 = 1000.0;

/// Simulation position to scene position.
pub fn to_scene(x: i32, y: i32) -> Vec3 {
    Vec3::new(x as f32 / MM, y as f32 / MM, 0.0)
}

/// The simulation is frozen.
#[derive(Resource, Default)]
pub struct Pause(pub bool);

/// An event of the simulation, forwarded to effects and sounds.
#[derive(Message, Clone, Copy, Debug)]
pub struct FightEvent(pub Event);

/// Where the inputs come from.
enum Source {
    Players,
    Mash([(Rng, InputFrame); 2]),
    Replay(std::vec::IntoIter<[InputFrame; 2]>),
}

/// The running match.
#[derive(Resource)]
pub struct Match {
    /// The simulation.
    pub sim: Sim,
    /// Positions before the latest step, for smooth motion between steps.
    pub previous: [(i32, i32); 2],
    source: Source,
    recording: Replay,
}

impl Match {
    /// Loads fighters and prepares the match described by the command line.
    pub fn start(options: &Options, assets: &Path) -> Result<Self, String> {
        let load = |id: &String| {
            let path = assets.join("fighters").join(format!("{id}.ron"));
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let def = FighterDef::from_ron(&text)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            Ok::<_, String>(Arc::new(def))
        };
        let (sim, source) = if let Some(path) = &options.replay {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let replay: Replay =
                ron::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
            let defs = [load(&replay.fighters[0])?, load(&replay.fighters[1])?];
            let sim = replay.world(defs).map_err(|error| error.to_string())?;
            (
                sim,
                Source::Replay(replay.frames().collect::<Vec<_>>().into_iter()),
            )
        } else {
            let defs = [load(&options.fighters[0])?, load(&options.fighters[1])?];
            let source = match options.mash {
                Some(seed) => {
                    Source::Mash([seed, seed + 1].map(|s| (Rng::new(s), InputFrame::NONE)))
                }
                None => Source::Players,
            };
            (Sim::new(defs, Rules::default()), source)
        };
        let previous = positions(&sim);
        Ok(Self {
            recording: Replay::new(&sim),
            sim,
            previous,
            source,
        })
    }

    /// Starts over with the same fighters.
    fn restart(&mut self) {
        self.sim = Sim::new(self.sim.defs.clone(), self.sim.rules);
        self.previous = positions(&self.sim);
        self.recording = Replay::new(&self.sim);
    }

    /// Inputs for the next step from the source of this match.
    fn next_inputs(&mut self, live: [InputFrame; 2]) -> [InputFrame; 2] {
        match &mut self.source {
            Source::Players => live,
            Source::Mash(mashers) => mashers.each_mut().map(|(rng, input)| {
                if rng.chance(20) {
                    let direction = 1 << rng.below(4);
                    let button = if rng.chance(60) {
                        1 << (4 + rng.below(6))
                    } else {
                        0
                    };
                    *input = InputFrame(direction | button);
                }
                *input
            }),
            // After the last recorded input both fighters stand still.
            Source::Replay(frames) => frames.next().unwrap_or_default(),
        }
    }

    /// Scene position of a fighter, `blend` of the way from the previous to the current step.
    pub fn position(&self, who: usize, blend: f32) -> Vec3 {
        let (x, y) = self.previous[who];
        let now = &self.sim.state.fighters[who];
        to_scene(x, y).lerp(to_scene(now.x, now.y), blend)
    }
}

fn positions(sim: &Sim) -> [(i32, i32); 2] {
    sim.state.fighters.each_ref().map(|f| (f.x, f.y))
}

/// Steps the simulation 60 times per second.
pub fn plugin(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_hz(f64::from(FPS)))
        .init_resource::<Pause>()
        .add_message::<FightEvent>()
        .add_systems(Update, controls)
        .add_systems(FixedUpdate, step)
        .add_systems(Last, (save_recording, screenshot));
}

fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut pause: ResMut<Pause>,
    mut fight: ResMut<Match>,
) {
    let start = pads
        .iter()
        .any(|pad| pad.just_pressed(GamepadButton::Start));
    let over = matches!(fight.sim.state.phase, Phase::MatchOver(_));
    if over && (start || keys.just_pressed(KeyCode::Enter)) {
        if matches!(fight.source, Source::Players) {
            fight.restart();
        }
    } else if start || keys.just_pressed(KeyCode::Escape) {
        pause.0 = !pause.0;
    }
    // Single step for inspecting frames.
    if pause.0 && keys.just_pressed(KeyCode::F3) {
        advance(&mut fight, [InputFrame::NONE; 2]);
    }
}

fn step(
    pause: Res<Pause>,
    options: Res<Options>,
    mut players: ResMut<Players>,
    mut fight: ResMut<Match>,
    mut messages: MessageWriter<FightEvent>,
) {
    if pause.0 {
        return;
    }
    // Screenshots skip ahead and only play the last second, so effects look natural.
    while options
        .screenshot_at
        .is_some_and(|tick| fight.sim.state.tick + FPS < tick)
    {
        let inputs = fight.next_inputs([InputFrame::NONE; 2]);
        advance(&mut fight, inputs);
    }
    let inputs = fight.next_inputs(players.take());
    for event in advance(&mut fight, inputs) {
        messages.write(FightEvent(event));
    }
}

fn advance(fight: &mut Match, inputs: [InputFrame; 2]) -> Vec<Event> {
    fight.previous = positions(&fight.sim);
    fight.recording.push(inputs);
    fight.sim.step(inputs)
}

/// Writes the replay when the program ends.
fn save_recording(
    mut exits: MessageReader<AppExit>,
    options: Res<Options>,
    mut fight: ResMut<Match>,
) {
    let (Some(path), Some(_)) = (&options.record, exits.read().next()) else {
        return;
    };
    fight.recording.final_hash = fight.sim.state_hash();
    let saved = ron::to_string(&fight.recording)
        .map_err(|error| error.to_string())
        .and_then(|text| std::fs::write(path, text).map_err(|error| error.to_string()));
    match saved {
        Ok(()) => info!("replay saved to {}", path.display()),
        Err(error) => error!("cannot save the replay: {error}"),
    }
}

/// Takes the picture requested with `--screenshot-at` and quits once it is written.
fn screenshot(
    mut commands: Commands,
    options: Res<Options>,
    fight: Res<Match>,
    mut pause: ResMut<Pause>,
    mut taken: Local<bool>,
) {
    let Some(tick) = options.screenshot_at else {
        return;
    };
    if *taken || fight.sim.state.tick < tick {
        return;
    }
    *taken = true;
    pause.0 = true;
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(options.screenshot.clone()))
        .observe(
            |_: On<Remove<Captured>>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            },
        );
}
