//! Tiny deterministic hashing and RNG helpers.
//!
//! Hand-rolled so a seed produces the same world forever, independent of
//! dependency upgrades.

/// SplitMix64 step: a fast, well-mixed 64-bit hash.
pub fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Hash a lattice point and seed to a float in `[0, 1)`.
pub fn hash2(x: i64, y: i64, seed: u64) -> f64 {
    let h = mix64(seed ^ mix64((x as u64) ^ mix64(y as u64).rotate_left(17)));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_in_range() {
        for i in -50..50 {
            let a = hash2(i, i * 3, 42);
            assert_eq!(a, hash2(i, i * 3, 42));
            assert!((0.0..1.0).contains(&a));
        }
        assert_ne!(hash2(1, 2, 1), hash2(1, 2, 2));
    }
}
