//! Gamepads shake when it hurts.

use std::time::Duration;

use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use devilish_sim::Event;

use crate::bridge::FightEvent;
use crate::flow::{Flow, Mode};
use crate::input::Players;
use crate::save::Save;

/// Lets gamepads rumble.
pub fn plugin(app: &mut App) {
    app.add_systems(Update, shake);
}

/// What both players feel: strong motor, weak motor, milliseconds.
fn feel(event: &Event) -> [Option<(f32, f32, u64)>; 2] {
    let mut felt = [None; 2];
    match *event {
        Event::Hit {
            attacker, heavy, ..
        } => {
            felt[1 - attacker] = Some(if heavy {
                (0.9, 0.6, 220)
            } else {
                (0.35, 0.4, 110)
            });
            felt[attacker] = Some(if heavy {
                (0.25, 0.4, 90)
            } else {
                (0.0, 0.25, 50)
            });
        }
        Event::Crash { who } => felt[who] = Some((0.7, 0.2, 180)),
        Event::Breaker { .. } => felt = [Some((0.5, 0.8, 200)); 2],
        Event::DamnationBeat { .. } => felt = [Some((0.8, 0.5, 260)); 2],
        Event::Rise { .. } => felt = [Some((1.0, 1.0, 700)); 2],
        _ => {}
    }
    felt
}

fn shake(
    mut events: MessageReader<FightEvent>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
    players: Res<Players>,
    save: Res<Save>,
    flow: Res<Flow>,
) {
    for FightEvent(event) in events.read() {
        if !save.settings.rumble || flow.mode == Mode::Demo {
            continue;
        }
        for (pad, felt) in players.pads.iter().zip(feel(event)) {
            let (Some(gamepad), Some((strong, weak, time))) = (*pad, felt) else {
                continue;
            };
            requests.write(GamepadRumbleRequest::Add {
                duration: Duration::from_millis(time),
                intensity: GamepadRumbleIntensity {
                    strong_motor: strong,
                    weak_motor: weak,
                },
                gamepad,
            });
        }
    }
}
