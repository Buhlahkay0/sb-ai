use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::actions::Action;
use crate::belief::determinize;
use crate::cards::Card;
use crate::deck_guess::{DeckGuesser, GuessSettings};
use crate::playouts::{Playout, playout_move};
use crate::rng::Rng;
use crate::rules::{apply_action, legal_actions};
use crate::shared_tree::search_together;
use crate::state::GameState;

pub const EXPLORATION: f64 = 1.4;
const MAX_PLAYOUT_TURNS: i32 = 40;

/// How long to think about each action
#[derive(Clone, Copy)]
pub enum Budget {
    Iterations(u32),
    Seconds(f64),
}

/// One point in the search tree. The whole tree is one list of nodes, and nodes refer to each other by position in it.
pub struct Node {
    parent: Option<usize>,
    mover: usize,
    pub children: Vec<(Action, usize)>,
    pub visits: u32,
    wins: f64,
    available: u32,
}

impl Node {
    pub fn new(parent: Option<usize>, mover: usize) -> Node {
        Node { parent, mover, children: Vec::new(), visits: 0, wins: 0.0, available: 1 }
    }
}

pub struct IsmctsAgent {
    pub rng: Rng,
    pub budget: Budget,
    pub exploration: f64,
    pub playout: Playout,
    /// How many separate trees vote on each move. The budget is for each tree.
    pub trees: usize,
    /// How many cores to use. With voting, this changes the speed but not the move.
    pub cores: usize,
    /// Every core grows the same tree, instead of one tree each. The budget is for the whole tree.
    pub shared: bool,
    /// Keep a shared tree after the search so its depth can be measured, which takes extra time and memory
    pub keep_shared_tree: bool,
    /// How to guess the opponent's deck. None means the AI knows their deck list.
    pub deck_guess: Option<GuessSettings>,
    /// Makes up the opponent's decks for the current search. Every core shares it.
    pub guesser: Option<Arc<DeckGuesser>>,
    /// How often the last search tried each move
    pub votes: Vec<(Action, u32)>,
    /// The tree from the last search. Empty if the move didn't need one, or if several trees voted.
    pub tree: Vec<Node>,
}

impl IsmctsAgent {
    pub fn new(seed: u64, budget: Budget) -> IsmctsAgent {
        IsmctsAgent {
            rng: Rng::new(seed),
            budget,
            exploration: EXPLORATION,
            playout: Playout::Random,
            trees: 1,
            cores: 1,
            shared: false,
            keep_shared_tree: false,
            deck_guess: None,
            guesser: None,
            votes: Vec::new(),
            tree: Vec::new(),
        }
    }

    pub fn choose_action(&mut self, state: &GameState, cards: &[Card]) -> Action {
        self.votes.clear();
        self.tree.clear();
        let actions = legal_actions(state, cards);
        if actions.len() == 1 {
            return actions[0];
        }

        // The search treats a win later the same as a win now, so take an immediate win if there is one
        let player = state.current_player;
        self.guesser =
            self.deck_guess.as_ref().map(|settings| Arc::new(DeckGuesser::new(settings, state, cards, player)));
        let world = determinize(state, cards, player, self.guesser.as_deref(), &mut self.rng);
        for &action in &actions {
            let mut after = world.clone();
            apply_action(&mut after, cards, action);
            if after.winner == Some(player) {
                return action;
            }
        }

        if self.shared {
            self.search_with_shared_tree(state, cards);
        } else if self.trees > 1 {
            self.search_with_voting(state, cards);
        } else {
            self.search(state, cards);
        }
        let mut best = self.votes[0];
        for &vote in &self.votes {
            if vote.1 > best.1 {
                best = vote;
            }
        }
        best.0
    }

    /// Build one tree, guessing the hidden cards again for every iteration, and count the visits to each move
    pub fn search(&mut self, state: &GameState, cards: &[Card]) {
        let start = Instant::now();
        let mut tree = vec![Node::new(None, state.current_player)];
        let mut count = 0;
        while self.keep_searching(count, start) {
            let world = determinize(state, cards, state.current_player, self.guesser.as_deref(), &mut self.rng);
            self.run_iteration(&mut tree, world, cards);
            count += 1;
        }

        self.votes.clear();
        for &(action, child) in &tree[0].children {
            self.votes.push((action, tree[child].visits));
        }
        self.tree = tree;
    }

    /// Build several separate trees, each with its own luck, and add up their votes
    fn search_with_voting(&mut self, state: &GameState, cards: &[Card]) {
        // With more trees than cores, each core builds a few in a row, so they have to share the time
        let trees_per_core = self.trees.div_ceil(self.cores);
        let budget = match self.budget {
            Budget::Seconds(seconds) => Budget::Seconds(seconds / trees_per_core as f64),
            iterations => iterations,
        };

        let mut voters = Vec::new();
        for _ in 0..self.trees {
            let seed = self.rng.below(1 << 32) as u64;
            voters.push(self.helper(Rng::new(seed), budget));
        }

        // The scope waits here until every core is done
        thread::scope(|scope| {
            for share in voters.chunks_mut(trees_per_core) {
                scope.spawn(move || {
                    for voter in share {
                        voter.search(state, cards);
                        // Only the votes are needed now, and big trees take a lot of memory
                        voter.tree = Vec::new();
                    }
                });
            }
        });

        for voter in &voters {
            for &(action, visits) in &voter.votes {
                match self.votes.iter_mut().find(|vote| vote.0 == action) {
                    Some(vote) => vote.1 += visits,
                    None => self.votes.push((action, visits)),
                }
            }
        }
    }

    /// The first core carries on with this agent's own luck, so one core does exactly what search does.
    /// With more cores the result changes a little every time, because it depends on which core gets somewhere first.
    fn search_with_shared_tree(&mut self, state: &GameState, cards: &[Card]) {
        let mut workers = Vec::new();
        for core in 0..self.cores {
            let rng = if core == 0 { self.rng.clone() } else { Rng::new(self.rng.below(1 << 32) as u64) };
            workers.push(self.helper(rng, self.budget));
        }
        let tree = search_together(workers, state, cards);
        self.votes = tree.votes();
        if self.keep_shared_tree {
            self.tree = tree.to_nodes();
        }
    }

    /// An agent with the same settings that searches by itself on another core
    fn helper(&self, rng: Rng, budget: Budget) -> IsmctsAgent {
        let mut helper = IsmctsAgent::new(0, budget);
        helper.rng = rng;
        helper.exploration = self.exploration;
        helper.playout = self.playout;
        helper.guesser = self.guesser.clone();
        helper
    }

    fn keep_searching(&self, count: u32, start: Instant) -> bool {
        match self.budget {
            Budget::Iterations(iterations) => count < iterations,
            Budget::Seconds(seconds) => count == 0 || start.elapsed() < Duration::from_secs_f64(seconds),
        }
    }

    fn run_iteration(&mut self, tree: &mut Vec<Node>, mut state: GameState, cards: &[Card]) {
        let mut current = 0;

        while state.winner.is_none() {
            let (available, untried) = split_moves(&tree[current], legal_actions(&state, cards));
            for &(_, child) in &available {
                tree[child].available += 1;
            }

            if !untried.is_empty() {
                let action = untried[self.rng.below(untried.len())];
                let child = tree.len();
                tree.push(Node::new(Some(current), state.current_player));
                tree[current].children.push((action, child));
                apply_action(&mut state, cards, action);
                current = child;
                break;
            }

            let (action, child) = best_child(tree, &available, self.exploration);
            apply_action(&mut state, cards, action);
            current = child;
        }

        let score = self.playout_score(&mut state, cards);

        let mut next = Some(current);
        while let Some(position) = next {
            let node = &mut tree[position];
            node.visits += 1;
            node.wins += if node.mover == 0 { score } else { 1.0 - score };
            next = node.parent;
        }
    }

    /// Play to the end with random or smart moves. Returns 1 if player 0 won, 0 if player 1 won, and 0.5 if it took too long.
    pub fn playout_score(&mut self, state: &mut GameState, cards: &[Card]) -> f64 {
        let last_turn = state.turn + MAX_PLAYOUT_TURNS;
        while state.winner.is_none() && state.turn <= last_turn {
            let action = playout_move(state, cards, self.playout, &mut self.rng);
            apply_action(state, cards, action);
        }
        match state.winner {
            Some(0) => 1.0,
            Some(_) => 0.0,
            None => 0.5,
        }
    }
}

/// Split the legal moves into the ones this node has already tried and the ones it hasn't
fn split_moves(node: &Node, actions: Vec<Action>) -> (Vec<(Action, usize)>, Vec<Action>) {
    let mut available = Vec::with_capacity(actions.len());
    let mut untried = Vec::with_capacity(actions.len());
    for action in actions {
        match node.children.iter().find(|child| child.0 == action) {
            Some(&child) => available.push(child),
            None => untried.push(action),
        }
    }
    (available, untried)
}

fn best_child(tree: &[Node], children: &[(Action, usize)], exploration: f64) -> (Action, usize) {
    let mut best = children[0];
    let mut best_value = f64::NEG_INFINITY;
    for &(action, position) in children {
        let child = &tree[position];
        let value = uct(child.wins, child.visits, child.available, exploration);
        if value > best_value {
            best = (action, position);
            best_value = value;
        }
    }
    best
}

/// UCT, but measured against how often each move was available instead of how often the parent was visited
pub fn uct(wins: f64, visits: u32, available: u32, exploration: f64) -> f64 {
    let visits = visits as f64;
    wins / visits + exploration * ((available as f64).ln() / visits).sqrt()
}
