use crate::state::{COLS, GameState, ROWS, TILE_COUNT};

pub fn baseline(player: usize) -> i32 {
    if player == 0 { ROWS - 1 } else { 0 }
}

pub fn frontline(state: &GameState, player: usize) -> i32 {
    let mut front = frontline_from_board(state, player);
    // On your own turn, the front line doesn't fall back when your units die until the turn ends
    if player == state.current_player {
        if let Some(mark) = state.frontline_mark {
            front = further_row(player, front, mark);
        }
    }
    front
}

fn frontline_from_board(state: &GameState, player: usize) -> i32 {
    let mut front = baseline(player);
    for row in 0..ROWS {
        for col in 0..COLS {
            if let Some(unit) = state.board.get(row, col) {
                if unit.owner == player {
                    front = further_row(player, front, row);
                }
            }
        }
    }

    // Units can't be placed on the enemy's back row
    if player == 0 { front.max(1) } else { front.min(ROWS - 2) }
}

/// Of two rows, the one further toward the enemy base
fn further_row(player: usize, first: i32, second: i32) -> i32 {
    if player == 0 { first.min(second) } else { first.max(second) }
}

pub fn placement_tiles(state: &GameState, player: usize) -> Vec<(i32, i32)> {
    let front = frontline(state, player);
    let back = baseline(player);
    let mut tiles = Vec::with_capacity(TILE_COUNT);
    for row in front.min(back)..=front.max(back) {
        for col in 0..COLS {
            if state.board.get(row, col).is_none() {
                tiles.push((row, col));
            }
        }
    }
    tiles
}
