//! Axis-aligned boxes in millimetres.

use serde::{Deserialize, Serialize};

/// A box relative to a fighter's feet, facing right. Written as `(x, y, w, h)` in fighter files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LocalBox(
    /// Horizontal centre, positive is forward.
    pub i32,
    /// Bottom edge above the floor.
    pub i32,
    /// Width.
    pub i32,
    /// Height.
    pub i32,
);

impl LocalBox {
    /// Places the box in the arena. `facing` is 1 or -1.
    pub const fn at(self, x: i32, y: i32, facing: i32) -> Rect {
        let centre = x + self.0 * facing;
        Rect {
            left: centre - self.2 / 2,
            right: centre + self.2 / 2,
            bottom: y + self.1,
            top: y + self.1 + self.3,
        }
    }
}

/// A box in arena coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub struct Rect {
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
}

impl Rect {
    /// True if both boxes share some area. Touching edges do not count.
    pub const fn overlaps(&self, other: &Rect) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.bottom < other.top
            && other.bottom < self.top
    }

    /// Centre of the shared area, where a hit spark belongs.
    pub fn contact_point(&self, other: &Rect) -> (i32, i32) {
        (
            (self.left.max(other.left) + self.right.min(other.right)) / 2,
            (self.bottom.max(other.bottom) + self.top.min(other.top)) / 2,
        )
    }
}
