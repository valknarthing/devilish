//! Keyboard and gamepads, translated to [`InputFrame`]s.
//!
//! Both players can always use their half of the keyboard. A gamepad joins the first free player
//! when any of its buttons is pressed and stays there until it is unplugged.

use bevy::input::InputSystems;
use bevy::input::gamepad::GamepadConnectionEvent;
use bevy::prelude::*;
use devilish_sim::InputFrame as I;

use crate::controls::{ACTIONS, BUTTONS, SPECIAL, Signs};
use crate::flow::Nav;
use crate::save::Save;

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
    /// What is printed on their buttons, if that is known.
    pub signs: [Option<Signs>; 2],
    /// Menu buttons pressed in this frame.
    pub nav: [Nav; 2],
    /// Escape was pressed: back in menus, pause in a fight.
    pub escape: bool,
    /// A gamepad in use was unplugged, or the window lost the focus.
    pub lost: bool,
    /// Key pressed in this frame, for the controls page.
    pub key: Option<KeyCode>,
    /// Gamepad button pressed in this frame by each player, as index of [`BUTTONS`].
    pub button: [Option<usize>; 2],
    /// Buttons that chose something in a menu and must be released before they count again.
    muted: [u16; 2],
    /// Any key or button at all was pressed in this frame.
    pub any: bool,
    /// Directions do not move the cursor until all of them were released.
    pub settle: bool,
    /// Held direction and the seconds until it repeats.
    repeat: [(u16, f32); 2],
}

impl Players {
    /// Input for the next step. Short presses are delivered once.
    pub fn take(&mut self) -> [I; 2] {
        let frames = [0, 1].map(|who| self.held[who].with(self.pressed[who].0));
        self.pressed = [I::NONE; 2];
        frames.map(|frame| I(frame.0 & I::MASK))
    }

    /// Who pressed the button for specials since the last step. To be called before [`Self::take`].
    pub fn specials(&self) -> [bool; 2] {
        self.pressed.map(|pressed| pressed.0 & SPECIAL != 0)
    }

    /// Ignores everything that is held right now until it is released.
    /// Directions and the guard choose nothing and go on: nobody drops their guard by pausing.
    pub fn mute(&mut self) {
        const KEPT: u16 = I::UP | I::DOWN | I::LEFT | I::RIGHT | I::BLOCK;
        self.muted = self.held.map(|held| held.0 & !KEPT);
        self.held = self.held.map(|held| I(held.0 & KEPT));
        self.pressed = [I::NONE; 2];
    }
}

const PAD_DIRECTIONS: [(GamepadButton, u16); 4] = [
    (GamepadButton::DPadUp, I::UP),
    (GamepadButton::DPadDown, I::DOWN),
    (GamepadButton::DPadLeft, I::LEFT),
    (GamepadButton::DPadRight, I::RIGHT),
];

/// Reads devices every rendered frame.
pub fn plugin(app: &mut App) {
    app.init_resource::<Players>().add_systems(
        PreUpdate,
        (disconnect, join, read).chain().after(InputSystems),
    );
}

/// Frees the player of an unplugged gamepad and pauses, so nobody loses a round to a dead battery.
fn disconnect(mut events: MessageReader<GamepadConnectionEvent>, mut players: ResMut<Players>) {
    for event in events.read().filter(|event| event.disconnected()) {
        for who in 0..2 {
            if players.pads[who] == Some(event.gamepad) {
                players.pads[who] = None;
                players.signs[who] = None;
                players.lost = true;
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
            players.signs[who] = Signs::of(pad.vendor_id());
            info!("gamepad joined as player {}", who + 1);
        }
    }
}

fn read(
    mut players: ResMut<Players>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    time: Res<Time<Real>>,
    save: Res<Save>,
) {
    let controls = &save.settings.controls;
    players.key = keys.get_just_pressed().next().copied();
    players.escape = keys.just_pressed(KeyCode::Escape);
    players.any = players.key.is_some_and(|key| key != KeyCode::F11)
        || pads
            .iter()
            .any(|pad| pad.get_just_pressed().next().is_some());
    // Bound to an action, the space bar does only that.
    let taken = controls.keys.as_flattened().contains(&KeyCode::Space);
    let mut directions = 0;
    for who in 0..2 {
        let (mut held, mut pressed) = (0, 0);
        for (key, (_, bits)) in controls.keys[who].into_iter().zip(ACTIONS) {
            held |= if keys.pressed(key) { bits } else { 0 };
            pressed |= if keys.just_pressed(key) { bits } else { 0 };
        }
        // Enter and the lower buttons of a gamepad work in menus whatever is bound.
        let mut ok = pressed & I::LK != 0
            || who == 0 && keys.just_pressed(KeyCode::Enter)
            || who == 0 && !taken && keys.just_pressed(KeyCode::Space);
        let mut back = pressed & I::HK != 0;
        let mut start = false;
        players.button[who] = None;
        if let Some(pad) = players.pads[who].and_then(|pad| pads.get(pad).ok()) {
            start = pad.just_pressed(GamepadButton::Start);
            held |= stick(pad.left_stick());
            ok |= pad.just_pressed(GamepadButton::South);
            back |= pad.just_pressed(GamepadButton::East);
            let bound = controls.pads[who].iter().zip(BUTTONS);
            let bound = bound.map(|(&action, (button, _))| (button, ACTIONS[action].1));
            for (button, bits) in bound.chain(PAD_DIRECTIONS) {
                held |= if pad.pressed(button) { bits } else { 0 };
                pressed |= if pad.just_pressed(button) { bits } else { 0 };
            }
            players.button[who] = BUTTONS
                .iter()
                .position(|(button, _)| pad.just_pressed(*button));
        }
        let (direction, mut step) = repeat(players.repeat[who], held & 15, time.delta_secs());
        players.repeat[who] = direction;
        directions |= held & 15;
        if players.settle {
            step = 0;
        }
        players.nav[who] = Nav {
            up: step & I::UP != 0,
            down: step & I::DOWN != 0,
            left: step & I::LEFT != 0,
            right: step & I::RIGHT != 0,
            ok,
            back,
            start,
        };
        players.muted[who] &= held;
        held &= !players.muted[who];
        pressed &= !players.muted[who];
        players.held[who] = I(held);
        players.pressed[who] = players.pressed[who].with(pressed);
    }
    players.settle &= directions != 0;
}

/// Directions that count in a menu now: at once when they change, then again and again.
fn repeat((last, left): (u16, f32), held: u16, seconds: f32) -> ((u16, f32), u16) {
    if held != last {
        // Only what is new: rolling from down to down-left is not another step down.
        ((held, 0.42), held & !last)
    } else if held != 0 && left <= seconds {
        ((held, 0.11), held)
    } else {
        ((held, left - seconds), 0)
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
    fn held_directions_repeat_after_a_pause() {
        let (mut state, mut steps) = ((0, 0.0), 0);
        for _ in 0..60 {
            let (next, step) = repeat(state, I::DOWN, 1.0 / 60.0);
            state = next;
            steps += i32::from(step == I::DOWN);
        }
        assert!((5..=7).contains(&steps), "{steps} steps in a second");
    }

    #[test]
    fn a_menu_mutes_kicks_but_not_the_guard() {
        let mut players = Players {
            held: [I(I::DOWN | I::BLOCK | I::LK), I::NONE],
            ..default()
        };
        players.mute();
        assert_eq!(players.take()[0], I(I::DOWN | I::BLOCK));
        assert_eq!(players.muted, [I::LK, 0]);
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
