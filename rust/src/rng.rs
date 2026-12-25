use std::collections::VecDeque;

use crate::effects::Tile;

/// Where the engine's random numbers come from
#[derive(Clone)]
pub enum Rng {
    /// Makes its own numbers. The same seed always gives the same numbers.
    Seeded(u64),
    /// Gives back numbers that Python recorded, in order, so a replayed game gets the same luck
    Recorded(VecDeque<f64>),
}

impl Rng {
    pub fn from_recording(numbers: Vec<f64>) -> Rng {
        Rng::Recorded(VecDeque::from(numbers))
    }

    /// A number from 0 up to but not including 1
    pub fn random(&mut self) -> f64 {
        match self {
            Rng::Seeded(state) => next_number(state),
            Rng::Recorded(numbers) => numbers.pop_front().expect("ran out of recorded random numbers"),
        }
    }

    /// A whole number from 0 up to but not including count
    pub fn below(&mut self, count: usize) -> usize {
        (self.random() * count as f64) as usize
    }

    pub fn shuffle(&mut self, items: &mut [usize]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }

    /// Pick this many different tiles
    pub fn sample(&mut self, tiles: &[Tile], count: usize) -> Vec<Tile> {
        let mut left = tiles.to_vec();
        let mut picked = Vec::new();
        for _ in 0..count {
            let position = self.below(left.len());
            picked.push(left.remove(position));
        }
        picked
    }

    pub fn recorded_numbers_left(&self) -> usize {
        match self {
            Rng::Seeded(_) => 0,
            Rng::Recorded(numbers) => numbers.len(),
        }
    }
}

/// SplitMix64, a well-known random number generator. It counts up by a fixed amount and scrambles the bits.
fn next_number(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut bits = *state;
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D049BB133111EB);
    bits ^= bits >> 31;

    // A decimal has room for 53 bits, so keep the top 53 and divide by 2^53
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_splitmix64_numbers() {
        let mut state = 1234567;
        for expected in [6457827717110365317u64, 3203168211198807973, 9817491932198370423] {
            let number = next_number(&mut state);
            assert_eq!(number, (expected >> 11) as f64 / (1u64 << 53) as f64);
        }
    }
}
