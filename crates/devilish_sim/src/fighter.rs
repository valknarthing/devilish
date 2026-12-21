//! One fighter: state machine, movement and command selection.

use crate::collision::{LocalBox, Rect};
use crate::command::InputBuffer;
use crate::data::{Dir, FighterDef, Kind, Level, MAX_METER, SEGMENT, Stance};
use crate::input::{Button, InputFrame};
use crate::world::{Event, STAGE_HALF};

/// Crouched frames before leaving the floor.
const JUMP_SQUAT: u16 = 4;
/// Recovery after an empty jump.
const LANDING: u16 = 3;
/// Recovery after an air special, or a blocked dive would leave the attacker first to act.
const DIVE_LANDING: u16 = 15;
/// Time on the floor after a knockdown.
const DOWN_TIME: u16 = 28;
/// Extra time on the floor while holding down.
const DOWN_DELAY: u16 = 22;
/// Standing up. Cannot be hit meanwhile.
const GET_UP: u16 = 22;
/// A special can be enhanced during its first frames.
const ENHANCE_WINDOW: u16 = 10;
/// A breaker costs two segments.
const BREAKER_COST: i32 = 2 * SEGMENT;
/// Duration of the breaker burst.
const BREAKER_TIME: u16 = 24;
/// Length of the endboss rising again.
pub const RISE_TIME: u16 = 110;
/// Both fighters recover for this long after a broken throw.
const TECH_TIME: u16 = 20;

/// What a fighter is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Standing.
    Idle,
    /// Walking: 1 forward, -1 back.
    Walk(i32),
    /// Crouching.
    Crouch,
    /// Dashing: 1 forward, -1 back.
    Dash(i32),
    /// About to jump: -1 back, 0 up, 1 forward.
    JumpSquat(i32),
    /// In the air and able to attack.
    Jump,
    /// Landing recovery of this many frames.
    Land(u16),
    /// Holding block.
    Block {
        /// Crouching.
        low: bool,
    },
    /// Performing the move with this index.
    Attack(usize),
    /// Holding the opponent, using the throw of this move.
    Throwing(usize),
    /// Held by the opponent.
    Held,
    /// A throw was broken.
    Tech,
    /// Stunned on the feet for this many frames.
    HitStun(u16),
    /// Stunned while blocking.
    BlockStun {
        /// Duration.
        time: u16,
        /// Crouching.
        low: bool,
    },
    /// Flying after a launch. Can be juggled.
    Launched,
    /// On the floor.
    Down,
    /// Standing up.
    GetUp,
    /// Breaker burst.
    Breaker,
    /// The endboss rises for a second life.
    Rise,
    /// Beaten, swaying, waiting for judgment.
    Dazed,
    /// Out of the fight.
    Dead,
    /// Won the round.
    Victory,
    /// Performing the Damnation with this index.
    Damning(usize),
    /// Suffering the opponent's Damnation with this index, and what is left afterwards.
    Damned(usize),
}

/// State of one fighter.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Fighter {
    /// Centre between the feet.
    pub x: i32,
    /// Height above the floor.
    pub y: i32,
    /// Horizontal speed in arena coordinates.
    pub vx: i32,
    /// Upward speed.
    pub vy: i32,
    /// Knockback speed, fades by itself.
    pub push: i32,
    /// 1 faces right, -1 faces left.
    pub facing: i32,
    /// Current action.
    pub action: Action,
    /// Frames since the action started.
    pub frame: u16,
    /// Remaining health.
    pub health: i32,
    /// Sin meter, 0 to [`MAX_METER`].
    pub meter: i32,
    /// Hits of the current move that already connected, as bits.
    pub connected: u8,
    /// The current move touched the opponent.
    pub contact: bool,
    /// The current move already absorbed a hit.
    pub armor_used: bool,
    /// Hits taken in the current combo.
    pub combo_hits: u16,
    /// Damage taken in the current combo.
    pub combo_damage: i32,
    /// Hits taken in the air during the current combo.
    pub juggle: u16,
    /// Extra jumps used since the last time on the ground.
    pub air_jumps: u8,
    /// Remaining frames at half speed.
    pub slowed: u16,
    /// Lost health in this round, even if it was healed since.
    pub hurt: bool,
    /// The endboss lives for the second time.
    pub enraged: bool,
    /// Input history.
    pub input: InputBuffer,
}

impl Fighter {
    /// A fighter ready for the first round.
    pub fn new(def: &FighterDef, x: i32, facing: i32) -> Self {
        Self {
            x,
            y: 0,
            vx: 0,
            vy: 0,
            push: 0,
            facing,
            action: Action::Idle,
            frame: 0,
            health: def.health,
            meter: 0,
            connected: 0,
            contact: false,
            armor_used: false,
            combo_hits: 0,
            combo_damage: 0,
            juggle: 0,
            air_jumps: 0,
            slowed: 0,
            hurt: false,
            enraged: false,
            input: InputBuffer::default(),
        }
    }

    /// Starts an action.
    pub fn set(&mut self, action: Action) {
        self.action = action;
        self.frame = 0;
        self.connected = 0;
        self.contact = false;
        self.armor_used = false;
        if matches!(
            action,
            Action::Idle | Action::Walk(_) | Action::Crouch | Action::Block { .. }
        ) {
            self.combo_hits = 0;
            self.combo_damage = 0;
            self.juggle = 0;
        }
    }

    /// Changes the action only if it differs, so loops do not restart.
    fn keep(&mut self, action: Action) {
        if self.action != action {
            self.set(action);
        }
    }

    /// True if feet are off the floor.
    pub fn airborne(&self) -> bool {
        self.y > 0 || matches!(self.action, Action::Jump | Action::Launched)
    }

    /// Ends an action: falls in the air, stands on the ground.
    fn rest(&mut self) {
        self.set(if self.airborne() {
            Action::Jump
        } else {
            Action::Idle
        });
    }

    /// True if the fighter can freely choose a new action.
    pub fn neutral(&self) -> bool {
        matches!(
            self.action,
            Action::Idle | Action::Walk(_) | Action::Crouch | Action::Block { .. }
        )
    }

    /// True while being comboed.
    pub fn stunned(&self) -> bool {
        matches!(self.action, Action::HitStun(_) | Action::Launched)
    }

    /// Adds meter.
    pub fn gain_meter(&mut self, amount: i32) {
        self.meter = (self.meter + amount).clamp(0, MAX_METER);
    }

    /// True if strikes and projectiles pass through.
    pub fn invincible(&self, def: &FighterDef) -> bool {
        match self.action {
            Action::GetUp
            | Action::Down
            | Action::Held
            | Action::Throwing(_)
            | Action::Tech
            | Action::Breaker
            | Action::Rise
            | Action::Dead
            | Action::Damning(_)
            | Action::Damned(_)
            | Action::Victory => true,
            Action::Attack(i) => def.moves[i]
                .invincible
                .is_some_and(|w| w.contains(self.frame)),
            _ => false,
        }
    }

    /// True if the current frame absorbs a hit.
    pub fn armored(&self, def: &FighterDef) -> bool {
        let Action::Attack(i) = self.action else {
            return false;
        };
        !self.armor_used && def.moves[i].armor.is_some_and(|w| w.contains(self.frame))
    }

    /// Walking, dashing and jumping speed under the current conditions.
    const fn pace(&self, speed: i32) -> i32 {
        if self.slowed > 0 { speed / 2 } else { speed }
    }

    /// Restores a share of `damage`. The beaten cannot heal.
    pub(crate) fn heal(&mut self, def: &FighterDef, damage: i32, percent: i32) {
        if self.health > 0 {
            self.health = (self.health + damage * percent / 100).min(def.health);
        }
    }

    /// Index of the move that answers a strike right now.
    pub(crate) fn counters(&self, def: &FighterDef) -> Option<usize> {
        let Action::Attack(i) = self.action else {
            return None;
        };
        let counter = def.moves[i].counter.as_ref()?;
        let ready = counter.window.contains(self.frame);
        ready.then(|| def.find(&counter.into)).flatten()
    }

    /// True if a throw can grab this fighter.
    pub fn throwable(&self, def: &FighterDef) -> bool {
        !self.airborne()
            && !self.invincible(def)
            && !matches!(
                self.action,
                Action::HitStun(_) | Action::BlockStun { .. } | Action::JumpSquat(_)
            )
    }

    /// True if an air throw can grab this fighter. Victims of a combo cannot be grabbed.
    pub fn catchable(&self, def: &FighterDef) -> bool {
        self.y > 0
            && !self.invincible(def)
            && matches!(self.action, Action::Jump | Action::Attack(_))
    }

    /// True if an attack of `level` is blocked right now.
    pub fn blocks(&self, level: Level) -> bool {
        let low = match self.action {
            Action::Block { low } | Action::BlockStun { low, .. } => low,
            _ => return false,
        };
        match level {
            Level::High | Level::Mid => true,
            Level::Low => low,
            Level::Overhead => !low,
            Level::Unblockable => false,
        }
    }

    /// True if the fighter is low enough for high attacks to pass overhead.
    pub fn ducking(&self, def: &FighterDef) -> bool {
        match self.action {
            Action::Crouch | Action::Block { low: true } | Action::BlockStun { low: true, .. } => {
                true
            }
            Action::Attack(i) => def.moves[i].stance == Stance::Crouch,
            _ => false,
        }
    }

    /// Vulnerable boxes for the current action, facing right.
    pub fn local_hurt_boxes<'a>(&self, def: &'a FighterDef) -> &'a [LocalBox] {
        if self.airborne() {
            &def.air
        } else if self.ducking(def) {
            &def.crouch
        } else {
            &def.stand
        }
    }

    /// Vulnerable boxes in arena coordinates.
    pub fn hurt_boxes<'a>(&'a self, def: &'a FighterDef) -> impl Iterator<Item = Rect> + 'a {
        self.local_hurt_boxes(def)
            .iter()
            .map(|area| area.at(self.x, self.y, self.facing))
    }

    /// Advances timers and ends finished actions. Runs before input is read.
    pub(crate) fn advance(&mut self, def: &FighterDef, events: &mut Vec<Event>, who: usize) {
        self.frame = self.frame.saturating_add(1);
        self.slowed = self.slowed.saturating_sub(1);
        let frame = self.frame;
        match self.action {
            Action::Dash(dir) => {
                let dash = if dir > 0 {
                    def.dash_forward
                } else {
                    def.dash_back
                };
                if frame >= dash.frames {
                    self.set(Action::Idle);
                }
            }
            Action::JumpSquat(dir) if frame >= JUMP_SQUAT => {
                self.vy = def.jump_speed;
                self.vx = self.pace(def.jump_drift) * dir * self.facing;
                self.set(Action::Jump);
                events.push(Event::Jump { who });
            }
            Action::Land(time) if frame >= time => self.set(Action::Idle),
            Action::Attack(i) if frame >= def.moves[i].total => self.rest(),
            Action::Throwing(i) if def.moves[i].throw.is_none_or(|t| frame >= t.total) => {
                self.rest();
            }
            Action::Tech if frame >= TECH_TIME => self.rest(),
            Action::Breaker if frame >= BREAKER_TIME => self.rest(),
            Action::Rise if frame >= RISE_TIME => self.rest(),
            Action::HitStun(time) if frame >= time => self.set(Action::Idle),
            Action::BlockStun { time, low } if frame >= time => {
                self.set(if self.input.now().button(Button::Block) {
                    Action::Block { low }
                } else {
                    Action::Idle
                });
            }
            Action::Down => {
                let delayed = self.input.now().has(InputFrame::DOWN);
                if frame >= DOWN_TIME + if delayed { DOWN_DELAY } else { 0 } {
                    self.set(Action::GetUp);
                }
            }
            Action::GetUp if frame >= GET_UP => self.set(Action::Idle),
            _ => {}
        }
    }

    /// Turns towards the opponent if the feet are free.
    pub(crate) fn face(&mut self, other_x: i32) {
        let free = self.neutral() || matches!(self.action, Action::Land(_) | Action::GetUp);
        if free && self.y == 0 && other_x != self.x {
            self.facing = (other_x - self.x).signum();
        }
    }

    /// Reads input and picks the next action. Returns true if a breaker was triggered.
    /// `shot` is true while an own projectile is in flight.
    pub(crate) fn decide(
        &mut self,
        def: &FighterDef,
        shot: bool,
        events: &mut Vec<Event>,
        who: usize,
    ) -> bool {
        if self.stunned()
            && self.meter >= BREAKER_COST
            && self.input.pressed(Button::Block).is_some()
            && self.input.held(Dir::Forward, self.facing)
        {
            self.meter -= BREAKER_COST;
            self.input.consume();
            self.vx = 0;
            self.vy = 0;
            self.push = 0;
            self.set(Action::Breaker);
            events.push(Event::Breaker { who });
            return true;
        }
        if self.try_enhance(def, shot, events, who) {
            return false;
        }
        if let Some(index) = self.choose_move(def, shot) {
            let mv = &def.moves[index];
            self.meter -= mv.cost;
            self.input.consume();
            if !self.airborne() {
                self.vx = 0;
            }
            self.set(Action::Attack(index));
            events.push(Event::MoveStart { who, index });
            return false;
        }
        if self.neutral() && self.y == 0 {
            self.move_freely();
        } else if self.action == Action::Jump
            && self.air_jumps < def.air_jumps
            && self.input.tapped(Dir::Up, self.facing)
        {
            self.air_jumps += 1;
            self.vy = def.jump_speed * 4 / 5;
            self.vx = self.pace(def.jump_drift) * self.input.now().x();
            self.set(Action::Jump);
            events.push(Event::Jump { who });
        }
        false
    }

    /// Ground movement and blocking.
    fn move_freely(&mut self) {
        let (facing, input) = (self.facing, self.input.now());
        let forward = input.x() * facing;
        let low = input.has(InputFrame::DOWN);
        self.vx = 0;
        if input.button(Button::Block) {
            self.keep(Action::Block { low });
        } else if self.input.double_tap(Dir::Forward, facing) {
            self.input.consume();
            self.set(Action::Dash(1));
        } else if self.input.double_tap(Dir::Back, facing) {
            self.input.consume();
            self.set(Action::Dash(-1));
        } else if input.has(InputFrame::UP) {
            self.set(Action::JumpSquat(forward));
        } else if low {
            self.keep(Action::Crouch);
        } else if forward != 0 {
            self.keep(Action::Walk(forward));
        } else {
            self.keep(Action::Idle);
        }
    }

    /// Upgrades a special that just started.
    fn try_enhance(
        &mut self,
        def: &FighterDef,
        shot: bool,
        events: &mut Vec<Event>,
        who: usize,
    ) -> bool {
        let Action::Attack(i) = self.action else {
            return false;
        };
        let Some(index) = def.moves[i].enhanced.as_deref().and_then(|id| def.find(id)) else {
            return false;
        };
        let cost = def.moves[index].cost;
        if self.frame > ENHANCE_WINDOW
            || self.contact
            || self.meter < cost
            || (shot && def.moves[index].projectile.is_some())
            || def.moves[i]
                .startup()
                .is_some_and(|startup| self.frame >= startup)
            || self.input.pressed(Button::Block).is_none()
        {
            return false;
        }
        self.meter -= cost;
        self.input.consume();
        // Keeps the frame: the enhanced version continues the same animation.
        self.action = Action::Attack(index);
        events.push(Event::Enhanced { who, index });
        true
    }

    /// The most specific move whose command matches and that is allowed now.
    fn choose_move(&self, def: &FighterDef, shot: bool) -> Option<usize> {
        let current = match self.action {
            Action::Attack(i) => {
                if !def.moves[i].cancel.is_some_and(|w| w.contains(self.frame)) {
                    return None;
                }
                Some(&def.moves[i])
            }
            Action::Jump => None,
            _ if self.neutral() => None,
            _ => return None,
        };
        let crouching = self.input.held(Dir::Down, self.facing);
        let allowed = |mv: &crate::data::MoveDef| {
            if mv.cost > self.meter || (shot && mv.projectile.is_some()) {
                return false;
            }
            let stance = match mv.stance {
                Stance::Air => self.airborne(),
                _ if self.airborne() => false,
                Stance::Crouch => crouching,
                Stance::Stand => !crouching || mv.kind != Kind::Normal,
            };
            let order = match current {
                None => mv.follows.is_empty(),
                Some(now) => {
                    mv.follows.contains(&now.id)
                        || (self.contact && mv.follows.is_empty() && rank(mv.kind) > rank(now.kind))
                }
            };
            // Blocking is safe, so it must be released before a normal comes out.
            let blocking = matches!(self.action, Action::Block { .. });
            stance && order && !(blocking && mv.kind == Kind::Normal)
        };
        def.moves
            .iter()
            .enumerate()
            .filter_map(|(index, mv)| {
                let trigger = mv.trigger.as_ref()?;
                (allowed(mv) && self.input.matches(trigger, self.facing))
                    .then_some((index, trigger.priority()))
            })
            // Ties go to the move listed first.
            .rev()
            .max_by_key(|(_, priority)| *priority)
            .map(|(index, _)| index)
    }

    /// Applies speed and gravity.
    pub(crate) fn travel(&mut self, def: &FighterDef, events: &mut Vec<Event>, who: usize) {
        let mut gravity = def.gravity;
        match self.action {
            Action::Walk(dir) => {
                let speed = if dir > 0 {
                    def.walk_forward
                } else {
                    def.walk_back
                };
                let percent = match def.boss {
                    Some(boss) if self.enraged => boss.speed,
                    _ => 100,
                };
                self.vx = self.pace(speed * percent / 100) * dir * self.facing;
            }
            Action::Dash(dir) => {
                let dash = if dir > 0 {
                    def.dash_forward
                } else {
                    def.dash_back
                };
                self.vx = self.pace(dash.speed) * dir * self.facing;
            }
            Action::Attack(i) => {
                if self.y == 0 {
                    self.vx = 0;
                }
                for motion in &def.moves[i].motion {
                    if motion.from <= self.frame && self.frame <= motion.to {
                        self.vx = motion.x * self.facing;
                        if motion.y != 0 {
                            self.vy = motion.y;
                            gravity = 0;
                        }
                    }
                }
            }
            Action::Jump => {}
            // Every further juggle hit makes the victim heavier.
            Action::Launched => gravity += gravity * i32::from(self.juggle) / 6,
            Action::Held => return,
            // Both hang in the air until the victim is released.
            Action::Throwing(i)
                if def.moves[i]
                    .throw
                    .is_some_and(|t| t.air && self.frame < t.release) =>
            {
                self.vx = 0;
                self.vy = 0;
                gravity = 0;
            }
            _ => self.vx = 0,
        }
        self.x += self.vx + self.push;
        self.push = self.push * 5 / 6;

        if self.y > 0 || self.vy != 0 {
            self.y += self.vy;
            self.vy -= gravity;
            if self.y <= 0 && self.vy <= 0 {
                self.land(def, events, who);
            }
        }
        self.y = self.y.max(0);
        self.x = self
            .x
            .clamp(-STAGE_HALF + def.push_half, STAGE_HALF - def.push_half);
    }

    fn land(&mut self, def: &FighterDef, events: &mut Vec<Event>, who: usize) {
        self.y = 0;
        self.air_jumps = 0;
        self.vx = 0;
        self.vy = 0;
        match self.action {
            Action::Launched => {
                self.set(if self.health > 0 {
                    Action::Down
                } else {
                    Action::Dead
                });
                events.push(Event::Crash { who });
            }
            Action::Jump | Action::Attack(_) => {
                let dived = matches!(self.action, Action::Attack(i)
                    if def.moves[i].kind == Kind::Special && def.moves[i].stance == Stance::Air);
                self.set(Action::Land(if dived { DIVE_LANDING } else { LANDING }));
                events.push(Event::Land { who });
            }
            _ => {}
        }
    }
}

/// Moves cancel only into a higher category.
const fn rank(kind: Kind) -> u8 {
    match kind {
        Kind::Normal => 0,
        Kind::Special => 1,
        Kind::Super => 2,
    }
}
