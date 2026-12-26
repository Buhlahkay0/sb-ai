/// SplitMix64, a well-known random number generator. It counts up by a fixed amount and scrambles the bits.
/// The same seed always gives the same numbers. The tests have a Python copy, so both engines can get the same luck.
#[derive(Clone)]
pub struct Rng {
    pub counter: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { counter: seed }
    }

    /// A number from 0 up to but not including 1
    pub fn random(&mut self) -> f64 {
        self.counter = self.counter.wrapping_add(0x9E3779B97F4A7C15);
        let mut bits = self.counter;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D049BB133111EB);
        bits ^= bits >> 31;

        // A decimal has room for 53 bits, so keep the top 53 and divide by 2^53
        (bits >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A whole number from 0 up to but not including count
    pub fn below(&mut self, count: usize) -> usize {
        (self.random() * count as f64) as usize
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }

    /// Pick this many different items, or all of them if there aren't enough
    pub fn sample<T: Copy>(&mut self, items: &[T], count: usize) -> Vec<T> {
        let mut left = items.to_vec();
        if count >= left.len() {
            return left;
        }
        let mut picked = Vec::new();
        for _ in 0..count {
            let position = self.below(left.len());
            picked.push(left.remove(position));
        }
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_splitmix64_numbers() {
        let mut rng = Rng::new(1234567);
        for expected in [6457827717110365317u64, 3203168211198807973, 9817491932198370423] {
            assert_eq!(rng.random(), (expected >> 11) as f64 / (1u64 << 53) as f64);
        }
    }
}
