#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Play { card: usize, row: i32, col: i32 },
    EndTurn,
}
