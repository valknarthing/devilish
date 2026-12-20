//! Stable state hashing. The standard library's default hasher may change between releases, this
//! one does not.

use std::hash::{Hash, Hasher};

/// FNV-1a, 64 bit.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

/// Hashes `value`. Equal on all 64-bit little-endian platforms.
pub fn stable_hash(value: &impl Hash) -> u64 {
    let mut hasher = Fnv(0xCBF2_9CE4_8422_2325);
    value.hash(&mut hasher);
    hasher.finish()
}
