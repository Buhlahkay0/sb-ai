//! A list of everything that happens during a move, for the web page to show one step at a time.
use crate::effects::{Status, Tile};
use crate::frontline::frontline;
use crate::state::{Board, GameState, Unit};

#[derive(Clone, Copy)]
pub enum EventKind {
    EndTurn { player: usize },
    TurnStart { player: usize },
    /// A unit or structure was played from the hand
    Place { unit: Unit, at: Tile },
    /// A spell was played. Some of them don't have a target.
    Cast { player: usize, card: usize, at: Option<Tile> },
    Cycle { player: usize, card: usize },
    Discard { player: usize, card: usize },
    Move { unit: Unit, from: Tile, to: Tile },
    Attack { attacker: Unit, from: Tile, defender: Unit, to: Tile, damage: i32 },
    Die { unit: Unit, at: Tile },
    /// A unit attacked the enemy base
    BaseHit { unit: Unit, from: Tile, target_player: usize, damage: i32 },
    /// A card's ability damaged a base. The player is whoever's card it was.
    BaseDamage { player: usize, target_player: usize, amount: i32 },
    BaseStrengthen { player: usize, amount: i32 },
    Damage { unit: Unit, at: Tile, amount: i32 },
    Destroy { unit: Unit, at: Tile },
    LoseStrength { unit: Unit, at: Tile, amount: i32 },
    Strengthen { unit: Unit, at: Tile, amount: i32 },
    Spawn { unit: Unit, at: Tile },
    Speed { unit: Unit, at: Tile, amount: i32 },
    GiveStatus { unit: Unit, at: Tile, status: Status },
    LoseStatus { unit: Unit, at: Tile, status: Status },
    GainMana { player: usize, amount: i32 },
    LoseMana { player: usize, amount: i32 },
    GameOver { player: usize },
}

/// Something that happened, and what the game looked like right after it
#[derive(Clone)]
pub struct Event {
    pub kind: EventKind,
    pub board: Board,
    pub base_health: [i32; 2],
    pub frontlines: [i32; 2],
}

impl GameState {
    /// Does nothing unless events are on. They're off while the AI searches, because all this copying is slow.
    pub fn record(&mut self, kind: EventKind) {
        if self.events.is_none() {
            return;
        }
        let event = Event {
            kind,
            board: self.board.clone(),
            base_health: [self.players[0].base_health, self.players[1].base_health],
            frontlines: [frontline(self, 0), frontline(self, 1)],
        };
        self.events.as_mut().unwrap().push(event);
    }

    /// Everything since the last time this was called
    pub fn take_events(&mut self) -> Vec<Event> {
        match &mut self.events {
            Some(events) => std::mem::take(events),
            None => Vec::new(),
        }
    }
}
