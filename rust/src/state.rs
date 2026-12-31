use crate::draw::DeckCard;
use crate::events::Event;
use crate::rng::Rng;

pub const ROWS: i32 = 5;
pub const COLS: i32 = 4;
pub const TILE_COUNT: usize = (ROWS * COLS) as usize;
pub const BASE_HEALTH: i32 = 20;
pub const FIRST_PLAYER_MANA: i32 = 3;
pub const SECOND_PLAYER_MANA: i32 = 4;
pub const MANA_CAP: i32 = 99;

#[derive(Clone, Copy)]
pub struct Unit {
    pub owner: usize,
    pub card: usize,
    pub strength: i32,
    pub unit_id: u32,
    pub vitalized: bool,
    pub poisoned: bool,
    /// Can't move or use its ability until it has missed a move
    pub frozen: bool,
    /// Its next step goes sideways instead of forward
    pub confused: bool,
    /// Has lost its ability for good
    pub disabled: bool,
    /// An i8 keeps units at 32 bytes. The AI copies the board all the time, so bigger ones slow it down.
    pub extra_movement: i8,
}

impl Unit {
    pub fn can_use_ability(&self) -> bool {
        !self.disabled && !self.frozen
    }
}

/// Row 0 is player 2's back row and row 4 is player 1's back row.
#[derive(Clone)]
pub struct Board {
    tiles: [[Option<Unit>; COLS as usize]; ROWS as usize],
}

impl Board {
    pub fn new() -> Board {
        Board { tiles: [[None; COLS as usize]; ROWS as usize] }
    }

    /// A copy of the unit on a tile. Changing the copy doesn't change the board.
    pub fn get(&self, row: i32, col: i32) -> Option<Unit> {
        self.tiles[row as usize][col as usize]
    }

    /// The real unit on a tile, for changing it
    pub fn unit_mut(&mut self, row: i32, col: i32) -> &mut Unit {
        self.tiles[row as usize][col as usize].as_mut().expect("no unit on this tile")
    }

    /// Units are copied around, so the ID tells whether it's still the same one
    pub fn has_unit(&self, row: i32, col: i32, unit_id: u32) -> bool {
        match self.get(row, col) {
            Some(unit) => unit.unit_id == unit_id,
            None => false,
        }
    }

    pub fn place(&mut self, row: i32, col: i32, unit: Unit) {
        assert!(self.get(row, col).is_none(), "tile ({row}, {col}) is already occupied");
        self.tiles[row as usize][col as usize] = Some(unit);
    }

    pub fn remove(&mut self, row: i32, col: i32) {
        self.tiles[row as usize][col as usize] = None;
    }
}

/// The other player sees which card was played. They don't see cycles, and don't know which card was discarded.
#[derive(Clone, Copy)]
pub enum PastMove {
    Play(usize),
    Cycle(usize),
    Discard(usize),
    /// The card that was just played came back to the hand as this cheaper copy
    Return(usize),
}

impl PastMove {
    pub fn card(self) -> usize {
        match self {
            PastMove::Play(card) | PastMove::Cycle(card) | PastMove::Discard(card) | PastMove::Return(card) => card,
        }
    }
}

#[derive(Clone)]
pub struct PlayerState {
    pub base_health: i32,
    pub max_mana: i32,
    pub mana: i32,
    pub hand: Vec<usize>,
    pub deck: Vec<DeckCard>,
    /// The 12 cards this player brought, which both players know
    pub deck_list: Vec<usize>,
    pub history: Vec<PastMove>,
    pub cycled_this_turn: bool,
}

impl PlayerState {
    fn new(max_mana: i32) -> PlayerState {
        PlayerState {
            base_health: BASE_HEALTH,
            max_mana,
            mana: max_mana,
            hand: Vec::new(),
            deck: Vec::new(),
            deck_list: Vec::new(),
            history: Vec::new(),
            cycled_this_turn: false,
        }
    }
}

#[derive(Clone)]
pub struct GameState {
    pub board: Board,
    pub players: [PlayerState; 2],
    pub rng: Rng,
    pub current_player: usize,
    pub turn: i32,
    pub winner: Option<usize>,
    pub next_unit_id: u32,
    /// On your own turn your front line can't fall back until the turn ends, so remember how far it reached
    pub frontline_mark: Option<i32>,
    /// The ID of each unit that took damage and the amount, waiting for "after surviving damage" abilities
    pub damaged: Vec<(u32, i32)>,
    /// What has happened, for the web page. None means events are off.
    pub events: Option<Vec<Event>>,
}

impl GameState {
    pub fn new(first_player: usize, rng: Rng) -> GameState {
        let mut players = [PlayerState::new(SECOND_PLAYER_MANA), PlayerState::new(SECOND_PLAYER_MANA)];
        players[first_player] = PlayerState::new(FIRST_PLAYER_MANA);
        GameState {
            board: Board::new(),
            players,
            rng,
            current_player: first_player,
            turn: 1,
            winner: None,
            next_unit_id: 1,
            frontline_mark: None,
            damaged: Vec::new(),
            events: None,
        }
    }
}
