//! Input history: button buffering, taps and motions.

use crate::data::{Dir, Trigger};
use crate::input::{Button, InputFrame};

/// Remembered frames.
const HISTORY: usize = 48;
/// A button press stays valid this long, so slightly early inputs still come out.
pub const BUTTON_BUFFER: usize = 5;
/// Longest pause between two directions of a motion, and between the last one and the button.
const MOTION_GAP: usize = 14;
/// Longest pause between the two taps of a dash.
const DASH_GAP: usize = 12;

/// The last frames of one player's input, newest at `head`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InputBuffer {
    frames: [InputFrame; HISTORY],
    head: usize,
    /// Presses older than this many frames were already used.
    fresh: usize,
    /// Which of the last frames fell into the freeze of an impact, newest in the lowest bit.
    frozen: u64,
}

impl Default for InputBuffer {
    fn default() -> Self {
        Self {
            frames: [InputFrame::NONE; HISTORY],
            head: 0,
            fresh: HISTORY,
            frozen: 0,
        }
    }
}

const fn dir_bits(dir: Dir, facing: i32) -> u16 {
    match (dir, facing > 0) {
        (Dir::Up, _) => InputFrame::UP,
        (Dir::Down, _) => InputFrame::DOWN,
        (Dir::Forward, true) | (Dir::Back, false) => InputFrame::RIGHT,
        (Dir::Forward, false) | (Dir::Back, true) => InputFrame::LEFT,
    }
}

impl InputBuffer {
    /// Adds the input of a new frame. Presses do not grow old while an impact freezes the fight.
    pub fn push(&mut self, input: InputFrame, frozen: bool) {
        self.frozen = self.frozen << 1 | u64::from(frozen);
        self.head = (self.head + 1) % HISTORY;
        self.frames[self.head] = input.cleaned();
        self.fresh = (self.fresh + 1).min(HISTORY);
    }

    /// Marks all presses as used, so one press never starts two moves.
    pub fn consume(&mut self) {
        self.fresh = 0;
    }

    fn at(&self, age: usize) -> InputFrame {
        self.frames[(self.head + HISTORY - age) % HISTORY]
    }

    /// Current input.
    pub fn now(&self) -> InputFrame {
        self.at(0)
    }

    /// True if `dir` is held now.
    pub fn held(&self, dir: Dir, facing: i32) -> bool {
        self.now().has(dir_bits(dir, facing))
    }

    /// True if `bits` went down exactly `age` frames ago.
    fn pressed_at(&self, bits: u16, age: usize) -> bool {
        age + 1 < HISTORY && self.at(age).has(bits) && !self.at(age + 1).has(bits)
    }

    /// Age of an unused press of `button` within the buffer window.
    pub fn pressed(&self, button: Button) -> Option<usize> {
        let bits = InputFrame::NONE.with(1 << (4 + button as u16)).0;
        let newer = |age: usize| self.frozen & ((1 << age) - 1);
        (0..self.fresh)
            .take_while(|age| age - newer(*age).count_ones() as usize <= BUTTON_BUFFER)
            .find(|age| self.pressed_at(bits, *age))
    }

    /// True if the button of `trigger` was pressed recently with the right directions.
    pub fn matches(&self, trigger: &Trigger, facing: i32) -> bool {
        let Some(mut age) = self.pressed(trigger.button) else {
            return false;
        };
        if let Some(dir) = trigger.hold
            && !self.at(age).has(dir_bits(dir, facing))
        {
            return false;
        }
        // Walk back in time through the motion.
        for (index, dir) in trigger.motion.iter().enumerate().rev() {
            let bits = dir_bits(*dir, facing);
            let window = age..=age + MOTION_GAP;
            let Some(found) = window.clone().find(|a| self.pressed_at(bits, *a)) else {
                // Whoever was crouching before the command need not press Down again.
                return index == 0
                    && *dir == Dir::Down
                    && !self.now().has(bits)
                    && window.skip(1).any(|a| a < HISTORY && self.at(a).has(bits));
            };
            age = found;
        }
        true
    }

    /// True if `dir` was pressed right now.
    pub fn tapped(&self, dir: Dir, facing: i32) -> bool {
        self.pressed_at(dir_bits(dir, facing), 0)
    }

    /// True if `dir` was tapped twice, the second time right now.
    pub fn double_tap(&self, dir: Dir, facing: i32) -> bool {
        let bits = dir_bits(dir, facing);
        self.pressed_at(bits, 0)
            && (1..=DASH_GAP).any(|age| self.pressed_at(bits, age) && age < self.fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(inputs: &[u16]) -> InputBuffer {
        let mut buffer = InputBuffer::default();
        for bits in inputs {
            buffer.push(InputFrame(*bits), false);
        }
        buffer
    }

    fn fireball() -> Trigger {
        Trigger {
            motion: vec![Dir::Down, Dir::Forward],
            hold: None,
            button: Button::HP,
        }
    }

    const D: u16 = InputFrame::DOWN;
    const R: u16 = InputFrame::RIGHT;
    const L: u16 = InputFrame::LEFT;
    const HP: u16 = InputFrame::HP;

    #[test]
    fn button_bits_match_enum_order() {
        for button in Button::ALL {
            let bits = 1 << (4 + button as u16);
            assert!(InputFrame(bits).button(button));
            assert_eq!(feed(&[0, bits]).pressed(button), Some(0));
        }
    }

    #[test]
    fn motion_works_tapped_and_rolled() {
        assert!(feed(&[0, D, 0, R, 0, HP]).matches(&fireball(), 1));
        assert!(feed(&[0, D, D | R, R, R | HP]).matches(&fireball(), 1));
    }

    #[test]
    fn motion_is_relative_to_facing() {
        assert!(feed(&[0, D, L, L | HP]).matches(&fireball(), -1));
        assert!(!feed(&[0, D, L, L | HP]).matches(&fireball(), 1));
    }

    #[test]
    fn motion_order_and_speed_matter() {
        assert!(!feed(&[0, R, 0, D, 0, HP]).matches(&fireball(), 1));
        let mut slow = vec![0, D];
        slow.extend([0; 30]);
        slow.extend([R, R | HP]);
        assert!(!feed(&slow).matches(&fireball(), 1));
    }

    #[test]
    fn press_is_buffered_then_expires_and_is_used_once() {
        assert!(feed(&[0, HP, 0, 0, 0, 0]).pressed(Button::HP).is_some());
        assert!(
            feed(&[0, HP, 0, 0, 0, 0, 0, 0])
                .pressed(Button::HP)
                .is_none()
        );
        let mut buffer = feed(&[0, HP]);
        buffer.consume();
        assert!(buffer.pressed(Button::HP).is_none());
        buffer.push(InputFrame(HP), false);
        assert!(
            buffer.pressed(Button::HP).is_none(),
            "holding is not pressing"
        );
    }

    #[test]
    fn crouching_counts_as_the_first_down() {
        let mut inputs = vec![D; 40];
        inputs.extend([D | R, R, R | HP]);
        assert!(feed(&inputs).matches(&fireball(), 1));
        // Still crouching: that is a crouching punch.
        let mut inputs = vec![D; 40];
        inputs.extend([D | R, D | R | HP]);
        assert!(!feed(&inputs).matches(&fireball(), 1));
        // Down must have been held just before.
        let mut inputs = vec![D; 40];
        inputs.extend([0; 20]);
        inputs.extend([R, R | HP]);
        assert!(!feed(&inputs).matches(&fireball(), 1));
    }

    #[test]
    fn presses_wait_for_the_end_of_an_impact() {
        let mut buffer = feed(&[0, HP]);
        for _ in 0..16 {
            buffer.push(InputFrame::NONE, true);
        }
        assert!(buffer.pressed(Button::HP).is_some());
        for _ in 0..BUTTON_BUFFER {
            buffer.push(InputFrame::NONE, false);
        }
        assert!(buffer.pressed(Button::HP).is_some());
        buffer.push(InputFrame::NONE, false);
        assert!(buffer.pressed(Button::HP).is_none());
    }

    #[test]
    fn double_tap_dashes() {
        assert!(feed(&[0, R, 0, 0, R]).double_tap(Dir::Forward, 1));
        assert!(!feed(&[0, R, R, R, R]).double_tap(Dir::Forward, 1));
    }
}
