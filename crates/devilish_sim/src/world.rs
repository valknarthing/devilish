//! The match: two fighters, projectiles, rounds and the rules between them.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::collision::Rect;
use crate::data::{FighterDef, HitDef, Kind, Level, ProjectileDef, Reaction};
use crate::fighter::{Action, Fighter};
use crate::hash::stable_hash;
use crate::input::{Button, InputFrame};
use crate::rng::Rng;

/// Half the width of the arena.
pub const STAGE_HALF: i32 = 6000;
/// The camera never shows more than this distance between both fighters.
pub const MAX_DISTANCE: i32 = 5200;
/// Distance from the centre at the start of a round.
const START_X: i32 = 1100;
/// Height difference at which fighters pass over each other.
const PASS_HEIGHT: i32 = 700;
/// Frames before the fight starts.
const INTRO: u32 = 90;
/// Frames between the end of a round and the next one.
const ROUND_END: u32 = 180;
/// The loser of the match sways for this long: 8 seconds.
const JUDGMENT: u32 = 480;
/// The swaying loser is left alone for this long, so the last blow never skips a Damnation.
const MERCY: u16 = 30;
/// Frames in which a throw can be broken.
const TECH_WINDOW: u16 = 10;
/// After this many rounds an undecided match is a draw.
const MAX_ROUNDS: u8 = 5;
/// Hits after which a juggled victim can no longer be hit.
const MAX_JUGGLE: u16 = 8;
/// Largest difference in height at which an air throw grabs.
const AIR_GRAB: i32 = 800;
/// Distance both fighters are pushed apart by a breaker.
const BREAKER_PUSH: i32 = 170;

/// Match settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rules {
    /// Rounds needed to win.
    pub rounds_to_win: u8,
    /// Round length in seconds. 0 means no limit.
    pub round_seconds: u32,
    /// Starting value of the random number generator.
    pub seed: u64,
    /// Health at the start of each round, in percent.
    pub health: [i32; 2],
    /// Player two is the endboss and gets a second life.
    pub boss: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            rounds_to_win: 2,
            round_seconds: 99,
            seed: 1,
            health: [100; 2],
            boss: false,
        }
    }
}

/// Section of the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Both fighters wait for the signal.
    Intro,
    /// Fighting.
    Fight,
    /// A round is over. `None` is a draw.
    RoundOver(Option<usize>),
    /// The match is decided, the winner may finish the loser.
    Judgment(usize),
    /// Finished. `None` is a draw.
    MatchOver(Option<usize>),
}

/// Something worth a sound, an effect or a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Event {
    RoundStart {
        round: u8,
    },
    Fight,
    RoundEnd {
        winner: Option<usize>,
        perfect: bool,
        time_out: bool,
    },
    Judgment {
        winner: usize,
    },
    MatchEnd {
        winner: Option<usize>,
    },
    DamnationStart {
        winner: usize,
        index: usize,
    },
    /// A dramatic moment of a Damnation, counted from 0.
    DamnationBeat {
        winner: usize,
        beat: usize,
    },
    MoveStart {
        who: usize,
        index: usize,
    },
    Enhanced {
        who: usize,
        index: usize,
    },
    Jump {
        who: usize,
    },
    Land {
        who: usize,
    },
    Crash {
        who: usize,
    },
    Hit {
        attacker: usize,
        /// The move that hit, also for its projectile.
        index: usize,
        at: (i32, i32),
        damage: i32,
        combo: u16,
        heavy: bool,
    },
    Blocked {
        attacker: usize,
        at: (i32, i32),
    },
    Armored {
        attacker: usize,
        at: (i32, i32),
    },
    /// `who` caught a strike and answers it.
    Countered {
        who: usize,
        at: (i32, i32),
    },
    /// `who` left `from` and appeared elsewhere.
    Warp {
        who: usize,
        from: (i32, i32),
    },
    ThrowStart {
        attacker: usize,
    },
    ThrowTech,
    /// The endboss rises for a second life.
    Rise {
        who: usize,
    },
    Breaker {
        who: usize,
    },
    /// It may hit within the same step and never show up in the state.
    ProjectileSpawn {
        owner: usize,
        move_index: usize,
        at: (i32, i32),
    },
    ProjectileClash {
        at: (i32, i32),
    },
}

/// A projectile in flight.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Projectile {
    /// Fighter who fired it.
    pub owner: usize,
    /// Index of the move that created it.
    pub move_index: usize,
    /// Position.
    pub x: i32,
    /// Height.
    pub y: i32,
    /// Upward speed.
    pub vy: i32,
    /// Flight direction.
    pub facing: i32,
    /// Frames since it appeared.
    pub age: u16,
}

/// Everything that changes during a match.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct State {
    /// Steps since the match began.
    pub tick: u32,
    /// Both fighters.
    pub fighters: [Fighter; 2],
    /// Projectiles in flight.
    pub projectiles: Vec<Projectile>,
    /// Current section.
    pub phase: Phase,
    /// Frames spent in the current section.
    pub phase_frame: u32,
    /// Round number, starting at 1.
    pub round: u8,
    /// Rounds won.
    pub wins: [u8; 2],
    /// Remaining frames of the round.
    pub clock: u32,
    /// Remaining frames of impact freeze.
    pub hit_stop: u8,
    /// Random numbers.
    pub rng: Rng,
}

/// A running match.
#[derive(Clone, Debug)]
pub struct World {
    /// Definitions of both fighters. Never change during a match.
    pub defs: [Arc<FighterDef>; 2],
    /// Match settings.
    pub rules: Rules,
    /// Changing state.
    pub state: State,
}

/// Effects of the hits of one frame that are settled together.
#[derive(Default)]
struct Aftermath {
    push: [Option<i32>; 2],
    /// Damage dealt and the share of it that heals.
    heal: [Option<(i32, i32)>; 2],
}

impl Aftermath {
    fn add_push(&mut self, who: usize, push: i32) {
        *self.push[who].get_or_insert(0) += push;
    }
}

/// A strike found during collision, applied after both sides were checked.
struct Contact {
    attacker: usize,
    /// The move behind it.
    index: usize,
    hit: HitDef,
    kind: Kind,
    at: (i32, i32),
    /// Direction the victim is pushed in.
    direction: i32,
    projectile: bool,
}

impl World {
    /// Prepares a match.
    pub fn new(defs: [Arc<FighterDef>; 2], rules: Rules) -> Self {
        let fighters = [0, 1].map(|who| enter(&defs[who], &rules, who));
        let state = State {
            tick: 0,
            fighters,
            projectiles: Vec::new(),
            phase: Phase::Intro,
            phase_frame: 0,
            round: 1,
            wins: [0; 2],
            clock: rules.round_seconds * crate::FPS,
            hit_stop: 0,
            rng: Rng::new(rules.seed),
        };
        Self { defs, rules, state }
    }

    /// A match that starts with judgment: `winner` may finish the opponent right away.
    pub fn judgment(defs: [Arc<FighterDef>; 2], rules: Rules, winner: usize) -> Self {
        let mut world = Self::new(defs, rules);
        world.state.wins[winner] = rules.rounds_to_win;
        world.state.fighters[1 - winner].health = 1;
        world.set_phase(Phase::Judgment(winner));
        world
    }

    /// Fingerprint of the current state. Two matches with the same inputs always agree.
    pub fn state_hash(&self) -> u64 {
        stable_hash(&self.state)
    }

    /// Advances the match by one frame.
    pub fn step(&mut self, inputs: [InputFrame; 2]) -> Vec<Event> {
        let mut events = Vec::new();
        let s = &mut self.state;
        if s.tick == 0 {
            events.push(Event::RoundStart { round: 1 });
        }
        s.tick += 1;
        for (fighter, input) in s.fighters.iter_mut().zip(inputs) {
            fighter.input.push(input, s.hit_stop > 0);
        }
        if s.hit_stop > 0 {
            s.hit_stop -= 1;
            return events;
        }
        s.phase_frame += 1;
        self.start_damnation(&mut events);
        self.advance_fighters(&mut events);
        self.advance_warps(&mut events);
        self.separate();
        self.advance_projectiles(&mut events);
        self.resolve_throws(&mut events);
        self.resolve_strikes(&mut events);
        self.advance_phase(&mut events);
        events
    }

    fn set_phase(&mut self, phase: Phase) {
        self.state.phase = phase;
        self.state.phase_frame = 0;
    }

    /// True if `who` may act.
    fn has_control(&self, who: usize) -> bool {
        match self.state.phase {
            Phase::Fight => true,
            Phase::Judgment(winner) => winner == who,
            _ => false,
        }
    }

    /// Starts a Damnation if the winner entered its command at the right distance.
    fn start_damnation(&mut self, events: &mut Vec<Event>) {
        let Phase::Judgment(winner) = self.state.phase else {
            return;
        };
        let [me, other] = [winner, 1 - winner].map(|who| &self.state.fighters[who]);
        if !me.neutral() || me.y > 0 || other.action != Action::Dazed {
            return;
        }
        let distance = (other.x - me.x).abs();
        let Some(index) = self.defs[winner].finishers().position(|scene| {
            (scene.range.0..=scene.range.1).contains(&distance)
                && me.input.matches(&scene.trigger, me.facing)
        }) else {
            return;
        };
        let facing = me.facing;
        for (who, action, facing) in [
            (winner, Action::Damning(index), facing),
            (1 - winner, Action::Damned(index), -facing),
        ] {
            let fighter = &mut self.state.fighters[who];
            fighter.set(action);
            fighter.facing = facing;
            fighter.vx = 0;
            fighter.push = 0;
            fighter.input.consume();
        }
        self.state.projectiles.clear();
        events.push(Event::DamnationStart { winner, index });
    }

    /// Runs a Damnation. Returns true while one is in progress.
    fn advance_damnation(&mut self, winner: usize, events: &mut Vec<Event>) -> bool {
        let me = &self.state.fighters[winner];
        let Action::Damning(index) = me.action else {
            return false;
        };
        let scene = self.defs[winner].finisher(index);
        let (frame, facing) = (me.frame, me.facing);
        if frame <= scene.approach {
            // Both are led to their marks, the loser only if a wall leaves too little room.
            let half = STAGE_HALF - self.defs[winner].push_half;
            let mark = (self.state.fighters[1 - winner].x - facing * scene.gap).clamp(-half, half);
            let left = i32::from(scene.approach - frame) + 1;
            let me = &mut self.state.fighters[winner];
            me.x += (mark - me.x) / left;
            let mark = mark + facing * scene.gap;
            let loser = &mut self.state.fighters[1 - winner];
            loser.x += (mark - loser.x) / left;
        }
        if let Some(beat) = scene.beats.iter().position(|beat| beat.0 == frame) {
            self.state.hit_stop = scene.beats[beat].1;
            events.push(Event::DamnationBeat { winner, beat });
        }
        if frame >= scene.total {
            self.state.fighters[winner].set(Action::Idle);
            self.finish(Some(winner), events);
        }
        true
    }

    fn advance_fighters(&mut self, events: &mut Vec<Event>) {
        let positions = [self.state.fighters[0].x, self.state.fighters[1].x];
        let mut broke = [false; 2];
        let shots = [0, 1].map(|who| self.state.projectiles.iter().any(|p| p.owner == who));
        for who in 0..2 {
            let control = self.has_control(who);
            let phase = self.state.phase;
            let def = &self.defs[who];
            let fighter = &mut self.state.fighters[who];
            fighter.advance(def, events, who);
            fighter.face(positions[1 - who]);
            if control {
                broke[who] = fighter.decide(def, shots[who], events, who);
            } else if fighter.neutral() {
                let rest = match phase {
                    Phase::Judgment(winner) if winner != who => Action::Dazed,
                    Phase::RoundOver(Some(w)) | Phase::MatchOver(Some(w)) if w == who => {
                        Action::Victory
                    }
                    _ => Action::Idle,
                };
                fighter.vx = 0;
                if fighter.action != rest {
                    fighter.set(rest);
                }
            }
            fighter.travel(def, events, who);
        }
        for who in 0..2 {
            if broke[who] {
                let away = self.state.fighters[who].facing;
                let other = &mut self.state.fighters[1 - who];
                if !other.airborne() {
                    other.set(Action::BlockStun {
                        time: 24,
                        low: false,
                    });
                }
                other.push = away * BREAKER_PUSH;
            }
        }
    }

    /// Moves vanishing fighters behind their opponents.
    fn advance_warps(&mut self, events: &mut Vec<Event>) {
        let places = [0, 1].map(|who| {
            let fighter = &self.state.fighters[who];
            let Action::Attack(i) = fighter.action else {
                return None;
            };
            let warp = self.defs[who].moves[i].warp?;
            if fighter.frame != warp.at {
                return None;
            }
            let other = self.state.fighters[1 - who].x;
            let side = if other == fighter.x {
                fighter.facing
            } else {
                (other - fighter.x).signum()
            };
            let wall = STAGE_HALF - self.defs[who].push_half;
            // With a wall behind the opponent there is only room in front.
            let behind = other + side * warp.distance;
            let x = if behind.abs() <= wall {
                behind
            } else {
                other - side * warp.distance
            };
            Some((x, (other - x).signum()))
        });
        for (who, place) in places.into_iter().enumerate() {
            if let Some((x, facing)) = place {
                let fighter = &mut self.state.fighters[who];
                let from = (fighter.x, fighter.y);
                fighter.x = x;
                fighter.facing = facing;
                events.push(Event::Warp { who, from });
            }
        }
    }

    /// Keeps fighters from standing inside each other or leaving the screen.
    fn separate(&mut self) {
        let half = [self.defs[0].push_half, self.defs[1].push_half];
        let [a, b] = &mut self.state.fighters;
        let led = |f: &Fighter| matches!(f.action, Action::Held | Action::Damned(_));
        if led(a) || led(b) {
            return;
        }
        // Whoever is further left stays left. On equal positions facing decides.
        let a_left = if a.x == b.x { a.facing >= 0 } else { a.x < b.x };
        let (l, r, lh, rh) = if a_left {
            (a, b, half[0], half[1])
        } else {
            (b, a, half[1], half[0])
        };
        let solid = |f: &Fighter| !matches!(f.action, Action::Down | Action::Dead);
        // Jumping fighters pass over each other's heads.
        let vertical = (l.y - r.y).abs() < PASS_HEIGHT;
        let overlap = lh + rh - (r.x - l.x);
        if overlap > 0 && vertical && solid(l) && solid(r) {
            // Rounded up, so both sides move equally.
            let half_overlap = (overlap + 1) / 2;
            l.x -= half_overlap;
            r.x += half_overlap;
            // A wall passes the remaining distance on to the other fighter.
            let left_wall = -STAGE_HALF + lh;
            let right_wall = STAGE_HALF - rh;
            if l.x < left_wall {
                l.x = left_wall;
                r.x = r.x.max(l.x + lh + rh);
            }
            if r.x > right_wall {
                r.x = right_wall;
                l.x = l.x.min(r.x - lh - rh);
            }
        }
        let excess = r.x - l.x - MAX_DISTANCE;
        if excess > 0 {
            l.x += (excess + 1) / 2;
            r.x -= (excess + 1) / 2;
        }
    }

    /// Definition of the projectile fired by a move.
    pub fn projectile_def(&self, projectile: &Projectile) -> Option<&ProjectileDef> {
        self.defs[projectile.owner].moves[projectile.move_index]
            .projectile
            .as_ref()
    }

    /// Striking box of a projectile.
    pub fn projectile_box(&self, projectile: &Projectile) -> Option<Rect> {
        let def = self.projectile_def(projectile)?;
        Some(
            def.hit
                .area
                .at(projectile.x, projectile.y, projectile.facing),
        )
    }

    /// Active striking boxes of a fighter's current move.
    pub fn hit_boxes(&self, who: usize) -> impl Iterator<Item = (usize, &HitDef, Rect)> {
        let fighter = &self.state.fighters[who];
        let hits = match fighter.action {
            Action::Attack(i) => self.defs[who].moves[i].hits.as_slice(),
            _ => &[],
        };
        hits.iter().enumerate().filter_map(move |(i, hit)| {
            let active = (hit.from..=hit.to).contains(&fighter.frame);
            let fresh = fighter.connected & (1 << i) == 0;
            (active && fresh).then(|| (i, hit, hit.area.at(fighter.x, fighter.y, fighter.facing)))
        })
    }

    fn advance_projectiles(&mut self, events: &mut Vec<Event>) {
        let defs = &self.defs;
        let s = &mut self.state;
        s.projectiles.retain_mut(|p| {
            let Some(def) = &defs[p.owner].moves[p.move_index].projectile else {
                return false;
            };
            p.age += 1;
            p.x += def.speed.0 * p.facing;
            p.y += p.vy;
            p.vy -= def.gravity;
            p.age < def.lifetime && p.x.abs() < STAGE_HALF + 500 && p.y > -200
        });
        for owner in 0..2 {
            let fighter = &s.fighters[owner];
            let Action::Attack(move_index) = fighter.action else {
                continue;
            };
            let Some(def) = &defs[owner].moves[move_index].projectile else {
                continue;
            };
            if matches!(s.phase, Phase::Judgment(winner) if winner != owner) {
                continue;
            }
            // One projectile per fighter at a time.
            if fighter.frame == def.spawn && s.projectiles.iter().all(|p| p.owner != owner) {
                s.projectiles.push(Projectile {
                    owner,
                    move_index,
                    x: fighter.x + def.offset.0 * fighter.facing,
                    y: fighter.y + def.offset.1,
                    vy: def.speed.1,
                    facing: fighter.facing,
                    age: 0,
                });
                let at = (
                    fighter.x + def.offset.0 * fighter.facing,
                    fighter.y + def.offset.1,
                );
                events.push(Event::ProjectileSpawn {
                    owner,
                    move_index,
                    at,
                });
            }
        }
        // Opposing projectiles destroy each other.
        if let (Some(a), Some(b)) = (
            self.state.projectiles.iter().find(|p| p.owner == 0),
            self.state.projectiles.iter().find(|p| p.owner == 1),
        ) && let (Some(box_a), Some(box_b)) = (self.projectile_box(a), self.projectile_box(b))
            && box_a.overlaps(&box_b)
        {
            events.push(Event::ProjectileClash {
                at: box_a.contact_point(&box_b),
            });
            self.state.projectiles.clear();
        }
    }

    fn resolve_throws(&mut self, events: &mut Vec<Event>) {
        self.advance_holds(events);
        let grabs = [0, 1].map(|who| self.grabs(who));
        match grabs {
            [true, true] => self.break_throw(events),
            [false, false] => {}
            [first, _] => {
                let attacker = usize::from(!first);
                // A strike that lands in the same frame beats the throw.
                if self.hit_boxes(1 - attacker).any(|(_, _, area)| {
                    self.state.fighters[attacker]
                        .hurt_boxes(&self.defs[attacker])
                        .any(|hurt| hurt.overlaps(&area))
                }) {
                    return;
                }
                let Action::Attack(index) = self.state.fighters[attacker].action else {
                    return;
                };
                let f = &mut self.state.fighters;
                f[attacker].set(Action::Throwing(index));
                f[1 - attacker].set(Action::Held);
                f[1 - attacker].facing = -f[attacker].facing;
                f[1 - attacker].y = f[attacker].y;
                for fighter in f {
                    fighter.vx = 0;
                    fighter.push = 0;
                    // Only a press after the grab breaks it.
                    fighter.input.consume();
                }
                events.push(Event::ThrowStart { attacker });
            }
        }
    }

    /// True if the throw of `who` reaches the opponent this frame.
    fn grabs(&self, who: usize) -> bool {
        let (me, other) = (&self.state.fighters[who], &self.state.fighters[1 - who]);
        let Action::Attack(i) = me.action else {
            return false;
        };
        let Some(throw) = self.defs[who].moves[i].throw else {
            return false;
        };
        let distance = (other.x - me.x) * me.facing;
        throw.active.contains(me.frame)
            && (0..=throw.range).contains(&distance)
            && if throw.air {
                other.catchable(&self.defs[1 - who]) && (other.y - me.y).abs() <= AIR_GRAB
            } else {
                other.throwable(&self.defs[1 - who])
            }
            && !matches!(self.state.phase, Phase::RoundOver(_) | Phase::MatchOver(_))
            && self.state.phase != Phase::Judgment(1 - who)
    }

    fn break_throw(&mut self, events: &mut Vec<Event>) {
        for fighter in &mut self.state.fighters {
            fighter.set(Action::Tech);
            fighter.push = -fighter.facing * 90;
        }
        events.push(Event::ThrowTech);
    }

    /// Runs throws in progress.
    fn advance_holds(&mut self, events: &mut Vec<Event>) {
        for attacker in 0..2 {
            let victim = 1 - attacker;
            let Action::Throwing(i) = self.state.fighters[attacker].action else {
                continue;
            };
            if self.state.fighters[victim].action != Action::Held {
                continue;
            }
            let Some(mut throw) = self.defs[attacker].moves[i].throw else {
                continue;
            };
            throw.damage = self.power(attacker, throw.damage);
            let frame = self.state.fighters[attacker].frame;
            let judgment = matches!(self.state.phase, Phase::Judgment(_));
            if frame <= TECH_WINDOW
                && !judgment
                && self.state.fighters[victim]
                    .input
                    .pressed(Button::Throw)
                    .is_some()
            {
                self.break_throw(events);
                return;
            }
            if frame >= throw.release {
                let facing = self.state.fighters[attacker].facing;
                let target = &mut self.state.fighters[victim];
                target.set(Action::Launched);
                target.vx = throw.launch.0 * facing;
                target.vy = throw.launch.1;
                // Throws cannot be extended into a combo.
                target.juggle = MAX_JUGGLE;
                target.combo_hits = 1;
                target.combo_damage = throw.damage;
                target.hurt = true;
                target.health = (target.health - throw.damage).max(0);
                let at = (target.x, target.y + 900);
                let thief = &mut self.state.fighters[attacker];
                thief.gain_meter(throw.damage / 6);
                thief.heal(&self.defs[attacker], throw.damage, throw.heal);
                events.push(Event::Hit {
                    attacker,
                    index: i,
                    at,
                    damage: throw.damage,
                    combo: 1,
                    heavy: true,
                });
                self.state.hit_stop = 6;
            }
        }
    }

    fn resolve_strikes(&mut self, events: &mut Vec<Event>) {
        if matches!(self.state.phase, Phase::RoundOver(_) | Phase::MatchOver(_)) {
            return;
        }
        // Find all contacts first, so simultaneous hits trade.
        let mut contacts = Vec::new();
        for attacker in 0..2 {
            contacts.extend(self.find_strike(attacker));
        }
        let mut used = Vec::new();
        for (index, projectile) in self.state.projectiles.iter().enumerate() {
            let Some(def) = self.projectile_def(projectile) else {
                continue;
            };
            let Some(area) = self.projectile_box(projectile) else {
                continue;
            };
            if let Some(at) = self.touches(1 - projectile.owner, &def.hit, &area) {
                used.push(index);
                contacts.push(Contact {
                    attacker: projectile.owner,
                    index: projectile.move_index,
                    hit: def.hit.clone(),
                    kind: Kind::Special,
                    at,
                    direction: projectile.facing,
                    projectile: true,
                });
            }
        }
        for index in used.into_iter().rev() {
            self.state.projectiles.remove(index);
        }
        // Blocking is judged before any contact is applied.
        let blocked: Vec<bool> = contacts
            .iter()
            .map(|c| self.state.fighters[1 - c.attacker].blocks(c.hit.level))
            .collect();
        // When both hit at once, the order must not matter: push and healing come last.
        let mut after = Aftermath::default();
        for (contact, blocked) in contacts.into_iter().zip(blocked) {
            self.apply(contact, blocked, &mut after, events);
        }
        for who in 0..2 {
            let fighter = &mut self.state.fighters[who];
            if let Some(push) = after.push[who] {
                fighter.push = push;
            }
            if let Some((damage, share)) = after.heal[who]
                && fighter.health > 0
            {
                fighter.heal(&self.defs[who], damage, share);
            }
        }
    }

    fn find_strike(&mut self, attacker: usize) -> Option<Contact> {
        let Action::Attack(move_index) = self.state.fighters[attacker].action else {
            return None;
        };
        let (index, hit, at) = self.hit_boxes(attacker).find_map(|(index, hit, area)| {
            Some((index, hit.clone(), self.touches(1 - attacker, hit, &area)?))
        })?;
        let fighter = &mut self.state.fighters[attacker];
        fighter.connected |= 1 << index;
        fighter.contact = true;
        Some(Contact {
            attacker,
            index: move_index,
            hit,
            kind: self.defs[attacker].moves[move_index].kind,
            at,
            direction: fighter.facing,
            projectile: false,
        })
    }

    /// Contact point if `hit` at `area` reaches the fighter `victim`.
    fn touches(&self, victim: usize, hit: &HitDef, area: &Rect) -> Option<(i32, i32)> {
        let (fighter, def) = (&self.state.fighters[victim], &self.defs[victim]);
        // Attacks of the loser come too late.
        if self.state.phase == Phase::Judgment(victim) {
            return None;
        }
        let falling = matches!(self.state.phase, Phase::Judgment(winner) if winner != victim)
            && (fighter.action != Action::Dazed || fighter.frame < MERCY);
        if falling
            || fighter.invincible(def)
            || fighter.juggle >= MAX_JUGGLE
            || (hit.level == Level::High && fighter.ducking(def) && !fighter.airborne())
        {
            return None;
        }
        fighter
            .hurt_boxes(def)
            .find(|hurt| hurt.overlaps(area))
            .map(|h| h.contact_point(area))
    }

    fn apply(
        &mut self,
        contact: Contact,
        blocked: bool,
        after: &mut Aftermath,
        events: &mut Vec<Event>,
    ) {
        let Contact {
            attacker,
            index,
            mut hit,
            kind,
            at,
            direction,
            projectile,
        } = contact;
        hit.damage = self.power(attacker, hit.damage);
        let victim = 1 - attacker;
        if !projectile
            && let Some(answer) = self.state.fighters[victim].counters(&self.defs[victim])
        {
            let f = &mut self.state.fighters;
            f[victim].set(Action::Attack(answer));
            f[victim].gain_meter(hit.damage / 5);
            // The caught move cannot be cancelled into safety.
            f[attacker].contact = false;
            self.state.hit_stop = 16;
            events.push(Event::Countered { who: victim, at });
            return;
        }
        let armored = self.state.fighters[victim].armored(&self.defs[victim]);
        self.state.hit_stop = self.state.hit_stop.max(hit.hit_stop);
        let f = &mut self.state.fighters;
        let edge = STAGE_HALF - self.defs[victim].push_half;
        let cornered = f[victim].x * direction >= edge;
        let mut push = hit.push;

        if blocked {
            let low = matches!(
                f[victim].action,
                Action::Block { low: true } | Action::BlockStun { low: true, .. }
            );
            // Only specials hurt through a block, and they never kill that way.
            let chip = if kind == Kind::Normal {
                0
            } else {
                hit.damage / 8
            };
            f[victim].health = (f[victim].health - chip).max(1);
            f[victim].hurt |= chip > 0;
            f[victim].set(Action::BlockStun {
                time: hit.block_stun,
                low,
            });
            f[victim].gain_meter(hit.damage / 12);
            f[attacker].gain_meter(hit.damage / 12);
            events.push(Event::Blocked { attacker, at });
        } else if armored {
            f[victim].armor_used = true;
            f[victim].hurt = true;
            f[victim].health = (f[victim].health - hit.damage / 2).max(1);
            events.push(Event::Armored { attacker, at });
            return;
        } else {
            let target = &mut f[victim];
            let was_airborne = target.airborne();
            let damage = scaled(hit.damage, target.combo_hits);
            let hits = target.combo_hits + 1;
            let total = target.combo_damage + damage;
            let juggle = target.juggle + u16::from(was_airborne);
            target.health = (target.health - damage).max(0);
            let dead = target.health == 0;
            let reaction = match hit.reaction {
                // Airborne victims always keep flying.
                Reaction::Stagger if was_airborne => Reaction::Launch(hit.push / 2, 75),
                Reaction::Stagger if dead => Reaction::Launch(45, 90),
                reaction => reaction,
            };
            match reaction {
                Reaction::Stagger => {
                    // Long combos leave less and less stun, so they always end.
                    let stun = hit
                        .hit_stun
                        .saturating_sub(hits.saturating_sub(3) * 2)
                        .max(4);
                    target.set(Action::HitStun(stun));
                    target.vx = 0;
                }
                Reaction::Launch(x, y) => {
                    target.set(Action::Launched);
                    target.vx = x * direction;
                    target.vy = y;
                    push = 0;
                }
                Reaction::Trip => {
                    target.set(Action::Launched);
                    target.vx = 20 * direction;
                    target.vy = 45;
                    push = 0;
                }
            }
            target.combo_hits = hits;
            target.hurt = true;
            target.combo_damage = total;
            target.juggle = juggle;
            target.gain_meter(damage / 10);
            target.slowed = target.slowed.max(hit.slow);
            f[attacker].gain_meter(damage / 5);
            if hit.heal > 0 {
                after.heal[attacker] = Some((damage, hit.heal));
            }
            let heavy = hit.damage >= 70;
            events.push(Event::Hit {
                attacker,
                index,
                at,
                damage,
                combo: hits,
                heavy,
            });
        }
        // In the corner the attacker slides back instead.
        if cornered && !projectile {
            after.add_push(attacker, -direction * push.max(hit.push / 2));
        } else {
            after.add_push(victim, direction * push);
        }
    }

    fn advance_phase(&mut self, events: &mut Vec<Event>) {
        let frame = self.state.phase_frame;
        match self.state.phase {
            Phase::Intro => {
                if frame >= INTRO {
                    self.set_phase(Phase::Fight);
                    events.push(Event::Fight);
                }
            }
            Phase::Fight => self.check_round(events),
            Phase::RoundOver(_) => {
                if frame >= ROUND_END {
                    self.next_round(events);
                }
            }
            Phase::Judgment(winner) => {
                if self.advance_damnation(winner, events) {
                    return;
                }
                let loser = &mut self.state.fighters[1 - winner];
                let struck = frame > 1
                    && (loser.combo_hits > 0 && loser.action != Action::Launched)
                    && matches!(loser.action, Action::Dead | Action::HitStun(_));
                let standing = loser.action == Action::Dazed;
                if struck || (frame >= JUDGMENT && standing) {
                    if loser.action != Action::Dead {
                        loser.set(Action::Dead);
                    }
                    self.finish(Some(winner), events);
                } else if frame >= 2 * JUDGMENT {
                    self.finish(Some(winner), events);
                }
            }
            Phase::MatchOver(_) => {}
        }
    }

    fn finish(&mut self, winner: Option<usize>, events: &mut Vec<Event>) {
        self.set_phase(Phase::MatchOver(winner));
        events.push(Event::MatchEnd { winner });
    }

    fn check_round(&mut self, events: &mut Vec<Event>) {
        let timed = self.rules.round_seconds > 0;
        if timed {
            self.state.clock = self.state.clock.saturating_sub(1);
        }
        let time_out = timed && self.state.clock == 0;
        self.rage(time_out, events);
        let time_out = time_out && self.state.clock == 0;
        let health = [0, 1].map(|who| self.state.fighters[who].health);
        let [a, b] = self.shares();
        let knockout = health[0] == 0 || health[1] == 0;
        if !knockout && !time_out {
            return;
        }
        let winner = match a.cmp(&b) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        };
        let perfect = winner.is_some_and(|who| !self.state.fighters[who].hurt);
        events.push(Event::RoundEnd {
            winner,
            perfect,
            time_out: !knockout,
        });
        self.state.projectiles.clear();
        if time_out && self.state.fighters.iter().any(|f| f.action == Action::Held) {
            // Time also ends a hold.
            self.break_throw(events);
        }
        if let Some(winner) = winner {
            self.state.wins[winner] += 1;
            if self.state.wins[winner] >= self.rules.rounds_to_win {
                // The loser gets up once more to face judgment.
                let loser = &mut self.state.fighters[1 - winner];
                loser.health = 1;
                loser.combo_hits = 0;
                self.set_phase(Phase::Judgment(winner));
                events.push(Event::Judgment { winner });
                return;
            }
        }
        self.set_phase(Phase::RoundOver(winner));
    }

    /// Health of both fighters as shares of their full health, on a common scale.
    fn shares(&self) -> [i32; 2] {
        [0, 1].map(|who| self.state.fighters[who].health * self.defs[1 - who].health)
    }

    /// Denies the endboss its final defeat once, and feeds its anger afterwards.
    fn rage(&mut self, time_out: bool, events: &mut Vec<Event>) {
        let Some(boss) = self.defs[1].boss.filter(|_| self.rules.boss) else {
            return;
        };
        let last = self.state.wins[0] + 1 >= self.rules.rounds_to_win;
        let frame = self.state.phase_frame;
        let [ahead, behind] = self.shares();
        let late = time_out && ahead > behind;
        let [player, devil] = &mut self.state.fighters;
        if devil.enraged {
            if frame.is_multiple_of(crate::FPS) {
                devil.gain_meter(boss.meter);
            }
            return;
        }
        // If both fall together there is nobody left to frighten.
        if (devil.health > 0 && !late) || player.health == 0 || !last {
            return;
        }
        devil.enraged = true;
        devil.health = (self.defs[1].health * boss.health / 100).max(1);
        devil.y = 0;
        devil.vx = 0;
        devil.vy = 0;
        devil.push = 0;
        devil.set(Action::Rise);
        devil.combo_hits = 0;
        devil.combo_damage = 0;
        devil.juggle = 0;
        player.push = player.facing * -BREAKER_PUSH;
        if !player.airborne() {
            player.set(Action::BlockStun {
                time: 50,
                low: false,
            });
        }
        self.state.projectiles.clear();
        // Time to fight the second life.
        self.state.clock = self.rules.round_seconds * crate::FPS;
        events.push(Event::Rise { who: 1 });
    }

    /// Damage of `attacker` including the rage of the endboss.
    fn power(&self, attacker: usize, damage: i32) -> i32 {
        match self.defs[attacker].boss {
            Some(boss) if self.state.fighters[attacker].enraged => damage * boss.damage / 100,
            _ => damage,
        }
    }

    fn next_round(&mut self, events: &mut Vec<Event>) {
        if self.state.round >= MAX_ROUNDS {
            let [a, b] = self.state.wins;
            let winner = match a.cmp(&b) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => None,
            };
            self.finish(winner, events);
            return;
        }
        self.state.round += 1;
        self.state.clock = self.rules.round_seconds * crate::FPS;
        self.state.hit_stop = 0;
        self.state.projectiles.clear();
        for who in 0..2 {
            let before = &self.state.fighters[who];
            // Meter and rage carry over, health does not.
            let (meter, enraged) = (before.meter, before.enraged);
            let fighter = &mut self.state.fighters[who];
            *fighter = enter(&self.defs[who], &self.rules, who);
            fighter.meter = meter;
            fighter.enraged = enraged;
        }
        self.set_phase(Phase::Intro);
        events.push(Event::RoundStart {
            round: self.state.round,
        });
    }
}

/// A fighter at the start of a round.
fn enter(def: &FighterDef, rules: &Rules, who: usize) -> Fighter {
    let side = if who == 0 { -1 } else { 1 };
    let mut fighter = Fighter::new(def, side * START_X, -side);
    fighter.health = (def.health * rules.health[who] / 100).clamp(1, def.health);
    fighter
}

/// Combo scaling: full damage for two hits, then 10% less per hit, at least 30%.
fn scaled(damage: i32, previous_hits: u16) -> i32 {
    let percent = (110 - 10 * i32::from(previous_hits)).clamp(30, 100);
    (damage * percent / 100).max(1)
}
