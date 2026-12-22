//! Connects [`Flow`] with the rest: buttons go in, orders come out.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Captured, Screenshot, save_to_disk};
use bevy::window::{WindowCloseRequested, WindowFocused, WindowMode};
use devilish_sim::{Performer, Phase};

use crate::audio::Jingles;
use crate::bridge::{AssetFolder, Match, Pause, Upcoming};
use crate::cli::Options;
use crate::flow::{Flow, Mode, Nav, Order, Outcome, Screen};
use crate::input::Players;
use crate::loading::Ready;
use crate::quit::Leave;
use crate::save::{Place, Save};
use crate::school::School;
use crate::training::Training;
use crate::words::Words;

/// Steps between the end of a match and the next screen.
const LAST_WORDS: u32 = 190;
/// Frames between two steps of a script.
const SCRIPT_PACE: u32 = 14;

/// Everything that moves the game from screen to screen.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Drive;

/// Automated button presses, see `--script`.
#[derive(Resource, Default)]
struct Script {
    steps: VecDeque<String>,
    pause: u32,
    running: bool,
}

/// Runs the session.
pub fn plugin(app: &mut App) {
    let steps = app
        .world()
        .resource::<Options>()
        .script
        .iter()
        .flat_map(|text| text.split(','))
        .map(|step| step.trim().to_string())
        .collect::<VecDeque<_>>();
    app.insert_resource(Script {
        running: !steps.is_empty(),
        steps,
        pause: 60,
    })
    .add_systems(
        Update,
        (script, watch_focus, drive, obey, apply_settings)
            .chain()
            .in_set(Drive),
    )
    .add_systems(PostUpdate, keep_settings);
}

/// Pauses when another program comes to the front. Automated runs go on.
fn watch_focus(
    mut events: MessageReader<WindowFocused>,
    options: Res<Options>,
    mut players: ResMut<Players>,
) {
    let automated = options.script.is_some()
        || options.screenshot_at.is_some()
        || options.mash.is_some()
        || options.replay.is_some()
        || options.autoplay
        || options.watch
        || options.film.is_some();
    if events.read().any(|event| !event.focused) && !automated {
        players.lost = true;
    }
}

/// Whoever closes the window on the options page means what they have set there.
fn keep_settings(
    mut wishes: MessageReader<Leave>,
    mut closed: MessageReader<WindowCloseRequested>,
    flow: Res<Flow>,
    save: Res<Save>,
    place: Res<Place>,
) {
    let leaving = wishes.read().count() + closed.read().count() > 0;
    if leaving
        && matches!(
            flow.screen,
            Screen::Options | Screen::Picture | Screen::Access | Screen::Controls
        )
        && let Err(problem) = save.store(&place)
    {
        error!("cannot save: {problem}");
    }
}

fn drive(
    time: Res<Time<Real>>,
    ready: Res<Ready>,
    fight: Res<Match>,
    keys: Res<ButtonInput<KeyCode>>,
    mut flow: ResMut<Flow>,
    mut save: ResMut<Save>,
    mut players: ResMut<Players>,
    mut pause: ResMut<Pause>,
    mut training: ResMut<Training>,
    mut school: ResMut<School>,
    mut clock: ResMut<Time<Virtual>>,
) {
    let flow = flow.bypass_change_detection();
    let before = flow.screen;
    // A long frame while something loads must not eat the countdown.
    flow.tick(time.delta_secs().min(0.1), ready.0);
    let mut navs = std::mem::take(&mut players.nav);
    if flow.waiting {
        // Start is never bound: players without a keyboard get out too.
        if players.escape || navs.iter().any(|nav| nav.start) {
            flow.stop_waiting();
        } else {
            let mut changed = save.bypass_change_detection().clone();
            flow.bind(players.key, players.button, &mut changed);
            save.set_if_neq(changed);
            // The new key is still held and may be a direction now.
            players.settle = !flow.waiting;
        }
        return;
    }
    if players.escape {
        navs[0].back = true;
        navs[0].start = flow.fighting();
        // Only for going back: it must never confirm anything.
        navs[0].ok = false;
    }
    // On the card the fight is about to begin and has to wait then.
    if flow.screen != Screen::Card
        && std::mem::take(&mut players.lost)
        && flow.fighting()
        && flow.mode != Mode::Demo
    {
        // Nobody loses a round to an empty battery.
        navs[0].start = true;
    }
    if players.any && (flow.screen == Screen::Title || flow.fighting() && flow.mode == Mode::Demo) {
        navs[0].ok = true;
    }
    if flow.fighting() && flow.mode != Mode::Demo {
        // Kicks are kicks here, not choices.
        for nav in &mut navs {
            *nav = Nav {
                start: nav.start,
                ..default()
            };
        }
    }
    let mut changed = save.bypass_change_detection().clone();
    flow.press(navs, &mut changed);
    if school.news() {
        flow.praise();
    }
    if flow.fighting() && school.passed() {
        flow.passed(&mut changed);
    }
    if let Phase::MatchOver(winner) = fight.sim.state.phase
        && fight.sim.state.phase_frame > LAST_WORDS
        && ready.0
        // A rematch was just ordered, and the old match is still there.
        && flow.screen == before
    {
        let fighter = &fight.sim.state.fighters[0];
        let outcome = Outcome {
            winner,
            tally: fight.tally.clone(),
            health: fighter.health * 100 / fight.sim.defs[0].health,
        };
        flow.finished(outcome, &mut changed);
    }
    save.set_if_neq(changed);
    if flow.mode == Mode::Training && flow.fighting() {
        if keys.just_pressed(KeyCode::F5) {
            training.record();
        }
        if keys.just_pressed(KeyCode::F6) {
            training.play();
        }
    }
    if flow.screen != before {
        // The kick that chose a line must not become a kick in the fight.
        players.mute();
    }
    pause.set_if_neq(Pause(flow.paused()));
    // Behind the card everything has to settle, but a paused fight is a still picture.
    if flow.paused() && flow.screen != Screen::Card {
        clock.pause();
    } else {
        clock.unpause();
    }
}

fn obey(
    mut flow: ResMut<Flow>,
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetFolder>,
    save: Res<Save>,
    place: Res<Place>,
    mut upcoming: ResMut<Upcoming>,
    mut fight: ResMut<Match>,
    mut training: ResMut<Training>,
    mut school: ResMut<School>,
    mut jingles: ResMut<Jingles>,
    mut exit: MessageWriter<AppExit>,
    mut leave: MessageWriter<Leave>,
) {
    let mut orders = flow.bypass_change_detection().take_orders();
    if flow.mode == Mode::Training && flow.fighting() && keys.just_pressed(KeyCode::F7) {
        orders.push(Order::Reset);
    }
    for order in orders {
        let next = match order {
            Order::Fight(setup) => {
                school.begin();
                Match::prepare(&setup, &assets.0).map(|mut next| {
                    if flow.learning() {
                        let fighter = &setup.fighters[0];
                        next.set_up(school.stage(flow.mode, fighter, flow.task));
                    }
                    next
                })
            }
            Order::Task | Order::Show => {
                school.begin();
                let stage = school.stage(flow.mode, &flow.fighters[0], flow.task);
                fight.set_up(stage);
                if order == Order::Show {
                    school.show = Some(Performer::default());
                }
                continue;
            }
            Order::Backdrop => Match::backdrop(&assets.0),
            Order::Rematch => {
                fight.restart();
                continue;
            }
            Order::Reset => {
                fight.reset();
                continue;
            }
            Order::Judgment => {
                fight.judge();
                continue;
            }
            Order::Record => {
                training.record();
                continue;
            }
            Order::Play => {
                training.play();
                continue;
            }
            Order::Store => {
                if let Err(problem) = save.store(&place) {
                    error!("cannot save: {problem}");
                }
                continue;
            }
            Order::Quit => {
                leave.write(Leave);
                continue;
            }
            Order::Sound(name) => {
                jingles.0.push(name);
                continue;
            }
        };
        match next {
            Ok(next) => upcoming.0 = Some(next),
            Err(problem) => {
                error!("{problem}");
                if !flow.bypass_change_detection().retreat() {
                    exit.write(AppExit::error());
                }
            }
        }
    }
}

fn apply_settings(
    mut save: ResMut<Save>,
    keys: Res<ButtonInput<KeyCode>>,
    place: Res<Place>,
    mut options: ResMut<Options>,
    mut window: Single<&mut Window>,
    mut words: ResMut<Words>,
) {
    if keys.just_pressed(KeyCode::F11) {
        save.settings.fullscreen = !save.settings.fullscreen;
        if let Err(problem) = save.store(&place) {
            error!("cannot save: {problem}");
        }
    }
    // Automated runs keep their window.
    let free =
        options.script.is_none() && options.screenshot_at.is_none() && options.film.is_none();
    if save.is_changed() && free {
        let mode = if save.settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if window.mode != mode {
            window.mode = mode;
        }
    }
    if words.language != save.settings.language {
        words.language = save.settings.language;
    }
    if save.is_changed() && !options.gore_given && options.gore != save.settings.gore {
        options.gore = save.settings.gore;
    }
}

/// Presses buttons for automated checks. Steps: ok, back, up, down, left, right, start (with a 2
/// at the end for player two, for example `ok2`),
/// `wait:SECONDS`, `key:KeyF` (for the controls page), `fight` (until a match runs), `win`, `lose`, `low` (health of player two),
/// `done` (finishes a lesson or combo) and
/// `shot:FILE`.
fn script(
    mut commands: Commands,
    mut script: ResMut<Script>,
    ready: Res<Ready>,
    mut players: ResMut<Players>,
    (mut fight, mut school): (ResMut<Match>, ResMut<School>),
    flow: Res<Flow>,
    mut exit: MessageWriter<AppExit>,
    mut leave: MessageWriter<Leave>,
) {
    if !script.running || !ready.0 && flow.screen != Screen::Card {
        return;
    }
    if script.pause > 0 {
        script.pause -= 1;
        return;
    }
    let Some(step) = script.steps.front().cloned() else {
        script.running = false;
        leave.write(Leave);
        return;
    };
    script.pause = SCRIPT_PACE;
    let (name, value) = step.split_once(':').unwrap_or((&step, ""));
    let fighting = flow.fighting() && ready.0;
    let begun = fighting && fight.sim.state.phase != Phase::Intro;
    // A trailing 2 means player two.
    let (name, who) = match name.strip_suffix('2') {
        Some(name) => (name, 1),
        None => (name, 0),
    };
    let nav = &mut players.nav[who];
    match name {
        "ok" => nav.ok = true,
        "back" => nav.back = true,
        "up" => nav.up = true,
        "down" => nav.down = true,
        "left" => nav.left = true,
        "right" => nav.right = true,
        "start" => nav.start = true,
        "key" => {
            let key = serde_json::from_value(value.into()).ok();
            players.key = key;
        }
        "wait" => script.pause = (value.parse().unwrap_or(1.0) * 60.0) as u32,
        "fight" | "win" | "lose" | "low" | "done" if !begun => {
            script.pause = 2;
            return;
        }
        "fight" => {}
        "done" => school.finish(),
        "low" => fight.sim.state.fighters[1].health = 1,
        "win" | "lose" => {
            fight.sim.state.phase = Phase::MatchOver(Some(usize::from(name == "lose")));
            fight.sim.state.phase_frame = LAST_WORDS;
        }
        "shot" => {
            // The program must not end before the picture is written.
            script.pause = 100_000;
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(std::path::PathBuf::from(value)))
                .observe(|_: On<Remove<Captured>>, mut script: ResMut<Script>| {
                    script.pause = 5;
                });
        }
        other => {
            error!("unknown step {other}");
            exit.write(AppExit::error());
        }
    }
    script.steps.pop_front();
}
