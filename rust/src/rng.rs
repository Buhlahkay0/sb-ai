use std::collections::VecDeque;

use crate::effects::Tile;

/// Gives back random numbers that Python recorded, in order, so a replayed game gets the same luck.
#[derive(Clone)]
pub struct Rng {
    recorded: VecDeque<f64>,
}

impl Rng {
    pub fn from_recording(numbers: Vec<f64>) -> Rng {
        Rng { recorded: VecDeque::from(numbers) }
    }

    /// A number from 0 up to but not including 1
    pub fn random(&mut self) -> f64 {
        self.recorded.pop_front().expect("ran out of recorded random numbers")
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

    pub fn numbers_left(&self) -> usize {
        self.recorded.len()
    }
}
