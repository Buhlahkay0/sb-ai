#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    /// The tile is None for spells that don't target anything, like Bladestorm
    Play { card: usize, tile: Option<(i32, i32)> },
    Cycle { card: usize },
    EndTurn,
}
