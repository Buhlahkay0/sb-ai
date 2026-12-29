use crate::state::COLS;

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    /// The tile is None for spells that don't target anything, like Bladestorm
    Play { card: usize, tile: Option<(i32, i32)> },
    Cycle { card: usize },
    EndTurn,
}

impl Action {
    /// A different number for every action, because one number is faster to compare than a whole action
    pub fn number(self) -> u32 {
        match self {
            Action::EndTurn => 0,
            Action::Cycle { card } => 32 * (card as u32 + 1),
            Action::Play { card, tile: None } => 32 * (card as u32 + 1) + 1,
            Action::Play { card, tile: Some((row, col)) } => 32 * (card as u32 + 1) + 2 + (row * COLS + col) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ROWS;

    #[test]
    fn every_action_has_its_own_number() {
        let mut numbers = vec![Action::EndTurn.number()];
        for card in 0..300 {
            numbers.push(Action::Cycle { card }.number());
            numbers.push(Action::Play { card, tile: None }.number());
            for row in 0..ROWS {
                for col in 0..COLS {
                    numbers.push(Action::Play { card, tile: Some((row, col)) }.number());
                }
            }
        }
        let count = numbers.len();
        numbers.sort();
        numbers.dedup();
        assert_eq!(numbers.len(), count);
    }
}
