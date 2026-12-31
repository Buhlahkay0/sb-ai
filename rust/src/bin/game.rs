//! Runs one game for the web page or a tournament. agents/rust_game.py starts one of these for each game.
//! The first line it reads sets up the game, and each line after that is a request. It answers every line with a line
//! of JSON: what the page should show, the result of a tournament game, or an error if the request isn't allowed.
use std::io;
use std::time::Instant;

use serde_json::{Map, Value, json};

use stormbound::cards::{Card, load_cards};
use stormbound::draw::setup_deck;
use stormbound::events::{Event, EventKind};
use stormbound::frontline::frontline;
use stormbound::ismcts::IsmctsAgent;
use stormbound::json::{card_list, describe_action, describe_board, describe_card, describe_events, read_agent};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::GameState;

enum Player {
    Human,
    Random(Rng),
    Search(IsmctsAgent),
}

/// How much thinking went into one of the AI's moves
struct Search {
    /// Which event in the next answer the move starts with
    event: usize,
    /// 0 if the AI didn't have to search, because it had one legal move or could win right away
    iterations: u32,
    seconds: f64,
}

struct Game {
    state: GameState,
    cards: Vec<Card>,
    players: Vec<Player>,
    /// What both bases start with
    base_health: i32,
    /// The human's seat, or None when two AIs play. Then whoever is watching sees both hands.
    human: Option<usize>,
    /// The AI's searches since the last answer
    searches: Vec<Search>,
}

fn main() {
    let mut lines = io::stdin().lines().map(|line| {
        let message: Value = serde_json::from_str(&line.unwrap()).expect("the message is not valid JSON");
        message
    });
    let Some(setup) = lines.next() else {
        return;
    };
    let mut game = Game::new(&setup);
    println!("{}", game.start());
    // This ends by itself when the server closes, because there are no more lines to read
    for request in lines {
        println!("{}", game.answer(&request).unwrap_or_else(|problem| json!({ "error": problem })));
    }
}

impl Game {
    fn new(setup: &Value) -> Game {
        let mut card_ids = Vec::new();
        for deck in setup["decks"].as_array().unwrap() {
            card_ids.extend(strings(deck));
        }
        // An AI that guesses decks needs every card it could guess
        for agent in setup["agents"].as_array().unwrap() {
            if agent["deck_guess"].is_object() {
                card_ids.extend(strings(&agent["deck_guess"]["cards"]));
            }
        }
        card_ids.sort();
        card_ids.dedup();
        let cards = load_cards(setup["card_file"].as_str().unwrap(), &card_ids);

        let seed = setup["seed"].as_u64().unwrap();
        let mut state = GameState::new(setup["first_player"].as_u64().unwrap() as usize, Rng::new(seed));
        state.events = Some(Vec::new());
        let base_health = setup["base_health"].as_i64().unwrap() as i32;
        let mut players = Vec::new();
        for seat in 0..2 {
            state.players[seat].base_health = base_health;
            setup_deck(&mut state, seat, &card_list(&setup["decks"][seat], &cards));
            // The game itself uses the first seed
            players.push(new_player(&setup["agents"][seat], seed + 1 + seat as u64, &cards));
        }
        let human = players.iter().position(|player| matches!(player, Player::Human));
        Game { state, cards, players, base_health, human, searches: Vec::new() }
    }

    fn start(&mut self) -> Value {
        if self.human.is_some() {
            self.play_ai_turn();
        }
        self.describe()
    }

    fn answer(&mut self, request: &Value) -> Result<Value, &'static str> {
        match request["request"].as_str() {
            Some("look") => {}
            Some("step") => {
                if self.human.is_some() {
                    return Err("Only AI vs AI games can be stepped");
                }
                if self.state.winner.is_none() {
                    self.play_ai_move();
                }
            }
            Some("finish") => {
                if self.human.is_some() {
                    return Err("Only AI vs AI games can be played to the end");
                }
                return Ok(self.finish(request["max_turns"].as_i64().unwrap() as i32));
            }
            Some("act") => {
                if self.human != Some(self.state.current_player) {
                    return Err("It's not your turn");
                }
                let wanted = json!([request["kind"], request["card_id"], request["row"], request["col"]]);
                let actions = legal_actions(&self.state, &self.cards);
                let action = actions.into_iter().find(|&action| describe_action(action, &self.cards) == wanted);
                apply_action(&mut self.state, &self.cards, action.ok_or("That move isn't allowed")?);
                self.play_ai_turn();
            }
            _ => return Err("Unknown request"),
        }
        Ok(self.describe())
    }

    /// Play the rest of a tournament game. If it passes max_turns it stops with no winner, so a stuck game can't go on
    /// forever.
    fn finish(&mut self, max_turns: i32) -> Value {
        self.state.events = None;
        while self.state.winner.is_none() && self.state.turn <= max_turns {
            self.play_ai_move();
        }
        json!({ "winner": self.state.winner, "turns": self.state.turn })
    }

    /// Play until it's the human's turn or the game is over
    fn play_ai_turn(&mut self) {
        while self.state.winner.is_none() && self.human != Some(self.state.current_player) {
            self.play_ai_move();
        }
    }

    fn play_ai_move(&mut self) {
        let action = match &mut self.players[self.state.current_player] {
            Player::Human => panic!("the human picks their own moves"),
            Player::Random(rng) => {
                let actions = legal_actions(&self.state, &self.cards);
                actions[rng.below(actions.len())]
            }
            Player::Search(agent) => {
                // The AI copies the game over and over, so leave out the list of what has happened
                let events = self.state.events.take();
                let start = Instant::now();
                let action = agent.choose_action(&self.state, &self.cards);
                let seconds = start.elapsed().as_secs_f64();
                self.state.events = events;
                // Tournament games don't record events, and nobody is watching them
                if let Some(events) = &self.state.events {
                    // Every iteration votes for one move
                    let iterations = agent.votes.iter().map(|&(_, visits)| visits).sum();
                    self.searches.push(Search { event: events.len(), iterations, seconds });
                }
                action
            }
        };
        apply_action(&mut self.state, &self.cards, action);
    }

    /// The whole answer for the page: the game now, and everything that happened since the last answer
    fn describe(&mut self) -> Value {
        let events = self.state.take_events();
        let mut shown = describe_events(&events, &self.cards);
        for (i, event) in events.iter().enumerate() {
            if let EventKind::Discard { player, .. } = event.kind {
                if self.is_ai_against_human(player) {
                    shown[i]["card_id"] = Value::Null;
                }
            }
        }
        for search in self.searches.drain(..) {
            shown[search.event]["search"] = json!({ "iterations": search.iterations, "seconds": search.seconds });
        }
        // This comes last, because each search knows its event by its position in the full list
        let mut visible = Vec::new();
        for (i, event) in events.iter().enumerate() {
            if !self.is_hidden(event) {
                visible.push(shown[i].take());
            }
        }
        json!({ "state": self.describe_state(), "events": visible })
    }

    /// The human can't see the AI cycle
    fn is_hidden(&self, event: &Event) -> bool {
        match event.kind {
            EventKind::Cycle { player, .. } => self.is_ai_against_human(player),
            _ => false,
        }
    }

    fn is_ai_against_human(&self, player: usize) -> bool {
        self.human.is_some_and(|human| human != player)
    }

    fn describe_state(&self) -> Value {
        let state = &self.state;
        let mut players = Vec::new();
        for (seat, player) in state.players.iter().enumerate() {
            let mut info = json!({
                "base_health": player.base_health,
                "mana": player.mana,
                "max_mana": player.max_mana,
                "hand_size": player.hand.len(),
            });
            if self.human.is_none_or(|human| human == seat) {
                let hand: Vec<&String> = player.hand.iter().map(|&card| &self.cards[card].card_id).collect();
                info["hand"] = json!(hand);
            }
            players.push(info);
        }

        let mut actions = Vec::new();
        if self.human == Some(state.current_player) {
            for action in legal_actions(state, &self.cards) {
                let parts = describe_action(action, &self.cards);
                actions.push(json!({"kind": parts[0], "card_id": parts[1], "row": parts[2], "col": parts[3]}));
            }
        }

        let mut cards = Map::new();
        for card in &self.cards {
            cards.insert(card.card_id.clone(), describe_card(card));
        }

        json!({
            "board": describe_board(&state.board, &self.cards),
            "frontlines": [frontline(state, 0), frontline(state, 1)],
            "players": players,
            "cards": cards,
            "current_player": state.current_player,
            "turn": state.turn,
            "winner": state.winner,
            "max_base_health": self.base_health,
            "legal_actions": actions,
        })
    }
}

fn strings(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|text| text.as_str().unwrap().to_string()).collect()
}

/// A seat without an AI is the human's
fn new_player(agent: &Value, seed: u64, cards: &[Card]) -> Player {
    match agent["name"].as_str() {
        None => Player::Human,
        Some("random") => Player::Random(Rng::new(seed)),
        Some("rust") => Player::Search(read_agent(agent, seed, cards)),
        Some(name) => panic!("unknown AI: {name}"),
    }
}
