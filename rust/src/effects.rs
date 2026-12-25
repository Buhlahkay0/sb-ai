//! The toolbox that card abilities are built from: finding tiles and targets, and changing units.
use crate::cards::{Card, CardType};
use crate::rng::Rng;
use crate::state::{COLS, GameState, ROWS, TILE_COUNT, Unit};

pub type Tile = (i32, i32);

/// What an ability can hit. Enemy and Any include structures.
#[derive(Clone, Copy)]
pub enum Kind {
    Enemy,
    EnemyUnit,
    FriendlyUnit,
    Unit,
    Any,
}

impl Kind {
    pub fn from_name(name: &str) -> Kind {
        match name {
            "enemy" => Kind::Enemy,
            "enemy_unit" => Kind::EnemyUnit,
            "friendly_unit" => Kind::FriendlyUnit,
            "unit" => Kind::Unit,
            "any" => Kind::Any,
            _ => panic!("unknown target kind: {name}"),
        }
    }
}

pub fn opponent(player: usize) -> usize {
    if player == 0 { 1 } else { 0 }
}

pub fn forward(player: usize) -> i32 {
    if player == 0 { -1 } else { 1 }
}

pub fn on_board(row: i32, col: i32) -> bool {
    row >= 0 && row < ROWS && col >= 0 && col < COLS
}

/// A fixed-size list, because this runs constantly and making a new Vec each time is slow
pub fn all_tiles() -> [Tile; TILE_COUNT] {
    let mut tiles = [(0, 0); TILE_COUNT];
    for row in 0..ROWS {
        for col in 0..COLS {
            tiles[(row * COLS + col) as usize] = (row, col);
        }
    }
    tiles
}

/// The 8 tiles around a tile, diagonals included
pub fn surrounding_tiles(row: i32, col: i32) -> Vec<Tile> {
    let mut tiles = Vec::new();
    for next_row in row - 1..=row + 1 {
        for next_col in col - 1..=col + 1 {
            if (next_row, next_col) != (row, col) && on_board(next_row, next_col) {
                tiles.push((next_row, next_col));
            }
        }
    }
    tiles
}

/// The 4 tiles above, below, left and right of a tile
pub fn bordering_tiles(row: i32, col: i32) -> Vec<Tile> {
    let mut tiles = Vec::new();
    for (next_row, next_col) in [(row - 1, col), (row + 1, col), (row, col - 1), (row, col + 1)] {
        if on_board(next_row, next_col) {
            tiles.push((next_row, next_col));
        }
    }
    tiles
}

fn matches(unit: Unit, cards: &[Card], player: usize, kind: Kind) -> bool {
    let friendly = unit.owner == player;
    let structure = cards[unit.card].card_type == CardType::Structure;
    match kind {
        Kind::Enemy => !friendly,
        Kind::EnemyUnit => !friendly && !structure,
        Kind::FriendlyUnit => friendly && !structure,
        Kind::Unit => !structure,
        Kind::Any => true,
    }
}

/// Which of these tiles hold something that matches kind.
/// Units at 0 strength are already dying, so they can't be targeted (or saved).
pub fn find_targets(state: &GameState, cards: &[Card], player: usize, kind: Kind, tiles: &[Tile]) -> Vec<Tile> {
    let mut found = Vec::new();
    for &(row, col) in tiles {
        if let Some(unit) = state.board.get(row, col) {
            if unit.strength > 0 && matches(unit, cards, player, kind) {
                found.push((row, col));
            }
        }
    }
    found
}

/// One random tile from the list, or None if the list is empty
pub fn pick_random(rng: &mut Rng, tiles: &[Tile]) -> Option<Tile> {
    if tiles.is_empty() {
        return None;
    }
    Some(tiles[rng.below(tiles.len())])
}

/// The tile a unit is on, or None if it has left the board
pub fn find_unit(state: &GameState, unit_id: u32) -> Option<Tile> {
    all_tiles().into_iter().find(|&(row, col)| state.board.has_unit(row, col, unit_id))
}

/// Put a new unit on the board and return its ID. This alone doesn't move it or use its on-play ability.
pub fn spawn_unit(state: &mut GameState, player: usize, card: usize, row: i32, col: i32, strength: i32) -> u32 {
    let unit_id = state.next_unit_id;
    state.next_unit_id += 1;
    let unit = Unit { owner: player, card, strength, unit_id, vitalized: false, disabled: false, extra_movement: 0 };
    state.board.place(row, col, unit);
    unit_id
}

/// Lower a unit's strength. The rules remove anything left at 0 once the ability finishes.
pub fn deal_damage(state: &mut GameState, row: i32, col: i32, amount: i32) {
    let unit = state.board.unit_mut(row, col);
    let damage = amount.min(unit.strength);
    unit.strength -= damage;
    if damage > 0 {
        state.damaged.push((unit.unit_id, damage));
    }
}

/// Damage a player's base. A base at 0 loses the game.
pub fn damage_base(state: &mut GameState, player: usize, amount: i32) {
    let base = &mut state.players[player];
    base.base_health = (base.base_health - amount).max(0);
    if base.base_health == 0 && state.winner.is_none() {
        state.winner = Some(opponent(player));
    }
}
