//! Devilish, a dark 1v1 fighting game.
//!
//! The rules live in the `devilish_sim` crate. This crate feeds it with input ([`input`]), runs it
//! at 60 steps per second ([`bridge`]) and shows the result ([`stage`], [`model`], [`hud`], [`debug`]).

mod bridge;
mod cli;
mod debug;
mod hud;
mod input;
mod model;
mod stage;

use bevy::prelude::*;
use bevy::window::WindowResolution;

fn main() -> AppExit {
    let options = match cli::Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return AppExit::from_code(u8::from(message != cli::HELP) * 2);
        }
    };
    let assets = cli::asset_root();
    let fight = match bridge::Match::start(&options, &assets) {
        Ok(fight) => fight,
        Err(message) => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };

    let looks = fight.sim.defs.each_ref();
    let looks = match looks.map(|def| model::Look::load(&assets, &def.id)) {
        [Ok(a), Ok(b)] => model::Looks([a, b]),
        [Err(message), _] | [_, Err(message)] => {
            eprintln!("devilish: {message}");
            return AppExit::error();
        }
    };

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Devilish".into(),
                        name: Some("devilish".into()),
                        resolution: WindowResolution::new(1600, 900),
                        ..default()
                    }),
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
        .add_plugins((
            input::plugin,
            bridge::plugin,
            stage::plugin,
            model::plugin,
            hud::plugin,
            debug::plugin,
        ))
        .run()
}
