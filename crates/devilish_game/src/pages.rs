//! Draws every screen that is not a fight, and the training display.
//!
//! A page is rebuilt whenever [`Flow`] says that something changed. Pages are laid out on a canvas
//! of 1920x1080 units that scales with the window.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::text::FontSize;
use devilish_sim::campaign::{DEVIL, ROSTER, TABLE};
use devilish_sim::data::{Dir, Kind, Trigger};
use devilish_sim::trials::{JUMP, plain};
use devilish_sim::{Action, Button as Key, Difficulty, FighterDef, InputFrame, Progress};
use serde::Deserialize;

use crate::arena::ARENAS;
use crate::bridge::{AssetFolder, Match};
use crate::cli::Gore;
use crate::controls::{ACTIONS, Controls, DIRECTIONS, Signs, key_name};
use crate::flow::{COLUMNS, COMBOS, Choice, Flow, MENU, Mode, PauseItem, SCHOOL, Screen, tables};
use crate::hud::{Fonts, badge, print};
use crate::input::Players;
use crate::logo::{Emblem, SHAPE};
use crate::save::{LOUDEST, Quality, Save, Settings, Smoothing};
use crate::school::{LESSONS, Press, School, command_of};
use crate::stage::palette::{BONE, EMBER, GOLD, IRON};
use crate::training::{Tape, Training};
use crate::words::{Language, Words};

/// Words of a fighter outside of a match.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Story {
    wish: String,
    taunt: String,
    /// Three parts.
    ending: Vec<String>,
}

/// Names, titles and stories of all fighters.
#[derive(Resource)]
struct Cast {
    all: HashMap<String, (FighterDef, Story)>,
    /// The same stories in German.
    german: HashMap<String, Story>,
}

impl Cast {
    fn load(assets: &std::path::Path) -> Result<Self, String> {
        let read = |path: String| {
            std::fs::read_to_string(assets.join(&path)).map_err(|error| format!("{path}: {error}"))
        };
        let stories = |path: &str| -> Result<HashMap<String, Story>, String> {
            ron::from_str(&read(path.into())?).map_err(|error| format!("{path}: {error}"))
        };
        let mut english = stories("stories.ron")?;
        let all = ROSTER
            .iter()
            .map(|id| {
                let text = read(format!("fighters/{id}.ron"))?;
                let def = FighterDef::from_ron(&text).map_err(|error| error.to_string())?;
                let story = english.remove(*id).ok_or(format!("{id} has no story"))?;
                Ok((id.to_string(), (def, story)))
            })
            .collect::<Result<_, String>>()?;
        let german = stories("words/stories_de.ron")?;
        Ok(Self { all, german })
    }

    fn def(&self, id: &str) -> &FighterDef {
        &self.all[id].0
    }

    fn name(&self, id: &str) -> &str {
        &self.def(id).name
    }

    fn story(&self, id: &str, language: Language) -> &Story {
        let german = self.german.get(id).filter(|_| language == Language::German);
        german.unwrap_or(&self.all[id].1)
    }
}

/// Root of the current page.
#[derive(Component)]
struct Page;

/// Something that breathes to catch the eye.
#[derive(Component)]
struct Pulse;

/// Moves in from a side when a page opens: distance in pixels.
#[derive(Component)]
struct Slide(f32);

/// Root of the training display.
#[derive(Component)]
struct Board;

/// The task of a lesson or trial.
#[derive(Component)]
struct SchoolBoard;

/// Draws pages.
pub fn plugin(app: &mut App) {
    let folder = app.world().resource::<AssetFolder>().0.clone();
    let cast = Cast::load(&folder).unwrap_or_else(|message| panic!("{message}"));
    app.insert_resource(cast).add_systems(
        Update,
        (
            draw,
            crate::logo::dress,
            pulse,
            slide,
            training_board,
            school_board,
        )
            .chain()
            .after(crate::game::Drive),
    );
}

/// Helps to write pages down.
struct Pen<'a> {
    assets: &'a AssetServer,
    fonts: &'a Fonts,
    words: &'a Words,
    /// Small print is larger.
    large: bool,
}

type Parent<'a, 'b> = &'a mut ChildSpawnerCommands<'b>;

fn at(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    }
}

impl Pen<'_> {
    /// Everything written goes through here and is translated.
    fn text(&self, text: &str, size: f32, color: Color, display: bool) -> impl Bundle + use<> {
        // The ornate face is wider than the plain one.
        let size = if display {
            size * 0.85
        } else {
            print(size, self.large)
        };
        let font = if display {
            self.fonts.display.clone()
        } else {
            self.fonts.plain.clone()
        };
        (
            Text::new(self.words.say(text)),
            TextFont {
                font: font.into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            TextShadow {
                offset: Vec2::splat(3.0),
                color: Color::BLACK.with_alpha(0.85),
            },
        )
    }

    /// Text in a box, aligned to the left, centre or right (-1, 0, 1).
    fn line(
        &self,
        parent: Parent,
        place: (f32, f32, f32),
        align: i32,
        text: &str,
        size: f32,
        color: Color,
        display: bool,
    ) {
        let (left, mut top, width) = place;
        if !display {
            // Larger print grows in all directions.
            top -= (print(size, self.large) - size) * 0.6;
        }
        let mut node = at(left, top, width, size * 1.3);
        node.height = auto();
        node.justify_content = match align {
            -1 => JustifyContent::FlexStart,
            0 => JustifyContent::Center,
            _ => JustifyContent::FlexEnd,
        };
        let justify = match align {
            -1 => Justify::Left,
            0 => Justify::Center,
            _ => Justify::Right,
        };
        parent.spawn(node).with_child((
            self.text(text, size, color, display),
            TextLayout::justify(justify),
        ));
    }

    fn picture(&self, name: &str, flip: bool) -> ImageNode {
        ImageNode {
            image: self.assets.load(format!("ui/{name}.png")),
            flip_x: flip,
            image_mode: NodeImageMode::Stretch,
            ..default()
        }
    }

    /// An iron plate.
    fn frame(&self, parent: Parent, place: (f32, f32, f32, f32)) {
        let mut image = self.picture("frame", false);
        image.image_mode = NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect::all(44.0),
            ..default()
        });
        parent.spawn((at(place.0, place.1, place.2, place.3), image));
    }

    fn heading(&self, parent: Parent, text: &str) {
        self.line(parent, (0.0, 56.0, 1920.0), 0, text, 112.0, BONE, true);
        let mut rule = at(660.0, 206.0, 600.0, 3.0);
        rule.border = UiRect::ZERO;
        parent.spawn((rule, BackgroundColor(GOLD.with_alpha(0.7))));
    }

    fn hint(&self, parent: Parent, text: &str) {
        let color = BONE.with_alpha(0.6);
        self.line(parent, (0.0, 1012.0, 1920.0), 0, text, 30.0, color, false);
    }

    /// Two red lines around what is chosen. `middle` is the height between them.
    fn band(&self, parent: Parent, (left, middle, width): (f32, f32, f32), height: f32) {
        let mut band = self.picture("band", false);
        band.color = Color::srgb(1.6, 0.35, 0.2).with_alpha(0.75);
        parent.spawn((Pulse, at(left, middle - height / 2.0, width, height), band));
    }

    /// A list of choices with an optional value on the right.
    fn list(
        &self,
        parent: Parent,
        (left, top, width): (f32, f32, f32),
        lines: &[(String, String)],
        cursor: usize,
        size: f32,
    ) {
        let step = size * 1.42;
        let plain = lines.iter().all(|(_, value)| value.is_empty());
        for (index, (name, value)) in lines.iter().enumerate() {
            let y = top + step * index as f32;
            let chosen = index == cursor;
            if chosen {
                // Capitals have their middle a bit below half of the size.
                self.band(parent, (left - 40.0, y + size * 0.485, width + 80.0), step);
            }
            let color = if chosen { BONE } else { BONE.with_alpha(0.55) };
            let align = if plain { 0 } else { -1 };
            self.line(parent, (left, y, width), align, name, size, color, true);
            if !value.is_empty() {
                let color = if chosen { GOLD } else { GOLD.with_alpha(0.6) };
                let place = (left, y + size * 0.03, width);
                self.line(parent, place, 1, value, size * 0.78, color, false);
            }
        }
    }

    /// A few words. Returns about where they end.
    fn word(&self, parent: Parent, (x, y): (f32, f32), text: &str, color: Color) -> f32 {
        self.line(parent, (x, y, 420.0), -1, text, 31.0, color, false);
        x + 16.0 + text.chars().count() as f32 * print(31.0, self.large) * 0.42
    }

    /// An arrow. `angle` is clockwise, 0 points forward.
    fn arrow(&self, parent: Parent, (x, y): (f32, f32), angle: f32, size: f32) {
        parent.spawn((
            at(x, y + size * 0.12, size, size),
            self.picture("arrow", false),
            UiTransform::from_rotation(Rot2::degrees(angle)),
        ));
    }

    /// One step of a combo: the name of the move, and below it what to press.
    fn step(
        &self,
        parent: Parent,
        (x, y): (f32, f32),
        def: &FighterDef,
        id: &str,
        facing: f32,
        color: Color,
    ) {
        let below = (x, y + 34.0);
        if id == JUMP {
            self.line(
                parent,
                (x, y, 800.0),
                -1,
                "Jump forward",
                30.0,
                color,
                false,
            );
            let angle = if facing > 0.0 { -45.0 } else { -135.0 };
            return self.arrow(parent, below, angle, 28.0);
        }
        let Some(mv) = def.find(id).map(|index| &def.moves[index]) else {
            return;
        };
        let base = plain(def, id);
        let shown = base.unwrap_or(mv);
        let name = shown.name.split(": ").last().unwrap_or(&shown.name);
        self.line(parent, (x, y, 800.0), -1, name, 30.0, color, false);
        if let Some(trigger) = &shown.trigger {
            let end = self.command(parent, below, trigger, 28.0, facing);
            if base.is_some() {
                let place = (end, below.1, 400.0);
                self.line(parent, place, -1, "then Block", 26.6, EMBER, false);
            }
        }
    }

    /// Directions as arrows, then the button. Returns about where it ends.
    fn command(
        &self,
        parent: Parent,
        (x, y): (f32, f32),
        trigger: &Trigger,
        size: f32,
        facing: f32,
    ) -> f32 {
        let mut left = x;
        for dir in trigger.motion.iter().chain(&trigger.hold) {
            self.arrow(parent, (left, y), degrees(*dir, facing), size);
            left += size * 1.12;
        }
        let plus = if left > x { "+ " } else { "" };
        let text = format!("{plus}{}", self.words.say(button_name(trigger.button)));
        let place = (left + 6.0, y, 400.0);
        self.line(parent, place, -1, &text, size * 0.95, GOLD, false);
        let print = print(size * 0.95, self.large);
        left + 24.0 + text.chars().count() as f32 * print * 0.42
    }
}

/// Angle of the arrow for a direction.
fn degrees(dir: Dir, facing: f32) -> f32 {
    match dir {
        Dir::Forward => 90.0 - 90.0 * facing,
        Dir::Down => 90.0,
        Dir::Back => 90.0 + 90.0 * facing,
        Dir::Up => -90.0,
    }
}

fn button_name(button: Key) -> &'static str {
    match button {
        Key::LP => "Light punch",
        Key::HP => "Heavy punch",
        Key::LK => "Light kick",
        Key::HK => "Heavy kick",
        Key::Block => "Block",
        Key::Throw => "Throw",
    }
}

fn points(value: u32) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

fn draw(
    mut commands: Commands,
    mut flow: ResMut<Flow>,
    save: Res<Save>,
    fight: Res<Match>,
    (cast, words, players, school): (Res<Cast>, Res<Words>, Res<Players>, Res<School>),
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    old: Query<Entity, With<Page>>,
    mut signs: Local<[Option<Signs>; 2]>,
) {
    // Another gamepad may have other buttons.
    let new = flow.screen == Screen::Controls && *signs != players.signs;
    *signs = players.signs;
    if !flow.dirty && !new {
        return;
    }
    flow.bypass_change_detection().dirty = false;
    for page in &old {
        commands.entity(page).despawn();
    }
    let flow = &*flow;
    let shade = match flow.screen {
        Screen::Fight if flow.mode != Mode::Demo => return,
        Screen::Fight => 0.0,
        Screen::Title => 0.28,
        Screen::Card => 1.0,
        Screen::Pause | Screen::Dummy | Screen::Moves => 0.66,
        Screen::Result | Screen::Continue => 0.45,
        Screen::Ending(_) | Screen::Freed => 0.93,
        _ => 0.72,
    };
    let pen = Pen {
        assets: &assets,
        fonts: &fonts,
        words: &words,
        large: save.settings.large,
    };
    let root = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let mut canvas = at(0.0, 0.0, 1920.0, 1080.0);
    canvas.position_type = PositionType::Relative;
    canvas.flex_shrink = 0.0;
    commands
        .spawn((
            Page,
            root,
            BackgroundColor(IRON.with_alpha(shade)),
            GlobalZIndex(110),
        ))
        .with_children(|root| {
            root.spawn(canvas).with_children(|page| match flow.screen {
                Screen::Fight => demo(&pen, page),
                Screen::Title => title(&pen, page),
                Screen::Menu => menu(&pen, page, flow),
                Screen::Level => level(&pen, page, flow),
                Screen::School => school_menu(&pen, page, flow, &save),
                Screen::Trials => combos(&pen, page, flow, &save, &cast, &school),
                Screen::Select => select(&pen, page, flow, &save, &cast),
                Screen::Arena => arenas(&pen, page, flow),
                Screen::Card => card(&pen, page, flow, &cast),
                Screen::Pause => pause(&pen, page, flow),
                Screen::Moves => moves(&pen, page, &fight),
                Screen::Dummy => {
                    pen.heading(page, "Training");
                    let lines = flow
                        .drill_lines()
                        .map(|(name, value)| (name.to_string(), value.to_string()));
                    pen.frame(page, (500.0, 250.0, 920.0, 700.0));
                    pen.list(page, (570.0, 290.0, 780.0), &lines, flow.cursor, 48.0);
                }
                Screen::Result => result(&pen, page, flow, &cast),
                Screen::Continue => proceed(&pen, page, flow),
                Screen::Ending(part) => ending(&pen, page, flow, &cast, part),
                Screen::Freed => freed(&pen, page),
                Screen::Initials => initials(&pen, page, flow, &save),
                Screen::Scores => scores(&pen, page, flow, &save, &cast),
                Screen::Options | Screen::Picture | Screen::Access => {
                    options(&pen, page, flow, &save);
                }
                Screen::Controls => controls(&pen, page, flow, &save, players.signs),
                Screen::Credits => credits(&pen, page),
            });
        });
}

/// The moving logo.
fn emblem(page: Parent, left: f32, top: f32, width: f32) {
    page.spawn((Emblem, at(left, top, width, width / SHAPE)));
}

fn title(pen: &Pen, page: Parent) {
    let version = pen.words.fill("Version {}", &[env!("CARGO_PKG_VERSION")]);
    let faint = BONE.with_alpha(0.45);
    pen.line(
        page,
        (1500.0, 1020.0, 390.0),
        1,
        &version,
        28.0,
        faint,
        false,
    );
    // NVIDIA's licence asks for its marks on the first screen of builds that carry DLSS.
    if cfg!(feature = "dlss") {
        let place = (30.0, 1020.0, 600.0);
        pen.line(page, place, -1, "Uses NVIDIA DLSS", 28.0, faint, false);
    }
    emblem(page, 420.0, 0.0, 1080.0);
    let motto = "Seven keys. Seven fools. One door.";
    pen.line(page, (0.0, 786.0, 1920.0), 0, motto, 44.0, GOLD, false);
    let mut node = at(0.0, 880.0, 1920.0, 80.0);
    node.justify_content = JustifyContent::Center;
    page.spawn(node)
        .with_child((Pulse, pen.text("Press any button", 52.0, EMBER, false)));
}

fn demo(pen: &Pen, page: Parent) {
    let mut node = at(0.0, 900.0, 1920.0, 80.0);
    node.justify_content = JustifyContent::Center;
    page.spawn(node)
        .with_child((Pulse, pen.text("Press any button", 46.0, EMBER, false)));
}

fn menu(pen: &Pen, page: Parent, flow: &Flow) {
    emblem(page, 40.0, 285.0, 650.0);
    pen.frame(page, (720.0, 110.0, 760.0, 800.0));
    let lines = MENU.map(|(name, _)| (name.to_string(), String::new()));
    pen.list(page, (790.0, 150.0, 620.0), &lines, flow.cursor, 62.0);
    let place = (720.0, 936.0, 760.0);
    pen.line(page, place, 0, MENU[flow.cursor].1, 38.0, GOLD, false);
    pen.hint(
        page,
        "Choose: light kick or Enter    Back: heavy kick or Esc",
    );
}

fn school_menu(pen: &Pen, page: Parent, flow: &Flow, save: &Save) {
    pen.heading(page, "Training");
    pen.frame(page, (530.0, 300.0, 860.0, 400.0));
    let known = |count: usize, all: usize| {
        let count = count.min(all).to_string();
        pen.words.fill("{} of {}", &[&count, &all.to_string()])
    };
    let combos = save.learned.combos.values().map(|all| all.len()).sum();
    let values = [
        known(save.learned.lessons, LESSONS.len()),
        known(combos, COMBOS * ROSTER.len()),
        " ".to_string(),
    ];
    let mut lines = values.into_iter().zip(SCHOOL);
    let lines = [(); 3].map(|()| {
        let (value, (name, _)) = lines.next().unwrap_or_default();
        (name.to_string(), value)
    });
    pen.list(page, (610.0, 352.0, 700.0), &lines, flow.cursor, 68.0);
    let text = SCHOOL[flow.cursor.min(2)].1;
    pen.line(page, (0.0, 750.0, 1920.0), 0, text, 40.0, GOLD, false);
    pen.hint(
        page,
        "Choose: light kick or Enter    Back: heavy kick or Esc",
    );
}

/// All combos of the chosen fighter, and the steps of one of them.
fn combos(pen: &Pen, page: Parent, flow: &Flow, save: &Save, cast: &Cast, school: &School) {
    let def = cast.def(&flow.fighters[0]);
    pen.heading(page, "Combos");
    pen.line(page, (0.0, 222.0, 1920.0), 0, &def.name, 44.0, GOLD, false);
    pen.frame(page, (110.0, 300.0, 720.0, 600.0));
    let lines = [0, 1, 2, 3, 4, 5].map(|combo: usize| {
        let name = pen.words.fill("Combo {}", &[&(combo + 1).to_string()]);
        let known = save.learned.knows(&def.id, combo);
        (name, if known { "Mastered" } else { " " }.to_string())
    });
    pen.list(page, (180.0, 350.0, 580.0), &lines, flow.cursor, 58.0);
    pen.frame(page, (880.0, 300.0, 930.0, 600.0));
    if let Some(trial) = school.trial(&def.id, flow.cursor) {
        for (index, (_, id)) in trial.steps.iter().enumerate() {
            let y = 350.0 + 80.0 * index as f32;
            pen.step(page, (945.0, y), def, id, 1.0, BONE);
        }
    }
    pen.hint(
        page,
        "Choose: light kick or Enter    Back: heavy kick or Esc",
    );
}

fn level(pen: &Pen, page: Parent, flow: &Flow) {
    pen.heading(page, "Difficulty");
    pen.frame(page, (580.0, 270.0, 760.0, 560.0));
    let lines = Difficulty::ALL.map(|level| {
        let factor = pen.words.tenths(level.bonus() / 10);
        let bonus = pen.words.fill("score x{}", &[&factor]);
        (level.name().to_string(), bonus)
    });
    pen.list(page, (650.0, 325.0, 620.0), &lines, flow.cursor, 64.0);
    let words = [
        "They will let you live for a while.",
        "Mistakes hurt. Both yours and theirs.",
        "They know what you are about to do.",
        "You will learn all their names.",
        "Nobody expects you back.",
    ];
    let place = (0.0, 870.0, 1920.0);
    pen.line(page, place, 0, words[flow.cursor.min(4)], 40.0, GOLD, false);
}

/// Large portrait with name and title on one side of the screen.
fn bust(pen: &Pen, page: Parent, def: &FighterDef, who: usize, top: f32, faded: bool) {
    let left = if who == 0 { 10.0 } else { 1250.0 };
    let mut image = pen.picture(&format!("busts/{}", def.id), who == 0);
    if faded {
        image.color = Color::WHITE.with_alpha(0.45);
    }
    let from = if who == 0 { -120.0 } else { 120.0 };
    page.spawn((Slide(from), at(left, top, 660.0, 660.0), image));
    let name = (left, top + 560.0, 660.0);
    pen.line(page, name, 0, &def.name, 104.0, BONE, true);
    let title = (left, top + 690.0, 660.0);
    pen.line(page, title, 0, &def.title, 38.0, GOLD, false);
}

fn select(pen: &Pen, page: Parent, flow: &Flow, save: &Save, cast: &Cast) {
    let heading = match (flow.picks_two(), flow.picks[0].done) {
        (true, true) if flow.mode != Mode::Versus => "Choose a victim",
        _ => "Choose your sin",
    };
    let free = save.progress.devil_free();
    let show_second = flow.picks_two() && (flow.mode == Mode::Versus || flow.picks[0].done);
    for who in 0..=usize::from(show_second) {
        let id = ROSTER[flow.picks[who].at];
        if id == DEVIL && !free {
            let left = if who == 0 { 10.0 } else { 1250.0 };
            let mut image = pen.picture("busts/devil", who == 0);
            image.color = Color::srgb(0.2, 0.05, 0.05);
            page.spawn((at(left, 130.0, 660.0, 660.0), image));
            let place = (left, 690.0, 660.0);
            pen.line(page, place, 0, "In chains", 104.0, BONE, true);
            let text = "Beat the Devil with all seven others";
            let place = (left, 820.0, 660.0);
            pen.line(page, place, 0, text, 38.0, GOLD, false);
        } else {
            bust(pen, page, cast.def(id), who, 130.0, !flow.picks[who].done);
        }
    }
    pen.heading(page, heading);
    let (size, gap) = (138.0, 16.0);
    let left = 960.0 - (COLUMNS as f32 * (size + gap) - gap) / 2.0;
    for (index, id) in ROSTER.iter().enumerate() {
        let x = left + (index % COLUMNS) as f32 * (size + gap);
        let y = 330.0 + (index / COLUMNS) as f32 * (size + gap + 26.0);
        let mut image = pen.picture(&format!("portraits/{id}"), false);
        let locked = *id == DEVIL && !free;
        if locked {
            image.color = Color::srgb(0.3, 0.1, 0.1);
        }
        page.spawn((at(x + 10.0, y + 10.0, size - 20.0, size - 20.0), image));
        page.spawn((at(x, y, size, size), pen.picture("portrait", false)));
        for (who, color) in [(1, Color::srgb(0.35, 0.55, 1.0)), (0, EMBER)] {
            if flow.picks[who].at != index || who == 1 && !show_second {
                continue;
            }
            // Both cursors stay visible on the same fighter.
            let out = 5.0 + 6.0 * who as f32;
            let mut node = at(x - out, y - out, size + 2.0 * out, size + 2.0 * out);
            node.border = UiRect::all(px(5));
            let mut cursor = page.spawn((node, BorderColor::all(color)));
            if !flow.picks[who].done {
                cursor.insert(Pulse);
            }
            // Colours alone would not be enough for everyone.
            if show_second {
                let corner = [-16.0, size - 24.0][who];
                let place = at(x + corner, y - 20.0, 40.0, 40.0);
                badge(page, &pen.fonts.plain, place, who);
            }
        }
    }
    candles(pen, page, &save.progress, 758.0);
    let hint = match flow.mode {
        Mode::Versus => "Both players choose with their own controls",
        _ => "Choose: light kick or Enter    Back: heavy kick or Esc",
    };
    pen.hint(page, hint);
}

fn arenas(pen: &Pen, page: Parent, flow: &Flow) {
    pen.heading(page, "Where shall they fall?");
    pen.frame(page, (90.0, 250.0, 640.0, 720.0));
    let mut lines: Vec<_> = ARENAS
        .iter()
        .map(|(_, name, _)| (name.to_string(), String::new()))
        .collect();
    lines.push(("At random".into(), String::new()));
    pen.list(page, (140.0, 285.0, 540.0), &lines, flow.cursor, 51.0);
    pen.frame(page, (780.0, 270.0, 1070.0, 620.0));
    if let Some((id, ..)) = ARENAS.get(flow.cursor) {
        page.spawn((
            at(800.0, 290.0, 1030.0, 580.0),
            pen.picture(&format!("arenas/{id}"), false),
        ));
    }
}

/// One candle for every fighter who beat the Devil.
fn candles(pen: &Pen, page: Parent, progress: &Progress, top: f32) {
    for (index, id) in Progress::keepers().enumerate() {
        let lit = progress.arcade_clears.contains(id);
        let name = if lit { "candle_lit" } else { "candle_cold" };
        let x = 960.0 - 7.0 * 25.0 + index as f32 * 50.0 + 4.0;
        page.spawn((at(x, top, 42.0, 77.0), pen.picture(name, false)));
    }
    let count = progress
        .arcade_clears
        .iter()
        .filter(|id| *id != DEVIL)
        .count();
    let text = match count {
        7 => "The Devil is free".to_string(),
        _ => pen
            .words
            .fill("{} of 7 chains broken", &[&count.to_string()]),
    };
    let place = (0.0, top + 88.0, 1920.0);
    pen.line(page, place, 0, &text, 32.0, BONE.with_alpha(0.7), false);
}

fn card(pen: &Pen, page: Parent, flow: &Flow, cast: &Cast) {
    for who in 0..2 {
        bust(pen, page, cast.def(&flow.fighters[who]), who, 150.0, false);
    }
    let against = (660.0, 400.0, 600.0);
    pen.line(page, against, 0, "against", 120.0, EMBER, true);
    let (heading, words) = match &flow.ladder {
        Some(ladder) if flow.mode == Mode::Arcade && ladder.at_boss() => (
            "The ninth circle".to_string(),
            "You broke a chain to get in here. How kind.".to_string(),
        ),
        Some(ladder) if flow.mode == Mode::Arcade => {
            let count = ladder.opponents.len();
            let wish = &cast.story(&ladder.fighter, pen.words.language).wish;
            let taunt = &cast.story(ladder.opponent(), pen.words.language).wish;
            let words = if ladder.stage == 0 { wish } else { taunt };
            (
                pen.words.fill(
                    "Circle {} of {}",
                    &[&(ladder.stage + 1).to_string(), &count.to_string()],
                ),
                words.clone(),
            )
        }
        _ if flow.mode == Mode::Survival => (
            pen.words
                .fill("Enemy {}", &[&(flow.streak + 1).to_string()]),
            "No rest, only a little breath.".to_string(),
        ),
        _ if flow.mode == Mode::Lessons => (
            "First steps".to_string(),
            "Everyone falls at first.".to_string(),
        ),
        _ if flow.mode == Mode::Trials => ("Combos".to_string(), "Again. And again.".to_string()),
        _ if flow.mode == Mode::Training => {
            ("Training".to_string(), "Nobody is watching.".to_string())
        }
        _ => ("Duel".to_string(), String::new()),
    };
    pen.heading(page, &heading);
    pen.line(page, (110.0, 930.0, 1700.0), 0, &words, 42.0, BONE, false);
    if let Some(ladder) = flow.ladder.as_ref().filter(|_| flow.mode == Mode::Arcade) {
        let size = 74.0;
        let left = 960.0 - ladder.opponents.len() as f32 * (size + 8.0) / 2.0;
        for (index, id) in ladder.opponents.iter().enumerate() {
            let x = left + index as f32 * (size + 8.0);
            let mut image = pen.picture(&format!("portraits/{id}"), false);
            if index != ladder.stage {
                image.color = Color::srgb(0.22, 0.2, 0.2);
            }
            page.spawn((at(x, 250.0, size, size), image));
            if index < ladder.stage {
                // Beaten: crossed out in blood.
                for angle in [0.785, -0.785] {
                    page.spawn((
                        at(x - 8.0, 250.0 + size / 2.0 - 3.0, size + 16.0, 6.0),
                        BackgroundColor(Color::srgb(0.55, 0.04, 0.05)),
                        UiTransform::from_rotation(Rot2::radians(angle)),
                    ));
                }
            }
        }
    }
}

fn pause(pen: &Pen, page: Parent, flow: &Flow) {
    pen.heading(page, "Paused");
    let lines: Vec<_> = flow
        .pause_items()
        .into_iter()
        .map(|item| {
            let name = match item {
                PauseItem::Resume => "Fight on",
                PauseItem::Moves => "Move list",
                PauseItem::Dummy => "Training settings",
                PauseItem::Show => "Show me",
                PauseItem::Next if flow.mode == Mode::Lessons => "Next lesson",
                PauseItem::Next => "Next combo",
                PauseItem::Combos => "All combos",
                PauseItem::Again => "Start over",
                PauseItem::Leave if flow.mode == Mode::Direct => "Leave the game",
                PauseItem::Leave if matches!(flow.mode, Mode::Arcade | Mode::Survival) => "Give up",
                PauseItem::Leave => "Main menu",
            };
            (name.to_string(), String::new())
        })
        .collect();
    let height = lines.len() as f32 * 90.0 + 90.0;
    pen.frame(page, (610.0, 290.0, 700.0, height));
    pen.list(page, (680.0, 335.0, 560.0), &lines, flow.cursor, 62.0);
}

fn moves(pen: &Pen, page: Parent, fight: &Match) {
    for who in 0..2 {
        let def = &fight.sim.defs[who];
        let left = 70.0 + 900.0 * who as f32;
        pen.frame(page, (left, 40.0, 880.0, 960.0));
        let name = (left + 50.0, 66.0, 780.0);
        pen.line(page, name, -1, &def.name, 76.0, BONE, true);
        let title = (left + 50.0, 98.0, 780.0);
        pen.line(page, title, 1, &def.title, 34.0, GOLD, false);
        let special = |kind: Kind| def.moves.iter().filter(move |mv| mv.kind == kind);
        let mut y = 186.0;
        let mut row = |page: Parent, name: &str, trigger: &Trigger, note: &str| {
            let size = 33.0;
            let place = (left + 50.0, y, 420.0);
            pen.line(page, place, -1, name, size, BONE, false);
            if !note.is_empty() {
                let color = BONE.with_alpha(0.5);
                let below = if pen.large { 39.0 } else { 36.0 };
                let place = (left + 50.0, y + below, 420.0);
                pen.line(page, place, -1, note, 23.0, color, false);
            }
            pen.command(page, (left + 470.0, y), trigger, size, 1.0);
            y += if note.is_empty() { 50.0 } else { 70.0 };
        };
        for mv in special(Kind::Special) {
            let Some(trigger) = &mv.trigger else { continue };
            let note = match (mv.stance, mv.follows.first(), &mv.enhanced) {
                (devilish_sim::Stance::Air, ..) => "in the air. Block afterwards: enhanced",
                (_, Some(_), _) => "during the move above",
                (.., Some(_)) => "Block afterwards: enhanced, costs one seal",
                _ => "",
            };
            row(page, &mv.name, trigger, note);
        }
        for mv in special(Kind::Super) {
            if let Some(trigger) = &mv.trigger {
                let name = mv.name.split(": ").nth(1).unwrap_or(&mv.name);
                row(page, name, trigger, "Infernal Wrath, costs three seals");
            }
        }
        // Strings: the first attack and everything that follows it.
        let normal = |mv: &&devilish_sim::MoveDef| mv.kind == Kind::Normal;
        for mv in def.moves.iter().filter(normal) {
            if let (Some(before), Some(trigger)) = (mv.follows.first(), &mv.trigger) {
                let first = def.find(before).map_or("", |i| &def.moves[i].name);
                let note = pen.words.fill("after {}", &[&pen.words.say(first)]);
                row(page, &mv.name, trigger, &note);
            }
        }
        for scene in def.finishers() {
            let kind = if scene.id == "stage" {
                "Any arena, {} to {} m away"
            } else {
                "Damnation, {} to {} m away"
            };
            let metres = |range: i32| pen.words.tenths(range.unsigned_abs() / 100);
            let (near, far) = (metres(scene.range.0), metres(scene.range.1));
            let note = pen.words.fill(kind, &[&near, &far]);
            row(page, &scene.name, &scene.trigger, &note);
        }
    }
    pen.hint(page, "Arrows show directions when facing right");
}

fn result(pen: &Pen, page: Parent, flow: &Flow, cast: &Cast) {
    let winner = flow.outcome.winner;
    let heading = match winner {
        Some(who) => {
            let name = pen.words.say(cast.name(&flow.fighters[who]));
            pen.words.fill("{} wins", &[&name])
        }
        None => "Draw".to_string(),
    };
    pen.heading(page, &heading);
    if let Some(who) = winner {
        let story = cast.story(&flow.fighters[who], pen.words.language);
        let words = pen.words.fill("\"{}\"", &[&story.taunt]);
        pen.line(page, (110.0, 228.0, 1700.0), 0, &words, 42.0, GOLD, false);
    }
    if matches!(flow.mode, Mode::Versus | Mode::Computer) {
        pen.frame(page, (610.0, 330.0, 700.0, 470.0));
        let count = format!("{} : {}", flow.wins[0], flow.wins[1]);
        pen.line(page, (610.0, 360.0, 700.0), 0, &count, 92.0, EMBER, true);
        let lines = Flow::AGAIN.map(|name| (name.to_string(), String::new()));
        pen.list(page, (680.0, 510.0, 560.0), &lines, flow.cursor, 56.0);
        return;
    }
    pen.frame(page, (560.0, 320.0, 800.0, 620.0));
    // A victory in Survival has the longest list.
    let step = if flow.mode == Mode::Survival {
        50.0
    } else {
        56.0
    };
    let mut y = 360.0;
    let mut row = |page: Parent, name: &str, value: String, color: Color| {
        pen.line(page, (630.0, y, 660.0), -1, name, 42.0, color, false);
        pen.line(page, (630.0, y, 660.0), 1, &value, 42.0, color, false);
        y += step;
    };
    let won = winner == Some(0);
    if won {
        for (name, value) in flow.outcome.tally.lines() {
            row(page, name, points(value), BONE);
        }
        let bonus = match &flow.ladder {
            Some(ladder) if flow.mode == Mode::Arcade => ladder.level.bonus(),
            _ => 100 + 10 * flow.streak,
        };
        let factor = format!("x {}", pen.words.tenths(bonus / 10));
        row(page, "Bonus", factor, GOLD);
        row(page, "This match", points(flow.gained), GOLD);
    }
    if flow.mode == Mode::Survival {
        row(page, "Enemies beaten", flow.streak.to_string(), BONE);
    }
    row(page, "Score", points(flow.points), EMBER);
    let next = if won {
        "Go on: Enter"
    } else {
        "The end: Enter"
    };
    pen.hint(page, next);
}

fn proceed(pen: &Pen, page: Parent, flow: &Flow) {
    pen.heading(page, "Not yet?");
    let number = flow.countdown.to_string();
    pen.line(page, (0.0, 330.0, 1920.0), 0, &number, 330.0, EMBER, true);
    let words = "Go on against the same opponent. The score starts again at zero.";
    pen.line(page, (0.0, 770.0, 1920.0), 0, words, 42.0, BONE, false);
    pen.hint(
        page,
        "Go on: light kick or Enter    Give up: heavy kick or Esc",
    );
}

fn ending(pen: &Pen, page: Parent, flow: &Flow, cast: &Cast, part: usize) {
    let Some(ladder) = &flow.ladder else { return };
    let def = cast.def(&ladder.fighter);
    let story = cast.story(&ladder.fighter, pen.words.language);
    let image = pen.picture(&format!("busts/{}", def.id), false);
    page.spawn((at(90.0, 170.0, 760.0, 760.0), image));
    pen.line(
        page,
        (860.0, 190.0, 900.0),
        -1,
        &def.name,
        130.0,
        BONE,
        true,
    );
    pen.line(
        page,
        (865.0, 350.0, 900.0),
        -1,
        &def.title,
        42.0,
        GOLD,
        false,
    );
    // Large print can need three lines.
    let (mut y, step) = if pen.large {
        (430.0, 184.0)
    } else {
        (450.0, 150.0)
    };
    for (index, text) in story.ending.iter().take(part + 1).enumerate() {
        let color = if index == part {
            BONE
        } else {
            BONE.with_alpha(0.5)
        };
        pen.line(page, (865.0, y, 960.0), -1, text, 44.0, color, false);
        y += step;
    }
    pen.hint(page, "Enter");
}

fn freed(pen: &Pen, page: Parent) {
    let image = pen.picture("busts/devil", false);
    page.spawn((Slide(160.0), at(540.0, 130.0, 840.0, 840.0), image));
    pen.heading(page, "The last chain breaks");
    let words = "All seven have been here, and nobody locked the door.";
    pen.line(page, (0.0, 850.0, 1920.0), 0, words, 44.0, BONE, false);
    let news = "The Devil can be played from now on";
    pen.line(page, (0.0, 915.0, 1920.0), 0, news, 48.0, EMBER, false);
    pen.hint(page, "Enter");
}

fn initials(pen: &Pen, page: Parent, flow: &Flow, save: &Save) {
    pen.heading(page, "Sign in blood");
    let place = save
        .progress
        .place(&tables()[flow.table], flow.points)
        .unwrap_or(0);
    let text = pen.words.fill(
        "Place {} with {} points",
        &[&(place + 1).to_string(), &points(flow.points)],
    );
    pen.line(page, (0.0, 250.0, 1920.0), 0, &text, 46.0, GOLD, false);
    pen.frame(page, (560.0, 370.0, 800.0, 370.0));
    for (index, letter) in flow.initials.iter().enumerate() {
        let x = 620.0 + 227.0 * index as f32;
        let chosen = index == flow.cursor;
        let color = if chosen { EMBER } else { BONE };
        let letter = char::from(*letter).to_string();
        // The plain font: letters must be easy to tell apart.
        pen.line(page, (x, 400.0, 227.0), 0, &letter, 220.0, color, false);
        if chosen {
            let line = at(x + 40.0, 682.0, 147.0, 8.0);
            page.spawn((Pulse, line, BackgroundColor(EMBER)));
        }
    }
    pen.hint(
        page,
        "Up and down: letter    Left and right: position    Enter: next",
    );
}

fn scores(pen: &Pen, page: Parent, flow: &Flow, save: &Save, cast: &Cast) {
    let name = &tables()[flow.table];
    pen.heading(page, name);
    pen.frame(page, (360.0, 250.0, 1200.0, 730.0));
    let entries = save
        .progress
        .tables
        .get(name)
        .map_or(&[][..], Vec::as_slice);
    for index in 0..TABLE {
        let y = 290.0 + 65.0 * index as f32;
        let new = flow.place == Some(index);
        let color = if new { EMBER } else { BONE };
        let mut cell = |left: f32, width: f32, align: i32, text: &str, color: Color| {
            pen.line(page, (left, y, width), align, text, 44.0, color, false);
        };
        cell(420.0, 70.0, 1, &(index + 1).to_string(), GOLD);
        match entries.get(index) {
            Some(entry) => {
                cell(540.0, 160.0, -1, &entry.initials, color);
                let fighter = if ROSTER.contains(&entry.fighter.as_str()) {
                    cast.name(&entry.fighter)
                } else {
                    "?"
                };
                cell(730.0, 260.0, -1, fighter, color);
                let beaten = pen.words.fill("{} beaten", &[&entry.wins.to_string()]);
                cell(980.0, 240.0, -1, &beaten, color.with_alpha(0.6));
                cell(1200.0, 300.0, 1, &points(entry.points), color);
            }
            None => cell(540.0, 200.0, -1, "---", BONE.with_alpha(0.25)),
        }
    }
    pen.hint(
        page,
        "Left and right: other tables    Back: heavy kick or Esc",
    );
}

/// Current value of an option.
fn value(words: &Words, set: &Settings, line: Choice) -> String {
    let volume = |value: u32| match value {
        0 => words.say("silent"),
        LOUDEST => words.say("full"),
        _ => words.fill("{} of {}", &[&value.to_string(), &LOUDEST.to_string()]),
    };
    let switch = |on: bool| words.say(if on { "on" } else { "off" });
    match line {
        Choice::Language => set.language.name().into(),
        Choice::Music => volume(set.music),
        Choice::Effects => volume(set.effects),
        Choice::Gore => words.say(match set.gore {
            Gore::Full => "full",
            Gore::Reduced => "reduced",
            Gore::Off => "off",
        }),
        Choice::Seconds => match set.seconds {
            0 => words.say("no limit"),
            seconds => words.fill("{} seconds", &[&seconds.to_string()]),
        },
        Choice::Quality => words.say(match set.quality {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }),
        Choice::Smoothing => words.say(match set.smoothing {
            Smoothing::Smaa => "SMAA",
            Smoothing::Taa => "TAA",
            Smoothing::Dlss => "DLSS",
        }),
        Choice::Blur => switch(set.motion_blur),
        Choice::Lines => match set.lines {
            0 => words.say("as the quality"),
            u32::MAX => words.say("every pixel"),
            lines => words.fill("{} lines", &[&lines.to_string()]),
        },
        Choice::Frames => match set.frames {
            0 => words.say("as the screen"),
            frames => words.fill("at most {}", &[&frames.to_string()]),
        },
        Choice::Fullscreen => switch(set.fullscreen),
        Choice::Rumble => switch(set.rumble),
        Choice::Markers => switch(set.markers),
        Choice::Large => words.say(if set.large { "large" } else { "normal" }),
        Choice::Calm => words.say(if set.calm { "calm" } else { "full" }),
        Choice::Picture | Choice::Access => "...".into(),
        Choice::Controls | Choice::Credits | Choice::Back => String::new(),
    }
}

fn options(pen: &Pen, page: Parent, flow: &Flow, save: &Save) {
    let all = Choice::all(flow.screen);
    pen.heading(
        page,
        match flow.screen {
            Screen::Picture => "Picture",
            Screen::Access => "Reading and seeing",
            _ => "Options",
        },
    );
    let lines: Vec<_> = all
        .iter()
        .map(|line| {
            let value = value(pen.words, &save.settings, *line);
            (line.name().to_string(), value)
        })
        .collect();
    // The short pages have room for larger lines.
    let (top, size) = if all.len() > 6 {
        (226.0, 42.0)
    } else {
        (330.0, 50.0)
    };
    let height = size * 1.42 * all.len() as f32 + 56.0;
    pen.frame(page, (440.0, top, 1040.0, height));
    let place = (520.0, top + 32.0, 880.0);
    pen.list(page, place, &lines, flow.cursor, size);
    let words = match all[flow.cursor.min(all.len() - 1)] {
        Choice::Language => "The announcer speaks English in both languages.",
        Choice::Gore => "How Damnations end: severed, with little blood, or burnt to ashes.",
        Choice::Seconds => "Duels and Versus only. Arcade and Survival always use 99 seconds.",
        Choice::Picture => "Quality, edges, sharpness, blur, pictures a second, full screen.",
        Choice::Access => "Larger print, numbers above the fighters, no flashes.",
        Choice::Quality => "Smoother edges, shadows, mirrors and haze. Low has no shadows.",
        Choice::Smoothing => {
            "SMAA is sharp and steady. TAA calms hair, chains and feathers. DLSS calms them most, on NVIDIA RTX cards."
        }
        Choice::Lines => "How finely the fight is drawn. Fewer lines are faster, more are sharper.",
        Choice::Blur => {
            "Fast strikes blur a little. Off with the calm picture and on low and medium quality."
        }
        Choice::Frames => "Fewer pictures save power and keep the computer quiet.",
        Choice::Fullscreen => "F11 does the same everywhere.",
        Choice::Large => "Hints, notes and explanations.",
        Choice::Markers => "Tells the players apart without colours: 1 in a square, 2 in a circle.",
        Choice::Calm => "Calm: no lightning, no flashing impacts, and the camera stays still.",
        _ => "",
    };
    // Readable over the brightest floor.
    let shade = BackgroundColor(IRON.with_alpha(0.7));
    page.spawn((at(0.0, 942.0, 1920.0, 114.0), shade));
    pen.line(page, (0.0, 950.0, 1920.0), 0, words, 36.0, GOLD, false);
    pen.hint(page, "Left and right: change    Back: heavy kick or Esc");
}

fn controls(pen: &Pen, page: Parent, flow: &Flow, save: &Save, signs: [Option<Signs>; 2]) {
    let bound = &save.settings.controls;
    pen.heading(page, "Controls");
    pen.frame(page, (130.0, 226.0, 1660.0, 770.0));
    let columns = [470.0, 730.0, 1000.0, 1370.0];
    let heads = ["Player 1", "Player 2", "Gamepad 1", "Gamepad 2"];
    for (column, head) in heads.iter().enumerate() {
        let color = if column == flow.column { BONE } else { GOLD };
        pen.line(
            page,
            (columns[column], 254.0, 380.0),
            -1,
            head,
            36.0,
            color,
            false,
        );
    }
    let step = 49.0;
    for (line, (name, _)) in ACTIONS.iter().enumerate() {
        let y = 308.0 + step * line as f32;
        let chosen = line == flow.cursor;
        let color = if chosen { BONE } else { BONE.with_alpha(0.6) };
        pen.line(page, (190.0, y, 270.0), -1, name, 34.0, color, false);
        for (column, left) in columns.into_iter().enumerate() {
            let here = chosen && column == flow.column;
            let text = match column {
                _ if here && flow.waiting => "press ...".to_string(),
                0 | 1 => key_name(bound.keys[column][line]),
                _ if line < DIRECTIONS => "D-pad, stick".to_string(),
                _ => {
                    let who = column - 2;
                    let names = bound.buttons(who, line, signs[who]);
                    let names: Vec<_> = names.iter().map(|name| pen.words.say(name)).collect();
                    names.join(", ")
                }
            };
            if here {
                pen.band(page, (left - 24.0, y + 21.0, 340.0), step);
            }
            let color = match (here, flow.waiting) {
                (true, true) => EMBER,
                (true, false) => BONE,
                _ => GOLD.with_alpha(if chosen { 1.0 } else { 0.7 }),
            };
            pen.line(page, (left, y, 400.0), -1, &text, 34.0, color, false);
        }
    }
    let last = flow.cursor.checked_sub(ACTIONS.len()).unwrap_or(usize::MAX);
    let lines = ["Back to the defaults", "Back"].map(|name| (name.to_string(), String::new()));
    pen.list(page, (560.0, 860.0, 800.0), &lines, last, 40.0);
    pen.hint(
        page,
        if flow.waiting {
            "Press the new key or button. Esc: leave it as it is"
        } else {
            "Special: performs a special move without its command. Keys are named as on an English keyboard"
        },
    );
}

/// What was used, and from whom. The complete list is in `docs/CREDITS.md`.
const CREDITS: [(&str, &str); 8] = [
    ("Engine", "Bevy, and bevy_kira_audio by Niklas Eicker"),
    (
        "Models, rigs and motions",
        "generated with Meshy from our own sheets",
    ),
    ("Textures", "Poly Haven, CC0"),
    ("Arenas", "built with Blender"),
    ("Title font", "New Rocker by Impallari Type, SIL OFL 1.1"),
    (
        "Text font",
        "Barlow Condensed by Jeremy Tribby, SIL OFL 1.1",
    ),
    ("Instruments", "FluidR3 GM by Frank Wen, MIT"),
    ("Rules, words, sounds and pictures", "made for this game"),
];

fn credits(pen: &Pen, page: Parent) {
    pen.heading(page, "Credits");
    let dlss =
        cfg!(feature = "dlss").then_some(("Edge smoothing", "NVIDIA DLSS, by NVIDIA Corporation"));
    for (index, (what, who)) in CREDITS.iter().chain(dlss.iter()).enumerate() {
        let y = 270.0 + 74.0 * index as f32;
        pen.line(page, (160.0, y, 740.0), 1, what, 40.0, GOLD, false);
        pen.line(page, (960.0, y, 860.0), -1, who, 40.0, BONE, false);
    }
    pen.hint(page, "Any button: back");
}

fn pulse(
    time: Res<Time<Real>>,
    mut images: Query<&mut ImageNode, With<Pulse>>,
    mut texts: Query<&mut TextColor, With<Pulse>>,
    mut borders: Query<&mut BorderColor, With<Pulse>>,
) {
    let wave = 0.5 + 0.5 * (time.elapsed_secs() * 4.5).sin();
    for mut image in &mut images {
        image.color.set_alpha(0.55 + 0.3 * wave);
    }
    for mut color in &mut texts {
        color.0.set_alpha(0.45 + 0.55 * wave);
    }
    for mut border in &mut borders {
        let mut color = border.top;
        color.set_alpha(0.4 + 0.6 * wave);
        *border = BorderColor::all(color);
    }
}

fn slide(flow: Res<Flow>, mut parts: Query<(&Slide, &mut UiTransform)>) {
    // Only when a page has just opened: redrawing it must not start over.
    let left = (1.0 - flow.age / 0.35).clamp(0.0, 1.0).powi(3);
    for (slide, mut transform) in &mut parts {
        transform.translation = Val2::px(slide.0 * left, 0.0);
    }
}

/// Everything the board of a lesson or trial depends on.
#[derive(Default, PartialEq)]
struct Shown {
    mode: Option<Mode>,
    task: usize,
    done: (usize, u32, u32),
    cheering: bool,
    show: bool,
    right: bool,
    large: bool,
    signs: Option<Signs>,
    pad: bool,
}

/// The current lesson or combo.
fn school_board(
    mut commands: Commands,
    (flow, fight, school): (Res<Flow>, Res<Match>, Res<School>),
    (save, players): (Res<Save>, Res<Players>),
    (words, assets, fonts): (Res<Words>, Res<AssetServer>, Res<Fonts>),
    old: Query<Entity, With<SchoolBoard>>,
    mut last: Local<Shown>,
) {
    // Nothing covers the scene of a Damnation.
    let scene = matches!(fight.sim.state.fighters[0].action, Action::Damning(_));
    let visible = flow.learning() && flow.screen == Screen::Fight && !scene;
    let right = fight.sim.state.fighters[0].facing > 0;
    let now = Shown {
        mode: visible.then_some(flow.mode),
        task: flow.task,
        done: (school.attempt.done, school.count, school.parts),
        cheering: school.cheering(),
        show: school.show.is_some(),
        right,
        large: save.settings.large,
        signs: players.signs[0],
        pad: players.pads[0].is_some(),
    };
    if now == *last {
        return;
    }
    for board in &old {
        commands.entity(board).despawn();
    }
    let facing = if right { 1.0 } else { -1.0 };
    let pen = Pen {
        assets: &assets,
        fonts: &fonts,
        words: &words,
        large: now.large,
    };
    let layer = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    if visible {
        commands.spawn((SchoolBoard, layer)).with_children(|board| {
            if now.cheering {
                let place = (560.0, 800.0, 800.0);
                pen.line(board, place, 0, "Well done", 120.0, GOLD, true);
            }
            if flow.mode == Mode::Trials {
                trial_steps(&pen, board, &flow, &fight.sim.defs[0], &school, facing);
            } else {
                let pad = now.pad.then_some(now.signs);
                lesson(
                    &pen,
                    board,
                    &flow,
                    &fight.sim.defs[0],
                    &school,
                    &save,
                    pad,
                    facing,
                );
            }
        });
    }
    *last = now;
}

/// A dark plate, so that text stays readable in front of every arena.
fn plate(page: Parent, height: f32) {
    let node = at(44.0, 236.0, 500.0, height);
    page.spawn((node, BackgroundColor(IRON.with_alpha(0.84))));
}

fn trial_steps(
    pen: &Pen,
    page: Parent,
    flow: &Flow,
    def: &FighterDef,
    school: &School,
    facing: f32,
) {
    let Some(trial) = school.trial(&def.id, flow.task) else {
        return;
    };
    plate(page, 100.0 + 80.0 * trial.steps.len() as f32);
    let name = pen.words.fill(
        "Combo {} of {}",
        &[&(flow.task + 1).to_string(), &COMBOS.to_string()],
    );
    pen.line(page, (72.0, 248.0, 440.0), -1, &name, 54.0, BONE, true);
    for (index, (_, id)) in trial.steps.iter().enumerate() {
        let y = 322.0 + 80.0 * index as f32;
        let done = index < school.attempt.done;
        if done {
            // A lit bar beside everything that worked.
            page.spawn((at(56.0, y + 4.0, 6.0, 62.0), BackgroundColor(EMBER)));
        }
        let color = if done { EMBER } else { BONE };
        pen.step(page, (78.0, y), def, id, facing, color);
    }
    let y = 336.0 + 80.0 * trial.steps.len() as f32;
    let text = if school.show.is_some() {
        "Watch. Any button: your turn"
    } else {
        "Esc or Start: let it be shown"
    };
    let faint = BONE.with_alpha(0.75);
    pen.line(page, (50.0, y + 6.0, 560.0), -1, text, 27.0, faint, false);
}

/// `pad` is set while a gamepad is in use.
fn lesson(
    pen: &Pen,
    page: Parent,
    flow: &Flow,
    def: &FighterDef,
    school: &School,
    save: &Save,
    pad: Option<Option<Signs>>,
    facing: f32,
) {
    let Some(lesson) = LESSONS.get(flow.task) else {
        return;
    };
    // The text breaks into lines of about 40 letters.
    let print = print(30.0, pen.large);
    let letters = pen.words.say(lesson.text).chars().count() as f32;
    let lines = (letters * print / 1130.0).ceil();
    let text_height = lines * print * 1.2 + 30.0;
    let count = lesson.press.len();
    plate(page, 150.0 + text_height + 50.0 * count as f32);
    let number = (flow.task + 1).to_string();
    let place = pen
        .words
        .fill("Lesson {} of {}", &[&number, &LESSONS.len().to_string()]);
    pen.line(page, (72.0, 250.0, 440.0), -1, &place, 28.0, GOLD, false);
    if lesson.times > 1 {
        let done = school.count.min(lesson.times).to_string();
        let text = pen
            .words
            .fill("{} of {}", &[&done, &lesson.times.to_string()]);
        pen.line(page, (72.0, 250.0, 444.0), 1, &text, 28.0, EMBER, false);
    }
    pen.line(
        page,
        (72.0, 284.0, 450.0),
        -1,
        lesson.title,
        58.0,
        BONE,
        true,
    );
    pen.line(
        page,
        (72.0, 362.0, 450.0),
        -1,
        lesson.text,
        30.0,
        BONE,
        false,
    );
    let controls = &save.settings.controls;
    for (index, row) in lesson.press.iter().enumerate() {
        let y = 370.0 + text_height + 50.0 * index as f32;
        let done = school.parts >> index & 1 == 1;
        if done {
            page.spawn((at(56.0, y - 2.0, 6.0, 40.0), BackgroundColor(EMBER)));
        }
        let mut left = 78.0;
        for (part, press) in row.iter().enumerate() {
            let direction = |dir: Dir| {
                let action = match (dir, facing > 0.0) {
                    (Dir::Up, _) => 0,
                    (Dir::Down, _) => 1,
                    (Dir::Back, true) | (Dir::Forward, false) => 2,
                    _ => 3,
                };
                (
                    Trigger {
                        motion: vec![dir],
                        hold: None,
                        button: Key::LP,
                    },
                    action,
                )
            };
            let (trigger, action) = match press {
                Press::Forward => direction(Dir::Forward),
                Press::Back => direction(Dir::Back),
                Press::Up => direction(Dir::Up),
                Press::Down => direction(Dir::Down),
                Press::Button(button) => {
                    let text = pen.words.say(button_name(*button));
                    let text = if part > 0 {
                        ["+ ", &text].concat()
                    } else {
                        text
                    };
                    let key = 4 + *button as usize;
                    left = pen.word(page, (left, y), &text, GOLD);
                    left = key_cap(pen, page, (left, y), controls, key, pad);
                    continue;
                }
                Press::Move(_) | Press::Damnation(_) => {
                    let Some(trigger) = command_of(def, press) else {
                        continue;
                    };
                    for dir in trigger.motion.iter().chain(&trigger.hold) {
                        pen.arrow(page, (left, y), degrees(*dir, facing), 32.0);
                        left += 36.0;
                    }
                    let text = pen.words.say(button_name(trigger.button));
                    let key = 4 + trigger.button as usize;
                    left = pen.word(page, (left + 4.0, y), &["+ ", &text].concat(), GOLD);
                    left = key_cap(pen, page, (left, y), controls, key, pad);
                    continue;
                }
            };
            for dir in &trigger.motion {
                pen.arrow(page, (left, y), degrees(*dir, facing), 32.0);
                left += 40.0;
            }
            // Arrows speak for themselves on a gamepad.
            if pad.is_none() && row.len() == 1 {
                left = key_cap(pen, page, (left, y), controls, action, pad);
            }
        }
    }
}

/// The key or gamepad button of an action. Returns where it ends.
fn key_cap(
    pen: &Pen,
    page: Parent,
    (x, y): (f32, f32),
    controls: &Controls,
    action: usize,
    pad: Option<Option<Signs>>,
) -> f32 {
    let name = match pad {
        Some(signs) => {
            let names = controls.buttons(0, action, signs);
            names.first().map(|name| pen.words.say(name))
        }
        None => Some(pen.words.say(&key_name(controls.keys[0][action]))),
    };
    let Some(name) = name else { return x };
    let width = 24.0 + name.chars().count() as f32 * print(28.0, pen.large) * 0.5;
    let mut node = at(x, y, width, 38.0);
    node.border = UiRect::all(px(2));
    node.border_radius = BorderRadius::all(px(5));
    node.justify_content = JustifyContent::Center;
    node.align_items = AlignItems::Center;
    page.spawn((
        node,
        BorderColor::all(BONE.with_alpha(0.7)),
        BackgroundColor(Color::BLACK.with_alpha(0.55)),
    ))
    .with_child(pen.text(&name, 28.0, BONE, false));
    x + width + 12.0
}

/// Inputs, frame data and the recorder.
fn training_board(
    mut commands: Commands,
    flow: Res<Flow>,
    fight: Res<Match>,
    training: Res<Training>,
    save: Res<Save>,
    words: Res<Words>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    old: Query<Entity, With<Board>>,
) {
    for board in &old {
        commands.entity(board).despawn();
    }
    if flow.mode != Mode::Training || flow.screen != Screen::Fight || !flow.drill.info {
        return;
    }
    let pen = Pen {
        assets: &assets,
        fonts: &fonts,
        words: &words,
        large: save.settings.large,
    };
    let mut lines = Vec::new();
    match training.state {
        Tape::Off => {}
        Tape::Recording => lines.push(("You control the dummy. F5 ends it".to_string(), EMBER)),
        Tape::Playing(_) => lines.push(("The dummy repeats. F6 ends it".to_string(), EMBER)),
    }
    if let Some(index) = training.last_move {
        let mv = &fight.sim.defs[0].moves[index];
        lines.push((mv.name.clone(), BONE));
        let startup = mv.startup().map_or("-".into(), |frame| frame.to_string());
        let total = mv.total.to_string();
        lines.push((
            words.fill("Startup {}, total {}", &[&startup, &total]),
            GOLD,
        ));
    }
    if let Some(lead) = training.advantage {
        let text = match lead {
            0 => "Both act at the same time".to_string(),
            1.. => words.fill("You act {} frames earlier", &[&lead.to_string()]),
            _ => words.fill("You act {} frames later", &[&(-lead).to_string()]),
        };
        let color = if lead < 0 { EMBER } else { GOLD };
        lines.push((text, color));
    }
    let victim = &fight.sim.state.fighters[1];
    if victim.combo_damage > 0 {
        let damage = victim.combo_damage.to_string();
        lines.push((words.fill("Damage {}", &[&damage]), GOLD));
    }
    commands
        .spawn((
            Board,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|board| {
            for (index, (text, color)) in lines.iter().enumerate() {
                let y = 540.0 + 42.0 * index as f32;
                pen.line(board, (64.0, y, 700.0), -1, text, 32.0, *color, false);
            }
            for (index, (input, frames)) in training.history.iter().rev().enumerate() {
                let y = 250.0 + 38.0 * index as f32;
                let mut node = at(0.0, y, 40.0, 34.0);
                node.left = auto();
                node.right = px(290);
                let text = frames.to_string();
                let color = BONE.with_alpha(0.4);
                board
                    .spawn(node)
                    .with_child(pen.text(&text, 26.0, color, false));
                let x = input.x() as f32;
                let y_bits = (i32::from(input.has(InputFrame::DOWN))
                    - i32::from(input.has(InputFrame::UP))) as f32;
                if x != 0.0 || y_bits != 0.0 {
                    let mut node = at(0.0, y + 2.0, 30.0, 30.0);
                    node.left = auto();
                    node.right = px(246);
                    board.spawn((
                        node,
                        pen.picture("arrow", false),
                        UiTransform::from_rotation(Rot2::radians(y_bits.atan2(x))),
                    ));
                }
                let pressed: Vec<_> = Key::ALL
                    .iter()
                    .filter(|key| input.button(**key))
                    .map(|key| match key {
                        Key::Block => words.say("Block"),
                        Key::Throw => words.say("Throw"),
                        key => format!("{key:?}"),
                    })
                    .collect();
                let mut node = at(0.0, y, 200.0, 34.0);
                node.left = auto();
                node.right = px(34);
                board
                    .spawn(node)
                    .with_child(pen.text(&pressed.join(" "), 26.0, GOLD, false));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_has_a_story_and_pictures() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let cast = Cast::load(&assets).unwrap();
        assert_eq!(cast.all.len(), ROSTER.len());
        assert_eq!(cast.german.len(), ROSTER.len());
        for id in ROSTER {
            assert_eq!(cast.all[id].1.ending.len(), 3);
            assert_eq!(cast.german[id].ending.len(), 3);
            for folder in ["busts", "portraits"] {
                let path = assets.join(format!("ui/{folder}/{id}.png"));
                assert!(path.exists(), "{}", path.display());
            }
        }
    }

    #[test]
    fn points_are_grouped() {
        assert_eq!(points(0), "0");
        assert_eq!(points(1234), "1 234");
        assert_eq!(points(1_234_567), "1 234 567");
    }
}
