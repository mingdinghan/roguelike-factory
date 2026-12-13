//! A small PCG32 generator implemented here on purpose.
//!
//! External RNG crates may change their algorithms between versions, which would silently
//! invalidate every golden replay. This one is ours, and a test pins its output.

use bevy_ecs::prelude::Resource;

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

#[derive(Clone, Debug, PartialEq, Eq, Resource)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    /// Create a generator from a seed. Same seed, same sequence, on every platform.
    pub fn seeded(seed: u64) -> Self {
        Self::with_stream(seed, 54)
    }

    fn with_stream(seed: u64, stream: u64) -> Self {
        let mut rng = Rng {
            state: 0,
            inc: (stream << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Uniform integer in `[lo, hi)`. Returns `lo` if the range is empty.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (i64::from(hi) - i64::from(lo)) as u32;
        // Rejection sampling avoids modulo bias.
        let threshold = span.wrapping_neg() % span;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return lo + (r % span) as i32;
            }
        }
    }

    /// True with probability `num / den`.
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        if den == 0 {
            return false;
        }
        self.range(0, den as i32) < num as i32
    }

    /// Derive an independent generator, for example one per subsystem.
    /// The parent advances, so forks are themselves reproducible.
    pub fn fork(&mut self) -> Rng {
        let seed = (u64::from(self.next_u32()) << 32) | u64::from(self.next_u32());
        let stream = u64::from(self.next_u32());
        Rng::with_stream(seed, stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::seeded(42);
        let mut b = Rng::seeded(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = Rng::seeded(1);
        let mut b = Rng::seeded(2);
        let same = (0..32).filter(|_| a.next_u32() == b.next_u32()).count();
        assert!(same < 4);
    }

    #[test]
    fn range_stays_in_bounds() {
        let mut rng = Rng::seeded(7);
        for _ in 0..10_000 {
            let v = rng.range(-3, 9);
            assert!((-3..9).contains(&v));
        }
        assert_eq!(rng.range(5, 5), 5);
    }

    #[test]
    fn fork_is_reproducible() {
        let mut a = Rng::seeded(9);
        let mut b = Rng::seeded(9);
        let mut fa = a.fork();
        let mut fb = b.fork();
        assert_eq!(fa.next_u32(), fb.next_u32());
    }

    /// Pins the algorithm. If this fails, every golden replay is invalid too.
    #[test]
    fn output_is_pinned() {
        let mut rng = Rng::seeded(42);
        let got: Vec<u32> = (0..4).map(|_| rng.next_u32()).collect();
        assert_eq!(got, PINNED);
    }

    // Recorded from this implementation (seed 42) as a regression pin, not checked against an external PCG32 reference.
    const PINNED: [u32; 4] = [2707161783, 2068313097, 3122475824, 2211639955];
}
