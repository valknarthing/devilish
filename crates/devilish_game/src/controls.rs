//! Which key and which gamepad button does what. Players can change all of it.

use bevy::prelude::*;
use devilish_sim::InputFrame as I;
use serde::{Deserialize, Serialize};

/// Performs a special move without its command. Not part of the simulation: the game types the
/// command instead of the player, so replays stay valid.
pub const SPECIAL: u16 = 1 << 10;

/// Everything that can be bound, with the name on the controls page.
pub const ACTIONS: [(&str, u16); 11] = [
    ("Up", I::UP),
    ("Down", I::DOWN),
    ("Left", I::LEFT),
    ("Right", I::RIGHT),
    ("Light punch", I::LP),
    ("Heavy punch", I::HP),
    ("Light kick", I::LK),
    ("Heavy kick", I::HK),
    ("Block", I::BLOCK),
    ("Throw", I::THROW),
    ("Special", SPECIAL),
];
/// Directions come first. On gamepads they are fixed.
pub const DIRECTIONS: usize = 4;

/// Gamepad buttons that can be bound: names for Xbox and PlayStation.
pub const BUTTONS: [(GamepadButton, &str); 8] = [
    (GamepadButton::South, "A / Cross"),
    (GamepadButton::East, "B / Circle"),
    (GamepadButton::West, "X / Square"),
    (GamepadButton::North, "Y / Triangle"),
    (GamepadButton::RightTrigger, "RB / R1"),
    (GamepadButton::RightTrigger2, "RT / R2"),
    (GamepadButton::LeftTrigger, "LB / L1"),
    (GamepadButton::LeftTrigger2, "LT / L2"),
];

/// Bindings of both players.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Controls {
    /// One key for every entry of [`ACTIONS`].
    pub keys: [[KeyCode; ACTIONS.len()]; 2],
    /// The action of every entry of [`BUTTONS`].
    pub pads: [[usize; BUTTONS.len()]; 2],
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            keys: [
                [
                    KeyCode::KeyW,
                    KeyCode::KeyS,
                    KeyCode::KeyA,
                    KeyCode::KeyD,
                    KeyCode::KeyU,
                    KeyCode::KeyI,
                    KeyCode::KeyJ,
                    KeyCode::KeyK,
                    KeyCode::KeyL,
                    KeyCode::KeyO,
                    KeyCode::KeyP,
                ],
                [
                    KeyCode::ArrowUp,
                    KeyCode::ArrowDown,
                    KeyCode::ArrowLeft,
                    KeyCode::ArrowRight,
                    KeyCode::Numpad4,
                    KeyCode::Numpad5,
                    KeyCode::Numpad1,
                    KeyCode::Numpad2,
                    KeyCode::Numpad3,
                    KeyCode::Numpad6,
                    KeyCode::Numpad0,
                ],
            ],
            pads: [[6, 7, 4, 5, 8, 8, 9, 10]; 2],
        }
    }
}

impl Controls {
    /// Gives a key to an action. Whoever had that key gets the old one, so nothing is ever unbound.
    /// Returns false for keys with a fixed meaning.
    pub fn bind_key(&mut self, who: usize, action: usize, key: KeyCode) -> bool {
        if reserved(key) {
            return false;
        }
        let old = std::mem::replace(&mut self.keys[who][action], key);
        for (player, keys) in self.keys.iter_mut().enumerate() {
            for (index, other) in keys.iter_mut().enumerate() {
                if *other == key && (player, index) != (who, action) {
                    *other = old;
                }
            }
        }
        true
    }

    /// Gives a gamepad button to an action. An action that loses its last button gets one back.
    pub fn bind_button(&mut self, who: usize, action: usize, button: usize) -> bool {
        if action < DIRECTIONS {
            return false;
        }
        let pad = &mut self.pads[who];
        let first = pad.iter().position(|&other| other == action);
        let loser = std::mem::replace(&mut pad[button], action);
        if loser != action
            && !pad.contains(&loser)
            && let Some(first) = first
        {
            pad[first] = loser;
        }
        true
    }

    /// Repairs what a hand-edited file can break.
    fn valid(&self) -> bool {
        let all: Vec<_> = self.keys.iter().flatten().collect();
        let unique = (1..all.len()).all(|i| !all[..i].contains(&all[i]));
        let free = !all.iter().any(|key| reserved(**key));
        let complete = self
            .pads
            .iter()
            .all(|pad| (DIRECTIONS..ACTIONS.len()).all(|action| pad.contains(&action)));
        let known = self
            .pads
            .iter()
            .flatten()
            .all(|action| (DIRECTIONS..ACTIONS.len()).contains(action));
        unique && free && complete && known
    }

    /// For serde: unusable bindings must not cost the whole save.
    pub fn lenient<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(source)?;
        let read: Option<Self> = serde_json::from_value(value).ok();
        Ok(read.filter(Self::valid).unwrap_or_default())
    }

    /// Buttons of an action, for the controls page.
    pub fn buttons(&self, who: usize, action: usize) -> String {
        if action < DIRECTIONS {
            return "D-pad, stick".into();
        }
        let names = self.pads[who].iter().zip(BUTTONS);
        let names = names.filter(|(bound, _)| **bound == action);
        names
            .map(|(_, (_, name))| name)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Keys that always do the same.
fn reserved(key: KeyCode) -> bool {
    let name = format!("{key:?}");
    let function = name
        .strip_prefix('F')
        .is_some_and(|number| number.parse::<u8>().is_ok());
    function
        || matches!(
            key,
            KeyCode::Escape | KeyCode::Enter | KeyCode::Unidentified(_)
        )
}

/// What is printed on a key of an English keyboard.
pub fn key_name(key: KeyCode) -> String {
    let name = format!("{key:?}");
    for (start, text) in [("Key", ""), ("Digit", ""), ("Numpad", "Num ")] {
        if let Some(rest) = name.strip_prefix(start) {
            return format!("{text}{rest}");
        }
    }
    if let Some(way) = name.strip_prefix("Arrow") {
        return format!("{way} arrow");
    }
    // ShiftLeft becomes Shift left.
    let mut text = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !text.is_empty() {
            text.push(' ');
            text.extend(letter.to_lowercase());
        } else {
            text.push(letter);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(Controls::default().valid());
    }

    #[test]
    fn a_taken_key_is_exchanged() {
        let mut controls = Controls::default();
        // Player one takes a key of player two.
        assert!(controls.bind_key(0, 4, KeyCode::ArrowUp));
        assert_eq!(controls.keys[0][4], KeyCode::ArrowUp);
        assert_eq!(controls.keys[1][0], KeyCode::KeyU);
        assert!(!controls.bind_key(0, 4, KeyCode::Escape));
        assert!(!controls.bind_key(0, 4, KeyCode::F5));
        assert!(controls.bind_key(0, 4, KeyCode::KeyF));
        assert!(controls.valid());
    }

    #[test]
    fn every_action_keeps_a_button() {
        let mut controls = Controls::default();
        for action in 0..ACTIONS.len() {
            for button in 0..BUTTONS.len() {
                assert_eq!(
                    controls.bind_button(1, action, button),
                    action >= DIRECTIONS
                );
                assert!(controls.valid(), "{action} on {button}");
                assert!(action < DIRECTIONS || controls.pads[1][button] == action);
            }
        }
        assert_eq!(controls.pads[0], Controls::default().pads[0]);
    }

    #[test]
    fn keys_have_readable_names() {
        let names = [KeyCode::KeyQ, KeyCode::Numpad7, KeyCode::ShiftLeft].map(key_name);
        assert_eq!(names, ["Q", "Num 7", "Shift left"]);
    }
}
