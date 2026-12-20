//! Small seeded random number generator (xorshift64*).

/// Deterministic random numbers. Part of the simulation state, so replays stay exact.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rng(u64);

impl Rng {
    /// Creates a generator. Any seed is valid.
    pub const fn new(seed: u64) -> Self {
        // Zero would stay zero forever.
        Self(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }

    /// Next raw value.
    pub const fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Value in `0..n`. `n` must not be zero.
    pub const fn below(&mut self, n: u32) -> u32 {
        ((self.next() >> 32) % n as u64) as u32
    }

    /// True in `percent` of cases.
    pub const fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }
}
