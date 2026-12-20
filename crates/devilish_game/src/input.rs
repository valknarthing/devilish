//! Keyboard and gamepads, translated to [`InputFrame`]s.
//!
//! Both players can always use their half of the keyboard. A gamepad joins the first free player
//! when any of its buttons is pressed and stays there until it is unplugged.

use bevy::input::InputSystems;
use bevy::input::gamepad::GamepadConnectionEvent;
use bevy::prelude::*;
use devilish_sim::InputFrame as I;

use crate::bridge::Pause;

/// Stick deflection that counts as a direction.
const DEAD_ZONE: f32 = 0.45;

/// What both players hold, and what they pressed since the last simulation step.
#[derive(Resource, Default)]
pub struct Players {
    held: [I; 2],
    /// Catches presses shorter than one step.
    pressed: [I; 2],
    /// Assigned gamepads.
    pub pads: [Option<Entity>; 2],
}

impl Players {
    /// Input for the next step. Short presses are delivered once.
    pub fn take(&mut self) -> [I; 2] {
        let frames = [0, 1].map(|who| self.held[who].with(self.pressed[who].0));
        self.pressed = [I::NONE; 2];
        frames
    }
}

type Keys = [(KeyCode, u16); 10];

const KEYS: [Keys; 2] = [
    [
        (KeyCode::KeyW, I::UP),
        (KeyCode::KeyS, I::DOWN),
        (KeyCode::KeyA, I::LEFT),
        (KeyCode::KeyD, I::RIGHT),
        (KeyCode::KeyU, I::LP),
        (KeyCode::KeyI, I::HP),
        (KeyCode::KeyJ, I::LK),
        (KeyCode::KeyK, I::HK),
        (KeyCode::KeyL, I::BLOCK),
        (KeyCode::KeyO, I::THROW),
    ],
    [
        (KeyCode::ArrowUp, I::UP),
        (KeyCode::ArrowDown, I::DOWN),
        (KeyCode::ArrowLeft, I::LEFT),
        (KeyCode::ArrowRight, I::RIGHT),
        (KeyCode::Numpad4, I::LP),
        (KeyCode::Numpad5, I::HP),
        (KeyCode::Numpad1, I::LK),
        (KeyCode::Numpad2, I::HK),
        (KeyCode::Numpad3, I::BLOCK),
        (KeyCode::Numpad6, I::THROW),
    ],
];

const PAD: [(GamepadButton, u16); 12] = [
    (GamepadButton::DPadUp, I::UP),
    (GamepadButton::DPadDown, I::DOWN),
    (GamepadButton::DPadLeft, I::LEFT),
    (GamepadButton::DPadRight, I::RIGHT),
    (GamepadButton::West, I::LP),
    (GamepadButton::North, I::HP),
    (GamepadButton::South, I::LK),
    (GamepadButton::East, I::HK),
    (GamepadButton::RightTrigger, I::BLOCK),
    (GamepadButton::RightTrigger2, I::BLOCK),
    (GamepadButton::LeftTrigger, I::THROW),
    (GamepadButton::LeftTrigger2, I::THROW),
];

/// Reads devices every rendered frame.
pub fn plugin(app: &mut App) {
    app.init_resource::<Players>().add_systems(
        PreUpdate,
        (disconnect, join, read).chain().after(InputSystems),
    );
}

/// Frees the player of an unplugged gamepad and pauses, so nobody loses a round to a dead battery.
fn disconnect(
    mut events: MessageReader<GamepadConnectionEvent>,
    mut players: ResMut<Players>,
    mut pause: ResMut<Pause>,
) {
    for event in events.read().filter(|event| event.disconnected()) {
        for pad in &mut players.pads {
            if *pad == Some(event.gamepad) {
                *pad = None;
                pause.0 = true;
            }
        }
    }
}

fn join(mut players: ResMut<Players>, pads: Query<(Entity, &Gamepad)>) {
    for (entity, pad) in &pads {
        if players.pads.contains(&Some(entity)) || pad.get_just_pressed().next().is_none() {
            continue;
        }
        if let Some(who) = players.pads.iter().position(Option::is_none) {
            players.pads[who] = Some(entity);
            info!("gamepad joined as player {}", who + 1);
        }
    }
}

fn read(mut players: ResMut<Players>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>) {
    for who in 0..2 {
        let (mut held, mut pressed) = (0, 0);
        for (key, bits) in KEYS[who] {
            held |= if keys.pressed(key) { bits } else { 0 };
            pressed |= if keys.just_pressed(key) { bits } else { 0 };
        }
        if let Some(pad) = players.pads[who].and_then(|pad| pads.get(pad).ok()) {
            held |= stick(pad.left_stick());
            for (button, bits) in PAD {
                held |= if pad.pressed(button) { bits } else { 0 };
                pressed |= if pad.just_pressed(button) { bits } else { 0 };
            }
        }
        players.held[who] = I(held);
        players.pressed[who] = players.pressed[who].with(pressed);
    }
}

/// Converts a stick position to directions.
fn stick(value: Vec2) -> u16 {
    let mut bits = 0;
    for (active, bit) in [
        (value.y > DEAD_ZONE, I::UP),
        (value.y < -DEAD_ZONE, I::DOWN),
        (value.x < -DEAD_ZONE, I::LEFT),
        (value.x > DEAD_ZONE, I::RIGHT),
    ] {
        if active {
            bits |= bit;
        }
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_has_a_dead_zone_and_diagonals() {
        assert_eq!(stick(Vec2::new(0.2, -0.3)), 0);
        assert_eq!(stick(Vec2::new(0.7, -0.7)), I::RIGHT | I::DOWN);
    }

    #[test]
    fn short_presses_survive_until_the_next_step_once() {
        let mut players = Players {
            pressed: [I(I::LP), I::NONE],
            ..default()
        };
        assert_eq!(players.take()[0], I(I::LP));
        assert_eq!(players.take()[0], I::NONE);
    }
}
