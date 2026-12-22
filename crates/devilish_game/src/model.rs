//! Fighter models. Every pose is a function of the simulation state, so what you see and what
//! hits are always the same, also during hitstop and in replays.

use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use bevy::app::AnimationSystems;
use bevy::gltf::{Gltf, GltfMaterialName};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::tasks::ComputeTaskPool;
use devilish_sim::data::MAX_METER;
use devilish_sim::{Action, FighterDef, MoveDef, Phase, World as Sim};
use serde::Deserialize;

use devilish_sim::fighter::RISE_TIME;

use crate::arena::Venue;
use crate::bridge::{FightEvent, Match, Moment};
use crate::cli::{Gore, Options};
use crate::save::{Quality, Save};

/// Seconds to blend into the clip of an action. Attacks and hits are quick, so that impacts stay on
/// their frames and feel sudden; standing, walking and blocking flow into each other.
fn fade_length(action: Action) -> f32 {
    match action {
        Action::Attack(_) | Action::Throwing(_) | Action::Breaker | Action::Tech => 0.05,
        Action::HitStun(_)
        | Action::BlockStun { .. }
        | Action::Launched
        | Action::Held
        | Action::Down => 0.04,
        Action::Idle
        | Action::Walk(_)
        | Action::Crouch
        | Action::Dash(_)
        | Action::Block { .. } => 0.16,
        _ => 0.1,
    }
}

/// A blend of one clip on its way to a weight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fade {
    start: f32,
    target: f32,
    /// From 0 to 1.
    done: f32,
}

impl Fade {
    /// The weight after `delta` seconds of a fade that takes `length` seconds, eased in and out.
    /// `now` is the weight shown at the moment. A new target starts a new fade from there; a small
    /// change, like a deeper crouch, only moves the goal.
    fn step(&mut self, now: f32, target: f32, delta: f32, length: f32) -> f32 {
        if (target - self.target).abs() > 0.3 {
            *self = Self {
                start: now,
                target,
                done: 0.0,
            };
        } else {
            self.target = target;
        }
        self.done = (self.done + delta / length.max(1e-3)).min(1.0);
        let eased = self.done * self.done * (3.0 - 2.0 * self.done);
        self.start + (self.target - self.start) * eased
    }
}
/// Distance covered by one cycle of the clips for walking forward, back and running, in millimetres.
const STRIDE: (f32, f32, f32) = (1450.0, 1370.0, 2600.0);
/// Yaw of a fighter facing right. A little less than a profile, so the chest stays visible.
const YAW: f32 = 1.35;

/// Part of a clip that shows an attack.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    clip: String,
    from: f32,
    /// Moment of impact, shown on the first frame that can connect.
    hit: f32,
    /// Impacts of the following hits.
    #[serde(default)]
    more: Vec<f32>,
    to: f32,
    /// Draws a weapon that is otherwise out of sight.
    #[serde(default)]
    pub weapon: bool,
    /// Pulls a hand or foot to a point on impact, so that low kicks are low.
    #[serde(default)]
    reach: Option<(Limb, f32, f32)>,
    /// Aims the weapon on impact: forward and up.
    #[serde(default)]
    point: Option<(f32, f32)>,
    /// During a hold: the left hand stays at the throat.
    #[serde(default)]
    pub grip: bool,
}

impl Strike {
    /// True if the weapon does the work, not a fist or a foot.
    pub fn swings(&self) -> bool {
        const SWINGS: [&str; 19] = [
            "claw_spin",
            "claw_combo",
            "shoulder_push",
            "lunge",
            "fan_cast",
            "hammer",
            "left_slash",
            "double_combo",
            "leaping_combo",
            "jump_attack",
            "raise_cast",
            "reaping_swing",
            "slash",
            "upward_slash",
            "chop",
            "spin_attack",
            "triple_combo",
            "cast",
            "uppercut",
        ];
        SWINGS.contains(&self.clip.as_str())
    }
}

/// An arm or a leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
enum Limb {
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Limb {
    /// Names of the three joints from the body outwards.
    const fn joints(self) -> [&'static str; 3] {
        match self {
            Self::LeftArm => ["LeftArm", "LeftForeArm", "LeftHand"],
            Self::RightArm => ["RightArm", "RightForeArm", "RightHand"],
            Self::LeftLeg => ["LeftUpLeg", "LeftLeg", "LeftFoot"],
            Self::RightLeg => ["RightUpLeg", "RightLeg", "RightFoot"],
        }
    }
}

/// Plays part of a clip until the next cue of the same track.
#[derive(Clone, Debug, Deserialize)]
pub struct Cue(u16, String, f32, f32);

/// A camera position: first frame, eye at the start, eye at the end, focus, and optionally the
/// focus at the end, for a pan. In metres, seen from the winner: forward, up, towards the camera.
/// The camera eases from start to end.
#[derive(Clone, Debug, Deserialize)]
pub struct Shot(
    pub u16,
    pub (f32, f32, f32),
    pub (f32, f32, f32),
    pub (f32, f32, f32),
    #[serde(default)] pub Option<(f32, f32, f32)>,
);

/// A place in a scene.
#[derive(Clone, Copy, Debug, Deserialize)]
pub enum Spot {
    /// Distance from the own mark: the way the winner faces, up, towards the camera.
    By(f32, f32, f32),
    /// Fixed place in the arena: right, up, towards the camera.
    At(f32, f32, f32),
}

impl Spot {
    fn find(self, mark: Vec3, facing: f32) -> Vec3 {
        match self {
            Self::By(x, y, z) => mark + Vec3::new(x * facing, y, z),
            Self::At(x, y, z) => Vec3::new(x, y, z),
        }
    }
}

/// What happens to the skin of a victim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Skin {
    /// Frozen.
    Ice,
    /// Charred, still glowing.
    Ash,
    /// Grey and dry.
    Dry,
}

/// A timed effect. Instant ones happen at the start of their span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Act {
    /// The head comes off.
    Sever,
    /// The body bursts.
    Burst,
    /// The frozen body shatters.
    Shatter,
    /// The body is gone.
    Vanish,
    /// The body turns to dust and is gone at the end.
    Dissolve,
    /// An impact that breaks the floor.
    Blast(Magic),
    /// A gush of blood.
    Splash,
    /// Cuts, one every few frames.
    Cut,
    /// Great crystals from below.
    Impale,
    /// A ring of crystals.
    Thorns,
    /// The victim burns.
    Burn,
    /// Cold mist around the victim.
    Freeze,
    /// Blood flows to the winner.
    Drain,
    /// A whirlwind around the victim.
    Whirl,
    /// The soul leaves the body.
    Soul,
    /// Bats circle the victim.
    Bats,
    /// Hands from below.
    Hands,
    /// The floor opens.
    Pit,
    /// Light in the winner's hand.
    Light(Magic),
    /// Light along the way of the victim.
    Trail(Magic),
    /// A shard of ruby flies from the winner to the victim.
    Shard,
    /// Lightning.
    Bolt,
    /// Feathers.
    Feathers,
}

/// Scenery that takes part: node, places (right, up, towards the camera) and angles.
#[derive(Clone, Debug, Deserialize)]
pub struct Prop(
    pub String,
    pub Vec<(u16, (f32, f32, f32))>,
    #[serde(default)] pub Vec<(u16, f32)>,
);

const fn never() -> u16 {
    u16::MAX
}

/// Choreography of a Damnation. All times are frames of the scene.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// Title of a stage kill.
    #[serde(default)]
    pub name: String,
    winner: Vec<Cue>,
    loser: Vec<Cue>,
    #[serde(default)]
    winner_path: Vec<(u16, Spot)>,
    #[serde(default)]
    loser_path: Vec<(u16, Spot)>,
    /// How far the loser leans back and turns, in radians.
    #[serde(default)]
    tilt: Vec<(u16, f32, f32)>,
    /// The winner's left hand holds the loser's throat between these frames.
    #[serde(default)]
    grip: (u16, u16),
    /// The winner draws a weapon that is otherwise out of sight.
    #[serde(default)]
    weapon: (u16, u16),
    /// The winner's weapon points forward and up between these frames.
    #[serde(default)]
    aim: Option<(u16, u16, (f32, f32))>,
    /// The winner cannot be seen between these frames.
    #[serde(default)]
    absent: (u16, u16),
    /// The decisive moment, shown in slow motion.
    pub strike: u16,
    /// Change of the loser's skin and its strength.
    #[serde(default)]
    skin: Option<(Skin, Vec<(u16, f32)>)>,
    /// Effects: first frame, last frame.
    pub acts: Vec<(u16, u16, Act)>,
    /// Sounds: frame, name and volume in decibels.
    pub sounds: Vec<(u16, String, f32)>,
    /// Moving scenery.
    #[serde(default)]
    pub props: Vec<Prop>,
    /// Camera cuts.
    pub shots: Vec<Shot>,
    /// Field of view of the camera in degrees, eased between frames; empty keeps the usual lens.
    #[serde(default)]
    pub lens: Vec<(u16, f32)>,
    /// Slow motion: first frame, number of frames and speed. Without it the strike is slowed.
    #[serde(default)]
    pub slow: Option<(u16, u16, f32)>,
    /// From this frame on the camera positions are places in the arena.
    #[serde(default = "never")]
    pub grounds: u16,
}

impl Scene {
    /// First frame of an effect.
    fn when(&self, wanted: Act) -> Option<u16> {
        let mut acts = self.acts.iter();
        acts.find(|act| act.2 == wanted).map(|act| act.0)
    }

    /// True once the head is off.
    pub fn severed(&self, frame: u16, gore: Gore) -> bool {
        gore == Gore::Full && self.when(Act::Sever).is_some_and(|from| frame >= from)
    }

    /// True once nothing is left of the body.
    pub fn gone(&self, frame: u16, gore: Gore) -> bool {
        // Without gore every victim burns to ashes instead.
        if gore == Gore::Off && frame >= self.strike + 54 {
            return true;
        }
        self.acts.iter().any(|&(from, to, act)| match act {
            Act::Vanish => frame >= from,
            Act::Burst | Act::Shatter => gore != Gore::Off && frame >= from,
            Act::Dissolve => gore != Gore::Off && frame >= to,
            _ => false,
        })
    }

    /// Where a fighter with this mark is.
    fn place(&self, winner: bool, frame: f32, mark: Vec3, facing: f32) -> Vec3 {
        let path = if winner {
            &self.winner_path
        } else {
            &self.loser_path
        };
        let next = path.partition_point(|point| f32::from(point.0) <= frame);
        let spot = |i: usize| path[i].1.find(mark, facing);
        match (next.checked_sub(1), path.get(next)) {
            (Some(i), Some(&(end, _))) => {
                let start = f32::from(path[i].0);
                let part = (frame - start) / (f32::from(end) - start).max(1.0);
                let (a, b) = (spot(i), spot(next));
                // Victims fall faster and faster.
                let part = if !winner && b.y < a.y - 0.5 {
                    part * part
                } else {
                    part * part * (3.0 - 2.0 * part)
                };
                a.lerp(b, part)
            }
            (Some(i), None) => spot(i),
            (None, _) => mark,
        }
    }
}

/// Place and angle of scenery in a scene.
pub fn prop_at(prop: &Prop, home: Vec3, frame: f32) -> (Vec3, Option<f32>) {
    let axis = |get: fn(&(f32, f32, f32)) -> f32, rest: f32| {
        let points: Vec<_> = prop.1.iter().map(|(at, p)| (*at, get(p))).collect();
        let first = points
            .first()
            .is_none_or(|point| frame < f32::from(point.0));
        if first { rest } else { curve(&points, frame) }
    };
    let place = Vec3::new(
        axis(|p| p.0, home.x),
        axis(|p| p.1, home.y),
        axis(|p| p.2, home.z),
    );
    let turning = prop.2.first().is_some_and(|p| frame >= f32::from(p.0));
    (place, turning.then(|| curve(&prop.2, frame)))
}

/// Colour and shape of a fighter's magic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Magic {
    /// Golden light with rays.
    #[default]
    Star,
    /// Green ghost light.
    Soul,
    /// Blue cold.
    Frost,
    /// Hands from the grave.
    Grave,
    /// Red.
    Blood,
    /// Splinters of ruby.
    Ruby,
    /// Ruby that grows out of the floor.
    Crystal,
    /// Violet.
    Rose,
    /// A whirlwind.
    Gale,
    /// Flames.
    Hellfire,
    /// The weapon itself, thrown.
    Thrown,
}

impl Magic {
    /// Glow colour.
    pub const fn color(self) -> [f32; 4] {
        match self {
            Self::Star => [9.0, 4.4, 1.2, 1.0],
            Self::Soul => [0.5, 4.6, 3.4, 1.0],
            Self::Frost => [1.3, 3.4, 8.0, 1.0],
            Self::Grave => [2.6, 1.3, 5.0, 1.0],
            Self::Blood => [7.0, 0.22, 0.3, 1.0],
            Self::Ruby | Self::Crystal => [8.0, 0.2, 0.55, 1.0],
            Self::Rose => [4.6, 1.2, 6.0, 1.0],
            Self::Gale => [1.5, 1.9, 2.5, 1.0],
            Self::Hellfire | Self::Thrown => [11.0, 2.5, 0.3, 1.0],
        }
    }
}

/// Presentation of one fighter, from `assets/looks/<id>.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    model: String,
    /// Name of the weapon and distance from the hand to its striking end in metres.
    pub weapon: (String, f32),
    /// The weapon only appears for strikes with `weapon: true`.
    #[serde(default)]
    pub spectral: bool,
    /// Magic of trails, projectiles and enhanced moves.
    #[serde(default)]
    pub magic: Magic,
    /// Moves with another magic.
    #[serde(default)]
    spells: HashMap<String, Magic>,
    /// Own stance instead of the shared one: clip and the part that sways to and fro.
    #[serde(default)]
    idle: Option<(String, f32, f32)>,
    /// Aims the weapon in the own stance: forward and up.
    #[serde(default)]
    guard: Option<(f32, f32)>,
    /// Colours of player two when both choose this fighter.
    second: Dye,
    /// Colour of the light behind the fighter.
    rim: (f32, f32, f32),
    intro: (String, f32, f32),
    victory: (String, f32, f32),
    strikes: HashMap<String, Strike>,
    moves: HashMap<String, String>,
    #[serde(default)]
    damnations: HashMap<String, Scene>,
}

/// Another set of colours for a model.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dye {
    /// Turns all colours, in degrees.
    hue: f32,
    /// Brightness of dark parts, 1 leaves them alone.
    lift: f32,
    /// Colour of metal, leather and cloth.
    tint: (f32, f32, f32),
}

impl Dye {
    /// Recolours a whole picture on all cores.
    fn dye(&self, pixels: &mut [u8]) {
        ComputeTaskPool::get_or_init(Default::default).scope(|scope| {
            for part in pixels.chunks_mut(1 << 20) {
                scope.spawn(async move { self.apply(part) });
            }
        });
    }

    /// Recolours RGBA pixels. Skin, bone and gold stay as they are.
    fn apply(&self, pixels: &mut [u8]) {
        let (sin, cos) = self.hue.to_radians().sin_cos();
        // Rotation around the grey axis.
        let (even, odd) = ((1.0 - cos) / 3.0, sin / 3f32.sqrt());
        let tint = [self.tint.0, self.tint.1, self.tint.2];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let own = [0, 1, 2].map(|i| f32::from(pixel[i]) / 255.0);
            let [r, g, b] = own;
            let (high, low) = (r.max(g).max(b), r.min(g).min(b));
            let colourful = if high > 0.0 { (high - low) / high } else { 0.0 };
            let keep = skin_or_gold(own);
            let sum = r + g + b;
            let grey = sum / 3.0;
            // The less colour a part has, the more it takes the tint.
            let plain = 1.0 - smooth(0.35, 0.7, colourful);
            let lift = self.lift + (1.0 - self.lift) * smooth(0.3, 0.8, grey);
            for i in 0..3 {
                let turned =
                    own[i] * cos + sum * even + odd * (own[(i + 2) % 3] - own[(i + 1) % 3]);
                let dyed = (turned + (grey * tint[i] - turned) * plain) * lift;
                let value = dyed + (own[i] - dyed) * keep;
                pixel[i] = (value.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }
}

/// How much a colour is warm, bright and not quite red, between red and yellow: skin and gold.
fn skin_or_gold([r, g, b]: [f32; 3]) -> f32 {
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let warm = if r > g && g >= b && high > low {
        smooth(0.16, 0.36, (g - b) / (high - low))
    } else {
        0.0
    };
    warm * smooth(0.28, 0.45, high)
}

/// 0 below `from`, 1 above `to`, and a soft step between them.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

impl Look {
    /// Reads the look of a fighter.
    pub fn load(assets: &Path, def: &FighterDef) -> Result<Self, String> {
        let path = assets.join("looks").join(format!("{}.ron", def.id));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let look: Self = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(&text)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let fail = |text: String| Err(format!("{}: {text}", path.display()));
        let fallbacks = ["slash", "throwing"].map(String::from);
        for strike in look.moves.values().chain(&fallbacks) {
            if !look.strikes.contains_key(strike) {
                return fail(format!("unknown strike {strike}"));
            }
        }
        for scene in &def.damnations {
            if !look.damnations.contains_key(&scene.id) {
                return fail(format!("no choreography for {}", scene.id));
            }
        }
        Ok(look)
    }

    fn strike(&self, id: &str) -> &Strike {
        &self.strikes[self.moves.get(id).map_or("slash", String::as_str)]
    }

    /// Magic of a move.
    pub fn spell(&self, mv: &devilish_sim::MoveDef) -> Magic {
        let own = self.spells.get(mv.clip.as_ref().unwrap_or(&mv.id));
        own.copied().unwrap_or(self.magic)
    }

    /// The hold after a successful grab, listed as `throwing_<move>` or plain `throwing`.
    fn hold(&self, id: &str) -> &Strike {
        let own = self.strikes.get(&format!("throwing_{id}"));
        own.unwrap_or_else(|| &self.strikes["throwing"])
    }
}

/// The strike that `who` is performing.
pub fn current_strike<'a>(sim: &Sim, who: usize, look: &'a Look) -> Option<&'a Strike> {
    let moves = &sim.defs[who].moves;
    match sim.state.fighters[who].action {
        Action::Attack(i) => Some(look.strike(moves[i].clip.as_deref().unwrap_or(&moves[i].id))),
        Action::Throwing(i) => Some(look.hold(moves[i].clip.as_deref().unwrap_or(&moves[i].id))),
        _ => None,
    }
}

/// The Damnation in progress or just finished: winner, choreography and frame.
pub fn current_scene<'a>(sim: &Sim, looks: &'a Looks) -> Option<(usize, &'a Scene, u16)> {
    (0..2).find_map(|loser| {
        let Action::Damned(index) = sim.state.fighters[loser].action else {
            return None;
        };
        let winner = 1 - loser;
        let id = &sim.defs[winner].finisher(index).id;
        let frame = sim.state.fighters[loser].frame;
        let scene = looks.0[winner].damnations.get(id).unwrap_or(&looks.1);
        Some((winner, scene, frame))
    })
}

/// [`current_scene`] with the frame `blend` of the way between two steps.
pub fn shown_scene<'a>(
    fight: &Match,
    looks: &'a Looks,
    blend: f32,
) -> Option<(usize, &'a Scene, f32)> {
    let (winner, scene, _) = current_scene(&fight.sim, looks)?;
    Some((winner, scene, fight.moment(1 - winner, blend).frame))
}

/// The looks of both fighters and the stage kill of the arena.
#[derive(Resource)]
pub struct Looks(pub [Look; 2], pub Scene);

impl Looks {
    /// Reads everything that a match needs.
    pub fn load(assets: &Path, fight: &Match) -> Result<Self, String> {
        let [a, b] = fight.sim.defs.each_ref().map(|def| Look::load(assets, def));
        Ok(Self(
            [a?, b?],
            crate::arena::stage_kill(assets, &fight.arena)?,
        ))
    }
}

/// Root of a fighter model. Its origin is between the feet.
#[derive(Component)]
pub struct Body {
    /// Player index.
    pub who: usize,
    /// Brightness after being hit, fades out.
    pub flash: f32,
    gltf: Handle<Gltf>,
}

/// Material of all parts of a fighter.
pub type Surface = ExtendedMaterial<StandardMaterial, Fabric>;

/// What cloth, skin, feathers and glowing parts do with light, see `fighter.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Fabric {
    /// Brightness of the glow, 1 with a map of materials, start of the pulse, 1 with a glow.
    #[uniform(100)]
    glow: Vec4,
    /// Where the eyes look, 1 for eyes with lids, 1 when they do not blink.
    #[uniform(100)]
    eyes: Vec4,
    /// How far the lids are closed.
    #[uniform(100)]
    lids: Vec4,
    /// How open a place lies, cloth, how much light shines through.
    #[texture(101)]
    #[sampler(102)]
    kinds: Option<Handle<Image>>,
    /// Colour of the parts that shine by themselves.
    #[texture(103)]
    #[sampler(104)]
    shine: Option<Handle<Image>>,
}

impl MaterialExtension for Fabric {
    fn fragment_shader() -> ShaderRef {
        "shaders/fighter.wesl".into()
    }
}

/// Added when the model has appeared.
#[derive(Component)]
pub struct Animator {
    player: Entity,
    clips: HashMap<String, (AnimationNodeIndex, f32)>,
    /// Materials with their own colour and roughness.
    materials: Vec<(Handle<Surface>, LinearRgba, f32)>,
    limbs: HashMap<Limb, [Entity; 3]>,
    /// Blends of the clips on their way.
    fades: HashMap<AnimationNodeIndex, Fade>,
    /// The upper spine and the neck, from the hips up: they turn toward the opponent and flinch.
    spine: [Entity; 3],
    /// A part that looks where the face looks: its z axis points ahead.
    face: Option<Entity>,
    neck: Entity,
    /// Middle of the body.
    pub hips: Entity,
    weapon: Option<Entity>,
    /// The eyes, if they have lids, and a part that looks where the face looks.
    eyes: Option<(Handle<Surface>, Entity)>,
}

/// A piece of the model that is not always visible.
#[derive(Component)]
pub struct Part {
    /// Player index.
    pub who: usize,
    /// What it is.
    pub kind: PartKind,
}

/// Kinds of [`Part`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PartKind {
    Weapon,
    Head,
    Stump,
    /// Never shown itself. Severed heads are copies of it.
    LooseHead,
}

/// A wing that folds and spreads.
#[derive(Component)]
struct Wing {
    who: usize,
    /// 1 for the left wing, -1 for the right one.
    side: f32,
    rest: Quat,
    spread: f32,
}

/// One joint of a tail, counted from the root.
#[derive(Component)]
struct Tail {
    who: usize,
    index: u8,
    rest: Quat,
}

/// A weapon in flight.
#[derive(Component)]
struct Flying;

/// A clip and the time in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose<'a> {
    clip: &'a str,
    time: f32,
    /// Share of the crouching pose mixed in, 0 to 1.
    crouch: f32,
}

/// Shows the fighters of the running match.
pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Surface>::default());
    app.add_systems(
        PreUpdate,
        spawn
            .after(crate::bridge::begin)
            .run_if(resource_exists_and_changed::<Looks>),
    )
    .add_systems(PreUpdate, add_mipmaps)
    .add_systems(
        Update,
        (
            bind,
            place,
            outline,
            animate,
            flash,
            change_skin,
            shine,
            look,
            move_wings,
            move_tail,
            show_parts,
            throw_weapon,
            vanish,
        )
            .chain(),
    )
    .add_systems(
        PostUpdate,
        (sway, place_limbs)
            .chain()
            .after(AnimationSystems)
            .before(TransformSystems::Propagate),
    );
}

/// Light that follows a fighter: a coloured outline from behind, or plain light from the front.
#[derive(Component)]
struct Outline {
    who: usize,
    /// Place relative to the feet: towards the opponent and towards the camera is positive.
    offset: Vec3,
}

/// Brightness of the outlines in lumens.
const RIM: f32 = 450_000.0;
const KEY: f32 = 260_000.0;

fn spawn(mut commands: Commands, assets: Res<AssetServer>, looks: Res<Looks>) {
    for (who, look) in looks.0.iter().enumerate() {
        let (r, g, b) = look.rim;
        let lights = [
            (Color::srgb(r, g, b), RIM, Vec3::new(0.0, 2.3, -1.4)),
            (Color::srgb(1.0, 0.96, 0.9), KEY, Vec3::new(1.5, 2.5, 1.9)),
        ];
        for (color, intensity, offset) in lights {
            commands.spawn((
                Outline { who, offset },
                crate::bridge::Fleeting,
                Transform::from_translation(offset),
                PointLight {
                    color,
                    intensity,
                    range: 6.0,
                    radius: 0.3,
                    shadow_maps_enabled: false,
                    ..default()
                },
            ));
        }
        let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(look.model.clone()));
        commands.spawn((
            Body {
                who,
                flash: 0.0,
                gltf: assets.load(look.model.clone()),
            },
            WorldAssetRoot(scene),
        ));
    }
}

/// Connects a freshly loaded model with its clips.
fn bind(
    mut commands: Commands,
    bodies: Query<(Entity, &Body), Without<Animator>>,
    children: Query<&Children>,
    parts: Query<(Option<&Name>, &Transform, Has<AnimationPlayer>)>,
    surfaces: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
    gltfs: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut players: Query<&mut AnimationPlayer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    plain: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<Surface>>,
    mut images: ResMut<Assets<Image>>,
    looks: Res<Looks>,
) {
    let twins = looks.0[0].model == looks.0[1].model;
    for (entity, body) in &bodies {
        let Some(gltf) = gltfs.get(&body.gltf) else {
            continue;
        };
        let found = children
            .iter_descendants(entity)
            .find(|&part| parts.get(part).is_ok_and(|(.., player)| player));
        let Some(player_entity) = found else { continue };
        let Ok(mut player) = players.get_mut(player_entity) else {
            continue;
        };
        let mut graph = AnimationGraph::new();
        let mut nodes = HashMap::new();
        for (name, handle) in &gltf.named_animations {
            let Some(clip) = clips.get(handle) else {
                continue;
            };
            let node = graph.add_clip(handle.clone(), 1.0, graph.root);
            player.play(node).pause().set_weight(0.0);
            nodes.insert(name.to_string(), (node, clip.duration()));
        }
        commands
            .entity(player_entity)
            .insert(AnimationGraphHandle(graphs.add(graph)));
        // Own materials, so that only the fighter who was hit flashes.
        let mut own: HashMap<AssetId<StandardMaterial>, Handle<Surface>> = HashMap::new();
        let mut names = HashMap::new();
        let mut lidded = None;
        for part in children.iter_descendants(entity) {
            if let Ok((Some(name), ..)) = parts.get(part) {
                names.entry(name.to_string()).or_insert(part);
                let kind = match name.as_str() {
                    "Head_on" => Some(PartKind::Head),
                    "Stump" => Some(PartKind::Stump),
                    "Head_loose" => Some(PartKind::LooseHead),
                    name if name == looks.0[body.who].weapon.0 => Some(PartKind::Weapon),
                    _ => None,
                };
                if let Some(kind) = kind {
                    let who = body.who;
                    commands.entity(part).insert(Part { who, kind });
                }
            }
            if let Ok((surface, name)) = surfaces.get(part)
                && let Some(material) = plain.get(&surface.0).cloned()
            {
                let eyes = name.is_some_and(|name| name.0 == "Eyes");
                let copy = own.entry(surface.0.id()).or_insert_with(|| {
                    let mut base = material;
                    let mut shine = base.emissive_texture.take();
                    base.emissive = LinearRgba::BLACK;
                    // The map of materials takes the place of the occlusion in the file.
                    let kinds = base.occlusion_texture.take();
                    // Eyes have the colour of their lids there.
                    let mapped = kinds.is_some() && !eyes;
                    if mapped {
                        // Lets the shader decide for every pixel.
                        base.diffuse_transmission = 0.01;
                    }
                    if twins && body.who == 1 {
                        let dye = &looks.0[body.who].second;
                        let mut dyed = |picture: &mut Option<Handle<Image>>| {
                            let own = picture.as_ref().and_then(|it| images.get(it)).cloned();
                            if let Some(mut image) = own
                                && let Some(pixels) = &mut image.data
                            {
                                dye.dye(pixels);
                                *picture = Some(images.add(image));
                            }
                        };
                        // Eyes keep their colour.
                        if mapped {
                            dyed(&mut base.base_color_texture);
                            dyed(&mut shine);
                        }
                    }
                    let maps = f32::from(u8::from(mapped));
                    let lids = f32::from(u8::from(eyes && kinds.is_some()));
                    let glows = f32::from(u8::from(shine.is_some()));
                    let extension = Fabric {
                        glow: Vec4::new(0.0, maps, body.who as f32 * 2.0, glows),
                        eyes: Vec4::new(0.0, 0.0, lids, 0.0),
                        lids: Vec4::ZERO,
                        kinds,
                        shine,
                    };
                    materials.add(Surface { base, extension })
                });
                commands
                    .entity(part)
                    .remove::<MeshMaterial3d<StandardMaterial>>()
                    .insert(MeshMaterial3d(copy.clone()));
                if eyes {
                    lidded = Some(copy.clone());
                }
            }
            if let Ok((Some(name), transform, _)) = parts.get(part)
                && let Some(Ok(index)) = name.strip_prefix("Tail").map(str::parse)
            {
                commands.entity(part).insert(Tail {
                    who: body.who,
                    index,
                    rest: transform.rotation,
                });
            }
            let side = match parts.get(part) {
                Ok((Some(name), ..)) if name.as_str() == "WingL" => 1.0,
                Ok((Some(name), ..)) if name.as_str() == "WingR" => -1.0,
                _ => continue,
            };
            if let Ok((_, transform, _)) = parts.get(part) {
                commands.entity(part).insert(Wing {
                    who: body.who,
                    side,
                    rest: transform.rotation,
                    spread: 0.0,
                });
            }
        }
        let look = &looks.0[body.who];
        if let Some(&weapon) = names.get(&look.weapon.0).filter(|_| look.spectral) {
            // A ghostly glow.
            for part in children.iter_descendants(weapon).chain([weapon]) {
                if let Ok((surface, _)) = surfaces.get(part)
                    && let Some(copy) = own.get(&surface.0.id())
                    && let Some(mut material) = materials.get(copy).cloned()
                {
                    material.base.emissive = LinearRgba::rgb(0.10, 1.5, 1.05);
                    material.base.emissive_texture = material.base.base_color_texture.clone();
                    let glowing = MeshMaterial3d(materials.add(material));
                    commands.entity(part).insert(glowing);
                }
            }
        }
        commands.entity(entity).insert(Poise::default());
        commands.entity(entity).insert(Animator {
            player: player_entity,
            clips: nodes,
            materials: own
                .into_values()
                .filter_map(|handle| {
                    let found = &materials.get(&handle)?.base;
                    let (color, rough) = (found.base_color.to_linear(), found.perceptual_roughness);
                    Some((handle, color, rough))
                })
                .collect(),
            hips: names["Hips"],
            limbs: [Limb::LeftArm, Limb::RightArm, Limb::LeftLeg, Limb::RightLeg]
                .map(|limb| (limb, limb.joints().map(|joint| names[joint])))
                .into(),
            neck: names["neck"],
            fades: HashMap::new(),
            spine: [names["Spine01"], names["Spine02"], names["neck"]],
            face: names.get("Head_loose").copied(),
            weapon: names.get(&look.weapon.0).copied(),
            eyes: lidded
                .filter(|eyes| {
                    materials
                        .get(eyes)
                        .is_some_and(|it| it.extension.eyes.z > 0.0)
                })
                .zip(names.get("Head_loose").copied()),
        });
    }
}

/// Keeps the outlines with their fighters.
fn outline(
    bodies: Query<(&Body, &Transform, &Visibility), Without<Outline>>,
    mut lights: Query<(&Outline, &mut Transform, &mut PointLight)>,
    venue: Option<Res<Venue>>,
    fight: Res<Match>,
    time: Res<Time>,
) {
    // The light moves over smoothly when they change sides.
    let calm = (-time.delta_secs() * 8.0).exp();
    let key = venue
        .and_then(|venue| venue.def.optics.as_ref().map(|optics| optics.key))
        .unwrap_or(1.0);
    for (light, mut place, mut lamp) in &mut lights {
        if let Some((_, body, shown)) = bodies.iter().find(|(body, ..)| body.who == light.who) {
            // Nothing is left to be lit of a fighter who is gone, only a white patch on the floor.
            let wanted = match *shown {
                Visibility::Hidden => 0.0,
                _ if light.offset.z > 0.0 => KEY * key,
                _ => RIM,
            };
            lamp.intensity = wanted - (wanted - lamp.intensity) * calm;
            // From the side the fighter looks at: the face is bright, the back stays dark.
            let facing = fight.sim.state.fighters[light.who].facing as f32;
            let side = light.offset.x * facing;
            let wanted = side - (side - (place.translation.x - body.translation.x)) * calm;
            place.translation = body.translation + light.offset.with_x(wanted);
        }
    }
}

/// Moves the bodies to their fighters.
pub fn place(
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    looks: Res<Looks>,
    mut bodies: Query<(&Body, &mut Transform)>,
) {
    let blend = fixed.overstep_fraction();
    let scene = shown_scene(&fight, &looks, blend);
    for (body, mut transform) in &mut bodies {
        let facing = fight.sim.state.fighters[body.who].facing as f32;
        transform.translation = fight.position(body.who, blend);
        // Scenes are written for a winner facing right. Otherwise both bodies are mirrored, so
        // that the camera, mirrored as well, sees the same picture: poses and weapon hands are not
        // symmetric.
        let mirrored =
            scene.is_some_and(|(winner, ..)| fight.sim.state.fighters[winner].facing < 0);
        transform.scale.x = if mirrored { -1.0 } else { 1.0 };
        if let Some((winner, scene, frame)) = scene {
            let way = fight.sim.state.fighters[winner].facing as f32;
            let mine = winner == body.who;
            transform.translation = scene.place(mine, frame, transform.translation, way);
            let tilt = |get: fn(&(u16, f32, f32)) -> f32| {
                let points: Vec<_> = scene.tilt.iter().map(|p| (p.0, get(p))).collect();
                curve(&points, frame)
            };
            let (lean, turn) = (tilt(|p| p.1), tilt(|p| p.2));
            if !mine && (lean, turn) != (0.0, 0.0) {
                // Around the hips.
                let lean = Quat::from_rotation_z(-lean * way);
                transform.rotation = lean * Quat::from_rotation_y(YAW * facing + turn);
                transform.translation += Vec3::Y - lean * Vec3::Y;
                continue;
            }
        }
        transform.rotation.smooth_nudge(
            &Quat::from_rotation_y(YAW * facing),
            25.0,
            time.delta_secs(),
        );
    }
}

/// From `a` to `b` while `part` goes from 0 to 1.
fn ramp(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part.clamp(0.0, 1.0)
}

/// Time in a strike: every impact falls on the first frame of its hit.
fn strike_time(strike: &Strike, frame: f32, hits: &[f32], total: f32) -> f32 {
    let impacts = [strike.hit].into_iter().chain(strike.more.iter().copied());
    let (mut start, mut time) = (0.0, strike.from);
    for (&hit, impact) in hits.iter().zip(impacts) {
        if frame < hit {
            return ramp(time, impact, (frame - start) / (hit - start).max(1.0));
        }
        (start, time) = (hit, impact);
    }
    ramp(time, strike.to, (frame - start) / (total - start).max(1.0))
}

/// First frames of all hits of a move.
fn hit_frames(mv: &MoveDef) -> Vec<f32> {
    if mv.hits.is_empty() {
        vec![mv.startup().map_or(f32::from(mv.total) / 2.0, f32::from)]
    } else {
        mv.hits.iter().map(|hit| f32::from(hit.from)).collect()
    }
}

/// Clip and time of a track at `frame`.
fn cue(track: &[Cue], frame: f32, total: f32) -> (&str, f32) {
    let next = track.partition_point(|cue| f32::from(cue.0) <= frame);
    let Cue(start, clip, from, to) = &track[next.saturating_sub(1)];
    let start = f32::from(*start);
    let end = track.get(next).map_or(total, |cue| f32::from(cue.0));
    (
        clip,
        ramp(*from, *to, (frame - start) / (end - start).max(1.0)),
    )
}

/// Value of a curve through points at given frames.
pub fn curve(points: &[(u16, f32)], frame: f32) -> f32 {
    let next = points.partition_point(|point| f32::from(point.0) <= frame);
    match (next.checked_sub(1).map(|i| points[i]), points.get(next)) {
        (Some((x0, a)), Some(&(x1, b))) => {
            let part = (frame - f32::from(x0)) / f32::from(x1 - x0).max(1.0);
            ramp(a, b, part * part * (3.0 - 2.0 * part))
        }
        (Some((_, a)), None) | (None, Some(&(_, a))) => a,
        (None, None) => 0.0,
    }
}

/// Runs from `from` to `to` and back, over and over.
fn swing(from: f32, to: f32, time: f32) -> f32 {
    let part = (time / (to - from)).rem_euclid(2.0);
    ramp(from, to, if part > 1.0 { 2.0 - part } else { part })
}

/// Chooses the pose. `clock` only drives breathing and swaying.
fn pose<'a>(sim: &Sim, who: usize, looks: &'a Looks, clock: f32, now: Moment) -> Pose<'a> {
    let (fighter, def, look) = (&sim.state.fighters[who], &sim.defs[who], &looks.0[who]);
    let frame = now.frame;
    let at = |clip, time| Pose {
        clip,
        time,
        crouch: 0.0,
    };
    let travelled = now.x * fighter.facing as f32;
    let crouch = if fighter.ducking(def) { 1.0 } else { 0.0 };
    let phase_frame = now.phase_frame;
    match fighter.action {
        Action::Idle if sim.state.phase == Phase::Intro && sim.state.round == 1 => {
            let (clip, from, to) = &look.intro;
            at(clip, ramp(*from, *to, phase_frame / 84.0))
        }
        Action::Idle => match &look.idle {
            Some((clip, from, to)) => at(clip, swing(*from, *to, clock * 0.45)),
            None => at("idle", clock),
        },
        Action::Victory => {
            let (clip, from, to) = &look.victory;
            at(clip, swing(*from, *to, (phase_frame / 60.0 - 0.3).max(0.0)))
        }
        // Steps follow the distance, so the feet do not slide.
        Action::Walk(dir) if dir > 0 => at("advance", travelled / STRIDE.0),
        Action::Walk(_) => at("retreat", -travelled / STRIDE.1),
        Action::Dash(dir) if dir > 0 => at("run", travelled / STRIDE.2),
        Action::Dash(_) => at("jump", ramp(0.62, 1.2, frame / 20.0)),
        Action::Crouch => at("crouch", swing(1.0, 2.2, clock * 0.4)),
        Action::JumpSquat(_) => at("jump", ramp(0.2, 0.5, frame / 4.0)),
        Action::Land(_) => at("jump", 1.35),
        // Legs tuck on the way up and reach for the floor on the way down.
        Action::Jump if fighter.vy > 0 => {
            let speed = now.vy / def.jump_speed as f32;
            at("jump", ramp(0.88, 0.56, speed))
        }
        Action::Jump => {
            let speed = -now.vy / def.jump_speed as f32;
            at("jump", ramp(0.88, 1.2, speed))
        }
        Action::Block { .. } => Pose {
            crouch: crouch * 0.6,
            ..at("block", 0.2)
        },
        Action::BlockStun { time, .. } => Pose {
            crouch: crouch * 0.6,
            ..at("block", ramp(1.2, 2.2, frame / f32::from(time.max(1))))
        },
        Action::Breaker => at("taunt", ramp(2.2, 3.0, frame / 24.0)),
        Action::Rise => {
            let (clip, from, to) = &look.intro;
            at(clip, ramp(*from, *to, frame / f32::from(RISE_TIME)))
        }
        Action::Attack(i) => {
            let mv = &def.moves[i];
            let strike = look.strike(mv.clip.as_deref().unwrap_or(&mv.id));
            let time = strike_time(strike, frame, &hit_frames(mv), mv.total.into());
            Pose {
                crouch: crouch * 0.45,
                ..at(&strike.clip, time)
            }
        }
        Action::Throwing(i) => {
            let mv = &def.moves[i];
            let strike = look.hold(mv.clip.as_deref().unwrap_or(&mv.id));
            let times = mv.throw.map(|t| (t.release, t.total));
            let (release, total) = times.unwrap_or((15, 30));
            let time = strike_time(strike, frame, &[release.into()], total.into());
            at(&strike.clip, time)
        }
        Action::Held => at("strangled", ramp(1.6, 2.4, frame / 40.0)),
        Action::Tech => at("hit", ramp(0.8, 2.4, frame / 20.0)),
        Action::HitStun(time) => {
            let part = frame / f32::from(time.max(1));
            // Every other blow of a combo bends the body forward.
            let (clip, snap, peak, end) = if fighter.combo_hits % 2 == 0 {
                ("hit_body", 0.3, 0.75, 1.55)
            } else {
                ("hit", 0.55, 1.1, 2.4)
            };
            let time = if part < 0.3 {
                ramp(snap, peak, part / 0.3)
            } else {
                ramp(peak, end, (part - 0.3) / 0.7)
            };
            at(clip, time)
        }
        Action::Launched if fighter.vy > 0 => at("launch", ramp(0.0, 0.36, frame / 10.0)),
        Action::Launched => at("launch", ramp(0.6, 0.36, now.y / 700.0)),
        // Finished on the feet: first the knees, then the floor.
        Action::Dead
            if matches!(sim.state.phase, Phase::MatchOver(_)) && frame <= phase_frame + 1.0 =>
        {
            at("fall_front", ramp(0.9, 2.95, frame / 110.0))
        }
        Action::Down | Action::Dead => at("launch", ramp(0.65, 1.5, frame / 24.0)),
        Action::GetUp => at("get_up", ramp(4.5, 6.0, frame / 22.0)),
        Action::Dazed => at("hit", 1.3 + 0.35 * (clock * 2.2).sin()),
        Action::Damning(_) | Action::Damned(_) => {
            let Some((winner, scene, _)) = current_scene(sim, looks) else {
                return at("idle", clock);
            };
            let track = if who == winner {
                &scene.winner
            } else {
                &scene.loser
            };
            let total = match sim.state.fighters[1 - winner].action {
                Action::Damned(index) => sim.defs[winner].finisher(index).total,
                _ => 1,
            };
            let (clip, time) = cue(track, frame, total.into());
            at(clip, time)
        }
    }
}

fn animate(
    fight: Res<Match>,
    looks: Res<Looks>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut bodies: Query<(&Body, &mut Animator)>,
    mut players: Query<&mut AnimationPlayer>,
    mut last: Local<u32>,
) {
    let tick = fight.sim.state.tick;
    let stepped = std::mem::replace(&mut *last, tick) != tick;
    // Single steps through a paused fight change the pose although no time passes.
    let delta = if time.delta_secs() == 0.0 && stepped {
        1.0 / 60.0
    } else {
        time.delta_secs()
    };
    for (Body { who, .. }, mut animator) in &mut bodies {
        let animator = &mut *animator;
        let Ok(mut player) = players.get_mut(animator.player) else {
            continue;
        };
        // The players do not breathe in step.
        let clock = time.elapsed_secs() + *who as f32 * 0.7;
        let pose = pose(
            &fight.sim,
            *who,
            &looks,
            clock,
            fight.moment(*who, fixed.overstep_fraction()),
        );
        let length = fade_length(fight.sim.state.fighters[*who].action);
        for (name, &(node, duration)) in &animator.clips {
            let (target, seek) = match name.as_str() {
                name if name == pose.clip => {
                    let time = match name {
                        "idle" => pose.time.rem_euclid(duration),
                        "advance" | "retreat" | "run" => pose.time.rem_euclid(1.0) * duration,
                        _ => pose.time.clamp(0.0, duration),
                    };
                    (1.0 - pose.crouch, Some(time))
                }
                "crouch" if pose.crouch > 0.0 => (pose.crouch, Some(1.4)),
                _ => (0.0, None),
            };
            let Some(active) = player.animation_mut(node) else {
                continue;
            };
            let fade = animator.fades.entry(node).or_default();
            active.set_weight(fade.step(active.weight(), target, delta, length));
            if let Some(seek) = seek {
                active.seek_to(seek);
            }
        }
    }
}

/// Hides fighters while they step through space.
fn vanish(
    fight: Res<Match>,
    looks: Res<Looks>,
    options: Res<Options>,
    mut bodies: Query<(&Body, &mut Visibility)>,
) {
    let scene = current_scene(&fight.sim, &looks);
    for (body, mut visibility) in &mut bodies {
        let fighter = &fight.sim.state.fighters[body.who];
        let gone = match fighter.action {
            Action::Attack(i) => fight.sim.defs[body.who].moves[i].warp.is_some_and(|warp| {
                (warp.at.saturating_sub(4)..warp.at + 3).contains(&fighter.frame)
            }),
            Action::Damned(_) => {
                scene.is_some_and(|(_, scene, frame)| scene.gone(frame, options.gore))
            }
            Action::Damning(_) => scene
                .is_some_and(|(_, scene, frame)| (scene.absent.0..scene.absent.1).contains(&frame)),
            _ => false,
        };
        visibility.set_if_neq(if gone || options.empty {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// Shows spectral weapons only while they are used, and removes severed heads. Behind the curtain
/// everything is shown, so that the shaders of rare parts are ready when they are needed.
fn show_parts(
    fight: Res<Match>,
    ready: Res<crate::loading::Ready>,
    looks: Res<Looks>,
    options: Res<Options>,
    parts: Query<(Entity, &Part)>,
    mut commands: Commands,
) {
    let beheaded = current_scene(&fight.sim, &looks)
        .filter(|(_, scene, frame)| scene.severed(*frame, options.gore))
        .map(|(winner, ..)| 1 - winner);
    for (entity, part) in &parts {
        let visible = match part.kind {
            PartKind::Weapon => {
                let look = &looks.0[part.who];
                !thrown(&fight.sim, part.who, look) && !look.spectral
                    || look.spectral
                        && (current_strike(&fight.sim, part.who, look).is_some_and(|s| s.weapon)
                            || current_scene(&fight.sim, &looks).is_some_and(|(who, scene, at)| {
                                who == part.who && (scene.weapon.0..scene.weapon.1).contains(&at)
                            }))
            }
            PartKind::Head => beheaded != Some(part.who),
            PartKind::Stump => beheaded == Some(part.who),
            PartKind::LooseHead => false,
        };
        commands.entity(entity).insert(if visible || !ready.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Bends a limb so that its end comes closer to `target`. `weight` goes from 0 to 1.
fn bend(
    bones: &mut Bones,
    roots: &Query<&Transform, With<Body>>,
    joints: [Entity; 3],
    target: Vec3,
    weight: f32,
) {
    let places = joints.map(|joint| world(bones, roots, joint));
    let [root, middle, end] = places.map(|place| place.translation());
    let (upper, lower) = (root.distance(middle), middle.distance(end));
    let aim = end.lerp(target, weight) - root;
    let reach = aim
        .length()
        .clamp((upper - lower).abs() + 0.01, (upper + lower) * 0.995);
    let Some(aim) = aim.try_normalize() else {
        return;
    };
    let side = (middle - root)
        .reject_from_normalized(aim)
        .try_normalize()
        .unwrap_or_else(|| aim.any_orthonormal_vector());
    let along = (upper * upper + reach * reach - lower * lower) / (2.0 * reach);
    let across = (upper * upper - along * along).max(0.0).sqrt();
    let new_middle = root + aim * along + side * across;
    let new_end = root + aim * reach;
    let turn = |from: Vec3, to: Vec3| {
        Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y))
    };
    let first = turn(middle - root, new_middle - root);
    let second = turn(first * (end - middle), new_end - new_middle);
    // The turn of a joint, expressed in the space of its parent.
    for (joint, place, delta) in [
        (joints[0], places[0], first),
        (joints[1], places[1], first.inverse() * second * first),
    ] {
        if let Ok((mut transform, _)) = bones.get_mut(joint) {
            let parent = place.rotation() * transform.rotation.inverse();
            transform.rotation = parent.inverse() * delta * parent * transform.rotation;
        }
    }
}

/// Turns the hand of `weapon` so that the weapon points along `aim`.
fn point(bones: &mut Bones, root: Quat, weapon: Entity, aim: Vec3, weight: f32) {
    // Rotations from the hand up to the body.
    let Ok((own, Some(hand))) = bones.get(weapon) else {
        return;
    };
    let (hand, mut blade) = (hand.parent(), own.rotation);
    let mut above = Quat::IDENTITY;
    let mut next = Some(hand);
    while let Some(entity) = next {
        let Ok((transform, parent)) = bones.get(entity) else {
            break;
        };
        blade = transform.rotation * blade;
        if entity != hand {
            above = transform.rotation * above;
        }
        next = parent.map(ChildOf::parent);
    }
    let (above, blade) = (root * above, root * blade);
    let turn = Quat::from_rotation_arc((blade * Vec3::Y).normalize(), aim.normalize());
    let turn = Quat::IDENTITY.slerp(turn, weight);
    if let Ok((mut transform, _)) = bones.get_mut(hand) {
        transform.rotation = above.inverse() * turn * above * transform.rotation;
    }
}

/// All parts of the models below their roots.
pub type Bones<'w, 's> =
    Query<'w, 's, (&'static mut Transform, Option<&'static ChildOf>), Without<Body>>;

/// Place of a bone in this picture, before Bevy has worked it out.
pub fn world(
    bones: &Bones,
    roots: &Query<&Transform, With<Body>>,
    bone: Entity,
) -> GlobalTransform {
    let mut matrix = GlobalTransform::IDENTITY;
    let mut next = Some(bone);
    while let Some(entity) = next {
        if let Ok((transform, parent)) = bones.get(entity) {
            matrix = *transform * matrix;
            next = parent.map(ChildOf::parent);
        } else {
            if let Ok(transform) = roots.get(entity) {
                matrix = *transform * matrix;
            }
            next = None;
        }
    }
    matrix
}

/// How far a fighter turns toward the opponent, and how a hit throws the upper body back.
#[derive(Component, Default)]
pub struct Poise {
    /// Weight of looking at the opponent, eased.
    look: f32,
    /// Lean from hits, as a turn around an axis in the arena, and its speed.
    flinch: Vec3,
    speed: Vec3,
}

/// Most a fighter turns head and chest toward the opponent, in radians.
const LOOK: f32 = 0.45;
/// Stiffness and damping of the flinch: it is over after about a quarter of a second.
const SPRING: (f32, f32) = (20.0, 0.55);

/// How much a fighter in `action` looks at the opponent.
fn look_weight(action: Action) -> f32 {
    match action {
        Action::Idle
        | Action::Walk(_)
        | Action::Crouch
        | Action::Dash(_)
        | Action::JumpSquat(_)
        | Action::Jump
        | Action::Land(_)
        | Action::Block { .. } => 1.0,
        Action::Attack(_) | Action::Throwing(_) | Action::HitStun(_) | Action::BlockStun { .. } => {
            0.4
        }
        _ => 0.0,
    }
}

/// One step of a damped spring that pulls `place` back to zero.
fn spring(place: &mut Vec3, speed: &mut Vec3, delta: f32) {
    let (stiff, damping) = SPRING;
    // Small steps keep it steady when a picture takes long.
    let steps = (delta / (1.0 / 240.0)).ceil().max(1.0);
    let dt = delta / steps;
    for _ in 0..steps as u32 {
        let pull = -stiff * stiff * *place - 2.0 * damping * stiff * *speed;
        *speed += pull * dt;
        *place += *speed * dt;
    }
}

/// Turns a bone by `turn`, given in the arena.
fn turn_bone(bones: &mut Bones, roots: &Query<&Transform, With<Body>>, bone: Entity, turn: Quat) {
    let place = world(bones, roots, bone).rotation();
    if let Ok((mut transform, _)) = bones.get_mut(bone) {
        let parent = place * transform.rotation.inverse();
        transform.rotation = parent.inverse() * turn * parent * transform.rotation;
    }
}

/// Fighters turn head and chest toward the opponent, and hits throw the upper body back. Runs
/// after the clips and before the hands are placed, so that weapons and grips follow.
fn sway(
    fight: Res<Match>,
    time: Res<Time>,
    save: Res<Save>,
    mut events: MessageReader<FightEvent>,
    mut bodies: Query<(&Body, &Animator, &mut Poise)>,
    roots: Query<&Transform, With<Body>>,
    mut bones: Bones,
) {
    let delta = time.delta_secs();
    for FightEvent(event) in events.read() {
        if let devilish_sim::Event::Hit {
            attacker, heavy, ..
        } = *event
        {
            let away = (fight.sim.state.fighters[1 - attacker].x
                - fight.sim.state.fighters[attacker].x)
                .signum() as f32;
            for (body, _, mut poise) in &mut bodies {
                if body.who != attacker {
                    // Back, away from the attacker: a turn around the depth axis.
                    let kick = if heavy { 7.0 } else { 4.0 };
                    poise.speed += Vec3::Z * (-away * kick);
                }
            }
        }
    }
    let frozen = fight.sim.state.hit_stop > 0;
    let necks: Vec<_> = bodies
        .iter()
        .map(|(body, animator, _)| (body.who, animator.neck))
        .collect();
    for (body, animator, mut poise) in &mut bodies {
        let poise = &mut *poise;
        let fighter = &fight.sim.state.fighters[body.who];
        spring(&mut poise.flinch, &mut poise.speed, delta);
        let mut lean = poise.flinch;
        if frozen && !save.settings.calm && matches!(fighter.action, Action::HitStun(_)) {
            // A shiver while the impact holds everyone still.
            lean.z += 0.02 * (time.elapsed_secs() * 70.0).sin();
        }
        let wanted = look_weight(fighter.action);
        poise.look += (wanted - poise.look) * (1.0 - (-delta * 8.0).exp());
        let mut turn = Quat::IDENTITY;
        let other = necks.iter().find(|(who, _)| *who != body.who);
        if poise.look > 0.01
            && let (Some(face), Some(&(_, neck))) = (animator.face, other)
        {
            let face = world(&bones, &roots, face);
            let target = world(&bones, &roots, neck).translation();
            let ahead = face.rotation() * Vec3::Z;
            let way = (target - face.translation()).normalize_or(ahead);
            // Never twist round to look backwards.
            let facing = ((ahead.dot(way) - 0.2) / 0.4).clamp(0.0, 1.0);
            let (axis, angle) = Quat::from_rotation_arc(ahead, way).to_axis_angle();
            turn = Quat::from_axis_angle(axis, angle.min(LOOK) * poise.look * facing);
        }
        if lean.length_squared() < 1e-6 && turn == Quat::IDENTITY {
            continue;
        }
        let lean = Quat::from_scaled_axis(lean);
        // Shared out along the spine: the neck takes most of the look, the chest most of the lean.
        for (bone, (looks, leans)) in
            animator
                .spine
                .into_iter()
                .zip([(0.25, 0.4), (0.25, 0.35), (0.5, 0.25)])
        {
            let part = Quat::IDENTITY.slerp(turn, looks) * Quat::IDENTITY.slerp(lean, leans);
            turn_bone(&mut bones, &roots, bone, part);
        }
    }
}

/// Moves hands and feet from where the clip has them to where they have to be.
pub fn place_limbs(
    fight: Res<Match>,
    looks: Res<Looks>,
    fixed: Res<Time<Fixed>>,
    bodies: Query<(Entity, &Body, &Animator)>,
    roots: Query<&Transform, With<Body>>,
    heads: Query<&GlobalTransform>,
    mut bones: Bones,
) {
    let blend = fixed.overstep_fraction();
    for (entity, body, animator) in &bodies {
        let who = body.who;
        let Ok(root) = roots.get(entity) else {
            continue;
        };
        let fighter = &fight.sim.state.fighters[who];
        let frame = fight.moment(who, blend).frame;
        if let (Action::Attack(i), Some(strike)) = (
            fighter.action,
            current_strike(&fight.sim, who, &looks.0[who]),
        ) && let Some((limb, forward, up)) = strike.reach
        {
            let mv = &fight.sim.defs[who].moves[i];
            let hit = hit_frames(mv)[0];
            let weight = ((frame - hit + 5.0) / 5.0).min((hit + 10.0 - frame) / 7.0);
            let target = root.transform_point(Vec3::new(0.0, up, forward));
            if weight > 0.0 {
                let joints = animator.limbs[&limb];
                bend(&mut bones, &roots, joints, target, weight.min(1.0));
            }
        }
        let strike = current_strike(&fight.sim, who, &looks.0[who]);
        let aimed = match (fighter.action, strike) {
            (Action::Idle, _) => looks.0[who].guard.map(|aim| (aim, frame / 8.0)),
            (Action::Attack(i), Some(strike)) => strike.point.map(|aim| {
                let hit = hit_frames(&fight.sim.defs[who].moves[i])[0];
                (
                    aim,
                    ((frame - hit + 8.0) / 6.0).min((hit + 22.0 - frame) / 10.0),
                )
            }),
            (Action::Damning(_), _) => {
                shown_scene(&fight, &looks, blend).and_then(|(_, scene, frame)| {
                    let (from, to, aim) = scene.aim?;
                    let (from, to) = (f32::from(from), f32::from(to));
                    Some((aim, ((frame - from) / 10.0).min((to - frame) / 14.0)))
                })
            }
            _ => None,
        };
        if let (Some(((forward, up), weight)), Some(weapon)) = (aimed, animator.weapon)
            && weight > 0.0
        {
            let aim = root.rotation * Vec3::new(0.0, up, forward);
            point(&mut bones, root.rotation, weapon, aim, weight.min(1.0));
        }
        let hold = match (fighter.action, shown_scene(&fight, &looks, blend)) {
            (Action::Throwing(i), _) => {
                let mv = &fight.sim.defs[who].moves[i];
                let gripping =
                    current_strike(&fight.sim, who, &looks.0[who]).is_some_and(|s| s.grip);
                mv.throw
                    .filter(|_| gripping)
                    .map(|throw| (frame + 8.0, (0, throw.release)))
            }
            (Action::Damning(_), Some((winner, scene, frame))) if winner == who => {
                Some((frame, scene.grip))
            }
            _ => None,
        };
        if let Some((frame, grip)) = hold
            && let Some((.., other)) = bodies.iter().find(|(_, body, _)| body.who != who)
            && let Ok(neck) = heads.get(other.neck)
        {
            let (from, to) = (f32::from(grip.0), f32::from(grip.1));
            let weight = ((frame - from) / 14.0).min((to - frame) / 10.0);
            if weight > 0.0 {
                // The palm in front of the throat, not inside it.
                let palm = neck.translation() - root.rotation * Vec3::new(0.0, 0.0, 0.13);
                let joints = animator.limbs[&Limb::LeftArm];
                bend(&mut bones, &roots, joints, palm, weight.min(1.0));
            }
        }
    }
}

fn flash(
    time: Res<Time>,
    mut bodies: Query<(&mut Body, &Animator)>,
    mut materials: ResMut<Assets<Surface>>,
) {
    for (mut body, animator) in &mut bodies {
        if body.flash <= 0.0 {
            continue;
        }
        body.flash = (body.flash - time.delta_secs() * 7.0).max(0.0);
        for (handle, ..) in &animator.materials {
            if let Some(mut material) = materials.get_mut(handle) {
                material.base.emissive = LinearRgba::rgb(1.0, 0.25, 0.08) * (body.flash * 0.13);
            }
        }
    }
}

/// Frozen, charred or dried victims.
fn change_skin(
    fight: Res<Match>,
    looks: Res<Looks>,
    bodies: Query<(&Body, &Animator)>,
    mut materials: ResMut<Assets<Surface>>,
    mut before: Local<f32>,
) {
    let scene = current_scene(&fight.sim, &looks);
    let change = scene.and_then(|(winner, scene, frame)| {
        let (skin, strength) = scene.skin.as_ref()?;
        Some((1 - winner, *skin, curve(strength, frame.into())))
    });
    let (who, skin, strength) = change.unwrap_or((2, Skin::Dry, 0.0));
    if strength == 0.0 && *before == 0.0 {
        return;
    }
    *before = strength;
    let (tone, glow, smooth) = match skin {
        Skin::Ice => ([0.75, 1.15, 1.6], [0.035, 0.10, 0.19], 0.12),
        Skin::Ash => ([0.06, 0.05, 0.05], [0.05, 0.008, 0.0], 0.95),
        Skin::Dry => ([0.75, 0.68, 0.55], [0.012, 0.010, 0.006], 0.95),
    };
    for (body, animator) in &bodies {
        let strength = if body.who == who { strength } else { 0.0 };
        for (handle, color, rough) in &animator.materials {
            if let Some(mut material) = materials.get_mut(handle) {
                let mix = |own: f32, i: usize| own * ramp(1.0, tone[i], strength);
                material.base.base_color =
                    LinearRgba::rgb(mix(color.red, 0), mix(color.green, 1), mix(color.blue, 2))
                        .into();
                material.base.perceptual_roughness = ramp(*rough, smooth, strength);
                material.base.emissive = LinearRgba::rgb(glow[0], glow[1], glow[2]) * strength;
            }
        }
    }
}

/// Eyes, gems and runes: the more Sin a fighter has gathered, the brighter. The dead go dark.
fn shine(
    fight: Res<Match>,
    bodies: Query<(&Body, &Animator)>,
    mut materials: ResMut<Assets<Surface>>,
) {
    for (body, animator) in &bodies {
        let fighter = &fight.sim.state.fighters[body.who];
        let gathered = fighter.meter as f32 / MAX_METER as f32;
        let wanted = match fighter.action {
            Action::Damned(_) => 0.25,
            _ if fighter.health <= 0 => 0.25,
            _ => 2.6 + 5.0 * gathered,
        };
        for (handle, ..) in &animator.materials {
            let shown = materials.get(handle).map(|it| it.extension.glow.x);
            // Changing a material costs time, so do it in steps.
            if shown.is_some_and(|shown| (shown - wanted).abs() > 0.1)
                && let Some(mut material) = materials.get_mut(handle)
            {
                material.extension.glow.x = wanted;
            }
        }
    }
}

/// The eyes follow the opponent, narrow in pain and close when it is over.
fn look(
    fight: Res<Match>,
    time: Res<Time>,
    bodies: Query<(&Body, &Animator)>,
    faces: Query<&GlobalTransform>,
    mut materials: ResMut<Assets<Surface>>,
    mut states: Local<[Vec3; 2]>,
) {
    for (body, animator) in &bodies {
        let Some((eyes, face)) = &animator.eyes else {
            continue;
        };
        let other = bodies.iter().find(|(other, _)| other.who != body.who);
        let target = other.and_then(|(_, other)| faces.get(other.neck).ok());
        let (Ok(face), Some(target)) = (faces.get(*face), target) else {
            continue;
        };
        let fighter = &fight.sim.state.fighters[body.who];
        let over = fighter.health <= 0 || matches!(fighter.action, Action::Damned(_));
        // Seen from the face: to its left, up and ahead.
        let way = face.rotation().inverse() * (target.translation() - face.translation());
        let way = way.normalize_or(Vec3::Z);
        let aim = if over || way.z < 0.1 {
            Vec2::ZERO
        } else {
            Vec2::new(way.x.clamp(-0.36, 0.36), way.y.clamp(-0.2, 0.2))
        };
        let lids = match fighter.action {
            Action::Dead => 1.0,
            Action::Down if fighter.health <= 0 => 1.0,
            Action::HitStun(_) | Action::Launched => 0.55,
            Action::Dazed | Action::Damned(_) => 0.4,
            Action::Attack(_) | Action::Throwing(_) => 0.16,
            _ => 0.0,
        };
        let state = &mut states[body.who];
        state.smooth_nudge(&aim.extend(lids), 14.0, time.delta_secs());
        // Half, because the picture of the eye is two radii wide. Its rows count downwards.
        let wanted = Vec4::new(
            state.x * 0.5,
            state.y * -0.5,
            1.0,
            f32::from(u8::from(over)),
        );
        let shown = materials
            .get(eyes)
            .map(|it| (it.extension.eyes, it.extension.lids.x));
        // Changing a material costs time, so do it in steps.
        if shown.is_some_and(|(eyes, lids)| {
            eyes.distance(wanted) > 0.012 || (lids - state.z).abs() > 0.04
        }) && let Some(mut material) = materials.get_mut(eyes)
        {
            material.extension.eyes = wanted;
            material.extension.lids.x = state.z;
        }
    }
}

/// Wings fold at rest, spread in the air and in attacks, and always move a little.
fn move_wings(
    fight: Res<Match>,
    time: Res<Time>,
    bodies: Query<(&Body, &Animator)>,
    places: Query<&GlobalTransform>,
    mut wings: Query<(&mut Wing, &mut Transform)>,
) {
    // How much each fighter lies on the floor: 0 upright or in the air, 1 flat.
    let mut lying = [0.0; 2];
    // Face down, the wings sink to both sides of the body.
    let mut prone = [false; 2];
    for (body, animator) in &bodies {
        if let Ok([neck, hips]) = places.get_many([animator.neck, animator.hips]) {
            prone[body.who] = (hips.rotation() * Vec3::Z).y < -0.3;
            let (neck, hips) = (neck.translation(), hips.translation());
            let upright = (neck - hips).normalize_or(Vec3::Y).y.abs();
            let low = 1.0 - ((neck.y.max(hips.y) - 0.45) / 0.35).clamp(0.0, 1.0);
            lying[body.who] = low * (1.0 - ((upright - 0.4) / 0.3).clamp(0.0, 1.0));
        }
    }
    for (mut wing, mut transform) in &mut wings {
        let fighter = &fight.sim.state.fighters[wing.who];
        let floor = if prone[wing.who] { 3.0 } else { 2.0 };
        let target = match fighter.action {
            Action::Jump
            | Action::Launched
            | Action::Victory
            | Action::Breaker
            | Action::Rise
            | Action::Damning(_) => 1.0,
            Action::Attack(_) | Action::Throwing(_) | Action::Dash(_) => 0.55,
            Action::HitStun(_) | Action::Dazed => 0.35,
            // Flat on the floor.
            Action::Down | Action::Dead => floor,
            // Slack while the body stands, hangs or falls.
            Action::Damned(_) => ramp(0.3, floor, lying[wing.who]),
            _ => 0.0,
        };
        wing.spread.smooth_nudge(&target, 9.0, time.delta_secs());
        let sway = (time.elapsed_secs() * 1.7).sin() * 0.05;
        let flat = (wing.spread - 1.0).max(0.0) * 0.4;
        let fold = ramp(1.15, 0.15, wing.spread) - flat + sway;
        transform.rotation = wing.rest * Quat::from_rotation_y(fold * wing.side);
    }
}

/// The tail hangs with a raised tip and swings to and fro, faster in attacks.
fn move_tail(
    fight: Res<Match>,
    time: Res<Time>,
    mut tails: Query<(&Tail, &mut Transform)>,
    mut clock: Local<[(f32, f32); 2]>,
) {
    for (who, (phase, wildness)) in clock.iter_mut().enumerate() {
        let target = match fight.sim.state.fighters[who].action {
            Action::Attack(_) | Action::Throwing(_) | Action::Victory => 1.0,
            Action::Down | Action::Dead | Action::Damned(_) => -1.0,
            Action::Idle | Action::Walk(_) => 0.0,
            _ => 0.4,
        };
        wildness.smooth_nudge(&target, 7.0, time.delta_secs());
        *phase += time.delta_secs() * (1.8 + wildness.max(0.0) * 5.0);
    }
    for (tail, mut transform) in &mut tails {
        let (phase, wildness) = clock[tail.who];
        let along = f32::from(tail.index);
        // Limp on the floor: the root turns towards the legs and nothing moves.
        let limp = (-wildness).max(0.0);
        let root = if tail.index == 0 { 0.75 * limp } else { 0.0 };
        let curl = -0.05 - 0.075 * along - 0.05 * wildness.max(0.0)
            + (phase * 0.7 - along * 0.5).sin() * 0.05;
        let curl = root + curl * (1.0 - limp);
        let sway = (phase - along * 0.65).sin() * (0.11 + 0.05 * wildness) * (1.0 - limp);
        transform.rotation = tail.rest * Quat::from_rotation_z(curl) * Quat::from_rotation_x(sway);
    }
}

/// True while the weapon has left the hand.
fn thrown(sim: &Sim, who: usize, look: &Look) -> bool {
    let moves = &sim.defs[who].moves;
    let throws = |i: usize| look.spell(&moves[i]) == Magic::Thrown;
    let fighter = &sim.state.fighters[who];
    let mut shots = sim.state.projectiles.iter();
    shots.any(|shot| shot.owner == who && throws(shot.move_index))
        || matches!(fighter.action, Action::Attack(i) if throws(i)
            && moves[i].projectile.as_ref().is_some_and(|shot| fighter.frame >= shot.spawn))
}

/// Draws thrown weapons in flight.
fn throw_weapon(
    mut commands: Commands,
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    looks: Res<Looks>,
    old: Query<Entity, With<Flying>>,
    parts: Query<(Entity, &Part)>,
    children: Query<&Children>,
    surfaces: Query<(&Mesh3d, &MeshMaterial3d<Surface>)>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    for shot in &fight.sim.state.projectiles {
        let mv = &fight.sim.defs[shot.owner].moves[shot.move_index];
        if looks.0[shot.owner].spell(mv) != Magic::Thrown {
            continue;
        }
        let weapon = |part: &Part| part.who == shot.owner && matches!(part.kind, PartKind::Weapon);
        let Some((weapon, _)) = parts.iter().find(|(_, part)| weapon(part)) else {
            continue;
        };
        let along = Vec3::X * shot.facing as f32;
        let turn = Quat::from_axis_angle(along, f32::from(shot.age) * 0.25)
            * Quat::from_rotation_arc(Vec3::Y, along);
        for part in children.iter_descendants(weapon).chain([weapon]) {
            if let Ok((mesh, material)) = surfaces.get(part) {
                commands.spawn((
                    Flying,
                    crate::mirror::both(),
                    mesh.clone(),
                    material.clone(),
                    Transform::from_translation(
                        fight.shot(shot, fixed.overstep_fraction()) - along * 0.8,
                    )
                    .with_rotation(turn)
                    .with_scale(Vec3::splat(0.01)),
                ));
            }
        }
    }
}

/// Textures come without smaller versions and would flicker at a distance.
/// The largest version is only worth its memory on the higher qualities.
fn add_mipmaps(
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    save: Res<Save>,
) {
    use bevy::image::{ImageFilterMode, ImageSampler};
    use bevy::render::render_resource::{TextureDimension, TextureFormat};
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        // Pictures of menus are drawn in their own size.
        let model = assets
            .get_path(*id)
            .is_some_and(|path| path.path().extension().is_some_and(|end| end == "glb"));
        let fits = |image: &Image| {
            let shape = &image.texture_descriptor;
            let (width, height) = (image.width(), image.height());
            let plain = width == height && width >= 256 && width.is_power_of_two();
            shape.mip_level_count == 1
                && shape.dimension == TextureDimension::D2
                && matches!(
                    shape.format,
                    TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
                )
                && shape.size.depth_or_array_layers == 1
                && (plain || model && width.min(height) >= 64)
                && image.data.is_some()
        };
        if !images.get(*id).is_some_and(fits) {
            continue;
        }
        let Some(mut image) = images.get_mut(*id) else {
            continue;
        };
        let size = [image.width() as usize, image.height() as usize];
        let side = size[0].max(size[1]);
        let light = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
        if let Some(data) = &mut image.data {
            append_mipmaps(data, size, light);
        }
        image.texture_descriptor.mip_level_count = side.ilog2() + 1;
        if side > 2048 && save.settings.quality < Quality::High {
            if let Some(data) = &mut image.data {
                data.drain(..size[0] * size[1] * 4);
            }
            image.texture_descriptor.size.width /= 2;
            image.texture_descriptor.size.height /= 2;
            image.texture_descriptor.mip_level_count -= 1;
        }
        if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
            sampler.mipmap_filter = ImageFilterMode::Linear;
            sampler.anisotropy_clamp = 8;
        }
    }
}

/// Between the numbers in a file and amounts of light. The numbers are spaced for the eye:
/// their plain average is darker than the pixels were.
struct Gamma {
    light: [u16; 256],
    number: Vec<u8>,
}

static GAMMA: LazyLock<Gamma> = LazyLock::new(|| Gamma {
    light: std::array::from_fn(|number| {
        (Srgba::gamma_function(number as f32 / 255.0) * 65535.0).round() as u16
    }),
    number: (0..=u16::MAX)
        .map(|light| {
            (Srgba::gamma_function_inverse(f32::from(light) / 65535.0) * 255.0).round() as u8
        })
        .collect(),
});

/// Appends all smaller versions of an RGBA image, on all cores. `light` marks colours.
fn append_mipmaps(data: &mut Vec<u8>, mut size: [usize; 2], light: bool) {
    let mut start = 0;
    while size != [1, 1] {
        let half = size.map(|side| (side / 2).max(1));
        let end = data.len();
        data.resize(end + half[0] * half[1] * 4, 0);
        let (large, small) = data.split_at_mut(end);
        let large = &large[start..];
        ComputeTaskPool::get_or_init(Default::default).scope(|scope| {
            for (band, rows) in small.chunks_mut(half[0] * 4 * ROWS).enumerate() {
                scope.spawn(async move { halve(large, size, band * ROWS, rows, light) });
            }
        });
        start = end;
        size = half;
    }
}

/// Rows of a picture that one task makes smaller.
const ROWS: usize = 64;

/// Fills rows of the picture of half the size, starting with row `first`.
fn halve(large: &[u8], [width, height]: [usize; 2], first: usize, rows: &mut [u8], light: bool) {
    let gamma = &*GAMMA;
    let half = (width / 2).max(1);
    // A single column or row is its own neighbour.
    let right = if width > 1 { 4 } else { 0 };
    let line = |y: usize| &large[y * width * 4..(y + 1) * width * 4];
    for (y, row) in rows.chunks_exact_mut(half * 4).enumerate() {
        let upper = 2 * (first + y);
        let (above, below) = (line(upper), line((upper + 1).min(height - 1)));
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            for (i, value) in pixel.iter_mut().enumerate() {
                let at = x * 8 + i;
                let four = [above[at], above[at + right], below[at], below[at + right]];
                *value = if light && i < 3 {
                    let sum: u32 = four
                        .iter()
                        .map(|&number| u32::from(gamma.light[usize::from(number)]))
                        .sum();
                    gamma.number[(sum / 4) as usize]
                } else {
                    (four.iter().map(|&number| u16::from(number)).sum::<u16>() / 4) as u8
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_fade_smoothly_and_at_their_own_pace() {
        // Attacks blend in faster than walking.
        assert!(fade_length(Action::Attack(0)) < fade_length(Action::Walk(1)));
        assert!(fade_length(Action::HitStun(9)) < fade_length(Action::Idle));
        let mut fade = Fade::default();
        let (mut weight, mut last_step) = (0.0, 0.0);
        let mut steps = Vec::new();
        for _ in 0..12 {
            let next = fade.step(weight, 1.0, 1.0 / 60.0, 0.16);
            steps.push(next - weight);
            last_step = next - weight;
            assert!(next >= weight && next <= 1.0);
            weight = next;
        }
        assert!((weight - 1.0).abs() < 1e-5, "{weight}");
        // Eased: slow start, faster middle, slow end.
        assert!(steps[0] < steps[4] && last_step < steps[4]);
        // A new goal starts from where the weight is, without a jump.
        let back = fade.step(weight, 0.0, 1.0 / 60.0, 0.16);
        assert!(back < weight && weight - back < 0.05);
        // A deeper crouch only moves the goal.
        let mut crouch = Fade::default();
        let full = (0..20).fold(0.0, |w, _| crouch.step(w, 0.5, 0.02, 0.1));
        let deeper = crouch.step(full, 0.6, 0.02, 0.1);
        assert!((deeper - 0.6).abs() < 1e-5);
    }

    #[test]
    fn a_flinch_dies_out() {
        let (mut place, mut speed) = (Vec3::ZERO, Vec3::Z * 7.0);
        let mut most: f32 = 0.0;
        for _ in 0..15 {
            spring(&mut place, &mut speed, 1.0 / 60.0);
            most = most.max(place.z.abs());
        }
        // A clear lean, but not a fall.
        assert!(most > 0.12 && most < 0.4, "{most}");
        for _ in 0..30 {
            spring(&mut place, &mut speed, 1.0 / 60.0);
        }
        assert!(place.length() < 0.01, "{place}");
        // A long picture does not blow it up.
        let (mut place, mut speed) = (Vec3::ZERO, Vec3::Z * 7.0);
        spring(&mut place, &mut speed, 0.5);
        assert!(place.length() < 0.4);
    }

    #[test]
    fn fighters_look_only_while_they_stand_and_fight() {
        assert_eq!(look_weight(Action::Idle), 1.0);
        assert!(look_weight(Action::Attack(0)) < 1.0);
        for away in [
            Action::Down,
            Action::Launched,
            Action::Damned(0),
            Action::Dead,
        ] {
            assert_eq!(look_weight(away), 0.0);
        }
    }

    #[test]
    fn a_dye_changes_cloth_but_not_skin() {
        let dye = Dye {
            hue: 120.0,
            lift: 1.0,
            tint: (1.0, 1.0, 1.0),
        };
        // Red cloth, pale skin, grey iron.
        let before = [200, 0, 0, 255, 220, 170, 140, 255, 90, 90, 90, 255];
        let mut after = before;
        dye.apply(&mut after);
        assert!(after[1] > 150 && after[0] < 60, "{after:?}");
        for i in 4..12 {
            assert!(after[i].abs_diff(before[i]) <= 12, "{after:?}");
        }
    }

    #[test]
    fn impact_is_shown_on_the_first_active_frame() {
        let strike = Strike {
            clip: "jab".into(),
            from: 0.2,
            hit: 0.5,
            more: vec![0.8],
            to: 1.0,
            weapon: false,
            reach: None,
            point: None,
            grip: false,
        };
        for (frame, time) in [(0.0, 0.2), (6.0, 0.5), (12.0, 0.8), (20.0, 1.0)] {
            assert_eq!(strike_time(&strike, frame, &[6.0, 12.0], 20.0), time);
        }
        assert_eq!(strike_time(&strike, 20.0, &[6.0], 20.0), 1.0);
    }

    #[test]
    fn tracks_change_clips_at_their_cues() {
        let track = [
            Cue(0, "walk".into(), 0.0, 1.0),
            Cue(10, "slash".into(), 0.5, 0.9),
        ];
        assert_eq!(cue(&track, 5.0, 20.0), ("walk", 0.5));
        assert_eq!(cue(&track, 10.0, 20.0), ("slash", 0.5));
        assert_eq!(cue(&track, 99.0, 20.0), ("slash", 0.9));
        assert_eq!(curve(&[(10, 0.0), (20, 1.0)], 15.0), 0.5);
        assert_eq!(curve(&[(10, 0.0), (20, 1.0)], 90.0), 1.0);
    }

    #[test]
    fn mipmaps_average_four_pixels() {
        let mut data: Vec<u8> = [0, 40, 80, 120].iter().flat_map(|&v| [v; 4]).collect();
        append_mipmaps(&mut data, [2, 2], false);
        assert_eq!(data.len(), 20);
        assert_eq!(data[16..], [60; 4]);
    }

    #[test]
    fn mipmaps_keep_every_row_in_place() {
        // More rows than one task handles; each pixel holds the number of its row.
        let side = 256;
        let mut data: Vec<u8> = (0..side).flat_map(|y| vec![y as u8; side * 4]).collect();
        append_mipmaps(&mut data, [side; 2], false);
        let half = &data[side * side * 4..];
        for y in 0..side / 2 {
            assert_eq!(usize::from(half[y * side * 2]), 2 * y);
            assert_eq!(usize::from(half[(y + 1) * side * 2 - 1]), 2 * y);
        }
    }

    #[test]
    fn mipmaps_keep_the_brightness_and_fit_any_shape() {
        // Black beside white gives half the light, which is a bright grey for the eye.
        let mut data: Vec<u8> = [0, 255].iter().flat_map(|&v| [v, v, v, 255]).collect();
        append_mipmaps(&mut data, [2, 1], true);
        assert_eq!(data[8..], [188, 188, 188, 255]);
        for size in [[1024, 512], [1536, 1536], [96, 65]] {
            let mut data = vec![100; size[0] * size[1] * 4];
            append_mipmaps(&mut data, size, true);
            let levels = size[0].max(size[1]).ilog2();
            let sides = |level: u32| size.map(|side| (side >> level).max(1));
            let pixels: usize = (0..=levels).map(|i| sides(i)[0] * sides(i)[1]).sum();
            assert_eq!(data.len(), pixels * 4);
            assert!(data.iter().all(|&v| v == 100));
        }
    }

    #[test]
    fn every_look_loads() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for entry in std::fs::read_dir(assets.join("fighters")).unwrap() {
            let path = entry.unwrap().path();
            let def = FighterDef::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
            let look = Look::load(&assets, &def).unwrap();
            assert!(assets.join(&look.model).exists(), "{}: no model", def.id);
        }
    }
}
