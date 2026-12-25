//! How moves are picked once a search leaves its tree. agents/playouts.py is the Python version.
use crate::actions::Action;
use crate::cards::{Card, CardType};
use crate::effects::{Kind, forward};
use crate::rng::Rng;
use crate::rules::legal_actions;
use crate::state::GameState;

#[derive(Clone, Copy)]
pub enum Playout {
    Random,
    Smart,
}

impl Playout {
    pub fn from_name(name: &str) -> Playout {
        match name {
            "random" => Playout::Random,
            "smart" => Playout::Smart,
            _ => panic!("unknown playout policy: {name}"),
        }
    }
}

pub fn playout_move(state: &GameState, cards: &[Card], policy: Playout, rng: &mut Rng) -> Action {
    let mut actions = legal_actions(state, cards);
    if let Playout::Smart = policy {
        let sensible = sensible_plays(state, cards, &actions);
        if !sensible.is_empty() {
            actions = sensible;
        }
    }
    actions[rng.below(actions.len())]
}

/// Units go as far forward as they can, and spells that can hit either side go at an enemy if there is one.
/// Every other play is sensible too. The list is only empty if there is nothing to play.
fn sensible_plays(state: &GameState, cards: &[Card], actions: &[Action]) -> Vec<Action> {
    let mut front_row = None;
    let mut can_hit_enemy = Vec::new();
    for &action in actions {
        if let Action::Play { card, tile: Some((row, _)) } = action {
            if cards[card].card_type == CardType::Unit {
                if front_row.is_none_or(|front| is_ahead(state, row, front)) {
                    front_row = Some(row);
                }
            } else if hits_enemy(state, action) {
                can_hit_enemy.push(card);
            }
        }
    }

    let mut sensible = Vec::with_capacity(actions.len());
    for &action in actions {
        let Action::Play { card, tile } = action else {
            continue;
        };
        let keep = match cards[card].card_type {
            CardType::Unit => tile.map(|(row, _)| row) == front_row,
            CardType::Spell if matches!(cards[card].target, Some(Kind::Unit | Kind::Any)) => {
                hits_enemy(state, action) || !can_hit_enemy.contains(&card)
            }
            _ => true,
        };
        if keep {
            sensible.push(action);
        }
    }
    sensible
}

fn is_ahead(state: &GameState, row: i32, other: i32) -> bool {
    (row - other) * forward(state.current_player) > 0
}

fn hits_enemy(state: &GameState, action: Action) -> bool {
    let Action::Play { tile: Some((row, col)), .. } = action else {
        return false;
    };
    state.board.get(row, col).is_some_and(|unit| unit.owner != state.current_player)
}
