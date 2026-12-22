//! Heads-up display: health, clock, rounds, Sin meter, combos and announcements.
//!
//! Sizes are pixels on a 1920x1080 screen and scale with the window. The artwork comes from
//! `tools/build_ui.py`.

use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::UiScale;
use devilish_sim::data::SEGMENT;
use devilish_sim::{Action, Event, FPS, Phase};

use crate::bridge::{FightEvent, Match};
use crate::cli::Options;
use crate::flow::Flow;
use crate::model::{Looks, current_scene};
use crate::save::Save;
use crate::stage::{Eye, palette};
use crate::words::Words;

/// Seconds an announcement needs to settle.
const STAMP: f32 = 0.16;

/// Everything that is hidden during a Damnation.
#[derive(Component)]
struct Panel;

/// A black band of the wide screen during a Damnation: above or below the picture.
#[derive(Component)]
struct Band;

/// Picture shape of a Damnation, as in the cinema.
const CINEMA: f32 = 2.39;

/// Seconds the bands need to come in or go.
const BANDS: f32 = 0.4;

#[derive(Component, Clone, Copy)]
enum Bar {
    Health(usize),
    /// Health before the current combo, catches up slowly.
    Trail(usize),
}

#[derive(Component, Clone, Copy)]
enum Label {
    Clock,
    Combo(usize),
    ComboDamage(usize),
    /// Large announcement.
    Title,
    /// Smaller line below it.
    Subtitle,
}

/// The lit part of a wax seal: player and segment.
#[derive(Component)]
struct Seal(usize, i32);

/// The flame of a won round: player and number.
#[derive(Component)]
struct Candle(usize, u8);

/// Dark band behind announcements. Counts the seconds since the text changed.
#[derive(Component, Default)]
struct Banner {
    age: f32,
    title: String,
}

/// A remark such as "Breaker" below a player's bar, with its remaining seconds.
#[derive(Component)]
struct Remark(usize, f32);

/// The number above a fighter.
#[derive(Component)]
struct Marker(usize);

/// Size of plain text. Small print grows if the player wants that; large text is large enough.
pub fn print(size: f32, large: bool) -> f32 {
    if large && size < 50.0 {
        (size * 1.22).min(50.0)
    } else {
        size
    }
}

/// The sign of a player: "1" in a square, "2" in a circle, so that nobody needs the colours.
pub fn badge<'a>(
    parent: &'a mut ChildSpawnerCommands,
    font: &Handle<Font>,
    mut place: Node,
    who: usize,
) -> EntityCommands<'a> {
    place.align_items = AlignItems::Center;
    place.justify_content = JustifyContent::Center;
    place.border = UiRect::all(px(3));
    place.border_radius = BorderRadius::all(percent([18, 50][who]));
    let color = [palette::EMBER, Color::srgb(0.35, 0.55, 1.0)][who];
    let mut badge = parent.spawn((
        place,
        BackgroundColor(palette::IRON.with_alpha(0.88)),
        BorderColor::all(color),
    ));
    badge.with_child((
        Text::new(["1", "2"][who]),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(29.0),
            ..default()
        },
        TextColor(palette::BONE),
    ));
    badge
}

/// The two typefaces of the game.
#[derive(Resource)]
pub struct Fonts {
    /// Blackletter for names and headings.
    pub display: Handle<Font>,
    /// Everything that has to be read quickly.
    pub plain: Handle<Font>,
}

impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            display: assets.load("fonts/NewRocker-Regular.ttf"),
            plain: assets.load("fonts/BarlowCondensed-SemiBold.ttf"),
        }
    }
}

/// Draws the display.
pub fn plugin(app: &mut App) {
    app.init_resource::<Fonts>()
        .add_systems(Startup, spawn_bands)
        .add_systems(Update, move_bands)
        .add_systems(
            PreUpdate,
            spawn
                .after(crate::bridge::begin)
                .run_if(resource_exists_and_changed::<Looks>),
        );
    app.add_systems(
        Update,
        (
            scale,
            update_bars,
            update_seals,
            update_labels,
            remarks,
            announce,
            hide_for_scenes,
        ),
    )
    .add_systems(
        PostUpdate,
        follow_fighters.before(bevy::ui::UiSystems::Prepare),
    );
}

fn scale(window: Single<&Window>, mut ui: ResMut<UiScale>) {
    let target = (window.width() / 1920.0).min(window.height() / 1080.0);
    if (ui.0 - target).abs() > 0.001 {
        ui.0 = target.max(0.2);
    }
}

fn text(font: &Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (
        Text::default(),
        TextFont {
            font: font.clone().into(),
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

fn area(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    }
}

fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    fight: Res<Match>,
    (save, words, flow): (Res<Save>, Res<Words>, Res<Flow>),
    old: Query<Entity, Or<(With<Panel>, With<Banner>)>>,
) {
    let large = save.settings.large;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let image = |name: &str, flip: bool| ImageNode {
        image: assets.load(format!("ui/{name}.png")),
        flip_x: flip,
        image_mode: NodeImageMode::Stretch,
        ..default()
    };
    for who in 0..2 {
        let right = who == 1;
        // Distance from the own edge of the screen, turned into a node.
        let at = |edge: f32, top: f32, width: f32, height: f32| {
            let mut node = area(edge, top, width, height);
            if right {
                node.right = node.left;
                node.left = auto();
            }
            node
        };
        commands
            .spawn((Panel, at(178.0, 36.0, 680.0, 84.0)))
            .with_children(|bar| {
                let mut hole = area(8.0, 26.6, 643.0, 30.8);
                if right {
                    hole.left = px(29.0);
                }
                bar.spawn((hole, BackgroundColor(palette::IRON.with_alpha(0.85))))
                    .with_children(|hole| {
                        for (kind, name) in [(Bar::Trail(who), "hurt"), (Bar::Health(who), "blood")]
                        {
                            // Both bars empty towards the outside of the screen.
                            let mut node = area(0.0, 0.0, 0.0, 30.8);
                            node.width = percent(100);
                            if !right {
                                node.left = auto();
                                node.right = px(0);
                            }
                            hole.spawn((kind, node, image(name, false)));
                        }
                    });
                bar.spawn((area(0.0, 0.0, 680.0, 84.0), image("bar", right)));
            });
        commands
            .spawn((Panel, at(36.0, 24.0, 150.0, 150.0)))
            .with_children(|frame| {
                let id = &fight.sim.defs[who].id;
                frame.spawn((
                    area(11.0, 11.0, 128.0, 128.0),
                    image(&format!("portraits/{id}"), right),
                ));
                frame.spawn((area(0.0, 0.0, 150.0, 150.0), image("portrait", right)));
            });
        let mut name = at(202.0, 108.0, 400.0, 52.0);
        name.justify_content = if right {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::FlexStart
        };
        commands.spawn((Panel, name)).with_children(|line| {
            line.spawn(text(&fonts.display, 36.0, palette::BONE))
                .insert(Text::new(words.say(&fight.sim.defs[who].name)));
        });
        for number in 0..fight.sim.rules.rounds_to_win {
            let edge = 806.0 - 40.0 * f32::from(number);
            commands
                .spawn((
                    Panel,
                    at(edge, 108.0, 34.0, 62.0),
                    image("candle_cold", false),
                ))
                .with_child((
                    Candle(who, number),
                    area(0.0, 0.0, 34.0, 62.0),
                    image("candle_lit", false),
                    Visibility::Hidden,
                ));
        }
        for segment in 0..3 {
            let mut node = at(44.0 + 92.0 * segment as f32, 0.0, 84.0, 84.0);
            node.top = auto();
            node.bottom = px(34);
            commands
                .spawn((Panel, node, image("seal_cold", false)))
                .with_children(|seal| {
                    // Grows from the bottom and cuts off the rest of the lit seal.
                    let mut clip = area(0.0, 0.0, 84.0, 0.0);
                    clip.top = auto();
                    clip.bottom = px(0);
                    clip.overflow = Overflow::clip();
                    seal.spawn((Seal(who, segment), clip))
                        .with_children(|clip| {
                            let mut lit = area(0.0, 0.0, 84.0, 84.0);
                            lit.top = auto();
                            lit.bottom = px(0);
                            clip.spawn((lit, image("seal_lit", false)));
                        });
                });
        }
        let mut combo = at(64.0, 320.0, 520.0, 220.0);
        combo.flex_direction = FlexDirection::Column;
        // The task of a lesson or trial takes the place on the left.
        let aside = !right && flow.learning();
        if aside {
            combo.left = auto();
            combo.right = px(64);
            combo.top = px(500);
        }
        combo.align_items = if right || aside {
            AlignItems::FlexEnd
        } else {
            AlignItems::FlexStart
        };
        commands.spawn((Panel, combo)).with_children(|column| {
            column.spawn((
                Label::Combo(who),
                text(&fonts.display, 78.0, palette::EMBER),
            ));
            column.spawn((
                Label::ComboDamage(who),
                text(&fonts.plain, print(34.0, large), palette::BONE),
            ));
        });
        let mut remark = at(202.0, 162.0, 500.0, 50.0);
        remark.justify_content = if right {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::FlexStart
        };
        commands.spawn((Panel, remark)).with_children(|line| {
            line.spawn((
                Remark(who, 0.0),
                text(
                    &fonts.plain,
                    print(34.0, large),
                    palette::GOLD.lighter(0.15),
                ),
            ));
        });
    }
    if save.settings.markers {
        let mut whole = area(0.0, 0.0, 0.0, 0.0);
        whole.width = percent(100);
        whole.height = percent(100);
        commands.spawn((Panel, whole)).with_children(|whole| {
            for who in 0..2 {
                let mut place = area(0.0, 0.0, 44.0, 44.0);
                place.margin = UiRect::new(px(-22), px(0), px(-44), px(0));
                badge(whole, &fonts.plain, place, who).insert(Marker(who));
            }
        });
    }
    let mut clock = area(0.0, 8.0, 150.0, 150.0);
    clock.left = percent(50);
    clock.margin = UiRect::left(px(-75));
    clock.align_items = AlignItems::Center;
    clock.justify_content = JustifyContent::Center;
    commands
        .spawn((Panel, clock, image("clock", false)))
        .with_child((
            Label::Clock,
            text(&fonts.display, 60.0, palette::BONE),
            Node {
                margin: UiRect::bottom(px(6)),
                ..default()
            },
        ));

    let mut banner = area(0.0, 0.0, 0.0, 250.0);
    banner.width = percent(100);
    banner.top = percent(16);
    banner.flex_direction = FlexDirection::Column;
    banner.align_items = AlignItems::Center;
    banner.justify_content = JustifyContent::Center;
    commands
        .spawn((
            Banner::default(),
            banner,
            image("band", false),
            Visibility::Hidden,
        ))
        .with_children(|banner| {
            banner.spawn((Label::Title, text(&fonts.display, 104.0, palette::BONE)));
            banner.spawn((
                Label::Subtitle,
                text(&fonts.plain, print(40.0, large), palette::GOLD),
            ));
        });
}

fn update_bars(
    fight: Res<Match>,
    time: Res<Time>,
    mut bars: Query<(&Bar, &mut Node, &mut ImageNode)>,
) {
    for (bar, mut node, mut image) in &mut bars {
        let fraction = |who: usize| {
            // After the last round the loser is kept alive with a single point.
            match fight.sim.state.phase {
                Phase::Judgment(winner) if winner != who => 0.0,
                _ => {
                    fight.sim.state.fighters[who].health as f32 / fight.sim.defs[who].health as f32
                }
            }
        };
        let value = match *bar {
            Bar::Health(who) => {
                let share = fraction(who);
                // Glows when little is left.
                let pulse = if share < 0.2 {
                    1.4 + 0.6 * (time.elapsed_secs() * 7.0).sin()
                } else {
                    1.0
                };
                image.color = Color::linear_rgb(pulse, pulse, pulse);
                share * 100.0
            }
            Bar::Trail(who) => {
                let Val::Percent(shown) = node.width else {
                    continue;
                };
                let target = fraction(who) * 100.0;
                // Waits for the end of the combo.
                if target > shown || !fight.sim.state.fighters[who].stunned() {
                    (shown - 45.0 * time.delta_secs()).max(target)
                } else {
                    shown
                }
            }
        };
        node.width = percent(value);
    }
}

fn update_seals(
    fight: Res<Match>,
    mut seals: Query<(&Seal, &mut Node)>,
    mut candles: Query<(&Candle, &mut Visibility)>,
) {
    for (Seal(who, segment), mut node) in &mut seals {
        let filled = fight.sim.state.fighters[*who].meter - segment * SEGMENT;
        let share = filled.clamp(0, SEGMENT) as f32 / SEGMENT as f32;
        node.height = percent(share * 100.0);
    }
    for (Candle(who, number), mut visibility) in &mut candles {
        *visibility = if fight.sim.state.wins[*who] > *number {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Title and subtitle for the current moment.
fn announcement(fight: &Match, looks: &Looks, words: &Words, hidden: bool) -> (String, String) {
    let state = &fight.sim.state;
    let wins = |who: usize| words.fill("{} wins", &[&words.say(&fight.sim.defs[who].name)]);
    let line = |title: &str, subtitle: &str| (words.say(title), words.say(subtitle));
    if hidden {
        return line("", "");
    }
    match state.phase {
        Phase::Intro if state.phase_frame < 18 => line("", ""),
        Phase::Intro => {
            let needed = fight.sim.rules.rounds_to_win;
            let decisive = needed > 1 && state.wins == [needed - 1; 2];
            let number = ["I", "II", "III", "IV", "V"][usize::from(state.round - 1).min(4)];
            line(
                &words.fill("Round {}", &[number]),
                if decisive { "The last one" } else { "" },
            )
        }
        Phase::Fight if state.phase_frame < 42 => line("Fight", ""),
        // The boss rises again in the middle of a round.
        Phase::Fight if state.fighters[1].action == Action::Rise => {
            line("The ninth circle opens", "")
        }
        Phase::RoundOver(None) | Phase::MatchOver(None) => line("Draw", ""),
        Phase::RoundOver(Some(who)) => {
            let perfect = !state.fighters[who].hurt;
            let praise = if perfect { "Untouched" } else { "" };
            (wins(who), words.say(praise))
        }
        Phase::Judgment(_) if state.phase_frame < 110 => line("Pass judgment", ""),
        Phase::MatchOver(Some(who)) => {
            let damned = state.fighters[1 - who].action;
            if let devilish_sim::Action::Damned(index) = damned {
                let kill = index >= fight.sim.defs[who].damnations.len();
                if kill {
                    line(&looks.1.name, "Stage kill")
                } else {
                    line(&fight.sim.defs[who].damnations[index].name, "Damnation")
                }
            } else {
                (wins(who), String::new())
            }
        }
        _ => line("", ""),
    }
}

fn update_labels(
    fight: Res<Match>,
    flow: Res<Flow>,
    looks: Res<Looks>,
    options: Res<Options>,
    words: Res<Words>,
    mut banner: Single<(&mut Banner, &mut Visibility)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
) {
    let state = &fight.sim.state;
    let (title, subtitle) = announcement(
        &fight,
        &looks,
        &words,
        options.empty || options.clean || !flow.fighting(),
    );
    for (label, mut text, mut color) in &mut labels {
        let value = match *label {
            Label::Clock => {
                let seconds = state.clock.div_ceil(FPS);
                let timed = fight.sim.rules.round_seconds > 0;
                color.0 = if timed && seconds <= 10 {
                    palette::EMBER
                } else {
                    palette::BONE
                };
                if timed {
                    seconds.to_string()
                } else {
                    "–".into()
                }
            }
            Label::Combo(who) => match state.fighters[1 - who].combo_hits {
                hits @ 2.. => words.fill("{} hits", &[&hits.to_string()]),
                _ => String::new(),
            },
            Label::ComboDamage(who) => match &state.fighters[1 - who] {
                victim if victim.combo_hits >= 2 => {
                    words.fill("{} damage", &[&victim.combo_damage.to_string()])
                }
                _ => String::new(),
            },
            Label::Title => title.clone(),
            Label::Subtitle => subtitle.clone(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    let (banner, visibility) = &mut *banner;
    if banner.title != title {
        banner.age = 0.0;
        banner.title = title;
    }
    **visibility = if banner.title.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
}

/// Announcements slam onto the screen.
fn announce(
    time: Res<Time<Real>>,
    banner: Single<(&mut Banner, &mut ImageNode)>,
    mut titles: Query<(&Label, &mut UiTransform, &mut TextColor)>,
) {
    let (mut banner, mut band) = banner.into_inner();
    banner.age += time.delta_secs();
    let part = (banner.age / STAMP).min(1.0);
    band.color = Color::WHITE.with_alpha(part);
    for (label, mut transform, mut color) in &mut titles {
        if matches!(label, Label::Title) {
            transform.scale = Vec2::splat(1.0 + 1.3 * (1.0 - part).powi(2));
            // Cools down from white heat to bone.
            let heat = (-banner.age * 3.5).exp();
            color.0 = palette::BONE.mix(&Color::linear_rgb(3.0, 1.0, 0.25), heat);
            color.0.set_alpha(part);
        }
    }
}

fn remarks(
    mut events: MessageReader<FightEvent>,
    time: Res<Time>,
    fight: Res<Match>,
    words: Res<Words>,
    mut remarks: Query<(&mut Remark, &mut Text)>,
    mut opened: Local<bool>,
) {
    let mut say = |who: usize, line: &str| {
        let line = words.say(line);
        for (mut remark, mut text) in &mut remarks {
            if remark.0 == who {
                remark.1 = 1.5;
                text.0.clone_from(&line);
            }
        }
    };
    for FightEvent(event) in events.read() {
        match *event {
            Event::RoundStart { .. } => *opened = false,
            Event::Hit { attacker, .. } if !*opened => {
                *opened = true;
                say(attacker, "First blood");
            }
            Event::Breaker { who } => say(who, "Breaker"),
            Event::Rise { who } => say(who, "Not dead yet"),
            Event::Countered { who, .. } => say(who, "Countered"),
            Event::ThrowTech => {
                say(0, "Throw broken");
                say(1, "Throw broken");
            }
            Event::Enhanced { who, index } => {
                let name = &fight.sim.defs[who].moves[index].name;
                say(who, name.split(',').next().unwrap_or(name));
            }
            _ => {}
        }
    }
    for (mut remark, mut text) in &mut remarks {
        remark.1 -= time.delta_secs();
        if remark.1 <= 0.0 && !text.0.is_empty() {
            text.0.clear();
        }
    }
}

/// Keeps the numbers above the fighters.
fn follow_fighters(
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    camera: Single<(&Camera, &Transform), With<Eye>>,
    mut markers: Query<(&Marker, &mut Node)>,
) {
    let (camera, eye) = *camera;
    // The camera has moved in this frame, its global place follows later.
    let eye = GlobalTransform::from(*eye);
    for (Marker(who), mut node) in &mut markers {
        let head = fight.position(*who, fixed.overstep_fraction()) + Vec3::Y * 1.98;
        if let Some(ndc) = camera.world_to_ndc(&eye, head) {
            // Below the bars, even in the highest jump.
            node.left = percent((ndc.x * 0.5 + 0.5) * 100.0);
            node.top = percent((0.5 - ndc.y * 0.5).clamp(0.24, 1.0) * 100.0);
        }
    }
}

fn spawn_bands(mut commands: Commands) {
    for top in [true, false] {
        let mut node = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(0),
            ..default()
        };
        if top {
            node.top = px(0);
        } else {
            node.bottom = px(0);
        }
        // Above the scene, below the displays and the menus.
        commands.spawn((Band, node, BackgroundColor(Color::BLACK), GlobalZIndex(-1)));
    }
}

/// The bands of the wide screen come in when a Damnation begins and go when its name appears.
fn move_bands(
    time: Res<Time<Real>>,
    fight: Option<Res<Match>>,
    looks: Option<Res<Looks>>,
    flow: Res<Flow>,
    options: Res<Options>,
    window: Single<&Window>,
    mut bands: Query<&mut Node, With<Band>>,
    mut shown: Local<f32>,
) {
    let scene = match (&fight, &looks) {
        (Some(fight), Some(looks)) => {
            matches!(fight.sim.state.phase, Phase::Judgment(_))
                && current_scene(&fight.sim, looks).is_some()
        }
        _ => false,
    };
    let wanted = scene && flow.fighting() && !options.clean && !options.empty;
    // In film mode real time stands still while pictures are written: one step per picture.
    let step = if options.film.is_some() {
        1.0 / 60.0
    } else {
        time.delta_secs()
    };
    let goal = if wanted { 1.0 } else { 0.0 };
    *shown = if goal > *shown {
        (*shown + step / BANDS).min(goal)
    } else {
        (*shown - step / BANDS).max(goal)
    };
    let eased = *shown * *shown * (3.0 - 2.0 * *shown);
    let size = window.size();
    let band = band_share(size.x / size.y.max(1.0)) * eased * 100.0;
    for mut node in &mut bands {
        if node.height != percent(band) {
            node.height = percent(band);
        }
    }
}

/// Share of the window height that each band covers, so that the rest has the shape of the cinema.
fn band_share(aspect: f32) -> f32 {
    ((1.0 - aspect / CINEMA) / 2.0).max(0.0)
}

/// A Damnation gets the whole screen, and so do the menus.
fn hide_for_scenes(
    fight: Res<Match>,
    looks: Res<Looks>,
    flow: Res<Flow>,
    options: Res<Options>,
    mut panels: Query<&mut Visibility, With<Panel>>,
) {
    let quiet = options.empty || options.clean;
    let target = if quiet || !flow.fighting() || current_scene(&fight.sim, &looks).is_some() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut visibility in &mut panels {
        visibility.set_if_neq(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_leave_the_shape_of_the_cinema() {
        let aspect = 16.0 / 9.0;
        let picture = 1.0 - 2.0 * band_share(aspect);
        assert!((aspect / picture - CINEMA).abs() < 1e-4);
        // Wider screens need no bands.
        assert_eq!(band_share(2.6), 0.0);
    }
}
