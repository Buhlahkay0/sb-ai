pub fn opponent(player: usize) -> usize {
    if player == 0 { 1 } else { 0 }
}

pub fn forward(player: usize) -> i32 {
    if player == 0 { -1 } else { 1 }
}
