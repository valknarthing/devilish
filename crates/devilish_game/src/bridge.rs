//! Runs the simulation and hands its results to the rest of the game.

use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Captured, Screenshot, save_to_disk};
use devilish_sim::data::{Dir, MAX_METER, Trigger};
use devilish_sim::rng::Rng;
use devilish_sim::{
    Event, FPS, FighterDef, InputFrame, MoveDef, Phase, Replay, Rules, Stance, World as Sim,
};

use crate::cli::Options;
use crate::input::Players;
use crate::loading::Ready;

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

impl Source {
    /// Player one follows a script, player two stands still.
    fn script(inputs: Vec<InputFrame>) -> Self {
        let pairs: Vec<_> = inputs
            .into_iter()
            .map(|p1| [p1, InputFrame::NONE])
            .collect();
        Self::Replay(pairs.into_iter())
    }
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
    /// Step at which this match began: shown moves skip the opening.
    first: u32,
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
                _ if options.judgment => {
                    let script = damnation_inputs(&defs[0])
                        .ok_or(format!("{} has no Damnation", defs[0].name))?;
                    let sim = Sim::judgment(defs, Rules::default(), 0);
                    return Ok(Self::new(sim, Source::script(script)));
                }
                _ if options.show.is_some() => {
                    let id = options.show.as_deref().unwrap_or_default();
                    let script = show_inputs(&defs[0], id)
                        .ok_or(format!("{} has no move {id}", defs[0].name))?;
                    // Projectiles need room to be seen, fixed ones a victim in the right place.
                    let mv = defs[0].moves.iter().find(|mv| mv.id == *id);
                    let gap = match mv.and_then(|mv| mv.projectile.as_ref()) {
                        Some(shot) if shot.speed == (0, 0) => shot.offset.0,
                        Some(_) => 2400,
                        None => 1100,
                    };
                    let mut sim = close_fight(defs);
                    sim.state.fighters[0].x = -gap / 2;
                    sim.state.fighters[1].x = gap / 2;
                    return Ok(Self::new(sim, Source::Replay(script.into_iter())));
                }
                Some(seed) => {
                    Source::Mash([seed, seed + 1].map(|s| (Rng::new(s), InputFrame::NONE)))
                }
                None => Source::Players,
            };
            (Sim::new(defs, Rules::default()), source)
        };
        Ok(Self::new(sim, source))
    }

    fn new(sim: Sim, source: Source) -> Self {
        Self {
            recording: Replay::new(&sim),
            previous: positions(&sim),
            first: sim.state.tick,
            sim,
            source,
        }
    }

    /// Starts over with the same fighters.
    fn restart(&mut self) {
        self.sim = Sim::new(self.sim.defs.clone(), self.sim.rules);
        self.previous = positions(&self.sim);
        self.recording = Replay::new(&self.sim);
        self.first = 0;
    }

    /// Steps since this match began.
    fn age(&self) -> u32 {
        self.sim.state.tick - self.first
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

fn direction(dir: Dir) -> u16 {
    match dir {
        Dir::Up => InputFrame::UP,
        Dir::Down => InputFrame::DOWN,
        Dir::Forward => InputFrame::RIGHT,
        Dir::Back => InputFrame::LEFT,
    }
}

/// Inputs of player one for a command, facing right.
fn command(trigger: &Trigger, held: u16) -> Vec<InputFrame> {
    let mut script = Vec::new();
    for &dir in &trigger.motion {
        let bits = direction(dir);
        script.extend([InputFrame::NONE, InputFrame(bits), InputFrame(bits)]);
    }
    let held = held | trigger.hold.map_or(0, direction);
    let button = 1 << (4 + trigger.button as u16);
    script.extend([InputFrame(held), InputFrame(held | button)]);
    script
}

/// Player one walks up to the beaten opponent and enters the first Damnation.
fn damnation_inputs(def: &FighterDef) -> Option<Vec<InputFrame>> {
    let scene = def.damnations.first()?;
    let start = 2200;
    let steps = (start - (scene.range.0 + scene.range.1) / 2) / def.walk_forward;
    let mut script = vec![InputFrame::NONE; 60];
    script.extend(vec![InputFrame(InputFrame::RIGHT); steps.max(0) as usize]);
    script.extend(command(&scene.trigger, 0));
    Some(script)
}

/// Inputs that perform the move `id` once, including the moves it follows.
fn move_inputs(def: &FighterDef, id: &str) -> Option<Vec<InputFrame>> {
    let mv = &def.moves[def.find(id)?];
    if let Some(before) = mv.follows.first() {
        let mut script = move_inputs(def, before)?;
        // Until the move may be cancelled, counting the freeze of its impact.
        let before = &def.moves[def.find(before)?];
        let wait = before.cancel?.0 + before.hits.first().map_or(0, |hit| hit.hit_stop.into());
        script.extend(vec![InputFrame::NONE; usize::from(wait)]);
        script.extend(command(mv.trigger.as_ref()?, 0));
        return Some(script);
    }
    let enhances = |base: &&MoveDef| base.enhanced.as_deref() == Some(id);
    if let Some(base) = def.moves.iter().find(enhances) {
        let mut script = move_inputs(def, &base.id)?;
        script.extend([InputFrame::NONE, InputFrame(InputFrame::BLOCK)]);
        return Some(script);
    }
    let mut script = Vec::new();
    if mv.stance == Stance::Air {
        script.push(InputFrame(InputFrame::UP));
        script.extend(vec![InputFrame::NONE; 14]);
    }
    let held = if mv.stance == Stance::Crouch {
        InputFrame::DOWN
    } else {
        0
    };
    script.extend(command(mv.trigger.as_ref()?, held));
    Some(script)
}

/// Inputs of both players that perform a move. A counter needs an opponent who strikes.
fn show_inputs(def: &FighterDef, id: &str) -> Option<Vec<[InputFrame; 2]>> {
    let answers = |mv: &&MoveDef| mv.counter.as_ref().is_some_and(|c| c.into == id);
    let stance = def.moves.iter().find(answers);
    let mut script = vec![InputFrame::NONE; 10];
    script.extend(move_inputs(def, stance.map_or(id, |mv| &mv.id))?);
    let mut pairs: Vec<_> = script
        .into_iter()
        .map(|p1| [p1, InputFrame::NONE])
        .collect();
    if stance.is_some() {
        pairs.push([InputFrame::NONE, InputFrame(InputFrame::LP)]);
    }
    // An air throw needs an opponent who jumps too.
    let air = |mv: &MoveDef| mv.throw.is_some_and(|throw| throw.air);
    if def.find(id).is_some_and(|i| air(&def.moves[i])) {
        for [p1, p2] in &mut pairs {
            p2.0 = p1.0 & InputFrame::UP;
        }
    }
    Some(pairs)
}

/// A fight that has begun, with both fighters close together and a full Sin meter.
fn close_fight(defs: [Arc<FighterDef>; 2]) -> Sim {
    let mut sim = Sim::new(defs, Rules::default());
    while sim.state.phase != Phase::Fight {
        sim.step([InputFrame::NONE; 2]);
    }
    for (fighter, x) in sim.state.fighters.iter_mut().zip([-550, 550]) {
        fighter.x = x;
        fighter.meter = MAX_METER;
    }
    sim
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
    ready: Res<Ready>,
    options: Res<Options>,
    mut players: ResMut<Players>,
    mut fight: ResMut<Match>,
    mut messages: MessageWriter<FightEvent>,
) {
    if pause.0 || !ready.0 {
        return;
    }
    // Screenshots skip ahead and only play the last second, so effects look natural.
    while options
        .screenshot_at
        .is_some_and(|tick| fight.age() + FPS < tick)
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
    ready: Res<Ready>,
    mut pause: ResMut<Pause>,
    mut taken: Local<bool>,
) {
    let Some(tick) = options.screenshot_at else {
        return;
    };
    if *taken || !ready.0 || fight.age() < tick {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every move of every fighter can be performed with the inputs made for it.
    #[test]
    fn every_move_can_be_shown() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fighters");
        for entry in std::fs::read_dir(folder).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            let def = Arc::new(FighterDef::from_ron(&text).unwrap());
            for (index, mv) in def.moves.iter().enumerate() {
                let mut sim = close_fight([def.clone(), def.clone()]);
                let mut script = show_inputs(&def, &mv.id).unwrap();
                script.extend([[InputFrame::NONE; 2]; 12]);
                let performed = script.into_iter().any(|inputs| {
                    sim.step(inputs);
                    sim.state.fighters[0].action == devilish_sim::Action::Attack(index)
                });
                assert!(performed, "{}: {}", def.name, mv.id);
            }
        }
    }
}
