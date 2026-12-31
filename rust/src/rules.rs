use crate::abilities::{Attack, Trigger, can_target, use_ability};
use crate::actions::Action;
use crate::cards::{Card, CardType};
use crate::draw::{draw_card, fill_hand, return_to_deck};
use crate::effects::{
    Kind, Status, Tile, add_unit, all_tiles, bordering_tiles, deal_damage, find_targets, find_unit, forward,
    give_strength, lower_base, move_unit, on_board, opponent, pick_random, remove_status,
};
use crate::events::EventKind;
use crate::frontline::{baseline, frontline, placement_tiles};
use crate::state::{COLS, GameState, MANA_CAP, PastMove, TILE_COUNT};

pub fn movement_order(player: usize) -> [Tile; TILE_COUNT] {
    // Front row first, then left to right
    let mut order = all_tiles();
    if player == 1 {
        order.reverse();
    }
    order
}

pub fn end_turn(state: &mut GameState, cards: &[Card]) {
    state.record(EventKind::EndTurn { player: state.current_player });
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
    state.record(EventKind::TurnStart { player: state.current_player });
    let player = state.current_player;
    run_turn_start_abilities(state, cards, player, &movement_order(player));
    move_units(state, cards, state.current_player);
}

/// Abilities like Pillars of Doom's happen at the start of their owner's turn, before anything moves.
/// Doctor Mia can set them off too.
pub fn run_turn_start_abilities(state: &mut GameState, cards: &[Card], player: usize, tiles: &[Tile]) {
    let first_new_id = state.next_unit_id;
    for &(row, col) in tiles {
        if state.winner.is_some() {
            return;
        }
        if let Some(unit) = state.board.get(row, col) {
            // A new Temple of Life waits until next turn
            if unit.owner == player && unit.can_use_ability() && unit.unit_id < first_new_id {
                run_ability(state, cards, Trigger::TurnStart, unit.card, player, row, col, None);
            }
        }
    }
}

fn move_units(state: &mut GameState, cards: &[Card], player: usize) {
    let first_new_id = state.next_unit_id;
    let mut moved_sideways = Vec::new();
    for (row, col) in movement_order(player) {
        if state.winner.is_some() {
            return;
        }
        let Some(unit) = state.board.get(row, col) else {
            continue;
        };
        if unit.owner != player || cards[unit.card].card_type == CardType::Structure {
            continue;
        }
        // Only units that were here when movement started get to move. Anything spawned along the way waits.
        if unit.unit_id >= first_new_id {
            continue;
        }
        // A confused unit can end up on a tile that comes later in the order
        if moved_sideways.contains(&unit.unit_id) {
            continue;
        }
        if unit.vitalized {
            give_strength(state, row, col, 1);
        }
        if unit.poisoned {
            deal_damage(state, row, col, 1);
            resolve_deaths(state, cards);
            run_survive_abilities(state, cards);
            if state.winner.is_some() || !state.board.has_unit(row, col, unit.unit_id) {
                continue;
            }
        }
        let steps = 1 + take_extra_movement(state, row, col);
        if unit.frozen {
            miss_move(state, row, col);
            continue;
        }
        let (mut new_row, mut new_col) = (row, col);
        for _ in 0..steps {
            let Some(ready) = prepare_to_move(state, cards, new_row, new_col, false) else {
                break;
            };
            (new_row, new_col) = ready;
            match take_step(state, cards, new_row, new_col, false) {
                Some(tile) => (new_row, new_col) = tile,
                None => break,
            }
        }
        if new_row == row && new_col != col {
            moved_sideways.push(unit.unit_id);
        }
    }
}

/// The extra steps a unit was given. They only last for one move.
fn take_extra_movement(state: &mut GameState, row: i32, col: i32) -> i32 {
    std::mem::take(&mut state.board.unit_mut(row, col).extra_movement) as i32
}

/// A frozen unit stays where it is and thaws. That uses up its confusion too.
fn miss_move(state: &mut GameState, row: i32, col: i32) {
    state.board.unit_mut(row, col).confused = false;
    remove_status(state, row, col, Status::Freeze);
}

/// Where a unit goes next, or None if it's blocked or frozen. An enemy on that tile gets attacked, and so does the
/// enemy base when the tile is off the board. Only units that were just played can attack to the side.
fn next_tile(state: &GameState, row: i32, col: i32, just_played: bool) -> Option<Tile> {
    let unit = state.board.get(row, col).unwrap();
    if unit.frozen {
        return None;
    }
    let player = unit.owner;
    let front = (row + forward(player), col);
    if !on_board(front.0, front.1) || is_enemy(state, front.0, front.1, player) {
        return Some(front);
    }
    if just_played {
        for side in [inward(col), outward(col)] {
            if is_enemy(state, row, side, player) {
                return Some((row, side));
            }
        }
    }
    if state.board.get(front.0, front.1).is_none() { Some(front) } else { None }
}

/// Left or right at random, or the only way there is at the edge of the board
fn random_side(state: &mut GameState, row: i32, col: i32) -> Option<Tile> {
    let mut sides = vec![(row, col - 1), (row, col + 1)];
    sides.retain(|&(row, col)| on_board(row, col));
    pick_random(&mut state.rng, &sides)
}

/// Move or attack once. Returns the unit's new tile, or None if it can't go any further.
fn take_step(state: &mut GameState, cards: &[Card], row: i32, col: i32, just_played: bool) -> Option<Tile> {
    let unit = state.board.unit_mut(row, col);
    let (next_row, next_col) = if unit.confused && !unit.frozen {
        // One step uses up the confusion. A confused unit attacks anything in its way, even its own side.
        unit.confused = false;
        random_side(state, row, col)?
    } else {
        next_tile(state, row, col, just_played)?
    };
    if !on_board(next_row, next_col) {
        attack_base(state, cards, row, col, false);
        return None;
    }
    if state.board.get(next_row, next_col).is_none() {
        move_unit(state, row, col, next_row, next_col);
        return Some((next_row, next_col));
    }
    if attack(state, cards, row, col, next_row, next_col, false) { Some((next_row, next_col)) } else { None }
}

/// Make a unit take one step outside of its normal move, like Herald's Hymn does. A frozen unit stays put.
pub fn step_forward(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    if let Some((row, col)) = prepare_to_move(state, cards, row, col, false) {
        take_step(state, cards, row, col, false);
    }
}

/// What a unit could be forced to attack: anything bordering it on its own side. None stands for its own base.
pub fn forced_targets(state: &GameState, cards: &[Card], row: i32, col: i32) -> Vec<Option<Tile>> {
    let owner = state.board.get(row, col).unwrap().owner;
    let bordering = find_targets(state, cards, owner, Kind::Friendly, &bordering_tiles(row, col));
    let mut targets: Vec<Option<Tile>> = bordering.into_iter().map(Some).collect();
    if row == baseline(owner) {
        targets.push(None);
    }
    targets
}

/// Make a unit attack its own side, like Unhealthy Hysteria does
pub fn force_attack(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let targets = forced_targets(state, cards, row, col);
    if targets.is_empty() {
        return;
    }
    match targets[state.rng.below(targets.len())] {
        Some((target_row, target_col)) => {
            attack(state, cards, row, col, target_row, target_col, true);
        }
        None => attack_base(state, cards, row, col, true),
    }
}

/// Use a unit's "before moving" ability. Returns the unit's tile if it can still move afterwards, because an ability
/// like Angelic Tikas' can put it somewhere else.
fn prepare_to_move(state: &mut GameState, cards: &[Card], row: i32, col: i32, just_played: bool) -> Option<Tile> {
    let unit = state.board.get(row, col).unwrap();
    // Confused units always have somewhere to go
    let blocked = !unit.confused && next_tile(state, row, col, just_played).is_none();
    if unit.frozen || blocked {
        return None;
    }
    if cards[unit.card].trigger() != Some(Trigger::BeforeMove) {
        return Some((row, col));
    }
    run_unit_ability(state, cards, Trigger::BeforeMove, row, col, None);
    if state.winner.is_some() {
        return None;
    }
    let (row, col) = find_unit(state, unit.unit_id)?;
    if state.board.get(row, col).unwrap().frozen {
        // The ability froze the unit itself, like Erratic Neglects' can
        miss_move(state, row, col);
        return None;
    }
    Some((row, col))
}

/// Attack the unit or structure on another tile. Returns true if the attacker moved there.
fn attack(
    state: &mut GameState,
    cards: &[Card],
    row: i32,
    col: i32,
    target_row: i32,
    target_col: i32,
    forced: bool,
) -> bool {
    let attacker = state.board.get(row, col).unwrap();
    let defender = state.board.get(target_row, target_col).unwrap();

    let attack = Attack { target: Some((target_row, target_col)), forced };
    run_unit_ability(state, cards, Trigger::BeforeAttack, row, col, Some(attack));
    if state.winner.is_some() || !state.board.has_unit(row, col, attacker.unit_id) {
        return false;
    }
    if !state.board.has_unit(target_row, target_col, defender.unit_id) {
        // The ability already killed the defender or pushed it away, so there's nothing left to fight
        if state.board.get(target_row, target_col).is_some() {
            return false;
        }
        move_unit(state, row, col, target_row, target_col);
        return true;
    }

    let moved = fight(state, cards, row, col, target_row, target_col);
    if let Some((row, col)) = find_unit(state, attacker.unit_id) {
        run_unit_ability(state, cards, Trigger::AfterAttack, row, col, None);
    }
    moved && state.board.has_unit(target_row, target_col, attacker.unit_id)
}

/// Both sides lose strength until one is gone. Returns true if the attacker won and moved onto the defender's tile.
fn fight(state: &mut GameState, cards: &[Card], row: i32, col: i32, target_row: i32, target_col: i32) -> bool {
    let attacker = state.board.get(row, col).unwrap();
    let defender = state.board.get(target_row, target_col).unwrap();

    let damage = attacker.strength.min(defender.strength);
    state.board.unit_mut(row, col).strength -= damage;
    state.board.unit_mut(target_row, target_col).strength -= damage;
    state.record(EventKind::Attack { attacker, from: (row, col), defender, to: (target_row, target_col), damage });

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

/// Walk into the enemy base, or the unit's own base if it was forced to
fn attack_base(state: &mut GameState, cards: &[Card], row: i32, col: i32, forced: bool) {
    let attacker = state.board.get(row, col).unwrap();
    run_unit_ability(state, cards, Trigger::BeforeAttack, row, col, Some(Attack { target: None, forced }));
    if state.winner.is_some() || !state.board.has_unit(row, col, attacker.unit_id) {
        return;
    }
    let unit = state.board.get(row, col).unwrap();
    let target_player = if forced { unit.owner } else { opponent(unit.owner) };
    lower_base(state, target_player, unit.strength);
    state.record(EventKind::BaseHit { unit, from: (row, col), target_player, damage: unit.strength });
    let won = state.winner.is_some();
    remove_dead(state, cards, row, col);
    if won {
        state.record(EventKind::GameOver { player: opponent(target_player) });
    }
}

fn remove_dead(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let unit = state.board.get(row, col).unwrap();
    if unit.owner == state.current_player {
        state.frontline_mark = Some(frontline(state, unit.owner));
    }
    state.board.remove(row, col);
    state.record(EventKind::Die { unit, at: (row, col) });
    if unit.can_use_ability() {
        run_ability(state, cards, Trigger::Death, unit.card, unit.owner, row, col, None);
    }
}

/// Remove everything an ability brought down to 0 strength
pub fn resolve_deaths(state: &mut GameState, cards: &[Card]) {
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
    attack: Option<Attack>,
) {
    let card = &cards[card_index];
    if state.winner.is_some() || card.trigger() != Some(trigger) {
        return;
    }
    use_ability(state, cards, card, player, row, col, 0, attack);
    resolve_deaths(state, cards);
    run_survive_abilities(state, cards);
}

/// The same for a unit that's on the board, unless it has lost its ability
fn run_unit_ability(
    state: &mut GameState,
    cards: &[Card],
    trigger: Trigger,
    row: i32,
    col: i32,
    attack: Option<Attack>,
) {
    let unit = state.board.get(row, col).unwrap();
    if unit.can_use_ability() {
        run_ability(state, cards, trigger, unit.card, unit.owner, row, col, attack);
    }
}

/// Units that took damage and lived use their "after surviving damage" ability, like Bucks of Wasteland
fn run_survive_abilities(state: &mut GameState, cards: &[Card]) {
    while !state.damaged.is_empty() && state.winner.is_none() {
        let (unit_id, damage) = state.damaged.remove(0);
        if let Some((row, col)) = find_unit(state, unit_id) {
            let unit = state.board.get(row, col).unwrap();
            let card = &cards[unit.card];
            let survives = unit.strength > 0 && unit.can_use_ability();
            if survives && card.trigger() == Some(Trigger::Survive) {
                use_ability(state, cards, card, unit.owner, row, col, damage, None);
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
    if steps == 0 {
        return;
    }
    let Some(ready) = prepare_to_move(state, cards, row, col, true) else {
        return;
    };
    (row, col) = ready;
    for _ in 0..steps {
        match take_step(state, cards, row, col, true) {
            Some(tile) => (row, col) = tile,
            None => return,
        }
    }
}

/// The tiles a spell can target. A spell without a target gets one entry of None.
pub fn spell_targets(state: &GameState, cards: &[Card], card: &Card) -> Vec<Option<Tile>> {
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
        if small_enough && can_target(state, cards, card, state.current_player, (row, col)) {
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
    if card.card_type == CardType::Spell {
        cast_spell(state, cards, card_index, tile);
    } else {
        use_card(state, cards, card_index);
        let (row, col) = tile.unwrap();
        place_card(state, cards, card.copy_of.unwrap_or(card_index), row, col);
    }
}

/// Use a spell from the hand without paying for it
pub fn cast_spell(state: &mut GameState, cards: &[Card], card_index: usize, tile: Option<Tile>) {
    let player_index = state.current_player;
    use_card(state, cards, card_index);
    state.record(EventKind::Cast { player: player_index, card: card_index, at: tile });
    // Spells without a target ignore the tile
    let (row, col) = tile.unwrap_or((0, 0));
    run_ability(state, cards, Trigger::Spell, card_index, player_index, row, col, None);
}

/// Send a card from the hand back to the deck. A cheaper copy goes back to its normal cost.
fn use_card(state: &mut GameState, cards: &[Card], card_index: usize) {
    let player_index = state.current_player;
    remove_from_hand(state, player_index, card_index);
    return_to_deck(state, player_index, cards[card_index].copy_of.unwrap_or(card_index));
    state.players[player_index].history.push(PastMove::Play(card_index));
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
    let unit = add_unit(state, player, card_index, row, col, card.strength);
    state.record(EventKind::Place { unit, at: (row, col) });

    run_ability(state, cards, Trigger::Play, card_index, player, row, col, None);
    if card.card_type == CardType::Unit && state.board.has_unit(row, col, unit.unit_id) && state.winner.is_none() {
        let steps = card.movement + take_extra_movement(state, row, col);
        initial_movement(state, cards, row, col, steps);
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
    state.record(EventKind::Cycle { player: player_index, card });
}

/// Send a card from the hand back to the deck without drawing a new one
pub fn discard(state: &mut GameState, player_index: usize, card: usize) {
    remove_from_hand(state, player_index, card);
    return_to_deck(state, player_index, card);
    state.players[player_index].history.push(PastMove::Discard(card));
    state.record(EventKind::Discard { player: player_index, card });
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
