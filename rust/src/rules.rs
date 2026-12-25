use crate::abilities::{Ability, Trigger, use_ability};
use crate::actions::Action;
use crate::cards::{Card, CardType};
use crate::draw::{draw_card, fill_hand, return_to_deck};
use crate::effects::{Tile, all_tiles, damage_base, find_targets, find_unit, forward, on_board, opponent, spawn_unit};
use crate::frontline::{frontline, placement_tiles};
use crate::state::{COLS, GameState, MANA_CAP, PastMove, TILE_COUNT};

fn movement_order(player: usize) -> [Tile; TILE_COUNT] {
    // Front row first, then left to right
    let mut order = all_tiles();
    if player == 1 {
        order.reverse();
    }
    order
}

pub fn end_turn(state: &mut GameState, cards: &[Card]) {
    state.frontline_mark = None;
    fill_hand(state, state.current_player);
    let player = &mut state.players[state.current_player];
    player.max_mana = (player.max_mana + 1).min(MANA_CAP);
    state.current_player = opponent(state.current_player);
    state.turn += 1;
    start_turn(state, cards);
}

fn start_turn(state: &mut GameState, cards: &[Card]) {
    let player = &mut state.players[state.current_player];
    player.mana = player.max_mana;
    player.cycled_this_turn = false;
    run_turn_start_abilities(state, cards, state.current_player);
    move_units(state, cards, state.current_player);
}

/// Abilities like Pillars of Doom's happen at the start of their owner's turn, before anything moves
fn run_turn_start_abilities(state: &mut GameState, cards: &[Card], player: usize) {
    for (row, col) in movement_order(player) {
        if state.winner.is_some() {
            return;
        }
        if let Some(unit) = state.board.get(row, col) {
            if unit.owner == player && !unit.disabled {
                run_ability(state, cards, Trigger::TurnStart, unit.card, player, row, col);
            }
        }
    }
}

fn move_units(state: &mut GameState, cards: &[Card], player: usize) {
    // Only units already on the board when movement starts get to move. Units spawned along the way wait.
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
        if !state.board.has_unit(row, col, unit_id) {
            continue;
        }
        let unit = state.board.unit_mut(row, col);
        if unit.vitalized {
            unit.strength += 1;
        }
        move_forward(state, cards, row, col);
    }
}

fn move_forward(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    let next_row = row + forward(unit.owner);

    if !on_board(next_row, col) {
        attack_base(state, cards, row, col);
        return;
    }

    match state.board.get(next_row, col) {
        None => move_unit(state, row, col, next_row, col),
        Some(target) => {
            if target.owner != unit.owner {
                fight(state, cards, row, col, next_row, col);
            }
        }
    }
}

/// Returns true if the attacker won and moved onto the defender's tile
fn fight(state: &mut GameState, cards: &[Card], row: i32, col: i32, target_row: i32, target_col: i32) -> bool {
    let attacker = state.board.get(row, col).unwrap();
    let defender = state.board.get(target_row, target_col).unwrap();

    let damage = attacker.strength.min(defender.strength);
    state.board.unit_mut(row, col).strength -= damage;
    state.board.unit_mut(target_row, target_col).strength -= damage;

    // Defenders resolve first. Their on-death ability might already remove the attacker, so check it's still there.
    if defender.strength == damage {
        remove_dead(state, cards, target_row, target_col);
    }
    let mut moved = false;
    if state.board.has_unit(row, col, attacker.unit_id) {
        if state.board.get(row, col).unwrap().strength == 0 {
            remove_dead(state, cards, row, col);
        } else if state.board.get(target_row, target_col).is_none() {
            move_unit(state, row, col, target_row, target_col);
            moved = true;
        }
    }

    // Survivors of the fight use their "after surviving damage" abilities once the fight is over
    if damage > 0 {
        state.damaged.push((defender.unit_id, damage));
        state.damaged.push((attacker.unit_id, damage));
    }
    run_survive_abilities(state, cards);
    moved && state.board.has_unit(target_row, target_col, attacker.unit_id)
}

fn attack_base(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    damage_base(state, opponent(unit.owner), unit.strength);
    remove_dead(state, cards, row, col);
}

fn move_unit(state: &mut GameState, row: i32, col: i32, next_row: i32, next_col: i32) {
    let unit = state.board.get(row, col).unwrap();
    state.board.remove(row, col);
    state.board.place(next_row, next_col, unit);
}

fn remove_dead(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    if unit.owner == state.current_player {
        state.frontline_mark = Some(frontline(state, unit.owner));
    }
    state.board.remove(row, col);
    if !unit.disabled {
        run_ability(state, cards, Trigger::Death, unit.card, unit.owner, row, col);
    }
}

/// Remove everything an ability brought down to 0 strength
fn resolve_deaths(state: &mut GameState, cards: &[Card]) {
    let mut dying = Vec::new();
    for (row, col) in all_tiles() {
        if let Some(unit) = state.board.get(row, col) {
            if unit.strength <= 0 {
                dying.push((row, col, unit.unit_id));
            }
        }
    }
    for (row, col, unit_id) in dying {
        // An earlier death's ability may have already removed this one
        if state.board.has_unit(row, col, unit_id) {
            remove_dead(state, cards, row, col);
        }
    }
}

/// Use the card's ability if it has one for this trigger, then clear away anything it killed
fn run_ability(
    state: &mut GameState,
    cards: &[Card],
    trigger: Trigger,
    card_index: usize,
    player: usize,
    row: i32,
    col: i32,
) {
    let card = &cards[card_index];
    if state.winner.is_some() || card.ability.map(Ability::trigger) != Some(trigger) {
        return;
    }
    use_ability(state, cards, card, player, row, col, 0);
    resolve_deaths(state, cards);
    run_survive_abilities(state, cards);
}

/// Units that took damage and lived use their "after surviving damage" ability, like Bucks of Wasteland
fn run_survive_abilities(state: &mut GameState, cards: &[Card]) {
    while !state.damaged.is_empty() && state.winner.is_none() {
        let (unit_id, damage) = state.damaged.remove(0);
        if let Some((row, col)) = find_unit(state, unit_id) {
            let unit = state.board.get(row, col).unwrap();
            let card = &cards[unit.card];
            let survives = unit.strength > 0 && !unit.disabled;
            if survives && card.ability.map(Ability::trigger) == Some(Trigger::Survive) {
                use_ability(state, cards, card, unit.owner, row, col, damage);
                resolve_deaths(state, cards);
            }
        }
    }
}

fn inward(col: i32) -> i32 {
    if col < COLS / 2 { col + 1 } else { col - 1 }
}

fn outward(col: i32) -> i32 {
    if col < COLS / 2 { col - 1 } else { col + 1 }
}

fn is_enemy(state: &GameState, row: i32, col: i32, player: usize) -> bool {
    if !on_board(row, col) {
        return false;
    }
    match state.board.get(row, col) {
        Some(unit) => unit.owner != player,
        None => false,
    }
}

fn initial_movement(state: &mut GameState, cards: &[Card], mut row: i32, mut col: i32, steps: i32) {
    let player = state.board.get(row, col).unwrap().owner;
    for _ in 0..steps {
        let next_row = row + forward(player);

        if !on_board(next_row, col) {
            attack_base(state, cards, row, col);
            return;
        }

        if is_enemy(state, next_row, col, player) {
            if !fight(state, cards, row, col, next_row, col) {
                return;
            }
            row = next_row;
        } else if is_enemy(state, row, inward(col), player) {
            if !fight(state, cards, row, col, row, inward(col)) {
                return;
            }
            col = inward(col);
        } else if is_enemy(state, row, outward(col), player) {
            if !fight(state, cards, row, col, row, outward(col)) {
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

/// The tiles a spell can target. A spell without a target gets one entry of None.
fn spell_targets(state: &GameState, cards: &[Card], card: &Card) -> Vec<Option<Tile>> {
    let Some(kind) = card.target else {
        return vec![None];
    };
    let mut targets = Vec::new();
    for (row, col) in find_targets(state, cards, state.current_player, kind, &all_tiles()) {
        let strength = state.board.get(row, col).unwrap().strength;
        let small_enough = match card.target_max_strength {
            Some(limit) => strength <= limit,
            None => true,
        };
        if small_enough {
            targets.push(Some((row, col)));
        }
    }
    targets
}

/// Where a card can be played: a target for spells, an empty tile behind the front line for everything else
fn card_tiles(state: &GameState, cards: &[Card], card: &Card) -> Vec<Option<Tile>> {
    if card.card_type == CardType::Spell {
        return spell_targets(state, cards, card);
    }
    placement_tiles(state, state.current_player).into_iter().map(Some).collect()
}

fn play_card(state: &mut GameState, cards: &[Card], card_index: usize, tile: Option<Tile>) {
    let player_index = state.current_player;
    let card = &cards[card_index];
    assert!(card.cost <= state.players[player_index].mana, "not enough mana for {}", card.card_id);
    assert!(card_tiles(state, cards, card).contains(&tile), "cannot play {} on {tile:?}", card.card_id);

    state.players[player_index].mana -= card.cost;
    remove_from_hand(state, player_index, card_index);
    return_to_deck(state, player_index, card_index);
    state.players[player_index].history.push(PastMove::Play(card_index));

    // Spells without a target ignore the tile
    let (row, col) = tile.unwrap_or((0, 0));
    if card.card_type == CardType::Spell {
        run_ability(state, cards, Trigger::Spell, card_index, player_index, row, col);
    } else {
        place_card(state, cards, card_index, row, col);
    }
}

fn remove_from_hand(state: &mut GameState, player_index: usize, card: usize) {
    let hand = &mut state.players[player_index].hand;
    let position = hand.iter().position(|&held| held == card).expect("card is not in hand");
    hand.remove(position);
}

/// Put a unit or structure on the board, use its on-play ability, then let a unit make its first move
fn place_card(state: &mut GameState, cards: &[Card], card_index: usize, row: i32, col: i32) {
    let card = &cards[card_index];
    let player = state.current_player;
    let unit_id = spawn_unit(state, player, card_index, row, col, card.strength);

    run_ability(state, cards, Trigger::Play, card_index, player, row, col);
    if card.card_type == CardType::Unit && state.board.has_unit(row, col, unit_id) && state.winner.is_none() {
        let extra_movement = state.board.get(row, col).unwrap().extra_movement;
        initial_movement(state, cards, row, col, card.movement + extra_movement);
    }
}

fn cycle(state: &mut GameState, card: usize) {
    let player_index = state.current_player;
    assert!(!state.players[player_index].cycled_this_turn, "already cycled this turn");

    // Draw before returning the card so it can't come straight back
    remove_from_hand(state, player_index, card);
    draw_card(state, player_index);
    return_to_deck(state, player_index, card);
    state.players[player_index].history.push(PastMove::Cycle(card));
    state.players[player_index].cycled_this_turn = true;
}

pub fn legal_actions(state: &GameState, cards: &[Card]) -> Vec<Action> {
    if state.winner.is_some() {
        return Vec::new();
    }

    let player = &state.players[state.current_player];

    // A hand can hold copies of the same card, so only list each card once
    let mut unique_hand = Vec::with_capacity(player.hand.len());
    for &card in &player.hand {
        if !unique_hand.contains(&card) {
            unique_hand.push(card);
        }
    }

    // Making room up front is faster than letting the list grow. It can still grow past this if it has to.
    let mut actions = Vec::with_capacity(64);
    let placements = placement_tiles(state, state.current_player);
    for &card in &unique_hand {
        if cards[card].cost > player.mana {
            continue;
        }
        if cards[card].card_type == CardType::Spell {
            for tile in spell_targets(state, cards, &cards[card]) {
                actions.push(Action::Play { card, tile });
            }
        } else {
            for &tile in &placements {
                actions.push(Action::Play { card, tile: Some(tile) });
            }
        }
    }
    if !player.cycled_this_turn {
        for &card in &unique_hand {
            actions.push(Action::Cycle { card });
        }
    }
    actions.push(Action::EndTurn);
    actions
}

pub fn apply_action(state: &mut GameState, cards: &[Card], action: Action) {
    match action {
        Action::Play { card, tile } => play_card(state, cards, card, tile),
        Action::Cycle { card } => cycle(state, card),
        Action::EndTurn => end_turn(state, cards),
    }
}
