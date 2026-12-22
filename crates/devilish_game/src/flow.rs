//! Screens and modes: what is shown, what a button does there, and which match comes next.
//!
//! [`Flow`] knows nothing about windows, files or drawing. It takes [`Nav`] and answers with
//! [`Order`]s, so whole evenings of play can be tested in a moment.

use bevy::input::keyboard::KeyCode;
use devilish_sim::campaign::{DEVIL, ROSTER, Record};
use devilish_sim::rng::Rng;
use devilish_sim::{Difficulty, Ladder, Rules, Tally};

use crate::arena::{ARENAS, home};
use crate::cli::Gore;
use crate::controls::{ACTIONS, Controls, DIRECTIONS};
use crate::save::{LOUDEST, Quality, Save, Smoothing};
use crate::school::{LESSONS, PARTNER, PUPIL};
use crate::words::Language;

/// Seconds on the title screen before the game plays by itself.
const IDLE: f32 = 30.0;
/// Longest demo fight.
const DEMO: f32 = 60.0;
/// Seconds for which the highscores are shown between demos.
const SCORES: f32 = 10.0;
/// Seconds to decide whether to go on.
const COUNTDOWN: u32 = 9;
/// Seconds after a match in which buttons still belong to the fight.
const REFLEX: f32 = 0.6;
/// Shortest time of the versus card.
const CARD: f32 = 2.6;
/// Columns of the selection screen.
pub const COLUMNS: usize = 4;

/// Menu buttons of one player that went down in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub ok: bool,
    pub back: bool,
    pub start: bool,
}

impl Nav {
    /// True if anything was pressed.
    pub fn any(self) -> bool {
        self != Self::default()
    }

    /// Presses of either player.
    pub fn or(self, other: Self) -> Self {
        Self {
            up: self.up || other.up,
            down: self.down || other.down,
            left: self.left || other.left,
            right: self.right || other.right,
            ok: self.ok || other.ok,
            back: self.back || other.back,
            start: self.start || other.start,
        }
    }

    fn side(self) -> i32 {
        i32::from(self.right) - i32::from(self.left)
    }
}

/// What is being played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Mode {
    Arcade,
    /// Two players.
    Versus,
    /// One player against the computer.
    Computer,
    Survival,
    Training,
    /// First steps with a helpful partner.
    Lessons,
    /// Combos to learn.
    Trials,
    /// The computer against itself.
    Demo,
    /// A match from the command line.
    Direct,
}

/// What is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Screen {
    Title,
    Menu,
    Level,
    /// Ways to train.
    School,
    /// Combos of the chosen fighter.
    Trials,
    Select,
    Arena,
    /// Both names while the fighters load.
    Card,
    Fight,
    Pause,
    Moves,
    /// Training settings.
    Dummy,
    Result,
    Continue,
    /// Part of the story at the end of Arcade.
    Ending(usize),
    /// The Devil can be played from now on.
    Freed,
    Initials,
    Scores,
    Options,
    /// Options for the picture.
    Picture,
    /// Options that make reading and following easier.
    Access,
    Controls,
    Credits,
}

/// Who controls a fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Player,
    /// Skill from 0 to 100.
    Computer(u32),
    /// Follows the training settings.
    Dummy,
}

/// A match to start.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// Fighter IDs.
    pub fighters: [String; 2],
    /// Settings of the match.
    pub rules: Rules,
    /// Who plays.
    pub sides: [Side; 2],
    /// ID of the arena.
    pub arena: String,
}

/// Something the game has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Load and start a match.
    Fight(Setup),
    /// Show the scene behind the menus.
    Backdrop,
    /// The same match again.
    Rematch,
    /// Lessons and trials: set up the current task.
    Task,
    /// Trials: perform the combo.
    Show,
    /// Training: back to the start positions.
    Reset,
    /// Training: start with the final judgment.
    Judgment,
    /// Training: start or stop recording the dummy.
    Record,
    /// Training: start or stop the recording.
    Play,
    /// Write the save.
    Store,
    /// Leave the game.
    Quit,
    /// A sound.
    Sound(&'static str),
}

/// What the dummy does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Stance {
    Stand,
    Crouch,
    Jump,
    Guard,
    /// Takes the first hit and blocks afterwards.
    Recover,
    Fight,
}

impl Stance {
    const ALL: [(Self, &'static str); 6] = [
        (Self::Stand, "Stands"),
        (Self::Crouch, "Crouches"),
        (Self::Jump, "Jumps"),
        (Self::Guard, "Blocks everything"),
        (Self::Recover, "Blocks after a hit"),
        (Self::Fight, "Fights back"),
    ];

    /// Text on the settings page.
    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// Training settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drill {
    /// What the dummy does.
    pub stance: Stance,
    /// The Sin meter refills by itself.
    pub meter: bool,
    /// Frame data and inputs are shown.
    pub info: bool,
    /// Hit boxes are shown.
    pub boxes: bool,
}

impl Default for Drill {
    fn default() -> Self {
        Self {
            stance: Stance::Stand,
            meter: true,
            info: true,
            boxes: false,
        }
    }
}

/// A cursor on the selection screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    /// Index in the roster.
    pub at: usize,
    /// Chosen.
    pub done: bool,
}

/// How a match ended.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// `None` is a draw.
    pub winner: Option<usize>,
    /// What player one achieved.
    pub tally: Tally,
    /// Remaining health of player one in percent.
    pub health: i32,
}

/// Entries of the main menu.
pub const MENU: [(&str, &str); 8] = [
    ("Arcade", "Seven fighters. Then the Devil."),
    ("Versus", "Two players, one grave."),
    ("Duel", "One match against the computer."),
    ("Survival", "One life. No end of enemies."),
    (
        "Training",
        "First steps, combos and a dummy that never complains.",
    ),
    ("Highscores", "Names that are still remembered."),
    ("Options", "Language, sound, blood, picture and controls."),
    ("Leave", "Back to the living."),
];

/// A line of the options pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Choice {
    Language,
    Music,
    Effects,
    Gore,
    Seconds,
    Rumble,
    Picture,
    Access,
    Controls,
    Credits,
    Quality,
    Smoothing,
    Lines,
    Blur,
    Frames,
    Fullscreen,
    Large,
    Markers,
    Calm,
    Back,
}

impl Choice {
    /// Lines of an options page.
    pub fn all(screen: Screen) -> &'static [Self] {
        match screen {
            Screen::Picture => &[
                Self::Quality,
                Self::Smoothing,
                Self::Lines,
                Self::Blur,
                Self::Frames,
                Self::Fullscreen,
                Self::Back,
            ],
            Screen::Access => &[Self::Large, Self::Markers, Self::Calm, Self::Back],
            _ => &[
                Self::Language,
                Self::Music,
                Self::Effects,
                Self::Gore,
                Self::Seconds,
                Self::Rumble,
                Self::Picture,
                Self::Access,
                Self::Controls,
                Self::Credits,
                Self::Back,
            ],
        }
    }

    /// Name on the page.
    pub fn name(self) -> &'static str {
        match self {
            Self::Language => "Language",
            Self::Music => "Music",
            Self::Effects => "Effects",
            Self::Gore => "Gore",
            Self::Seconds => "Round length",
            Self::Rumble => "Rumble",
            Self::Picture => "Picture",
            Self::Access => "Reading and seeing",
            Self::Controls => "Controls",
            Self::Credits => "Credits",
            Self::Quality => "Picture quality",
            Self::Smoothing => "Edge smoothing",
            Self::Lines => "Sharpness",
            Self::Blur => "Motion blur",
            Self::Frames => "Pictures a second",
            Self::Fullscreen => "Full screen",
            Self::Large => "Small print",
            Self::Markers => "Numbers above fighters",
            Self::Calm => "Flashes and shaking",
            Self::Back => "Back",
        }
    }
}

/// Lines of the scene to choose from. 0 follows the quality, the last one is every pixel.
pub const LINES: [u32; 6] = [0, 720, 900, 1080, 1440, u32::MAX];
/// Most pictures a second to choose from. 0 follows the screen.
pub const FRAMES: [u32; 4] = [0, 120, 60, 30];

/// Entries of the pause menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PauseItem {
    Resume,
    Moves,
    Dummy,
    /// Lets the game perform the combo.
    Show,
    /// Next lesson or combo.
    Next,
    /// Another combo from the list.
    Combos,
    Again,
    Leave,
}

/// Ways to train.
pub const SCHOOL: [(&str, &str); 3] = [
    (
        "First steps",
        "Fourteen short lessons, from walking to judgment.",
    ),
    ("Combos", "Six for every fighter, from easy to hard."),
    ("Free training", "A dummy that never complains."),
];
/// Combos of each fighter.
pub const COMBOS: usize = 6;

/// Everything about the current session.
#[derive(bevy::prelude::Resource, Clone, Debug)]
pub struct Flow {
    /// Current screen.
    pub screen: Screen,
    /// Current mode.
    pub mode: Mode,
    /// Selected line of a list.
    pub cursor: usize,
    /// Cursors of both players on the selection screen.
    pub picks: [Pick; 2],
    /// Arcade run.
    pub ladder: Option<Ladder>,
    /// Opponents beaten in Survival.
    pub streak: u32,
    /// Score of this run, if the mode counts one.
    pub points: u32,
    /// Won matches of this pairing.
    pub wins: [u32; 2],
    /// Result of the last match.
    pub outcome: Outcome,
    /// Points of the last match.
    pub gained: u32,
    /// Fighters of the current match.
    pub fighters: [String; 2],
    /// Seconds left to continue.
    pub countdown: u32,
    /// Initials being entered.
    pub initials: [u8; 3],
    /// Highscore table on the screen.
    pub table: usize,
    /// New entry in that table.
    pub place: Option<usize>,
    /// Training settings.
    pub drill: Drill,
    /// Current lesson or combo.
    pub task: usize,
    /// Selected column of the controls page: keys of both players, then their gamepads.
    pub column: usize,
    /// The next key or button is bound to the selected action.
    pub waiting: bool,
    /// Chosen arena.
    arena: Option<&'static str>,
    /// Last line chosen in the main menu.
    line: usize,
    /// Seconds on this screen.
    pub age: f32,
    /// The picture has to be drawn again.
    pub dirty: bool,
    /// The computer plays for player one.
    pub autoplay: bool,
    done: bool,
    freed: bool,
    health: i32,
    seed: u64,
    /// Who has not been in a demo fight for a while.
    waiting_list: Vec<usize>,
    orders: Vec<Order>,
}

/// Names of all highscore tables.
pub fn tables() -> [String; 6] {
    let [a, b, c, d, e] = Difficulty::ALL.map(|level| format!("Arcade: {}", level.name()));
    [a, b, c, d, e, "Survival".into()]
}

impl Flow {
    /// Starts at the title.
    pub fn new(seed: u64) -> Self {
        Self {
            screen: Screen::Title,
            mode: Mode::Demo,
            cursor: 0,
            picks: [Pick::default(), Pick { at: 3, done: false }],
            ladder: None,
            streak: 0,
            points: 0,
            wins: [0; 2],
            outcome: Outcome::default(),
            gained: 0,
            fighters: Default::default(),
            countdown: COUNTDOWN,
            initials: *b"AAA",
            table: 0,
            place: None,
            drill: Drill::default(),
            task: 0,
            column: 0,
            waiting: false,
            arena: None,
            line: 0,
            age: 0.0,
            dirty: true,
            autoplay: false,
            done: false,
            freed: false,
            health: 100,
            seed,
            waiting_list: Vec::new(),
            orders: Vec::new(),
        }
    }

    /// Starts in the middle of a match that was prepared elsewhere.
    pub fn direct(fighters: [String; 2]) -> Self {
        Self {
            screen: Screen::Fight,
            mode: Mode::Direct,
            fighters,
            ..Self::new(1)
        }
    }

    /// True while a match should be running.
    pub fn fighting(&self) -> bool {
        self.screen == Screen::Fight
    }

    /// True if the fight is visible but stands still.
    pub fn paused(&self) -> bool {
        matches!(
            self.screen,
            Screen::Pause | Screen::Moves | Screen::Dummy | Screen::Card
        )
    }

    /// True if the scene is only a backdrop for a menu.
    pub fn in_menus(&self) -> bool {
        matches!(
            self.screen,
            Screen::Title
                | Screen::Menu
                | Screen::Level
                | Screen::School
                | Screen::Trials
                | Screen::Select
                | Screen::Arena
                | Screen::Scores
                | Screen::Options
                | Screen::Picture
                | Screen::Access
                | Screen::Controls
                | Screen::Credits
                | Screen::Initials
                | Screen::Freed
                | Screen::Ending(_)
        )
    }

    /// True on the pages after the last fight of Arcade.
    pub fn in_ending(&self) -> bool {
        matches!(self.screen, Screen::Ending(_) | Screen::Freed)
    }

    /// True on the result page if a player, and not the computer, won.
    pub fn triumph(&self) -> bool {
        self.screen == Screen::Result
            && match self.mode {
                Mode::Versus => self.outcome.winner.is_some(),
                _ => self.outcome.winner == Some(0),
            }
    }

    /// True if there is a task to learn.
    pub fn learning(&self) -> bool {
        matches!(self.mode, Mode::Lessons | Mode::Trials)
    }

    /// Everything to do since the last call.
    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    fn show(&mut self, screen: Screen) {
        if self.screen == Screen::Menu {
            self.line = self.cursor;
        }
        self.screen = screen;
        // The main menu remembers the last choice.
        self.cursor = if screen == Screen::Menu { self.line } else { 0 };
        self.age = 0.0;
        self.dirty = true;
    }

    fn sound(&mut self, name: &'static str) {
        self.orders.push(Order::Sound(name));
        self.dirty = true;
    }

    /// Returns to the main menu.
    fn leave(&mut self) {
        self.orders.push(Order::Backdrop);
        self.ladder = None;
        self.show(Screen::Menu);
    }

    /// A match could not be prepared: back to the menu. False if even that has failed.
    pub fn retreat(&mut self) -> bool {
        let possible = !self.in_menus() && self.mode != Mode::Direct;
        if possible {
            self.leave();
        }
        possible
    }

    fn title(&mut self) {
        self.orders.push(Order::Backdrop);
        self.show(Screen::Title);
    }

    /// Entries of the pause menu in this mode.
    pub fn pause_items(&self) -> Vec<PauseItem> {
        if self.learning() {
            let mut items = vec![PauseItem::Resume];
            if self.mode == Mode::Trials {
                items.extend([PauseItem::Show, PauseItem::Next, PauseItem::Combos]);
            } else {
                items.push(PauseItem::Next);
            }
            items.extend([PauseItem::Moves, PauseItem::Leave]);
            return items;
        }
        let mut items = vec![PauseItem::Resume, PauseItem::Moves];
        if self.mode == Mode::Training {
            items.push(PauseItem::Dummy);
        }
        if matches!(
            self.mode,
            Mode::Training | Mode::Versus | Mode::Computer | Mode::Direct
        ) {
            items.push(PauseItem::Again);
        }
        items.push(PauseItem::Leave);
        items
    }

    /// Moves the cursor in a list. Returns the chosen line.
    fn list(&mut self, nav: Nav, length: usize) -> Option<usize> {
        let step = usize::from(nav.down) + (length - 1) * usize::from(nav.up);
        if step > 0 {
            self.cursor = (self.cursor + step) % length;
            self.sound("step");
        }
        if nav.ok || nav.start {
            self.sound("parry");
            return Some(self.cursor);
        }
        None
    }

    /// Passes time. `ready` is true once the fighters are loaded.
    pub fn tick(&mut self, seconds: f32, ready: bool) {
        self.age += seconds;
        match self.screen {
            Screen::Title if self.age > IDLE => self.demo(),
            Screen::Fight if self.mode == Mode::Demo && self.age > DEMO => self.after_demo(),
            Screen::Scores if self.mode == Mode::Demo && self.age > SCORES => self.title(),
            Screen::Card if ready && self.age > CARD => self.show(Screen::Fight),
            Screen::Continue => {
                let left = COUNTDOWN.saturating_sub(self.age as u32);
                if left != self.countdown {
                    self.countdown = left;
                    self.sound("step");
                }
            }
            _ => {}
        }
    }

    /// Reacts to the buttons of both players.
    pub fn press(&mut self, navs: [Nav; 2], save: &mut Save) {
        let nav = navs[0].or(navs[1]);
        if self.screen == Screen::Continue && self.countdown == 0 && !nav.ok {
            self.give_up(save);
            return;
        }
        if !nav.any() {
            return;
        }
        // Kicks meant for the fight must not choose anything here.
        if matches!(self.screen, Screen::Continue | Screen::Result) && self.age < REFLEX {
            return;
        }
        match self.screen {
            Screen::Title => {
                self.sound("round");
                self.show(Screen::Menu);
            }
            Screen::Menu => self.menu(nav, save),
            Screen::Level => self.choose_level(nav, save),
            Screen::School => self.choose_school(nav, save),
            Screen::Trials => self.choose_trial(nav, save),
            Screen::Select => self.select(navs, nav, save),
            Screen::Arena => self.choose_arena(nav, save),
            Screen::Card if (nav.ok || nav.start) && self.age > 0.4 => self.age = CARD,
            Screen::Fight if self.mode == Mode::Demo => {
                self.orders.push(Order::Backdrop);
                self.show(Screen::Title);
            }
            Screen::Fight if nav.start => self.show(Screen::Pause),
            Screen::Pause => self.pause(nav, save),
            Screen::Moves => self.show(Screen::Pause),
            Screen::Dummy => self.adjust_drill(nav),
            Screen::Result => self.after_result(nav, save),
            Screen::Continue if nav.ok || nav.start => {
                if let Some(ladder) = &mut self.ladder {
                    ladder.continue_run();
                    self.points = 0;
                }
                self.sound("burst");
                self.next_stage();
            }
            Screen::Continue if nav.back => self.give_up(save),
            Screen::Ending(page) if nav.ok || nav.start => {
                if page < 2 {
                    self.show(Screen::Ending(page + 1));
                } else if self.freed {
                    self.freed = false;
                    self.sound("damnation");
                    self.show(Screen::Freed);
                } else {
                    self.rank(save);
                }
            }
            Screen::Freed if nav.ok || nav.start => self.rank(save),
            Screen::Initials => self.write_initials(nav, save),
            Screen::Scores => self.browse_scores(nav),
            Screen::Options | Screen::Picture | Screen::Access => self.adjust_options(nav, save),
            Screen::Controls => self.choose_control(nav, save),
            Screen::Credits => self.options_at(Choice::Credits),
            _ => {}
        }
    }

    fn menu(&mut self, nav: Nav, save: &Save) {
        if nav.back {
            self.show(Screen::Title);
            return;
        }
        let Some(choice) = self.list(nav, MENU.len()) else {
            return;
        };
        self.mode = match choice {
            0 => Mode::Arcade,
            1 => Mode::Versus,
            2 => Mode::Computer,
            3 => Mode::Survival,
            4 => return self.show(Screen::School),
            5 => {
                self.mode = Mode::Arcade;
                self.place = None;
                self.table = save.settings.level as usize;
                self.show(Screen::Scores);
                return;
            }
            6 => {
                self.show(Screen::Options);
                return;
            }
            _ => {
                self.orders.push(Order::Quit);
                return;
            }
        };
        self.wins = [0; 2];
        if matches!(self.mode, Mode::Arcade | Mode::Computer) {
            self.show(Screen::Level);
            self.cursor = save.settings.level as usize;
        } else {
            self.open_selection();
        }
    }

    fn choose_school(&mut self, nav: Nav, save: &Save) {
        if nav.back {
            return self.show(Screen::Menu);
        }
        match self.list(nav, SCHOOL.len()) {
            Some(0) => {
                self.mode = Mode::Lessons;
                // Goes on where it was left. Whoever knows everything starts over.
                self.task = save.learned.lessons % LESSONS.len();
                self.begin(PUPIL.into(), PARTNER.into(), save);
            }
            Some(1) => {
                self.mode = Mode::Trials;
                self.open_selection();
            }
            Some(_) => {
                self.mode = Mode::Training;
                self.open_selection();
            }
            None => {}
        }
    }

    /// Back to the ways to train.
    fn school_at(&mut self, line: usize) {
        self.show(Screen::School);
        self.cursor = line;
    }

    /// Shows the combos, with the cursor on the first one that is still missing.
    fn open_trials(&mut self, save: &Save) {
        self.show(Screen::Trials);
        let fighter = &self.fighters[0];
        let missing = (0..COMBOS).find(|combo| !save.learned.knows(fighter, *combo));
        self.cursor = missing.unwrap_or(0);
    }

    fn choose_trial(&mut self, nav: Nav, save: &Save) {
        if nav.back {
            self.open_selection();
        } else if let Some(choice) = self.list(nav, COMBOS) {
            self.task = choice;
            let fighter = self.fighters[0].clone();
            let partner = if fighter == PARTNER { PUPIL } else { PARTNER };
            self.begin(fighter, partner.into(), save);
        }
    }

    /// The task has just been done.
    pub fn praise(&mut self) {
        self.sound("holy");
    }

    /// The task was done and enjoyed: stores it and goes on.
    pub fn passed(&mut self, save: &mut Save) {
        if !self.fighting() || !self.learning() {
            return;
        }
        if self.mode == Mode::Lessons {
            save.learned.lessons = save.learned.lessons.max(self.task + 1);
        } else {
            let combos = save.learned.combos.entry(self.fighters[0].clone());
            combos.or_default().insert(self.task);
        }
        self.orders.push(Order::Store);
        self.next_task(save);
    }

    fn next_task(&mut self, save: &Save) {
        self.task += 1;
        let count = if self.mode == Mode::Lessons {
            LESSONS.len()
        } else {
            COMBOS
        };
        if self.task < count {
            self.orders.push(Order::Task);
            return self.show(Screen::Fight);
        }
        self.sound("victory");
        self.orders.push(Order::Backdrop);
        if self.mode == Mode::Lessons {
            self.school_at(1);
        } else {
            self.open_trials(save);
        }
    }

    fn choose_level(&mut self, nav: Nav, save: &mut Save) {
        if nav.back {
            self.show(Screen::Menu);
        } else if let Some(choice) = self.list(nav, Difficulty::ALL.len()) {
            save.settings.level = Difficulty::ALL[choice];
            self.orders.push(Order::Store);
            self.open_selection();
        }
    }

    fn open_selection(&mut self) {
        for pick in &mut self.picks {
            pick.done = false;
        }
        self.show(Screen::Select);
    }

    /// True if this mode asks for a second fighter.
    pub fn picks_two(&self) -> bool {
        matches!(self.mode, Mode::Versus | Mode::Computer | Mode::Training)
    }

    fn select(&mut self, navs: [Nav; 2], both: Nav, save: &Save) {
        if self.mode == Mode::Versus {
            for who in 0..2 {
                self.move_pick(who, navs[who], save);
            }
        } else {
            let who = usize::from(self.picks[0].done);
            self.move_pick(who, both, save);
        }
        if self.screen != Screen::Select {
            return;
        }
        if self.picks[0].done && (self.picks[1].done || !self.picks_two()) {
            if self.mode == Mode::Trials {
                self.fighters[0] = ROSTER[self.picks[0].at].into();
                self.open_trials(save);
            } else if self.picks_two() {
                self.show(Screen::Arena);
                // Suggests the home of the second fighter.
                let home = home(ROSTER[self.picks[1].at]);
                self.cursor = ARENAS.iter().position(|(id, ..)| *id == home).unwrap_or(0);
            } else {
                self.start_picked(save);
            }
        }
    }

    fn start_picked(&mut self, save: &Save) {
        let [a, b] = self.picks.map(|pick| ROSTER[pick.at].to_string());
        self.begin(a, b, save);
    }

    fn choose_arena(&mut self, nav: Nav, save: &Save) {
        if nav.back {
            self.open_selection();
        } else if let Some(choice) = self.list(nav, ARENAS.len() + 1) {
            self.seed += 1;
            let choice = match ARENAS.get(choice) {
                Some(arena) => arena,
                None => &ARENAS[self.seed as usize % ARENAS.len()],
            };
            self.arena = Some(choice.0);
            self.start_picked(save);
        }
    }

    fn move_pick(&mut self, who: usize, nav: Nav, save: &Save) {
        if nav.back {
            if self.picks[who].done {
                self.picks[who].done = false;
                self.dirty = true;
            } else if who == 1 && self.mode != Mode::Versus {
                self.picks[0].done = false;
                self.dirty = true;
            } else if matches!(self.mode, Mode::Arcade | Mode::Computer) {
                self.show(Screen::Level);
                self.cursor = save.settings.level as usize;
            } else if matches!(self.mode, Mode::Trials | Mode::Training) {
                self.school_at(if self.mode == Mode::Trials { 1 } else { 2 });
            } else {
                self.show(Screen::Menu);
            }
            return;
        }
        let pick = &mut self.picks[who];
        if pick.done {
            return;
        }
        let count = ROSTER.len();
        let step = match nav.side() {
            1 => 1,
            -1 => count - 1,
            _ if nav.up || nav.down => COLUMNS,
            _ => 0,
        };
        if step > 0 {
            pick.at = (pick.at + step) % count;
            self.sound("step");
        } else if nav.ok || nav.start {
            if ROSTER[pick.at] == DEVIL && !save.progress.devil_free() {
                self.sound("block");
            } else {
                pick.done = true;
                self.sound("blade");
            }
        }
    }

    /// Starts a mode with the chosen fighters.
    pub fn begin(&mut self, fighter: String, opponent: String, save: &Save) {
        self.points = 0;
        self.streak = 0;
        self.health = 100;
        self.done = false;
        self.freed = false;
        self.wins = [0; 2];
        match self.mode {
            Mode::Arcade => {
                self.seed += 1;
                self.ladder = Some(Ladder::new(&fighter, save.settings.level, self.seed));
                self.next_stage();
            }
            Mode::Survival => {
                self.fighters[0] = fighter;
                self.next_victim();
            }
            Mode::Training | Mode::Lessons | Mode::Trials => {
                let rules = Rules {
                    round_seconds: 0,
                    ..self.rules(99)
                };
                self.fight([fighter, opponent], rules, [Side::Player, Side::Dummy]);
            }
            Mode::Computer => {
                let side = Side::Computer(save.settings.level.skill());
                let rules = self.rules(save.settings.seconds);
                self.fight([fighter, opponent], rules, [Side::Player, side]);
            }
            Mode::Demo => {
                let rules = self.rules(save.settings.seconds);
                self.fight([fighter, opponent], rules, [Side::Computer(75); 2]);
            }
            Mode::Versus | Mode::Direct => {
                let rules = self.rules(save.settings.seconds);
                self.fight([fighter, opponent], rules, [Side::Player; 2]);
            }
        }
    }

    fn rules(&mut self, seconds: u32) -> Rules {
        self.seed += 1;
        Rules {
            round_seconds: seconds,
            seed: self.seed,
            ..Rules::default()
        }
    }

    fn fight(&mut self, fighters: [String; 2], rules: Rules, mut sides: [Side; 2]) {
        if self.autoplay {
            sides[0] = Side::Computer(100);
        }
        self.fighters.clone_from(&fighters);
        // Whoever was not asked fights at the opponent's home.
        let arena = match self.arena {
            Some(arena) if self.picks_two() => arena,
            _ => home(&fighters[1]),
        };
        self.orders.push(Order::Fight(Setup {
            fighters,
            rules,
            sides,
            arena: arena.to_string(),
        }));
        self.show(Screen::Card);
    }

    fn next_stage(&mut self) {
        let Some(ladder) = &self.ladder else { return };
        let fighters = [ladder.fighter.clone(), ladder.opponent().to_string()];
        let (skill, boss) = (ladder.skill(), ladder.at_boss());
        let rules = Rules {
            boss,
            ..self.rules(99)
        };
        self.fight(fighters, rules, [Side::Player, Side::Computer(skill)]);
    }

    fn next_victim(&mut self) {
        let rules = Rules {
            rounds_to_win: 1,
            health: [self.health, 100],
            ..self.rules(99)
        };
        // Never the same opponent twice in a row.
        let mut others = ROSTER.iter().filter(|id| **id != self.fighters[1]);
        let opponent = others
            .nth((self.seed.wrapping_mul(2_654_435_761) >> 7) as usize % (ROSTER.len() - 1))
            .unwrap_or(&ROSTER[0])
            .to_string();
        let skill = (10 + 6 * self.streak).min(100);
        let fighters = [self.fighters[0].clone(), opponent];
        self.fight(fighters, rules, [Side::Player, Side::Computer(skill)]);
    }

    fn demo(&mut self) {
        self.mode = Mode::Demo;
        let rules = self.rules(99);
        // Everybody has their turn before somebody comes back.
        if self.waiting_list.len() < 2 {
            let mut rng = Rng::new(self.seed.wrapping_mul(2));
            let mut all: Vec<usize> = (0..ROSTER.len()).collect();
            for last in (1..all.len()).rev() {
                all.swap(last, rng.below(last as u32 + 1) as usize);
            }
            self.waiting_list = all;
        }
        let mut next = || ROSTER[self.waiting_list.pop().unwrap_or(0)].to_string();
        let fighters = [next(), next()];
        self.fight(fighters, rules, [Side::Computer(75); 2]);
        self.show(Screen::Fight);
    }

    fn after_demo(&mut self) {
        self.orders.push(Order::Backdrop);
        self.place = None;
        self.table = (self.seed % 6) as usize;
        self.show(Screen::Scores);
    }

    /// The match is over and the winner had their moment.
    pub fn finished(&mut self, outcome: Outcome, save: &mut Save) {
        if !self.fighting() {
            return;
        }
        let won = outcome.winner == Some(0);
        if let Some(winner) = outcome.winner {
            self.wins[winner] += 1;
        }
        self.gained = 0;
        match self.mode {
            // Lessons and trials look after themselves.
            Mode::Direct | Mode::Lessons | Mode::Trials => return,
            Mode::Training => {
                self.orders.push(Order::Reset);
                return;
            }
            Mode::Demo => {
                self.after_demo();
                return;
            }
            Mode::Arcade => {
                if let Some(ladder) = self.ladder.as_mut().filter(|_| won) {
                    self.gained = outcome.tally.total(ladder.level.bonus());
                    self.done = ladder.win(self.gained);
                    self.points = ladder.score;
                    if self.done {
                        // Stored at once: nothing may take this away again.
                        self.freed = save.progress.clear(&ladder.fighter);
                        self.orders.push(Order::Store);
                    }
                }
            }
            Mode::Survival => {
                if won {
                    self.streak += 1;
                    self.gained = outcome.tally.total(100 + 10 * self.streak);
                    self.points += self.gained;
                    self.health = (outcome.health + 20).min(100);
                }
            }
            Mode::Versus | Mode::Computer => {}
        }
        self.outcome = outcome;
        if self.mode == Mode::Arcade && !won {
            self.countdown = COUNTDOWN;
            self.show(Screen::Continue);
        } else {
            self.show(Screen::Result);
        }
    }

    /// Choices after a match in the modes that can simply go on.
    pub const AGAIN: [&'static str; 3] = ["Rematch", "Other fighters", "Main menu"];

    fn after_result(&mut self, nav: Nav, save: &mut Save) {
        match self.mode {
            Mode::Arcade if nav.ok || nav.start => {
                if self.done {
                    self.sound("victory");
                    self.show(Screen::Ending(0));
                } else {
                    self.next_stage();
                }
            }
            Mode::Survival if nav.ok || nav.start => {
                if self.outcome.winner == Some(0) {
                    self.next_victim();
                } else {
                    self.rank(save);
                }
            }
            Mode::Arcade | Mode::Survival => {}
            _ => match self.list(nav, 3) {
                Some(0) => {
                    self.orders.push(Order::Rematch);
                    self.show(Screen::Fight);
                }
                Some(1) => {
                    self.orders.push(Order::Backdrop);
                    self.open_selection();
                }
                Some(_) => self.leave(),
                None => {}
            },
        }
    }

    fn give_up(&mut self, save: &mut Save) {
        self.sound("crash");
        self.rank(save);
    }

    /// Name of the table this run belongs to.
    fn own_table(&self, save: &Save) -> usize {
        if self.mode == Mode::Survival {
            5
        } else {
            let level = self.ladder.as_ref().map(|ladder| ladder.level);
            level.unwrap_or(save.settings.level) as usize
        }
    }

    /// Asks for initials if the run is good enough, then shows the table.
    fn rank(&mut self, save: &Save) {
        self.orders.push(Order::Backdrop);
        self.table = self.own_table(save);
        self.place = save.progress.place(&tables()[self.table], self.points);
        if self.place.is_some() {
            let last = save.settings.initials.as_bytes();
            if let Ok(last) = last.try_into() {
                self.initials = last;
            }
            self.show(Screen::Initials);
        } else {
            self.show(Screen::Scores);
        }
    }

    fn write_initials(&mut self, nav: Nav, save: &mut Save) {
        const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.";
        let turn = i32::from(nav.up) - i32::from(nav.down);
        if turn != 0 {
            let letter = &mut self.initials[self.cursor];
            let at = LETTERS.iter().position(|l| l == letter).unwrap_or(0);
            let count = LETTERS.len();
            let step = if turn > 0 { 1 } else { count - 1 };
            *letter = LETTERS[(at + step) % count];
            self.sound("step");
        } else if (nav.back || nav.left) && self.cursor > 0 {
            self.cursor -= 1;
            self.sound("step");
        } else if nav.right && self.cursor < 2 || nav.ok && self.cursor < 2 {
            self.cursor += 1;
            self.sound("step");
        } else if nav.ok || nav.start {
            let initials = String::from_utf8_lossy(&self.initials).into_owned();
            save.settings.initials.clone_from(&initials);
            let wins = match &self.ladder {
                Some(ladder) if self.mode == Mode::Arcade => {
                    ladder.stage as u32 + u32::from(self.done)
                }
                _ => self.streak,
            };
            let fighter = match &self.ladder {
                Some(ladder) if self.mode == Mode::Arcade => ladder.fighter.clone(),
                _ => self.fighters[0].clone(),
            };
            self.place = save.progress.enter(
                &tables()[self.table],
                Record {
                    initials,
                    fighter,
                    points: self.points,
                    wins,
                },
            );
            self.orders.push(Order::Store);
            self.sound("parry");
            self.show(Screen::Scores);
        }
    }

    fn browse_scores(&mut self, nav: Nav) {
        if self.mode == Mode::Demo {
            self.title();
        } else if nav.side() != 0 {
            self.table = (self.table + if nav.right { 1 } else { 5 }) % 6;
            self.place = None;
            self.sound("step");
        } else if nav.ok || nav.back || nav.start {
            self.ladder = None;
            self.show(Screen::Menu);
        }
    }

    /// Back to a line of the options page.
    fn options_at(&mut self, line: Choice) {
        self.show(Screen::Options);
        let all = Choice::all(Screen::Options);
        self.cursor = all.iter().position(|one| *one == line).unwrap_or(0);
    }

    /// One page up from an options page. What was changed is stored.
    fn leave_options(&mut self) {
        self.orders.push(Order::Store);
        match self.screen {
            Screen::Picture => self.options_at(Choice::Picture),
            Screen::Access => self.options_at(Choice::Access),
            _ => self.show(Screen::Menu),
        }
    }

    fn adjust_options(&mut self, nav: Nav, save: &mut Save) {
        if nav.back {
            return self.leave_options();
        }
        let all = Choice::all(self.screen);
        let chosen = self.list(nav, all.len()).is_some();
        let line = all[self.cursor];
        if chosen {
            match line {
                Choice::Picture => return self.show(Screen::Picture),
                Choice::Access => return self.show(Screen::Access),
                Choice::Controls => {
                    self.column = 0;
                    return self.show(Screen::Controls);
                }
                Choice::Credits => return self.show(Screen::Credits),
                Choice::Back => return self.leave_options(),
                _ => {}
            }
        }
        let side = if chosen { 1 } else { nav.side() };
        if side == 0 {
            return;
        }
        let set = &mut save.settings;
        let volume = |now: u32| {
            if chosen && now == LOUDEST {
                0
            } else {
                now.saturating_add_signed(side).min(LOUDEST)
            }
        };
        match line {
            Choice::Language => {
                let all = [Language::English, Language::German];
                set.language = turn(&all, set.language, side);
            }
            Choice::Music => set.music = volume(set.music),
            Choice::Effects => set.effects = volume(set.effects),
            Choice::Gore => {
                set.gore = turn(&[Gore::Full, Gore::Reduced, Gore::Off], set.gore, side);
            }
            Choice::Seconds => set.seconds = turn(&[99, 60, 30, 0], set.seconds, side),
            Choice::Rumble => set.rumble = !set.rumble,
            Choice::Quality => {
                let all = [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra];
                set.quality = turn(&all, set.quality, side);
            }
            Choice::Smoothing => {
                let all: &[Smoothing] = if crate::optics::dlss_ready() {
                    &[Smoothing::Smaa, Smoothing::Taa, Smoothing::Dlss]
                } else {
                    &[Smoothing::Smaa, Smoothing::Taa]
                };
                set.smoothing = turn(all, set.smoothing, side);
            }
            Choice::Blur => set.motion_blur = !set.motion_blur,
            Choice::Lines => set.lines = turn(&LINES, set.lines, side),
            Choice::Frames => set.frames = turn(&FRAMES, set.frames, side),
            Choice::Fullscreen => set.fullscreen = !set.fullscreen,
            Choice::Large => set.large = !set.large,
            Choice::Markers => set.markers = !set.markers,
            Choice::Calm => set.calm = !set.calm,
            Choice::Picture
            | Choice::Access
            | Choice::Controls
            | Choice::Credits
            | Choice::Back => return,
        }
        self.sound("step");
    }

    fn choose_control(&mut self, nav: Nav, save: &mut Save) {
        if nav.back {
            self.orders.push(Order::Store);
            return self.options_at(Choice::Controls);
        }
        if nav.side() != 0 {
            self.column = (self.column + 4).saturating_add_signed(nav.side() as isize) % 4;
            self.sound("step");
        }
        // Below the actions: defaults and back.
        let count = ACTIONS.len();
        match self.list(nav, count + 2) {
            Some(line) if line == count => save.settings.controls = Controls::default(),
            Some(line) if line > count => {
                self.orders.push(Order::Store);
                self.options_at(Choice::Controls);
            }
            // The directions of a gamepad are fixed.
            Some(line) => self.waiting = self.column < 2 || line >= DIRECTIONS,
            None => {}
        }
    }

    /// A key or button was pressed for the selected action, or neither to leave everything as it is.
    pub fn bind(&mut self, key: Option<KeyCode>, buttons: [Option<usize>; 2], save: &mut Save) {
        let controls = &mut save.settings.controls;
        let who = self.column % 2;
        let done = match (self.column < 2, key, buttons[who]) {
            (true, Some(key), _) => controls.bind_key(who, self.cursor, key),
            (false, _, Some(button)) => controls.bind_button(who, self.cursor, button),
            _ => return,
        };
        // Keys with a fixed meaning are refused, and the page keeps waiting.
        if done {
            self.stop_waiting();
            self.sound("parry");
        }
    }

    /// Leaves the binding as it is.
    pub fn stop_waiting(&mut self) {
        self.waiting = false;
        self.dirty = true;
    }

    fn pause(&mut self, nav: Nav, save: &Save) {
        if nav.back || nav.start {
            self.show(Screen::Fight);
            return;
        }
        let items = self.pause_items();
        let Some(choice) = self.list(nav, items.len()) else {
            return;
        };
        match items[choice] {
            PauseItem::Resume => self.show(Screen::Fight),
            PauseItem::Moves => self.show(Screen::Moves),
            PauseItem::Dummy => self.show(Screen::Dummy),
            PauseItem::Show => {
                self.orders.push(Order::Show);
                self.show(Screen::Fight);
            }
            PauseItem::Next => self.next_task(save),
            PauseItem::Combos => {
                self.orders.push(Order::Backdrop);
                self.open_trials(save);
            }
            PauseItem::Again => {
                self.orders.push(Order::Rematch);
                self.show(Screen::Fight);
            }
            PauseItem::Leave if self.mode == Mode::Direct => self.orders.push(Order::Quit),
            // A run that was given up still counts.
            PauseItem::Leave if matches!(self.mode, Mode::Arcade | Mode::Survival) => {
                self.rank(save);
            }
            PauseItem::Leave => self.leave(),
        }
    }

    /// Lines of the training page with their current values.
    pub fn drill_lines(&self) -> [(&'static str, &'static str); 9] {
        let switch = |on| if on { "on" } else { "off" };
        [
            ("Dummy", self.drill.stance.name()),
            ("Endless Sin meter", switch(self.drill.meter)),
            ("Frame data", switch(self.drill.info)),
            ("Hit boxes", switch(self.drill.boxes)),
            ("Record the dummy", "F5"),
            ("Play the recording", "F6"),
            ("Back to the middle", "F7"),
            ("Practise the judgment", ""),
            ("Back", ""),
        ]
    }

    fn adjust_drill(&mut self, nav: Nav) {
        if nav.back {
            self.show(Screen::Pause);
            return;
        }
        let side = nav.side();
        let chosen = self.list(nav, 9);
        if side == 0 && chosen.is_none() {
            return;
        }
        let drill = &mut self.drill;
        let order = match self.cursor {
            0 => {
                let all = Stance::ALL.map(|stance| stance.0);
                drill.stance = turn(&all, drill.stance, if side == 0 { 1 } else { side });
                None
            }
            1 => {
                drill.meter = !drill.meter;
                None
            }
            2 => {
                drill.info = !drill.info;
                None
            }
            3 => {
                drill.boxes = !drill.boxes;
                None
            }
            4 => Some(Order::Record),
            5 => Some(Order::Play),
            6 => Some(Order::Reset),
            7 => Some(Order::Judgment),
            _ => None,
        };
        self.sound("step");
        match (chosen, order) {
            (Some(_), Some(order)) => {
                self.orders.push(order);
                self.show(Screen::Fight);
            }
            (Some(8), None) => self.show(Screen::Pause),
            _ => {}
        }
    }
}

/// The neighbour of `now` in a ring of values.
fn turn<T: Copy + PartialEq>(values: &[T], now: T, side: i32) -> T {
    let at = values.iter().position(|value| *value == now).unwrap_or(0);
    let step = if side < 0 { values.len() - 1 } else { 1 };
    values[(at + step) % values.len()]
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    const OK: Nav = Nav {
        up: false,
        down: false,
        left: false,
        right: false,
        ok: true,
        back: false,
        start: false,
    };

    struct Player {
        flow: Flow,
        save: Save,
        orders: Vec<Order>,
    }

    impl Player {
        fn new() -> Self {
            Self {
                flow: Flow::new(3),
                save: Save::default(),
                orders: Vec::new(),
            }
        }

        fn press(&mut self, nav: Nav) {
            self.flow.press([nav, Nav::default()], &mut self.save);
            self.orders.extend(self.flow.take_orders());
        }

        fn ok(&mut self) {
            self.press(OK);
        }

        fn down(&mut self, times: usize) {
            for _ in 0..times {
                self.press(Nav {
                    down: true,
                    ..Nav::default()
                });
            }
        }

        fn right(&mut self, times: usize) {
            for _ in 0..times {
                self.press(Nav {
                    right: true,
                    ..Nav::default()
                });
            }
        }

        fn wait(&mut self, seconds: f32) {
            self.flow.tick(seconds, true);
            self.orders.extend(self.flow.take_orders());
        }

        /// From the menu into a match of the given mode.
        fn enter(&mut self, entry: usize, fighter: usize) {
            self.flow.show(Screen::Menu);
            // The menu remembers the last mode.
            self.flow.cursor = 0;
            self.flow.picks = Default::default();
            self.down(entry);
            self.ok();
            if self.flow.screen == Screen::Level {
                self.ok();
            }
            assert_eq!(self.flow.screen, Screen::Select);
            self.right(fighter);
            self.ok();
        }

        fn last_fight(&self) -> &Setup {
            let fights = self.orders.iter().rev();
            let mut fights = fights.filter_map(|order| match order {
                Order::Fight(setup) => Some(setup),
                _ => None,
            });
            fights.next().expect("no fight was started")
        }

        fn end_fight(&mut self, winner: usize) {
            self.wait(3.0);
            assert_eq!(self.flow.screen, Screen::Fight);
            let mut tally = Tally::default();
            tally.damage = 9000;
            let outcome = Outcome {
                winner: Some(winner),
                tally,
                health: 30,
            };
            self.flow.finished(outcome, &mut self.save);
            self.orders.extend(self.flow.take_orders());
            // The last kicks of the fight choose nothing.
            let screen = self.flow.screen;
            self.ok();
            assert_eq!(self.flow.screen, screen);
            self.wait(0.9);
        }

        /// Plays Arcade to the end and back to the menu. Returns true if the Devil was freed.
        fn arcade(&mut self, fighter: usize) -> bool {
            self.enter(0, fighter);
            let stages = self.flow.ladder.as_ref().unwrap().opponents.len();
            for stage in 0..stages {
                assert_eq!(self.last_fight().rules.boss, stage + 1 == stages);
                self.end_fight(0);
                assert_eq!(self.flow.screen, Screen::Result);
                self.ok();
            }
            for page in 0..3 {
                assert_eq!(self.flow.screen, Screen::Ending(page));
                self.ok();
            }
            let freed = self.flow.screen == Screen::Freed;
            if freed {
                self.ok();
            }
            assert_eq!(self.flow.screen, Screen::Initials);
            for _ in 0..3 {
                self.ok();
            }
            assert_eq!(self.flow.screen, Screen::Scores);
            self.ok();
            assert_eq!(self.flow.screen, Screen::Menu);
            freed
        }
    }

    #[test]
    fn seven_arcade_runs_free_the_devil() {
        let mut player = Player::new();
        // Locked: the cursor stays on the selection screen.
        player.enter(0, 7);
        assert_eq!(player.flow.screen, Screen::Select);
        for fighter in 0..7 {
            assert_eq!(player.arcade(fighter), fighter == 6);
        }
        assert!(player.save.progress.devil_free());
        assert_eq!(player.save.progress.tables["Arcade: Penance"].len(), 7);
        assert!(player.orders.contains(&Order::Store));
        assert!(!player.arcade(7), "the Devil has an ending too");
    }

    #[test]
    fn losing_in_arcade_can_be_continued_without_the_score() {
        let mut player = Player::new();
        player.enter(0, 0);
        player.end_fight(0);
        player.ok();
        let opponent = player.last_fight().fighters[1].clone();
        player.end_fight(1);
        assert_eq!(player.flow.screen, Screen::Continue);
        assert!(player.flow.points > 0);
        player.ok();
        assert_eq!(player.last_fight().fighters[1], opponent);
        assert_eq!(player.flow.points, 0);
        // Waiting too long ends the run. Without points there is nothing to sign.
        player.end_fight(1);
        for _ in 0..10 {
            player.wait(1.0);
            player.press(Nav::default());
        }
        assert_eq!(player.flow.screen, Screen::Scores);
    }

    #[test]
    fn survival_carries_wounds_and_ends_with_a_name() {
        let mut player = Player::new();
        player.enter(3, 2);
        assert_eq!(player.last_fight().rules.health, [100, 100]);
        let mut last = String::new();
        for streak in 1..=12 {
            player.end_fight(0);
            assert_eq!(player.flow.streak, streak);
            player.ok();
            let fight = player.last_fight();
            assert_eq!(
                (fight.rules.health, fight.rules.rounds_to_win),
                ([50, 100], 1)
            );
            assert_ne!(fight.fighters[1], last);
            last.clone_from(&fight.fighters[1]);
        }
        player.end_fight(1);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Initials);
        player.press(Nav {
            up: true,
            ..Nav::default()
        });
        for _ in 0..3 {
            player.ok();
        }
        let entry = &player.save.progress.tables["Survival"][0];
        assert_eq!((entry.initials.as_str(), entry.wins), ("BAA", 12));
        assert_eq!(entry.fighter, "lord");
    }

    #[test]
    fn versus_gives_each_player_a_cursor() {
        let mut player = Player::new();
        player.flow.show(Screen::Menu);
        player.down(1);
        player.ok();
        let right = Nav {
            right: true,
            ..Nav::default()
        };
        player.flow.press([right, right], &mut player.save);
        player.flow.press([OK, right], &mut player.save);
        assert_eq!(player.flow.screen, Screen::Select);
        player.flow.press([right, OK], &mut player.save);
        // The home of the second fighter is suggested.
        assert_eq!(player.flow.screen, Screen::Arena);
        assert_eq!(ARENAS[player.flow.cursor].0, home("harpy"));
        player.down(1);
        player.ok();
        let fight = player.last_fight();
        assert_eq!(fight.fighters, ["hel", "harpy"]);
        assert_eq!(fight.arena, home("reaper"));
        assert_eq!(fight.sides, [Side::Player; 2]);
        player.end_fight(1);
        assert_eq!(player.flow.wins, [0, 1]);
        player.ok();
        assert!(player.orders.contains(&Order::Rematch));
        assert_eq!(player.flow.screen, Screen::Fight);
    }

    #[test]
    fn the_title_plays_by_itself_until_someone_comes() {
        let mut player = Player::new();
        player.wait(31.0);
        assert_eq!(
            (player.flow.mode, player.flow.screen),
            (Mode::Demo, Screen::Fight)
        );
        assert_eq!(player.last_fight().sides, [Side::Computer(75); 2]);
        player.wait(61.0);
        assert_eq!(player.flow.screen, Screen::Scores);
        player.wait(11.0);
        assert_eq!(player.flow.screen, Screen::Title);
        player.wait(31.0);
        player.right(1);
        assert_eq!(player.flow.screen, Screen::Title);
    }

    #[test]
    fn demos_show_everybody() {
        for seed in 0..50 {
            let mut flow = Flow::new(seed);
            let mut seen = std::collections::BTreeSet::new();
            for _ in 0..4 {
                flow.demo();
                assert_ne!(flow.fighters[0], flow.fighters[1]);
                seen.extend(flow.fighters.clone());
            }
            assert_eq!(seen.len(), ROSTER.len());
        }
        // Another start begins with other fighters.
        let first = |seed| {
            let mut flow = Flow::new(seed);
            flow.demo();
            flow.fighters
        };
        let pairs: std::collections::BTreeSet<_> = (0..50).map(first).collect();
        assert!(pairs.len() > 20, "{}", pairs.len());
    }

    #[test]
    fn pausing_and_leaving() {
        let mut player = Player::new();
        player.flow.show(Screen::School);
        player.down(2);
        player.ok();
        player.right(1);
        player.ok();
        player.ok();
        assert_eq!(player.flow.screen, Screen::Arena);
        // At random: any arena that exists.
        player.down(ARENAS.len() - player.flow.cursor);
        player.ok();
        let arena = player.last_fight().arena.clone();
        assert!(ARENAS.iter().any(|(id, ..)| *id == arena));
        player.wait(3.0);
        let start = Nav {
            start: true,
            ..Nav::default()
        };
        player.press(start);
        assert!(player.flow.paused());
        player.down(2);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Dummy);
        player.right(1);
        assert_eq!(player.flow.drill.stance, Stance::Crouch);
        player.down(7);
        player.ok();
        assert!(player.orders.contains(&Order::Judgment));
        player.press(start);
        player.down(4);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Menu);
        assert_eq!(player.orders.last(), Some(&Order::Backdrop));
        // The choice does not follow into Arcade, which visits the opponents.
        player.enter(0, 1);
        player.ok();
        assert_eq!(player.flow.mode, Mode::Arcade);
        let fight = player.last_fight();
        assert_eq!(fight.arena, home(&fight.fighters[1]));
    }

    #[test]
    fn lessons_follow_each_other() {
        let mut player = Player::new();
        player.flow.show(Screen::School);
        player.ok();
        assert_eq!(player.last_fight().fighters, [PUPIL, PARTNER]);
        player.wait(3.0);
        for lesson in 0..LESSONS.len() {
            assert_eq!(
                (player.flow.task, player.flow.screen),
                (lesson, Screen::Fight)
            );
            player.flow.passed(&mut player.save);
        }
        assert_eq!(player.save.learned.lessons, LESSONS.len());
        assert_eq!(
            (player.flow.screen, player.flow.cursor),
            (Screen::School, 1)
        );
        // The next visit starts over.
        player.flow.cursor = 0;
        player.ok();
        assert_eq!(player.flow.task, 0);
    }

    #[test]
    fn combos_are_remembered() {
        let mut player = Player::new();
        player.flow.show(Screen::School);
        player.down(1);
        player.ok();
        player.right(6);
        player.ok();
        assert_eq!(
            (player.flow.screen, player.flow.cursor),
            (Screen::Trials, 0)
        );
        player.ok();
        // Nobody trains against themselves.
        assert_eq!(player.last_fight().fighters, ["reaper", "lucifer"]);
        player.wait(3.0);
        player.flow.passed(&mut player.save);
        assert!(player.save.learned.knows("reaper", 0));
        assert_eq!(player.flow.task, 1);
        // Skipping does not count.
        let start = Nav {
            start: true,
            ..Nav::default()
        };
        player.press(start);
        player.down(1);
        player.ok();
        assert!(player.flow.take_orders().is_empty());
        assert!(player.orders.contains(&Order::Show));
        player.press(start);
        player.down(2);
        player.ok();
        assert_eq!(player.flow.task, 2);
        player.press(start);
        player.down(3);
        player.ok();
        assert_eq!(
            (player.flow.screen, player.flow.cursor),
            (Screen::Trials, 1)
        );
    }

    #[test]
    fn options_are_stored() {
        let mut player = Player::new();
        player.save.settings.language = Language::English;
        player.flow.show(Screen::Options);
        player.right(1);
        assert_eq!(player.save.settings.language, Language::German);
        player.down(1);
        player.press(Nav {
            left: true,
            ..Nav::default()
        });
        player.down(2);
        player.right(1);
        player.down(3);
        // Left and right open no page.
        player.right(1);
        assert_eq!(player.flow.screen, Screen::Options);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Picture);
        player.ok();
        assert_eq!(player.save.settings.quality, Quality::Ultra);
        player.down(1);
        player.right(1);
        assert_eq!(player.save.settings.smoothing, Smoothing::Taa);
        player.down(1);
        player.right(5);
        assert_eq!(player.save.settings.lines, u32::MAX);
        player.down(1);
        player.right(1);
        assert!(!player.save.settings.motion_blur);
        player.down(1);
        player.right(2);
        assert_eq!(player.save.settings.frames, 60);
        player.down(2);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Options);
        // Back on the line that led there.
        player.down(1);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Access);
        player.down(1);
        player.ok();
        assert!(player.save.settings.markers);
        player.down(2);
        player.ok();
        player.down(3);
        player.ok();
        assert_eq!(player.save.settings.music, LOUDEST - 3);
        assert_eq!(player.save.settings.gore, Gore::Reduced);
        assert!(player.orders.contains(&Order::Store));
        assert_eq!(player.flow.screen, Screen::Menu);
    }

    #[test]
    fn controls_can_be_changed() {
        let mut player = Player::new();
        player.flow.show(Screen::Options);
        player.down(8);
        player.ok();
        assert_eq!(player.flow.screen, Screen::Controls);
        let Player { flow, save, .. } = &mut player;
        // The light punch of player two.
        flow.column = 1;
        flow.cursor = 4;
        flow.press([OK, Nav::default()], save);
        assert!(flow.waiting);
        flow.bind(Some(KeyCode::F1), [None; 2], save);
        assert!(flow.waiting, "fixed keys are refused");
        flow.bind(Some(KeyCode::KeyG), [None; 2], save);
        assert!(!flow.waiting);
        assert_eq!(save.settings.controls.keys[1][4], KeyCode::KeyG);
        // Directions of gamepads are fixed, other actions are not.
        flow.column = 2;
        flow.cursor = 0;
        flow.press([OK, Nav::default()], save);
        assert!(!flow.waiting);
        flow.cursor = 10;
        flow.press([OK, Nav::default()], save);
        flow.bind(Some(KeyCode::KeyH), [Some(0), None], save);
        assert_eq!(save.settings.controls.pads[0][0], 10);
        flow.cursor = 11;
        flow.press([OK, Nav::default()], save);
        assert_eq!(save.settings.controls, Controls::default());
    }
}
