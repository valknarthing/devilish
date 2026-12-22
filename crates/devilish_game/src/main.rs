//! Devilish, a dark 1v1 fighting game.
//!
//! The rules live in the `devilish_sim` crate. This crate feeds it with input ([`input`]), runs it
//! at 60 steps per second ([`bridge`]) and shows the result ([`stage`], [`arena`],
//! [`model`], [`fx`], [`hud`], [`debug`]).

// Windows: no console window beside the game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod air;
mod arena;
mod audio;
mod bridge;
mod cli;
mod cloth;
mod controls;
mod debug;
mod face;
mod film;
mod finisher;
mod flow;
mod fx;
mod game;
mod hud;
mod input;
mod loading;
mod logo;
mod mirror;
mod model;
mod optics;
mod pages;
mod quit;
mod rumble;
mod save;
mod school;
mod stage;
mod training;
mod upscale;
mod words;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

fn main() -> AppExit {
    let options = match cli::Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            let asked = message == cli::HELP || message == cli::VERSION;
            if asked {
                println!("{message}");
            } else {
                eprintln!("{message}");
            }
            return AppExit::from_code(u8::from(!asked) * 2);
        }
    };
    let assets = cli::asset_root();
    let place = save::Place::find();
    place.report_crashes();
    let save = save::Save::load(&place);
    let mut words = match words::Words::load(&assets) {
        Ok(words) => words,
        Err(message) => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };
    words.language = save.settings.language;
    let school = match school::School::load(&assets) {
        Ok(school) => school,
        Err(message) => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };
    let mut options = options;
    if !options.gore_given {
        options.gore = save.settings.gore;
    }
    let first = if options.direct {
        bridge::Match::start(&options, &assets)
    } else {
        bridge::Match::backdrop(&assets)
    };
    let fight = match first {
        Ok(fight) => fight,
        Err(message) => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };
    let looks = match model::Looks::load(&assets, &fight) {
        Ok(looks) => looks,
        Err(message) => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };
    // Films are the same every time they are made.
    let seed = match options.film {
        Some(_) => 1,
        None => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |time| time.as_secs()),
    };
    let mut flow = if options.direct {
        flow::Flow::direct(options.fighters.clone())
    } else {
        flow::Flow::new(seed)
    };
    flow.autoplay = options.autoplay;
    if let Some(mode) = options.mode {
        flow.mode = mode;
        let [a, b] = options.fighters.clone();
        flow.begin(a, b, &save);
    }

    let mut app = App::new();
    upscale::before_engine(&mut app);
    let exit = app
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Devilish".into(),
                        name: Some("devilish".into()),
                        resolution: WindowResolution::new(options.size.0, options.size.1),
                        // Window managers leave fixed windows at their size.
                        present_mode: if options.fps || options.film.is_some() {
                            PresentMode::AutoNoVsync
                        } else {
                            PresentMode::AutoVsync
                        },
                        resizable: options.screenshot_at.is_none()
                            && options.script.is_none()
                            && options.film.is_none()
                            && !options.fps,
                        ..default()
                    }),
                    close_when_requested: false,
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().into_owned(),
                    ..default()
                }),
        )
        .insert_resource(options)
        .insert_resource(fight)
        .insert_resource(looks)
        .insert_resource(flow)
        .insert_resource(save)
        .insert_resource(words)
        .insert_resource(school)
        .insert_resource(place)
        .insert_resource(bridge::AssetFolder(assets))
        .add_plugins((
            (input::plugin, rumble::plugin),
            bridge::plugin,
            stage::plugin,
            arena::plugin,
            (model::plugin, face::plugin),
            cloth::plugin,
            finisher::plugin,
            fx::plugin,
            (
                loading::plugin,
                logo::plugin,
                optics::plugin,
                upscale::plugin,
                air::plugin,
                mirror::plugin,
            ),
            audio::plugin,
            hud::plugin,
            debug::plugin,
            game::plugin,
            pages::plugin,
            (quit::plugin, film::plugin),
        ))
        .run();
    // Background threads still release the graphics device. The driver must not end before that.
    std::thread::sleep(std::time::Duration::from_millis(300));
    exit
}
