//! Runs the simulation and hands its results to the rest of the game.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Captured, Screenshot, save_to_disk};
use devilish_sim::data::Kind;
use devilish_sim::rng::Rng;
use devilish_sim::trials::{Performer, Trial, Trials, command, ring};
use devilish_sim::world::Projectile;
use devilish_sim::{
    Action, Ai, Event, FPS, FighterDef, InputFrame, MoveDef, Phase, Replay, Rules, Stance, Tally,
    World as Sim,
};

use crate::arena::home;
use crate::cli::Options;
use crate::flow::{Drill, Flow, Mode, Screen, Setup, Side};
use crate::input::Players;
use crate::loading::Ready;
use crate::model::{Body, Looks};
use crate::quit::Leave;
use crate::school::{School, Stage as Task};
use crate::training::{Tape, Training};

/// Millimetres per metre.
const MM: f32 = 1000.0;

/// Simulation position to scene position.
pub fn to_scene(x: i32, y: i32) -> Vec3 {
    Vec3::new(x as f32 / MM, y as f32 / MM, 0.0)
}

/// The simulation is frozen.
#[derive(Resource, Default, PartialEq, Eq)]
pub struct Pause(pub bool);

/// Folder with all assets.
#[derive(Resource, Clone)]
pub struct AssetFolder(pub std::path::PathBuf);

/// A match that replaces the current one at the beginning of the next frame.
#[derive(Resource, Default)]
pub struct Upcoming(pub Option<Match>);

/// Short-lived parts of a match, removed together with it.
#[derive(Component)]
pub struct Fleeting;

/// An event of the simulation, forwarded to effects and sounds.
#[derive(Message, Clone, Copy, Debug)]
pub struct FightEvent(pub Event);

/// Where the inputs come from.
enum Source {
    /// Both sides, and the computer players behind them.
    Sides([Side; 2], Box<[Ai; 2]>),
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
    previous: [(i32, i32); 2],
    /// State of the match before the latest step, for the same reason.
    before: Before,
    source: Source,
    recording: Replay,
    /// ID of the arena.
    pub arena: String,
    /// Points of player one.
    pub tally: Tally,
    /// Step at which this match began: shown moves skip the opening.
    first: u32,
    /// Commands the game types for players who pressed the button for specials.
    typing: [VecDeque<InputFrame>; 2],
}

/// What has to be known of a step to draw pictures between it and the next one.
#[derive(Clone, Default)]
struct Before {
    actions: [Option<(Action, u16, i32)>; 2],
    phase: Option<(Phase, u32)>,
    shots: Vec<Projectile>,
}

impl Before {
    fn new(sim: &Sim) -> Self {
        let state = &sim.state;
        Self {
            actions: state
                .fighters
                .each_ref()
                .map(|f| Some((f.action, f.frame, f.vy))),
            phase: Some((state.phase, state.phase_frame)),
            shots: state.projectiles.clone(),
        }
    }
}

/// A fighter between two steps.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Frame of the action.
    pub frame: f32,
    /// Frame of the phase of the match.
    pub phase_frame: f32,
    /// Position along the arena.
    pub x: f32,
    /// Height.
    pub y: f32,
    /// Upward speed.
    pub vy: f32,
}

/// Reads a fighter file.
fn load(assets: &Path, id: &str) -> Result<Arc<FighterDef>, String> {
    let path = assets.join("fighters").join(format!("{id}.ron"));
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let def =
        FighterDef::from_ron(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Arc::new(def))
}

impl Source {
    fn sides(sides: [Side; 2], seed: u64) -> Self {
        let [first, second] = two_seeds(seed);
        let skill = |side| match side {
            Side::Computer(skill) => skill,
            Side::Player | Side::Dummy => 60,
        };
        let [a, b] = sides.map(skill);
        Self::Sides(sides, Box::new([Ai::new(a, first), Ai::new(b, second)]))
    }
}

impl Match {
    /// Prepares a match chosen in the menus.
    pub fn prepare(setup: &Setup, assets: &Path) -> Result<Self, String> {
        let [a, b] = &setup.fighters;
        let defs = [load(assets, a)?, load(assets, b)?];
        let source = Source::sides(setup.sides, setup.rules.seed);
        Ok(Self {
            arena: setup.arena.clone(),
            ..Self::new(Sim::new(defs, setup.rules), source)
        })
    }

    /// The scene behind the menus: two fighters who face each other and wait.
    pub fn backdrop(assets: &Path) -> Result<Self, String> {
        let rules = Rules {
            round_seconds: 0,
            ..Rules::default()
        };
        let defs = [load(assets, "lucifer")?, load(assets, "devil")?];
        let sim = ring(defs, rules, 2300);
        Ok(Self::new(sim, Source::Replay(Vec::new().into_iter())))
    }

    /// Loads fighters and prepares the match described by the command line.
    pub fn start(options: &Options, assets: &Path) -> Result<Self, String> {
        let mut fight = Self::described(options, assets)?;
        if let Some(arena) = &options.arena {
            fight.arena.clone_from(arena);
        }
        Ok(fight)
    }

    fn described(options: &Options, assets: &Path) -> Result<Self, String> {
        let (sim, source) = if let Some(path) = &options.replay {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let replay: Replay =
                ron::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
            let [a, b] = &replay.fighters;
            let defs = [load(assets, a)?, load(assets, b)?];
            let sim = replay.world(defs).map_err(|error| error.to_string())?;
            (
                sim,
                Source::Replay(replay.frames().collect::<Vec<_>>().into_iter()),
            )
        } else {
            let [a, b] = &options.fighters;
            let defs = [load(assets, a)?, load(assets, b)?];
            let source = match options.mash {
                _ if options.judgment => {
                    let mut sim = Sim::judgment(defs, Rules::default(), 0);
                    let mut script = VecDeque::from(damnation_inputs(&sim, &options.finisher)?);
                    if options.swap {
                        let [one, two] = &mut sim.state.fighters;
                        std::mem::swap(&mut one.x, &mut two.x);
                        script
                            .iter_mut()
                            .for_each(|input| *input = mirrored(*input));
                    }
                    // Screenshots count from the first frame of the scene.
                    let skips = options.screenshot_at.is_some();
                    while skips && !matches!(sim.state.fighters[0].action, Action::Damning(_)) {
                        let Some(input) = script.pop_front() else {
                            return Err("the finisher does not start".into());
                        };
                        sim.step([input, InputFrame::NONE]);
                    }
                    return Ok(Self::new(sim, Source::script(script.into())));
                }
                _ if options.combo.is_some() => {
                    let number = options.combo.unwrap_or(1) as usize;
                    let path = assets.join("trials.ron");
                    let text = std::fs::read_to_string(&path)
                        .map_err(|error| format!("{}: {error}", path.display()))?;
                    let trials: Trials =
                        ron::from_str(&text).map_err(|error| format!("trials.ron: {error}"))?;
                    let trial = trials
                        .get(a)
                        .and_then(|list| list.get(number.saturating_sub(1)))
                        .ok_or(format!("{} has no combo {number}", defs[0].name))?;
                    let sim = ring(defs, Rules::default(), trial.gap);
                    let script = combo_inputs(&sim, trial);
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
                    let sim = ring(defs, Rules::default(), gap);
                    return Ok(Self::new(sim, Source::Replay(script.into_iter())));
                }
                Some(seed) => {
                    Source::Mash(two_seeds(seed).map(|s| (Rng::new(s), InputFrame::NONE)))
                }
                None if options.watch => Source::sides([Side::Computer(90); 2], 1),
                None => {
                    let first = if options.autoplay {
                        Side::Computer(90)
                    } else {
                        Side::Player
                    };
                    Source::sides([first, Side::Player], 1)
                }
            };
            (Sim::new(defs, Rules::default()), source)
        };
        Ok(Self::new(sim, source))
    }

    fn new(sim: Sim, source: Source) -> Self {
        Self {
            recording: Replay::new(&sim),
            previous: positions(&sim),
            before: Before::new(&sim),
            arena: home(&sim.defs[1].id).to_string(),
            tally: Tally::default(),
            first: sim.state.tick,
            typing: Default::default(),
            sim,
            source,
        }
    }

    /// Starts over with the same fighters.
    pub fn restart(&mut self) {
        self.sim = Sim::new(self.sim.defs.clone(), self.sim.rules);
        self.begin_again();
    }

    /// Training: the fight has begun already.
    pub fn reset(&mut self) {
        self.sim = ring(self.sim.defs.clone(), self.sim.rules, 1800);
        self.begin_again();
    }

    /// Lessons and trials: the start of a task.
    pub fn set_up(&mut self, task: Task) {
        match task {
            Task::Gap(gap) => {
                self.sim = ring(self.sim.defs.clone(), self.sim.rules, gap);
                self.begin_again();
            }
            Task::Judgment => self.judge(),
        }
    }

    /// Training: the opponent is beaten already.
    pub fn judge(&mut self) {
        self.sim = Sim::judgment(self.sim.defs.clone(), self.sim.rules, 0);
        self.begin_again();
    }

    fn begin_again(&mut self) {
        self.tally = Tally::default();
        self.previous = positions(&self.sim);
        self.before = Before::new(&self.sim);
        self.recording = Replay::new(&self.sim);
        self.first = 0;
        self.typing = Default::default();
    }

    /// Replaces the input of players who asked for a special by its command.
    fn type_specials(&mut self, mut live: [InputFrame; 2], wanted: [bool; 2]) -> [InputFrame; 2] {
        for who in 0..2 {
            let typing = &mut self.typing[who];
            if wanted[who] && typing.is_empty() {
                *typing = special_inputs(&self.sim, who, live[who]).into();
            }
            if let Some(input) = typing.pop_front() {
                live[who] = input;
            }
        }
        live
    }

    /// True if only player one is a person.
    fn alone(&self) -> bool {
        matches!(&self.source, Source::Sides([Side::Player, other], _) if *other != Side::Player)
    }

    /// Steps since this match began.
    fn age(&self) -> u32 {
        self.sim.state.tick - self.first
    }

    /// Inputs for the next step from the source of this match.
    fn next_inputs(
        &mut self,
        live: [InputFrame; 2],
        training: &mut Training,
        drill: &Drill,
    ) -> [InputFrame; 2] {
        match &mut self.source {
            Source::Sides([first, Side::Dummy], ais) => {
                let live = match first {
                    Side::Computer(_) => ais[0].next(&self.sim, 0),
                    _ => live[0],
                };
                training.inputs(&self.sim, drill, live, &mut ais[1])
            }
            Source::Sides(sides, ais) => [0, 1].map(|who| match sides[who] {
                Side::Computer(_) => ais[who].next(&self.sim, who),
                _ => live[who],
            }),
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

    /// The fighter `blend` of the way from the previous to the current step.
    pub fn moment(&self, who: usize, blend: f32) -> Moment {
        let state = &self.sim.state;
        let now = &state.fighters[who];
        let mix = |a: f32, b: f32| a + (b - a) * blend;
        // A new action starts at its first frame, and a reset does not run backwards.
        let same = self.before.actions[who]
            .filter(|&(action, frame, _)| action == now.action && frame <= now.frame);
        let phase = self
            .before
            .phase
            .filter(|&(phase, frame)| phase == state.phase && frame <= state.phase_frame);
        let (x, y) = self.previous[who];
        Moment {
            frame: same.map_or(now.frame.into(), |(_, frame, _)| {
                mix(frame.into(), now.frame.into())
            }),
            phase_frame: phase.map_or(state.phase_frame as f32, |(_, frame)| {
                mix(frame as f32, state.phase_frame as f32)
            }),
            x: mix(x as f32, now.x as f32),
            y: mix(y as f32, now.y as f32),
            vy: same.map_or(now.vy as f32, |(.., vy)| mix(vy as f32, now.vy as f32)),
        }
    }

    /// Scene position of a projectile, `blend` of the way from the previous to the current step.
    pub fn shot(&self, now: &Projectile, blend: f32) -> Vec3 {
        let at = to_scene(now.x, now.y);
        let old = self.before.shots.iter().find(|old| {
            (old.owner, old.move_index) == (now.owner, now.move_index)
                && (old.age == now.age || old.age + 1 == now.age)
        });
        old.map_or(at, |old| to_scene(old.x, old.y).lerp(at, blend))
    }
}

/// Seeds for two players. The generator treats an even number and the odd one after it alike, so
/// these must not form such a pair: both would do exactly the same.
fn two_seeds(seed: u64) -> [u64; 2] {
    let first = seed.wrapping_mul(2).wrapping_add(1);
    [first, first.wrapping_add(1)]
}

/// The command of a special chosen by the held direction: none, forward and back for the first
/// three of the move list, down for Infernal Wrath.
fn special_inputs(sim: &Sim, who: usize, held: InputFrame) -> Vec<InputFrame> {
    let (def, fighter) = (&sim.defs[who], &sim.state.fighters[who]);
    let right = fighter.facing > 0;
    let held = if right { held } else { mirrored(held) };
    let fits = |mv: &&MoveDef, kind: Kind| {
        mv.kind == kind
            && mv.follows.is_empty()
            && mv.trigger.is_some()
            && (mv.stance == Stance::Air) == fighter.airborne()
    };
    let list = |kind: Kind| def.moves.iter().filter(move |mv| fits(mv, kind));
    let wrath = list(Kind::Super).find(|mv| mv.cost <= fighter.meter);
    let place = if held.has(InputFrame::RIGHT) {
        1
    } else if held.has(InputFrame::LEFT) {
        2
    } else {
        0
    };
    let chosen = wrath
        .filter(|_| held.has(InputFrame::DOWN))
        .or_else(|| list(Kind::Special).take(place + 1).last());
    let Some(trigger) = chosen.and_then(|mv| mv.trigger.as_ref()) else {
        return Vec::new();
    };
    let mut script = command(trigger, 0);
    if !right {
        script
            .iter_mut()
            .for_each(|input| *input = mirrored(*input));
    }
    script
}

/// The same input for somebody who faces the other way.
fn mirrored(input: InputFrame) -> InputFrame {
    const BOTH: u16 = InputFrame::LEFT | InputFrame::RIGHT;
    let sides = input.0 & BOTH;
    if sides == 0 || sides == BOTH {
        input
    } else {
        InputFrame(input.0 ^ BOTH)
    }
}

/// Player one walks up to the beaten opponent and enters a finisher, the first one by default.
fn damnation_inputs(sim: &Sim, id: &str) -> Result<Vec<InputFrame>, String> {
    let def = &sim.defs[0];
    let scene = def
        .finishers()
        .find(|scene| id.is_empty() || scene.id == id)
        .ok_or_else(|| format!("{} has no Damnation {id}", def.name))?;
    let start = sim.state.fighters[1].x - sim.state.fighters[0].x;
    let steps = (start - (scene.range.0 + scene.range.1) / 2) / def.walk_forward;
    let mut script = vec![InputFrame::NONE; 60];
    script.extend(vec![InputFrame(InputFrame::RIGHT); steps.max(0) as usize]);
    script.extend(command(&scene.trigger, 0));
    Ok(script)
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
/// Inputs of player one for a combo, as "Show me" performs it, after a short pause.
fn combo_inputs(sim: &Sim, trial: &Trial) -> Vec<InputFrame> {
    let mut world = sim.clone();
    let mut performer = Performer::default();
    let mut script = vec![InputFrame::NONE; 20];
    for _ in &script {
        world.step([InputFrame::NONE; 2]);
    }
    while let Some(input) = performer.next(&world, trial) {
        script.push(input);
        world.step([input, InputFrame::NONE]);
    }
    script
}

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

fn positions(sim: &Sim) -> [(i32, i32); 2] {
    sim.state.fighters.each_ref().map(|f| (f.x, f.y))
}

/// Steps the simulation 60 times per second.
pub fn plugin(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_hz(f64::from(FPS)))
        .init_resource::<Pause>()
        .init_resource::<Upcoming>()
        .init_resource::<Training>()
        .add_message::<FightEvent>()
        .add_systems(PreUpdate, begin)
        .add_systems(Update, single_step)
        .add_systems(FixedUpdate, step)
        // The program ends right after the wish to quit: the recording has to notice it at once.
        .add_systems(Last, (save_recording.after(crate::quit::leave), screenshot));
}

/// Replaces the match. Everything that belongs to the old one disappears.
pub fn begin(
    mut commands: Commands,
    mut upcoming: ResMut<Upcoming>,
    assets: Res<AssetFolder>,
    old: Query<Entity, Or<(With<Body>, With<Fleeting>)>>,
    mut ready: ResMut<Ready>,
    mut flow: ResMut<Flow>,
    mut exit: MessageWriter<AppExit>,
) {
    if upcoming.0.is_none() {
        return;
    }
    let Some(fight) = upcoming.0.take() else {
        return;
    };
    match Looks::load(&assets.0, &fight) {
        Ok(looks) => {
            for entity in &old {
                commands.entity(entity).despawn();
            }
            ready.0 = false;
            commands.insert_resource(fight);
            commands.insert_resource(looks);
            commands.insert_resource(Training::default());
        }
        Err(message) => {
            error!("{message}");
            if !flow.bypass_change_detection().retreat() {
                exit.write(AppExit::error());
            }
        }
    }
}

/// F3 advances a paused fight by one frame.
fn single_step(
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<Pause>,
    flow: Res<Flow>,
    mut fight: ResMut<Match>,
    mut messages: MessageWriter<FightEvent>,
) {
    // Elsewhere it would let the clock run while the computer stands still.
    let allowed = matches!(flow.mode, Mode::Training | Mode::Direct) && flow.screen != Screen::Card;
    if pause.0 && allowed && keys.just_pressed(KeyCode::F3) {
        for event in advance(&mut fight, [InputFrame::NONE; 2]) {
            messages.write(FightEvent(event));
        }
    }
}

fn step(
    pause: Res<Pause>,
    ready: Res<Ready>,
    options: Res<Options>,
    mut players: ResMut<Players>,
    mut fight: ResMut<Match>,
    (mut training, mut school): (ResMut<Training>, ResMut<School>),
    flow: Res<Flow>,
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
        let inputs = fight.next_inputs([InputFrame::NONE; 2], &mut training, &flow.drill);
        advance(&mut fight, inputs);
    }
    let mut wanted = players.specials();
    let mut live = players.take();
    if fight.alone() {
        // Whoever plays alone may pick up any gamepad and use the whole keyboard.
        live = [live[0].with(live[1].0), InputFrame::NONE];
        wanted = [wanted[0] || wanted[1], false];
    }
    let live = if training.state == Tape::Recording {
        // Player one controls the dummy, with its moves and from its side.
        let [_, typed] = fight.type_specials([InputFrame::NONE, live[0]], [false, wanted[0]]);
        [typed, InputFrame::NONE]
    } else {
        fight.type_specials(live, wanted)
    };
    let inputs = if flow.learning() {
        school.inputs(&fight.sim, flow.mode, flow.task, live[0])
    } else {
        fight.next_inputs(live, &mut training, &flow.drill)
    };
    let events = advance(&mut fight, inputs);
    if flow.learning() {
        let next = school.after_step(&mut fight.sim, flow.mode, flow.task, live[0], &events);
        if let Some(task) = next {
            fight.set_up(task);
        }
    }
    if flow.mode == Mode::Training && fight.sim.state.phase == Phase::Fight {
        training.after_step(&mut fight.sim, &flow.drill, live[0], &events);
    }
    for event in events {
        messages.write(FightEvent(event));
    }
}

fn advance(fight: &mut Match, inputs: [InputFrame; 2]) -> Vec<Event> {
    fight.previous = positions(&fight.sim);
    fight.before = Before::new(&fight.sim);
    fight.recording.push(inputs);
    let events = fight.sim.step(inputs);
    fight.tally.observe(0, &fight.sim, &events);
    events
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
    let Some(tick) = options.screenshot_at.filter(|_| options.script.is_none()) else {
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
        .observe(|_: On<Remove<Captured>>, mut leave: MessageWriter<Leave>| {
            leave.write(Leave);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use devilish_sim::data::MAX_METER;

    #[test]
    fn pictures_between_steps_move_evenly() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let def = load(&assets, "lucifer").unwrap();
        let sim = ring([def.clone(), def], Rules::default(), 2400);
        let mut fight = Match::new(sim, Source::sides([Side::Player; 2], 1));
        let walk = [InputFrame(InputFrame::RIGHT), InputFrame::NONE];
        for _ in 0..5 {
            advance(&mut fight, walk);
        }
        let [a, b, c] = [0.0, 0.5, 1.0].map(|blend| fight.moment(0, blend));
        assert_eq!((a.frame + 1.0, b.frame * 2.0), (c.frame, a.frame + c.frame));
        assert!(a.x < b.x && b.x < c.x);
        // A new action does not start with the end of the old one.
        advance(&mut fight, [InputFrame(InputFrame::LP), InputFrame::NONE]);
        let fighter = &fight.sim.state.fighters[0];
        assert!(matches!(fighter.action, Action::Attack(_)));
        assert_eq!(fight.moment(0, 0.0).frame, f32::from(fighter.frame));
    }

    #[test]
    fn two_computers_do_not_mirror_each_other() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let def = load(&assets, "lucifer").unwrap();
        for seed in 0..10 {
            let mut sim = ring([def.clone(), def.clone()], Rules::default(), 1800);
            let Source::Sides(_, mut ais) = Source::sides([Side::Computer(75); 2], seed) else {
                unreachable!()
            };
            let mut mirrored_frames = 0;
            for _ in 0..600 {
                let inputs = [0, 1].map(|who| ais[who].next(&sim, who));
                sim.step(inputs);
                let [a, b] = &sim.state.fighters;
                mirrored_frames += u32::from(a.x == -b.x && a.action == b.action);
            }
            assert!(mirrored_frames < 300, "seed {seed}: {mirrored_frames}");
        }
    }

    /// Every move of every fighter can be performed with the inputs made for it.
    #[test]
    fn every_move_can_be_shown() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fighters");
        for entry in std::fs::read_dir(folder).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            let def = Arc::new(FighterDef::from_ron(&text).unwrap());
            for (index, mv) in def.moves.iter().enumerate() {
                let mut sim = ring([def.clone(), def.clone()], Rules::default(), 1100);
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

    /// One button reaches specials and Infernal Wrath from both sides of the screen.
    #[test]
    fn specials_without_commands() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for id in devilish_sim::ROSTER {
            let def = load(&folder, id).unwrap();
            for who in 0..2 {
                let [ahead, behind] = match who {
                    0 => [InputFrame::RIGHT, InputFrame::LEFT],
                    _ => [InputFrame::LEFT, InputFrame::RIGHT],
                };
                let mut seen = std::collections::BTreeSet::new();
                for (held, meter) in [(0, 0), (ahead, 0), (behind, 0), (InputFrame::DOWN, 3000)] {
                    let sim = ring([def.clone(), def.clone()], Rules::default(), 2000);
                    let mut fight = Match::new(sim, Source::sides([Side::Player; 2], 1));
                    fight.sim.state.fighters[who].meter = meter.min(MAX_METER);
                    let mut moves = Vec::new();
                    for step in 0..14 {
                        let mut live = [InputFrame::NONE; 2];
                        let mut wanted = [false; 2];
                        if step == 0 {
                            live[who] = InputFrame(held);
                            wanted[who] = true;
                        }
                        let inputs = fight.type_specials(live, wanted);
                        fight.sim.step(inputs);
                        if let devilish_sim::Action::Attack(index) =
                            fight.sim.state.fighters[who].action
                        {
                            moves.push(index);
                        }
                    }
                    let index = *moves
                        .last()
                        .unwrap_or_else(|| panic!("{id}: {held} does nothing"));
                    let kind = if meter > 0 {
                        Kind::Super
                    } else {
                        Kind::Special
                    };
                    assert_eq!(def.moves[index].kind, kind, "{id}: {held}");
                    seen.insert(index);
                }
                assert!(seen.len() >= 2, "{id}: {seen:?}");
            }
        }
    }
}
