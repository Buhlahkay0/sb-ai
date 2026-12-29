//! The toolbox that card abilities are built from: finding tiles and targets, and changing units.
use crate::cards::{Card, CardType, UnitType};
use crate::events::EventKind;
use crate::rng::Rng;
use crate::state::{COLS, GameState, ROWS, TILE_COUNT, Unit};

pub type Tile = (i32, i32);

/// What an ability can hit. Enemy, Friendly and Any include structures.
/// A card that says "enemy" means the enemy base too, but the base isn't on a tile, so abilities check it themselves.
#[derive(Clone, Copy)]
pub enum Kind {
    Enemy,
    EnemyUnit,
    EnemyStructure,
    Friendly,
    FriendlyUnit,
    FriendlyStructure,
    Unit,
    Structure,
    PoisonedUnit,
    FrozenUnit,
    Any,
}

impl Kind {
    pub fn from_name(name: &str) -> Kind {
        match name {
            "enemy" => Kind::Enemy,
            "enemy_unit" => Kind::EnemyUnit,
            "friendly" => Kind::Friendly,
            "friendly_unit" => Kind::FriendlyUnit,
            "unit" => Kind::Unit,
            "poisoned_unit" => Kind::PoisonedUnit,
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

pub fn tiles_in_row(row: i32) -> Vec<Tile> {
    (0..COLS).map(|col| (row, col)).collect()
}

/// Every tile that surrounds at least one of these, listed once each
pub fn tiles_around_any(centers: &[Tile]) -> Vec<Tile> {
    let mut tiles = all_tiles().to_vec();
    tiles.retain(|tile| centers.iter().any(|&(row, col)| surrounding_tiles(row, col).contains(tile)));
    tiles
}

/// Every tile in the column ahead, from this player's point of view, nearest first
pub fn tiles_in_front(player: usize, row: i32, col: i32) -> Vec<Tile> {
    tiles_in_column(row, col, forward(player))
}

/// Every tile in the column back towards this player's base, nearest first
pub fn tiles_behind(player: usize, row: i32, col: i32) -> Vec<Tile> {
    tiles_in_column(row, col, -forward(player))
}

fn tiles_in_column(row: i32, col: i32, step: i32) -> Vec<Tile> {
    let mut tiles = Vec::new();
    let mut next_row = row + step;
    while on_board(next_row, col) {
        tiles.push((next_row, col));
        next_row += step;
    }
    tiles
}

pub fn is_empty(state: &GameState, row: i32, col: i32) -> bool {
    state.board.get(row, col).is_none()
}

/// Whether the unit on this tile is a Dragon, a Hero and so on
pub fn has_type(state: &GameState, cards: &[Card], row: i32, col: i32, unit_type: UnitType) -> bool {
    let unit = state.board.get(row, col).unwrap();
    cards[unit.card].unit_types.contains(&unit_type)
}

/// A unit's first type, like Dragon for a Dragon Hero
pub fn main_type(state: &GameState, cards: &[Card], row: i32, col: i32) -> Option<UnitType> {
    let unit = state.board.get(row, col).unwrap();
    cards[unit.card].unit_types.first().copied()
}

pub fn is_temple(state: &GameState, cards: &[Card], row: i32, col: i32) -> bool {
    cards[state.board.get(row, col).unwrap().card].temple
}

/// Each type these units have, listed once
pub fn unique_types(state: &GameState, cards: &[Card], units: &[Tile]) -> Vec<UnitType> {
    let mut types = Vec::new();
    for &(row, col) in units {
        for &unit_type in &cards[state.board.get(row, col).unwrap().card].unit_types {
            if !types.contains(&unit_type) {
                types.push(unit_type);
            }
        }
    }
    types
}

/// The same, but without Hero, Elder and Ancient
pub fn primary_types(state: &GameState, cards: &[Card], units: &[Tile]) -> Vec<UnitType> {
    let mut types = unique_types(state, cards, units);
    types.retain(|unit_type| unit_type.is_primary());
    types
}

pub fn strength_at(state: &GameState, row: i32, col: i32) -> i32 {
    state.board.get(row, col).unwrap().strength
}

fn matches(unit: Unit, cards: &[Card], player: usize, kind: Kind) -> bool {
    let friendly = unit.owner == player;
    let structure = cards[unit.card].card_type == CardType::Structure;
    match kind {
        Kind::Enemy => !friendly,
        Kind::EnemyUnit => !friendly && !structure,
        Kind::EnemyStructure => !friendly && structure,
        Kind::Friendly => friendly,
        Kind::FriendlyUnit => friendly && !structure,
        Kind::FriendlyStructure => friendly && structure,
        Kind::Unit => !structure,
        Kind::Structure => structure,
        Kind::PoisonedUnit => unit.poisoned,
        Kind::FrozenUnit => unit.frozen,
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

/// Move a unit straight to an empty tile
pub fn move_unit(state: &mut GameState, row: i32, col: i32, next_row: i32, next_col: i32) {
    let unit = state.board.get(row, col).unwrap();
    state.board.remove(row, col);
    state.board.place(next_row, next_col, unit);
    state.record(EventKind::Move { unit, from: (row, col), to: (next_row, next_col) });
}

/// Where a unit ends up when it's pushed by something on the tile beside it. It slides until something is in the way.
pub fn push_destination(state: &GameState, pusher: Tile, unit: Tile) -> Tile {
    let (row_step, col_step) = (unit.0 - pusher.0, unit.1 - pusher.1);
    let (mut row, mut col) = unit;
    while on_board(row + row_step, col + col_step) && is_empty(state, row + row_step, col + col_step) {
        row += row_step;
        col += col_step;
    }
    (row, col)
}

/// Push a unit away and return the tile it ends up on
pub fn push_away(state: &mut GameState, pusher: Tile, unit: Tile) -> Tile {
    let end = push_destination(state, pusher, unit);
    if end != unit {
        move_unit(state, unit.0, unit.1, end.0, end.1);
    }
    end
}

/// Put a new unit on the board without playing a card. Spawned units don't move or use on-play abilities.
pub fn spawn_unit(state: &mut GameState, player: usize, card: usize, row: i32, col: i32, strength: i32) {
    let unit = add_unit(state, player, card, row, col, strength);
    state.record(EventKind::Spawn { unit, at: (row, col) });
}

pub fn add_unit(state: &mut GameState, player: usize, card: usize, row: i32, col: i32, strength: i32) -> Unit {
    let unit_id = state.next_unit_id;
    state.next_unit_id += 1;
    let unit = Unit {
        owner: player,
        card,
        strength,
        unit_id,
        vitalized: false,
        poisoned: false,
        frozen: false,
        confused: false,
        disabled: false,
        extra_movement: 0,
    };
    state.board.place(row, col, unit);
    unit
}

/// Lower a unit's strength. The rules remove anything left at 0 once the ability finishes.
pub fn deal_damage(state: &mut GameState, row: i32, col: i32, amount: i32) {
    let unit = state.board.unit_mut(row, col);
    let damage = amount.min(unit.strength);
    unit.strength -= damage;
    if damage > 0 {
        let unit = *unit;
        state.damaged.push((unit.unit_id, damage));
        state.record(EventKind::Damage { unit, at: (row, col), amount: damage });
    }
}

pub fn give_strength(state: &mut GameState, row: i32, col: i32, amount: i32) {
    let unit = state.board.unit_mut(row, col);
    unit.strength += amount;
    if amount > 0 {
        let unit = *unit;
        state.record(EventKind::Strengthen { unit, at: (row, col), amount });
    }
}

/// Unlike damage, this doesn't set off "after surviving damage" abilities
pub fn lose_strength(state: &mut GameState, row: i32, col: i32, amount: i32) {
    let unit = state.board.unit_mut(row, col);
    let lost = amount.min(unit.strength);
    unit.strength -= lost;
    if lost > 0 {
        let unit = *unit;
        state.record(EventKind::LoseStrength { unit, at: (row, col), amount: lost });
    }
}

/// This isn't damage either. The rules remove the unit once the ability finishes.
pub fn destroy(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.unit_mut(row, col);
    unit.strength = 0;
    let unit = *unit;
    state.record(EventKind::Destroy { unit, at: (row, col) });
}

/// The unit gains 1 strength before each move. This cures poison.
pub fn vitalize(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.unit_mut(row, col);
    unit.vitalized = true;
    unit.poisoned = false;
    record_status(state, row, col, Status::Vitality);
}

/// The unit takes 1 damage before each move. This takes away vitality.
pub fn poison(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.unit_mut(row, col);
    unit.poisoned = true;
    unit.vitalized = false;
    record_status(state, row, col, Status::Poison);
}

pub fn freeze(state: &mut GameState, row: i32, col: i32) {
    state.board.unit_mut(row, col).frozen = true;
    record_status(state, row, col, Status::Freeze);
}

pub fn is_frozen(state: &GameState, row: i32, col: i32) -> bool {
    state.board.get(row, col).unwrap().frozen
}

pub fn confuse(state: &mut GameState, row: i32, col: i32) {
    state.board.unit_mut(row, col).confused = true;
    record_status(state, row, col, Status::Confusion);
}

pub fn is_confused(state: &GameState, row: i32, col: i32) -> bool {
    state.board.get(row, col).unwrap().confused
}

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Poison,
    Vitality,
    Freeze,
    Confusion,
    Disable,
}

pub const ALL_STATUSES: [Status; 5] =
    [Status::Poison, Status::Vitality, Status::Freeze, Status::Confusion, Status::Disable];

fn record_status(state: &mut GameState, row: i32, col: i32, status: Status) {
    let unit = state.board.get(row, col).unwrap();
    state.record(EventKind::GiveStatus { unit, at: (row, col), status });
}

pub fn give_status(state: &mut GameState, row: i32, col: i32, status: Status) {
    match status {
        Status::Poison => poison(state, row, col),
        Status::Vitality => vitalize(state, row, col),
        Status::Freeze => freeze(state, row, col),
        Status::Confusion => confuse(state, row, col),
        Status::Disable => disable(state, row, col),
    }
}

/// Returns true if the unit had this status
pub fn remove_status(state: &mut GameState, row: i32, col: i32, status: Status) -> bool {
    let unit = state.board.unit_mut(row, col);
    let flag = match status {
        Status::Poison => &mut unit.poisoned,
        Status::Vitality => &mut unit.vitalized,
        Status::Freeze => &mut unit.frozen,
        Status::Confusion => &mut unit.confused,
        Status::Disable => &mut unit.disabled,
    };
    let had_it = *flag;
    *flag = false;
    if had_it {
        let unit = *unit;
        state.record(EventKind::LoseStatus { unit, at: (row, col), status });
    }
    had_it
}

/// Extra steps for the next move the unit makes
pub fn give_speed(state: &mut GameState, row: i32, col: i32, amount: i32) {
    let unit = state.board.unit_mut(row, col);
    unit.extra_movement += amount as i8;
    let unit = *unit;
    state.record(EventKind::Speed { unit, at: (row, col), amount });
}

/// Take away a unit's ability
pub fn disable(state: &mut GameState, row: i32, col: i32) {
    state.board.unit_mut(row, col).disabled = true;
    record_status(state, row, col, Status::Disable);
}

/// This can take a player above their maximum mana until the turn ends
pub fn gain_mana(state: &mut GameState, player: usize, amount: i32) {
    state.players[player].mana += amount;
    state.record(EventKind::GainMana { player, amount });
}

pub fn lose_mana(state: &mut GameState, player: usize, amount: i32) {
    let lost = amount.min(state.players[player].mana);
    state.players[player].mana -= lost;
    if lost > 0 {
        state.record(EventKind::LoseMana { player, amount: lost });
    }
}

/// This can take a base above the health it started with
pub fn strengthen_base(state: &mut GameState, player: usize, amount: i32) {
    state.players[player].base_health += amount;
    if amount > 0 {
        state.record(EventKind::BaseStrengthen { player, amount });
    }
}

/// Damage a player's base with an ability. The cause is the player whose card did it.
pub fn damage_base(state: &mut GameState, player: usize, amount: i32, cause: usize) {
    let already_over = state.winner.is_some();
    lower_base(state, player, amount);
    if amount > 0 {
        state.record(EventKind::BaseDamage { player: cause, target_player: player, amount });
    }
    if let (Some(winner), false) = (state.winner, already_over) {
        state.record(EventKind::GameOver { player: winner });
    }
}

/// A base at 0 loses the game
pub fn lower_base(state: &mut GameState, player: usize, amount: i32) {
    let base = &mut state.players[player];
    base.base_health = (base.base_health - amount).max(0);
    if base.base_health == 0 && state.winner.is_none() {
        state.winner = Some(opponent(player));
    }
}
