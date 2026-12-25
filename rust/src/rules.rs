use crate::actions::Action;
use crate::cards::{Card, CardType};
use crate::effects::{forward, opponent};
use crate::frontline::{frontline, placement_tiles};
use crate::state::{COLS, GameState, MANA_CAP, ROWS, Unit};

fn movement_order(player: usize) -> Vec<(i32, i32)> {
    // Front row first, then left to right
    let mut order = Vec::new();
    for row in 0..ROWS {
        for col in 0..COLS {
            order.push((row, col));
        }
    }
    if player == 1 {
        order.reverse();
    }
    order
}

pub fn end_turn(state: &mut GameState, cards: &[Card]) {
    state.frontline_mark = None;
    let player = &mut state.players[state.current_player];
    player.max_mana = (player.max_mana + 1).min(MANA_CAP);
    state.current_player = opponent(state.current_player);
    state.turn += 1;
    start_turn(state, cards);
}

fn start_turn(state: &mut GameState, cards: &[Card]) {
    let player = &mut state.players[state.current_player];
    player.mana = player.max_mana;
    move_units(state, cards, state.current_player);
}

fn move_units(state: &mut GameState, cards: &[Card], player: usize) {
    // Only units already on the board when movement starts get to move
    let mut movers = Vec::new();
    for (row, col) in movement_order(player) {
        if let Some(unit) = state.board.get(row, col) {
            if unit.owner == player && cards[unit.card].card_type != CardType::Structure {
                movers.push((row, col, unit.unit_id));
            }
        }
    }

    for (row, col, unit_id) in movers {
        if state.winner.is_some() {
            return;
        }
        // Skip units that died before their turn to move
        if state.board.has_unit(row, col, unit_id) {
            move_forward(state, row, col);
        }
    }
}

fn move_forward(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    let next_row = row + forward(unit.owner);

    if !state.board.in_bounds(next_row, col) {
        attack_base(state, row, col);
        return;
    }

    match state.board.get(next_row, col) {
        None => move_unit(state, row, col, next_row, col),
        Some(target) => {
            if target.owner != unit.owner {
                fight(state, row, col, next_row, col);
            }
        }
    }
}

/// Returns true if the attacker won and moved onto the defender's tile
fn fight(state: &mut GameState, row: i32, col: i32, target_row: i32, target_col: i32) -> bool {
    let attacker = state.board.get(row, col).unwrap();
    let defender = state.board.get(target_row, target_col).unwrap();

    let damage = attacker.strength.min(defender.strength);
    state.board.unit_mut(row, col).strength -= damage;
    state.board.unit_mut(target_row, target_col).strength -= damage;

    if defender.strength == damage {
        remove_dead(state, target_row, target_col);
    }
    if attacker.strength == damage {
        remove_dead(state, row, col);
        return false;
    }
    move_unit(state, row, col, target_row, target_col);
    true
}

fn attack_base(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    let enemy = &mut state.players[opponent(unit.owner)];
    enemy.base_health = (enemy.base_health - unit.strength).max(0);
    if enemy.base_health == 0 {
        state.winner = Some(unit.owner);
    }
    remove_dead(state, row, col);
}

fn move_unit(state: &mut GameState, row: i32, col: i32, next_row: i32, next_col: i32) {
    let unit = state.board.get(row, col).unwrap();
    state.board.remove(row, col);
    state.board.place(next_row, next_col, unit);
}

fn remove_dead(state: &mut GameState, row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    if unit.owner == state.current_player {
        state.frontline_mark = Some(frontline(state, unit.owner));
    }
    state.board.remove(row, col);
}

fn inward(col: i32) -> i32 {
    if col < COLS / 2 { col + 1 } else { col - 1 }
}

fn outward(col: i32) -> i32 {
    if col < COLS / 2 { col - 1 } else { col + 1 }
}

fn is_enemy(state: &GameState, row: i32, col: i32, player: usize) -> bool {
    if !state.board.in_bounds(row, col) {
        return false;
    }
    match state.board.get(row, col) {
        Some(unit) => unit.owner != player,
        None => false,
    }
}

fn initial_movement(state: &mut GameState, mut row: i32, mut col: i32, steps: i32) {
    let player = state.board.get(row, col).unwrap().owner;
    for _ in 0..steps {
        let next_row = row + forward(player);

        if !state.board.in_bounds(next_row, col) {
            attack_base(state, row, col);
            return;
        }

        if is_enemy(state, next_row, col, player) {
            if !fight(state, row, col, next_row, col) {
                return;
            }
            row = next_row;
        } else if is_enemy(state, row, inward(col), player) {
            if !fight(state, row, col, row, inward(col)) {
                return;
            }
            col = inward(col);
        } else if is_enemy(state, row, outward(col), player) {
            if !fight(state, row, col, row, outward(col)) {
                return;
            }
            col = outward(col);
        } else if state.board.get(next_row, col).is_none() {
            move_unit(state, row, col, next_row, col);
            row = next_row;
        } else {
            return;
        }
    }
}

fn play_card(state: &mut GameState, cards: &[Card], card_index: usize, row: i32, col: i32) {
    let player_index = state.current_player;
    let card = &cards[card_index];
    let can_place = placement_tiles(state, player_index).contains(&(row, col));
    let player = &mut state.players[player_index];

    let in_hand = player.hand.iter().position(|&held| held == card_index);
    let hand_position = in_hand.expect("card is not in hand");
    assert!(card.cost <= player.mana, "not enough mana for {}", card.card_id);
    assert!(can_place, "cannot play {} on ({row}, {col})", card.card_id);

    player.mana -= card.cost;
    player.hand.remove(hand_position);
    place_card(state, cards, card_index, row, col);
}

/// Put a unit or structure on the board, then let a unit make its first move
fn place_card(state: &mut GameState, cards: &[Card], card_index: usize, row: i32, col: i32) {
    let card = &cards[card_index];
    let unit = Unit {
        owner: state.current_player,
        card: card_index,
        strength: card.strength,
        unit_id: state.next_unit_id,
    };
    state.next_unit_id += 1;
    state.board.place(row, col, unit);

    if card.card_type == CardType::Unit {
        initial_movement(state, row, col, card.movement);
    }
}

pub fn legal_actions(state: &GameState, cards: &[Card]) -> Vec<Action> {
    let mut actions = Vec::new();
    if state.winner.is_some() {
        return actions;
    }

    let player = &state.players[state.current_player];
    let tiles = placement_tiles(state, state.current_player);

    // A hand can hold copies of the same card, so only list each card once
    let mut seen = Vec::new();
    for &card in &player.hand {
        if seen.contains(&card) {
            continue;
        }
        seen.push(card);
        if cards[card].cost <= player.mana {
            for &(row, col) in &tiles {
                actions.push(Action::Play { card, row, col });
            }
        }
    }
    actions.push(Action::EndTurn);
    actions
}

pub fn apply_action(state: &mut GameState, cards: &[Card], action: Action) {
    match action {
        Action::Play { card, row, col } => play_card(state, cards, card, row, col),
        Action::EndTurn => end_turn(state, cards),
    }
}
