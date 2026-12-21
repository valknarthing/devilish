//! The computer player.
//!
//! It plays by the same rules as everyone else: it returns an [`InputFrame`](crate::InputFrame) and has to enter
//! commands like a human. It sees the opponent only after a delay, and it never reads the
//! opponent's inputs. Skill changes delay, habits and mistakes, not the numbers of the fight.

use std::collections::VecDeque;

use crate::data::{Dir, FighterDef, Kind, Level, MAX_METER, MoveDef, SEGMENT, Stance, Trigger};
use crate::fighter::{Action, Fighter};
use crate::input::{Button, InputFrame as I};
use crate::rng::Rng;
use crate::world::{Phase, STAGE_HALF, World};

/// Frames in which the winner only enjoys the moment.
const SAVOUR: u32 = 70;

/// What the computer remembers about one frame of the opponent.
#[derive(Clone, Copy, Debug)]
struct Glimpse {
    x: i32,
    y: i32,
    action: Action,
    frame: u16,
    /// Number of the opponent's current action, to judge every attack only once.
    count: u32,
}

/// A move as the computer sees it.
#[derive(Clone, Debug)]
struct Tool {
    index: usize,
    startup: i32,
    /// Distances between both fighters at which it can connect.
    near: i32,
    far: i32,
    /// Highest point it reaches.
    top: i32,
    damage: i32,
    level: Level,
    shot: bool,
    grab: bool,
}

/// How well it plays.
#[derive(Clone, Copy, Debug)]
struct Skill {
    /// Frames until something is noticed.
    delay: usize,
    /// Frames between two decisions.
    pace: u32,
    /// Everything below is a chance in percent.
    guard: u32,
    wit: u32,
    combo: u32,
    punish: u32,
    escape: u32,
}

impl Skill {
    fn new(skill: u32) -> Self {
        let s = skill.min(100);
        let mix = |low: u32, high: u32| (low * (100 - s) + high * s) / 100;
        Self {
            delay: mix(34, 11) as usize,
            pace: mix(44, 9),
            guard: mix(10, 86),
            wit: mix(35, 92),
            combo: mix(8, 92),
            punish: mix(5, 85),
            escape: mix(2, 55),
        }
    }
}

/// What to do until the next decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mood {
    Wait,
    Approach,
    Retreat,
    Guard { low: bool },
}

/// A computer player.
#[derive(Clone, Debug)]
pub struct Ai {
    skill: Skill,
    rng: Rng,
    memory: VecDeque<Glimpse>,
    /// Inputs that were decided already, relative to the facing.
    plan: VecDeque<u16>,
    mood: Mood,
    /// Frames until the next decision.
    pause: u32,
    /// Opponent's attack or projectile that was judged last, and whether it will be blocked.
    judged: (u32, bool),
    shot: (u32, bool),
    /// Own action for which a follow-up was considered.
    followed: Option<(Action, u32)>,
    /// Numbers of own and opponent's actions, and the last frame seen.
    counts: [(u32, u16, Action); 2],
    /// Index of the finisher for this victim.
    taste: Option<u32>,
    /// Whether the loser will be damned.
    cruel: Option<bool>,
}

impl Ai {
    /// Creates a player with a skill from 0 to 100.
    pub fn new(skill: u32, seed: u64) -> Self {
        Self {
            skill: Skill::new(skill),
            rng: Rng::new(seed),
            memory: VecDeque::new(),
            plan: VecDeque::new(),
            mood: Mood::Wait,
            pause: 0,
            judged: (0, false),
            shot: (0, false),
            followed: None,
            counts: [(1, 0, Action::Idle); 2],
            cruel: None,
            taste: None,
        }
    }

    /// Input of fighter `who` for the next step.
    pub fn next(&mut self, world: &World, who: usize) -> I {
        self.watch(world, who);
        let bits = match world.state.phase {
            Phase::Fight => self.fight(world, who),
            Phase::Judgment(winner) if winner == who => self.judge(world, who),
            _ => {
                self.plan.clear();
                self.mood = Mood::Wait;
                self.pause = 10;
                self.cruel = None;
                0
            }
        };
        let input = I(bits);
        if world.state.fighters[who].facing > 0 {
            input
        } else {
            input.mirrored()
        }
    }

    fn watch(&mut self, world: &World, who: usize) {
        for (count, index) in self.counts.iter_mut().zip([who, 1 - who]) {
            let f = &world.state.fighters[index];
            if f.action != count.2 || f.frame < count.1 {
                count.0 += 1;
            }
            (count.1, count.2) = (f.frame, f.action);
        }
        let f = &world.state.fighters[1 - who];
        self.memory.push_back(Glimpse {
            x: f.x,
            y: f.y,
            action: f.action,
            frame: f.frame,
            count: self.counts[1].0,
        });
        while self.memory.len() > self.skill.delay + 1 {
            self.memory.pop_front();
        }
    }

    fn fight(&mut self, world: &World, who: usize) -> u16 {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        let Some(&seen) = self.memory.front() else {
            return 0;
        };
        self.pause = self.pause.saturating_sub(1);
        // Being hit ends every plan.
        if me.stunned() || me.action == Action::Held {
            return self.suffer(me, world.state.hit_stop);
        }
        if let Some(bits) = self.plan.pop_front() {
            return bits;
        }
        match me.action {
            Action::Attack(index) => {
                self.follow_up(world, who, index);
                return 0;
            }
            Action::Jump => {
                self.strike_from_above(me, def, &seen);
                return self.plan.pop_front().unwrap_or(0);
            }
            Action::BlockStun { low, .. } => {
                // Keeps the guard up and thinks about the answer.
                self.pause = self.pause.min(2);
                return I::BLOCK | if low { I::DOWN } else { 0 };
            }
            _ if !me.neutral() => return 0,
            _ => {}
        }
        if let Some(bits) = self.defend(world, who, &seen) {
            return bits;
        }
        let distance = (seen.x - me.x).abs();
        if self.exploit(world, who, &seen, distance) {
            return self.plan.pop_front().unwrap_or(0);
        }
        if self.pause == 0 {
            self.decide(world, who, &seen, distance);
            if let Some(bits) = self.plan.pop_front() {
                return bits;
            }
        }
        match self.mood {
            Mood::Wait => 0,
            Mood::Approach if distance < 750 => 0,
            Mood::Approach => I::RIGHT,
            Mood::Retreat => I::LEFT,
            Mood::Guard { low } => I::BLOCK | if low { I::DOWN } else { 0 },
        }
    }

    /// Breaks combos and throws, once per mishap.
    fn suffer(&mut self, me: &Fighter, freeze: u8) -> u16 {
        // Nobody can react before the impact is over.
        if freeze > 0 {
            return 0;
        }
        let now = (me.action, self.counts[0].0);
        if self.followed != Some(now) {
            self.followed = Some(now);
            self.plan.clear();
            self.mood = Mood::Wait;
            self.pause = 0;
            if me.action == Action::Held {
                if self.rng.chance(self.skill.escape) {
                    let late = 1 + self.rng.below(7);
                    self.plan.extend((0..late).map(|_| 0));
                    self.plan.extend([I::THROW, 0]);
                }
            } else if me.combo_hits >= 3
                && me.meter >= 2 * SEGMENT
                && self.rng.chance(self.skill.escape)
            {
                self.plan.extend([0, I::RIGHT | I::BLOCK, I::RIGHT]);
            }
        }
        self.plan.pop_front().unwrap_or(0)
    }

    /// Continues a combo or a feint.
    fn follow_up(&mut self, world: &World, who: usize, index: usize) {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        let mv = &def.moves[index];
        let now = (me.action, self.counts[0].0);
        let feint = mv.hits.is_empty()
            && mv.cancel.is_some_and(|window| window.contains(me.frame))
            && def.moves.iter().any(|next| next.follows.contains(&mv.id));
        // A press early in the freeze of the impact would expire before it ends.
        if world.state.hit_stop > 4 {
            return;
        }
        if self.followed == Some(now) || !(me.contact || feint) || mv.cancel.is_none() {
            return;
        }
        self.followed = Some(now);
        let hurt = world.state.fighters[1 - who].stunned();
        // Against a guard, going on is a risk.
        let chance = if hurt || feint {
            self.skill.combo
        } else {
            self.skill.combo / 3
        };
        if !self.rng.chance(chance) {
            return;
        }
        let stronger = |next: &MoveDef| next.kind as u8 > mv.kind as u8 && next.counter.is_none();
        let options: Vec<(usize, u32)> = def
            .moves
            .iter()
            .enumerate()
            .filter(|(_, next)| {
                next.trigger.is_some()
                    && next.cost <= me.meter
                    && (next.stance == Stance::Air) == me.airborne()
                    && next.throw.is_none()
                    && (next.follows.contains(&mv.id)
                        || (me.contact && next.follows.is_empty() && stronger(next)))
            })
            .map(|(i, next)| {
                let weight = match next.kind {
                    Kind::Normal => 12,
                    Kind::Special => 6,
                    Kind::Super if hurt => 14,
                    Kind::Super => 1,
                };
                (i, weight)
            })
            .collect();
        if let Some(next) = self.pick(&options) {
            self.perform(me, def, next);
        }
    }

    /// Attacks out of a jump.
    fn strike_from_above(&mut self, me: &Fighter, def: &FighterDef, seen: &Glimpse) {
        let now = (me.action, self.counts[0].0);
        let distance = (seen.x - me.x).abs();
        let ahead = (seen.x - me.x) * me.facing > -200;
        if self.followed == Some(now) || me.vy > 40 || !ahead {
            return;
        }
        self.followed = Some(now);
        if me.air_jumps < def.air_jumps && self.rng.chance(def.style.air / 4) {
            self.plan.extend([0, I::UP | I::RIGHT, 0]);
            return;
        }
        let options: Vec<(usize, u32)> = tools(def)
            .filter(|tool| def.moves[tool.index].stance == Stance::Air)
            .filter(|tool| distance <= tool.far + 350)
            .filter(|tool| !tool.grab || seen.y > 250)
            .map(|tool| (tool.index, if tool.grab { 40 } else { 10 }))
            .collect();
        if self.rng.chance(40 + self.skill.combo / 2)
            && let Some(index) = self.pick(&options)
        {
            self.perform(me, def, index);
        }
    }

    /// Blocks, evades or counters what comes.
    fn defend(&mut self, world: &World, who: usize, seen: &Glimpse) -> Option<u16> {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        let other = &*world.defs[1 - who];
        let distance = (seen.x - me.x).abs();
        let arrival = |p: &&crate::world::Projectile| {
            let (speed, cast) = world
                .projectile_def(p)
                .map_or((0, 0), |shot| (shot.speed.0.abs(), shot.spawn));
            let gap = (p.x - me.x).abs() - 700;
            // The gesture before it is a warning too.
            usize::from(p.age + cast) >= self.skill.delay && gap < (speed * 12).max(250)
        };
        let shots = &world.state.projectiles;
        if let Some(shot) = shots.iter().filter(|p| p.owner != who).find(arrival) {
            let key = world.state.tick - u32::from(shot.age);
            let low = world
                .projectile_def(shot)
                .is_some_and(|def| def.hit.level == Level::Low);
            if self.shot.0 != key {
                self.shot = (key, self.rng.chance(self.skill.guard));
                if !self.shot.1 && self.rng.chance(self.skill.guard / 2) {
                    self.leap(true);
                    return self.plan.pop_front();
                }
            }
            if self.shot.1 {
                return Some(I::BLOCK | if low { I::DOWN } else { 0 });
            }
        }
        let Action::Attack(index) = seen.action else {
            return None;
        };
        let mv = &other.moves[index];
        let now = i32::from(seen.frame) + self.skill.delay as i32;
        let threat = mv
            .hits
            .iter()
            .find(|hit| now <= i32::from(hit.to) + 2)
            .filter(|_| distance <= tool(index, mv).far + 250)?;
        if self.judged.0 != seen.count {
            self.judged = (seen.count, self.rng.chance(self.skill.guard));
            let counter = def
                .moves
                .iter()
                .position(|mv| mv.counter.is_some() && mv.trigger.is_some());
            if let Some(counter) = counter.filter(|_| self.rng.chance(self.skill.wit / 4)) {
                self.perform(me, def, counter);
                return self.plan.pop_front();
            }
            // Guesses the height: wrong guesses are how overheads and lows land.
            if self.judged.1 && !self.rng.chance(self.skill.wit) {
                self.judged.1 = false;
                self.mood = Mood::Guard {
                    low: threat.level != Level::Low,
                };
                self.pause = 14;
            }
        }
        self.judged.1.then(|| {
            I::BLOCK
                | if threat.level == Level::Low {
                    I::DOWN
                } else {
                    0
                }
        })
    }

    /// Uses openings: recovery, jumps, a helpless victim in the air.
    fn exploit(&mut self, world: &World, who: usize, seen: &Glimpse, distance: i32) -> bool {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        let shot = world.state.projectiles.iter().any(|p| p.owner == who);
        let now = i32::from(seen.frame) + self.skill.delay as i32;
        let (left, high) = match seen.action {
            Action::Attack(index) => {
                let mv = &world.defs[1 - who].moves[index];
                let last = mv.hits.last().map_or(0, |hit| i32::from(hit.to));
                let last = last.max(mv.throw.map_or(0, |t| i32::from(t.active.1)));
                if now <= last {
                    return false;
                }
                (i32::from(mv.total) - now, 0)
            }
            Action::Jump if distance < 1500 && seen.y > 300 => (20, 1500),
            Action::Launched if seen.y > 300 => (18, 0),
            _ => return false,
        };
        // One chance per opening.
        let key = seen.count + 1_000_000;
        if left < 5 || self.judged.0 == key {
            return false;
        }
        self.judged = (key, false);
        if !self.rng.chance(self.skill.punish) {
            return false;
        }
        let options: Vec<(usize, u32)> = tools(def)
            .filter(|tool| {
                usable(me, def, tool) && !(shot && tool.shot) && !tool.shot && !tool.grab
            })
            .filter(|tool| tool.near <= distance && distance <= tool.far && tool.top >= high)
            // Commands take a few frames to enter.
            .filter(|tool| tool.startup + 4 <= left)
            .map(|tool| (tool.index, tool.damage.max(1).unsigned_abs()))
            .collect();
        let Some(index) = self.pick(&options) else {
            return false;
        };
        self.perform(me, def, index);
        true
    }

    /// Chooses what to do in the open.
    fn decide(&mut self, world: &World, who: usize, seen: &Glimpse, distance: i32) {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        let style = def.style;
        let shot = world.state.projectiles.iter().any(|p| p.owner == who);
        self.pause = self.skill.pace / 2 + self.rng.below(self.skill.pace) + 3;
        self.mood = Mood::Wait;
        if matches!(seen.action, Action::Down | Action::GetUp | Action::Rise) {
            // Nothing can be hit now. Waits at arm's length.
            self.mood = if distance > 1300 {
                Mood::Approach
            } else if self.rng.chance(50) {
                Mood::Guard { low: true }
            } else {
                Mood::Retreat
            };
            return;
        }
        let blocking = match seen.action {
            Action::Block { low } | Action::BlockStun { low, .. } => Some(low),
            _ => None,
        };
        let ducking = matches!(seen.action, Action::Crouch) || blocking == Some(true);
        let smart = self.rng.chance(self.skill.wit);
        let mut options: Vec<(usize, u32)> = Vec::new();
        for tool in tools(def).filter(|tool| usable(me, def, tool) && !(shot && tool.shot)) {
            if distance < tool.near || distance > tool.far {
                continue;
            }
            let mv = &def.moves[tool.index];
            let mut weight = match mv.kind {
                Kind::Normal => 10,
                Kind::Special => 8,
                Kind::Super => 5,
            };
            if tool.shot {
                weight = 4 + style.zone / 8;
            }
            if tool.grab {
                weight = style.grab / 6
                    + if blocking.is_some() {
                        style.grab / 2
                    } else {
                        0
                    };
            }
            if smart {
                let opens = match blocking {
                    Some(true) => tool.level == Level::Overhead,
                    Some(false) => tool.level == Level::Low,
                    None => false,
                };
                weight *= if opens { 4 } else { 1 };
                if tool.level == Level::High && ducking {
                    weight = 0;
                }
            }
            options.push((tool.index, weight));
        }
        let close = distance < 1500;
        // Nobody can retreat through a wall.
        let room = STAGE_HALF - me.x.abs() > 1200 || me.x * me.facing < 0;
        let away = if close { 12 } else { 6 } + style.zone / 5;
        let choices = [
            (
                0,
                if options.is_empty() {
                    0
                } else {
                    22 + style.rush
                },
            ),
            (1, if close { 8 } else { 35 + style.rush / 2 }),
            (2, if room && distance < 3200 { away } else { 0 }),
            (3, 6 + style.air / if distance < 2600 { 5 } else { 9 }),
            (4, if close { 10 + self.skill.guard / 2 } else { 2 }),
            (5, if distance > 1900 { style.rush / 4 } else { 0 }),
            (6, if close && room { 5 } else { 0 }),
            (7, 14 - self.skill.wit / 8),
        ];
        match self.pick(&choices) {
            Some(0) => {
                if let Some(index) = self.pick(&options) {
                    self.perform(me, def, index);
                }
            }
            Some(1) => self.mood = Mood::Approach,
            Some(2) => self.mood = Mood::Retreat,
            Some(3) => {
                let forward = self.rng.chance(80);
                self.leap(forward);
            }
            Some(4) => {
                self.mood = Mood::Guard {
                    low: self.rng.chance(60),
                }
            }
            Some(5) => self.plan.extend([0, I::RIGHT, 0, I::RIGHT, I::RIGHT]),
            Some(6) => self.plan.extend([0, I::LEFT, 0, I::LEFT, I::LEFT]),
            _ => {}
        }
    }

    /// Ends a won match, if possible with a Damnation.
    fn judge(&mut self, world: &World, who: usize) -> u16 {
        let me = &world.state.fighters[who];
        let def = &*world.defs[who];
        if let Some(bits) = self.plan.pop_front() {
            return bits;
        }
        if world.state.phase_frame < SAVOUR || !me.neutral() {
            return 0;
        }
        let chance = self.skill.wit;
        let cruel = *self.cruel.get_or_insert_with(|| self.rng.chance(chance));
        let distance = (world.state.fighters[1 - who].x - me.x).abs();
        let count = def.finishers().count() as u32;
        let taste = *self.taste.get_or_insert_with(|| self.rng.below(count));
        let scene = cruel.then(|| def.finisher(taste as usize));
        let (near, far) = scene.map_or((0, 900), |scene| scene.range);
        let middle = (near + far) / 2;
        if (distance - middle).abs() > 120.max(def.walk_forward) && distance > 700 {
            return if distance > middle { I::RIGHT } else { I::LEFT };
        }
        match scene {
            Some(scene) => self.plan.extend(command(&scene.trigger, 0)),
            None => self.plan.extend([0, I::HP, I::HP]),
        }
        // The command might fail. Tries again a little later.
        self.plan.extend([0; 12]);
        self.plan.pop_front().unwrap_or(0)
    }

    /// Enters the command of a move, enhanced if there is meter to spare.
    fn perform(&mut self, me: &Fighter, def: &FighterDef, index: usize) {
        let mv = &def.moves[index];
        let Some(trigger) = &mv.trigger else { return };
        let held = if mv.stance == Stance::Crouch {
            I::DOWN
        } else {
            0
        };
        self.plan.extend(command(trigger, held));
        // Saves up for Infernal Wrath now and then.
        let spare = me.meter >= SEGMENT && me.meter < MAX_METER;
        if mv.enhanced.is_some() && spare && self.rng.chance(self.skill.combo / 3) {
            self.plan.extend([0, I::BLOCK, I::BLOCK]);
        }
    }

    fn leap(&mut self, forward: bool) {
        let bits = I::UP | if forward { I::RIGHT } else { 0 };
        self.plan.extend([bits; 5]);
    }

    /// Weighted choice.
    fn pick<T: Copy>(&mut self, options: &[(T, u32)]) -> Option<T> {
        let sum: u32 = options.iter().map(|option| option.1).sum();
        if sum == 0 {
            return None;
        }
        let mut left = self.rng.below(sum);
        for &(value, weight) in options {
            if left < weight {
                return Some(value);
            }
            left -= weight;
        }
        None
    }
}

/// True if the move can be started from the ground right now.
fn usable(me: &Fighter, def: &FighterDef, tool: &Tool) -> bool {
    let mv = &def.moves[tool.index];
    mv.stance != Stance::Air && mv.cost <= me.meter && mv.counter.is_none()
}

/// All moves with a command of their own.
fn tools(def: &FighterDef) -> impl Iterator<Item = Tool> + '_ {
    let open = |(_, mv): &(usize, &MoveDef)| mv.trigger.is_some() && mv.follows.is_empty();
    let moves = def.moves.iter().enumerate().filter(open);
    moves.map(|(index, mv)| tool(index, mv))
}

/// Judges a move by its frame data.
fn tool(index: usize, mv: &MoveDef) -> Tool {
    let mut tool = Tool {
        index,
        startup: i32::from(mv.startup().unwrap_or(mv.total)),
        near: 0,
        far: 0,
        top: 0,
        damage: mv.hits.iter().map(|hit| hit.damage).sum(),
        level: mv.hits.first().map_or(Level::Mid, |hit| hit.level),
        shot: mv.projectile.is_some(),
        grab: mv.throw.is_some(),
    };
    for hit in &mv.hits {
        let travelled: i32 = mv
            .motion
            .iter()
            .map(|m| m.x * (i32::from(m.to.min(hit.to)) - i32::from(m.from) + 1).max(0))
            .sum();
        // Half a body further, a little less to be safe.
        tool.far = tool.far.max(hit.area.0 + hit.area.2 / 2 + travelled + 120);
        tool.top = tool.top.max(hit.area.1 + hit.area.3);
    }
    if let Some(throw) = mv.throw {
        tool.far = throw.range - 40;
        tool.damage = throw.damage;
    }
    if let Some(shot) = &mv.projectile {
        let half = shot.hit.area.2 / 2 + 150;
        tool.damage += shot.hit.damage;
        tool.level = shot.hit.level;
        if shot.speed.0 == 0 {
            tool.near = shot.offset.0 - half;
            tool.far = shot.offset.0 + half;
        } else {
            tool.near = 1200;
            tool.far = (shot.offset.0 + shot.speed.0 * i32::from(shot.lifetime)).min(4600);
        }
    }
    if mv.warp.is_some() {
        tool.near = 900;
        tool.far = 3600;
    } else if mv.hits.is_empty() && mv.throw.is_none() && mv.projectile.is_none() {
        // A feint.
        tool.far = 1300;
    }
    tool
}

/// Inputs for a command, facing right.
fn command(trigger: &Trigger, held: u16) -> Vec<u16> {
    let bits = |dir: Dir| match dir {
        Dir::Up => I::UP,
        Dir::Down => I::DOWN,
        Dir::Forward => I::RIGHT,
        Dir::Back => I::LEFT,
    };
    let mut script = Vec::new();
    for &dir in &trigger.motion {
        // The pause makes repeated directions count twice.
        script.extend([0, bits(dir), bits(dir)]);
    }
    let held = held | trigger.hold.map_or(0, bits);
    let button = I::NONE.with(1 << (4 + trigger.button as u16)).0;
    debug_assert!(I(button).button(trigger.button) && trigger.button != Button::Block);
    script.extend([held, held | button, held | button]);
    script
}
