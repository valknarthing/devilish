//! Fighter definitions, loaded from `assets/fighters/<id>.ron`.
//!
//! All times are frames (1/60 s), all distances millimetres, all speeds millimetres per frame.

use std::collections::HashSet;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::collision::LocalBox;
use crate::input::Button;

/// Full meter. One segment is [`SEGMENT`].
pub const MAX_METER: i32 = 300;
/// One of the three seals of the Sin meter.
pub const SEGMENT: i32 = 100;

/// Everything that makes a fighter.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterDef {
    /// File name and save-game key.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Epithet shown on the versus screen.
    pub title: String,
    /// Starting health.
    pub health: i32,
    /// Forward walking speed.
    pub walk_forward: i32,
    /// Backward walking speed.
    pub walk_back: i32,
    /// Forward dash.
    pub dash_forward: Dash,
    /// Back dash.
    pub dash_back: Dash,
    /// Upward speed at the start of a jump.
    pub jump_speed: i32,
    /// Horizontal speed of a diagonal jump.
    pub jump_drift: i32,
    /// Extra jumps in the air.
    #[serde(default)]
    pub air_jumps: u8,
    /// Downward acceleration per frame.
    pub gravity: i32,
    /// Half the width that other fighters cannot enter.
    pub push_half: i32,
    /// Vulnerable boxes while standing.
    pub stand: Vec<LocalBox>,
    /// Vulnerable boxes while crouching.
    pub crouch: Vec<LocalBox>,
    /// Vulnerable boxes in the air.
    pub air: Vec<LocalBox>,
    /// How the computer plays this fighter.
    #[serde(default)]
    pub style: Style,
    /// What changes when this fighter is the endboss.
    #[serde(default)]
    pub boss: Option<BossDef>,
    /// All attacks.
    pub moves: Vec<MoveDef>,
    /// Ways to end a beaten opponent.
    #[serde(default)]
    pub damnations: Vec<DamnationDef>,
}

/// A finishing move. Only available while the loser of the match awaits judgment.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamnationDef {
    /// Unique within the fighter.
    pub id: String,
    /// Name in the move list.
    pub name: String,
    /// Command.
    pub trigger: Trigger,
    /// Smallest and largest distance from which it works.
    pub range: (i32, i32),
    /// Distance between both fighters during the scene.
    pub gap: i32,
    /// Frames until that distance is reached.
    pub approach: u16,
    /// Length of the scene.
    pub total: u16,
    /// Dramatic moments: frame and length of the impact freeze.
    pub beats: Vec<(u16, u8)>,
}

/// The finisher that works in every arena and for every fighter. What it looks like depends on
/// the arena, its command and timing do not.
pub static STAGE_KILL: LazyLock<DamnationDef> = LazyLock::new(|| DamnationDef {
    id: "stage".into(),
    name: "Stage kill".into(),
    trigger: Trigger {
        motion: vec![Dir::Down, Dir::Down],
        hold: None,
        button: Button::LK,
    },
    range: (0, 1500),
    gap: 820,
    approach: 24,
    total: 420,
    beats: vec![(40, 6), (112, 6), (200, 14)],
});

/// Habits of the computer player, from 0 to 100. 50 is average.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    /// Attacks instead of waiting.
    pub rush: u32,
    /// Keeps away and uses projectiles.
    pub zone: u32,
    /// Jumps.
    pub air: u32,
    /// Throws.
    pub grab: u32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            rush: 50,
            zone: 50,
            air: 50,
            grab: 50,
        }
    }
}

/// The second life of the endboss. It begins when the boss would lose the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossDef {
    /// Health of the second life in percent.
    pub health: i32,
    /// Damage in percent.
    pub damage: i32,
    /// Walking speed in percent.
    pub speed: i32,
    /// Meter gained every second.
    pub meter: i32,
}

/// A dash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dash {
    /// Speed while dashing.
    pub speed: i32,
    /// Duration.
    pub frames: u16,
}

/// Where a move can be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stance {
    /// On the ground, not holding down. Specials also come out while crouching.
    #[default]
    Stand,
    /// Holding down.
    Crouch,
    /// In the air.
    Air,
}

/// Category of a move. Decides cancels, meter and chip damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Punches, kicks and strings.
    #[default]
    Normal,
    /// Motion moves.
    Special,
    /// Infernal Wrath.
    Super,
}

/// A direction relative to the opponent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum Dir {
    Up,
    Down,
    Forward,
    Back,
}

/// What the player has to do.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    /// Directions tapped one after another before the button.
    #[serde(default)]
    pub motion: Vec<Dir>,
    /// Direction held while pressing the button.
    #[serde(default)]
    pub hold: Option<Dir>,
    /// The button.
    pub button: Button,
}

impl Trigger {
    /// More specific commands win over simpler ones.
    pub fn priority(&self) -> usize {
        self.motion.len() * 2 + usize::from(self.hold.is_some())
    }
}

/// How an attack must be blocked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Level {
    /// Misses crouching fighters.
    High,
    /// Blocked standing or crouching.
    #[default]
    Mid,
    /// Must be blocked crouching.
    Low,
    /// Must be blocked standing.
    Overhead,
    /// Cannot be blocked.
    Unblockable,
}

/// What a clean hit does to a grounded victim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Reaction {
    /// Hit stun on the feet.
    #[default]
    Stagger,
    /// Thrown into the air: forward and upward speed.
    Launch(i32, i32),
    /// Swept off the feet.
    Trip,
}

/// One strike of a move or projectile.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HitDef {
    /// First active frame, counted from the start of the move. Ignored for projectiles.
    #[serde(default)]
    pub from: u16,
    /// Last active frame.
    #[serde(default)]
    pub to: u16,
    /// The striking box.
    pub area: LocalBox,
    /// Damage before scaling.
    pub damage: i32,
    /// Blocking rule.
    #[serde(default)]
    pub level: Level,
    /// Stun on hit.
    pub hit_stun: u16,
    /// Stun on block.
    pub block_stun: u16,
    /// Freeze on contact, sells the impact.
    #[serde(default = "default_hit_stop")]
    pub hit_stop: u8,
    /// Initial speed the victim is pushed away with.
    #[serde(default = "default_push")]
    pub push: i32,
    /// Effect on a grounded victim.
    #[serde(default)]
    pub reaction: Reaction,
    /// Frames for which the victim moves at half speed afterwards.
    #[serde(default)]
    pub slow: u16,
    /// Share of the damage the attacker heals, in percent.
    #[serde(default)]
    pub heal: i32,
}

const fn default_hit_stop() -> u8 {
    7
}
const fn default_push() -> i32 {
    50
}

/// Movement during part of a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    /// First frame.
    pub from: u16,
    /// Last frame.
    pub to: u16,
    /// Forward speed.
    #[serde(default)]
    pub x: i32,
    /// Upward speed. Grounded moves that leave the floor land on their own.
    #[serde(default)]
    pub y: i32,
}

/// An inclusive range of frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Window(
    /// First frame.
    pub u16,
    /// Last frame.
    pub u16,
);

impl Window {
    /// True if `frame` is inside.
    pub const fn contains(self, frame: u16) -> bool {
        self.0 <= frame && frame <= self.1
    }
}

/// A grab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrowDef {
    /// Frames in which it can grab.
    pub active: Window,
    /// Maximum distance between both fighters' centres.
    pub range: i32,
    /// Frame of the hold at which the victim is released.
    pub release: u16,
    /// Total length of the hold for the attacker.
    pub total: u16,
    /// Damage on release.
    pub damage: i32,
    /// Forward and upward speed of the victim.
    pub launch: (i32, i32),
    /// Share of the damage the attacker heals, in percent.
    #[serde(default)]
    pub heal: i32,
    /// Grabs opponents in the air instead of on the ground.
    #[serde(default)]
    pub air: bool,
}

/// A stance that turns an opponent's strike against them. Projectiles and throws still work.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CounterDef {
    /// Frames in which a strike is caught.
    pub window: Window,
    /// Move that answers it.
    pub into: String,
}

/// Vanishing and appearing behind the opponent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarpDef {
    /// Frame of the jump.
    pub at: u16,
    /// Distance to the opponent afterwards.
    pub distance: i32,
}

/// A projectile created by a move.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileDef {
    /// Frame of the move in which it appears.
    pub spawn: u16,
    /// Start position, forward and up from the feet.
    pub offset: (i32, i32),
    /// Speed, forward and up.
    pub speed: (i32, i32),
    /// Downward acceleration.
    #[serde(default)]
    pub gravity: i32,
    /// Frames until it fades.
    pub lifetime: u16,
    /// What it does. The area is relative to the projectile.
    pub hit: HitDef,
}

/// One attack.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveDef {
    /// Unique within the fighter.
    pub id: String,
    /// Name in the move list.
    pub name: String,
    /// Command. Moves without one are only reached through `enhanced` or `counter`.
    #[serde(default)]
    pub trigger: Option<Trigger>,
    /// Where it can be used.
    #[serde(default)]
    pub stance: Stance,
    /// Category.
    #[serde(default)]
    pub kind: Kind,
    /// Total length.
    pub total: u16,
    /// Strikes. Each can connect once.
    #[serde(default)]
    pub hits: Vec<HitDef>,
    /// Grab.
    #[serde(default)]
    pub throw: Option<ThrowDef>,
    /// Projectile.
    #[serde(default)]
    pub projectile: Option<ProjectileDef>,
    /// Movement.
    #[serde(default)]
    pub motion: Vec<Motion>,
    /// Frames in which the move can be cancelled.
    #[serde(default)]
    pub cancel: Option<Window>,
    /// This move only exists as a follow-up of these moves.
    #[serde(default)]
    pub follows: Vec<String>,
    /// Better version, reached by pressing Block early in the move for one meter segment.
    #[serde(default)]
    pub enhanced: Option<String>,
    /// Meter consumed on use.
    #[serde(default)]
    pub cost: i32,
    /// Frames that cannot be hit.
    #[serde(default)]
    pub invincible: Option<Window>,
    /// Frames that absorb one hit without stun.
    #[serde(default)]
    pub armor: Option<Window>,
    /// Catches strikes.
    #[serde(default)]
    pub counter: Option<CounterDef>,
    /// Jumps behind the opponent.
    #[serde(default)]
    pub warp: Option<WarpDef>,
    /// Animation clip. Defaults to the move ID.
    #[serde(default)]
    pub clip: Option<String>,
}

impl MoveDef {
    /// First frame that can connect, shown as startup in the move list.
    pub fn startup(&self) -> Option<u16> {
        let hits = self.hits.iter().map(|hit| hit.from);
        let throw = self.throw.iter().map(|throw| throw.active.0);
        let projectile = self.projectile.iter().map(|projectile| projectile.spawn);
        hits.chain(throw).chain(projectile).min()
    }

    /// Frame advantage on block: positive means the attacker recovers first.
    pub fn advantage_on_block(&self) -> Option<i32> {
        let last = self.hits.last()?;
        Some(i32::from(last.block_stun) - i32::from(self.total - last.from))
    }
}

/// Why a fighter file was rejected.
#[derive(Debug)]
pub struct DataError(String);

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DataError {}

impl FighterDef {
    /// Everything that can end a match: the own Damnations, then the stage kill.
    pub fn finishers(&self) -> impl Iterator<Item = &DamnationDef> {
        self.damnations.iter().chain([&*STAGE_KILL])
    }

    /// The finisher with this index in [`Self::finishers`].
    pub fn finisher(&self, index: usize) -> &DamnationDef {
        self.damnations.get(index).unwrap_or(&STAGE_KILL)
    }

    /// Parses and checks a fighter file.
    pub fn from_ron(text: &str) -> Result<Self, DataError> {
        let options = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let def: Self = options
            .from_str(text)
            .map_err(|error| DataError(error.to_string()))?;
        def.check()?;
        Ok(def)
    }

    /// Finds a move by ID.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.moves.iter().position(|mv| mv.id == id)
    }

    /// Rejects definitions that would misbehave in a match.
    fn check(&self) -> Result<(), DataError> {
        let fail = |text: String| Err(DataError(format!("{}: {text}", self.id)));
        if self.health <= 0 || self.gravity <= 0 || self.jump_speed <= 0 || self.push_half <= 0 {
            return fail("health, gravity, jump_speed and push_half must be positive".into());
        }
        if self.stand.is_empty() || self.crouch.is_empty() || self.air.is_empty() {
            return fail("every stance needs a vulnerable box".into());
        }
        let mut ids = HashSet::new();
        for mv in &self.moves {
            let fail = |text: &str| fail(format!("move {}: {text}", mv.id));
            if !ids.insert(&mv.id) {
                return fail("duplicate ID");
            }
            if mv.total == 0 || mv.hits.len() > 8 {
                return fail("needs a length and at most 8 hits");
            }
            for hit in &mv.hits {
                // Frame 0 is the frame of the button press: nothing may connect instantly.
                if hit.from == 0 || hit.from > hit.to || hit.to >= mv.total {
                    return fail("hit window must lie inside the move and not start at 0");
                }
            }
            if let Some(throw) = mv.throw
                && (throw.active.0 == 0
                    || throw.active.1 >= mv.total
                    || throw.release >= throw.total)
            {
                return fail("throw timing is inconsistent");
            }
            if mv.throw.is_some_and(|throw| throw.air) && mv.stance != Stance::Air {
                return fail("air throws need the air stance");
            }
            if mv
                .projectile
                .as_ref()
                .is_some_and(|p| p.spawn == 0 || p.spawn >= mv.total)
            {
                return fail("projectile spawns outside the move");
            }
            if mv
                .warp
                .is_some_and(|warp| warp.at == 0 || warp.at >= mv.total)
            {
                return fail("warps outside the move");
            }
            if let Some(id) = mv
                .follows
                .iter()
                .chain(&mv.enhanced)
                .chain(mv.counter.iter().map(|counter| &counter.into))
                .find(|id| self.find(id).is_none())
            {
                return fail(&format!("unknown move {id}"));
            }
        }
        for scene in self.finishers() {
            if scene.approach == 0
                || scene.approach >= scene.total
                || scene.range.0 > scene.range.1
                || scene.beats.iter().any(|beat| beat.0 >= scene.total)
                || !ids.insert(&scene.id)
            {
                return fail(format!("damnation {}: inconsistent", scene.id));
            }
        }
        Ok(())
    }
}
