//! One frame of player input.

use serde::{Deserialize, Serialize};

/// An attack or action button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Button {
    /// Light punch.
    LP,
    /// Heavy punch.
    HP,
    /// Light kick.
    LK,
    /// Heavy kick.
    HK,
    /// Block. Also enhances specials and triggers the breaker.
    Block,
    /// Throw.
    Throw,
}

impl Button {
    /// All buttons, in display order.
    pub const ALL: [Button; 6] = [
        Button::LP,
        Button::HP,
        Button::LK,
        Button::HK,
        Button::Block,
        Button::Throw,
    ];

    pub(crate) const fn bit(self) -> u16 {
        match self {
            Button::LP => InputFrame::LP,
            Button::HP => InputFrame::HP,
            Button::LK => InputFrame::LK,
            Button::HK => InputFrame::HK,
            Button::Block => InputFrame::BLOCK,
            Button::Throw => InputFrame::THROW,
        }
    }
}

/// Everything one player holds down during one frame, as a bit set.
///
/// Directions are absolute (left and right on screen). The command parser turns them into
/// forward and back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InputFrame(pub u16);

#[allow(missing_docs)]
impl InputFrame {
    pub const NONE: Self = Self(0);
    pub const UP: u16 = 1;
    pub const DOWN: u16 = 1 << 1;
    pub const LEFT: u16 = 1 << 2;
    pub const RIGHT: u16 = 1 << 3;
    pub const LP: u16 = 1 << 4;
    pub const HP: u16 = 1 << 5;
    pub const LK: u16 = 1 << 6;
    pub const HK: u16 = 1 << 7;
    pub const BLOCK: u16 = 1 << 8;
    pub const THROW: u16 = 1 << 9;
    /// Every bit that has a meaning.
    pub const MASK: u16 = (1 << 10) - 1;
}

impl InputFrame {
    /// True if all `bits` are held.
    pub const fn has(self, bits: u16) -> bool {
        self.0 & bits == bits
    }

    /// True if `button` is held.
    pub const fn button(self, button: Button) -> bool {
        self.has(button.bit())
    }

    /// Adds `bits`.
    pub const fn with(self, bits: u16) -> Self {
        Self(self.0 | bits)
    }

    /// Opposite directions held together cancel out, so no device has an advantage.
    pub const fn cleaned(self) -> Self {
        let mut bits = self.0 & Self::MASK;
        if bits & (Self::LEFT | Self::RIGHT) == Self::LEFT | Self::RIGHT {
            bits &= !(Self::LEFT | Self::RIGHT);
        }
        if bits & (Self::UP | Self::DOWN) == Self::UP | Self::DOWN {
            bits &= !(Self::UP | Self::DOWN);
        }
        Self(bits)
    }

    /// Swaps left and right.
    pub const fn mirrored(self) -> Self {
        let mut bits = self.0 & !(Self::LEFT | Self::RIGHT);
        if self.0 & Self::LEFT != 0 {
            bits |= Self::RIGHT;
        }
        if self.0 & Self::RIGHT != 0 {
            bits |= Self::LEFT;
        }
        Self(bits)
    }

    /// Horizontal direction: -1 left, 0 none, 1 right.
    pub const fn x(self) -> i32 {
        self.has(Self::RIGHT) as i32 - self.has(Self::LEFT) as i32
    }
}
