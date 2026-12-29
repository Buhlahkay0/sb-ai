//! One search tree that several cores grow at the same time.
//!
//! Every spot in the tree has a lock, so only one core can use that spot at a time. The slow parts, which are guessing
//! the hidden cards and playing to the end, need no lock at all.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

use crate::actions::Action;
use crate::belief::determinize;
use crate::cards::Card;
use crate::ismcts::{Budget, IsmctsAgent, Node, uct};
use crate::rules::{apply_action, legal_actions};
use crate::state::GameState;

/// One spot in the tree. Arc lets several cores hold on to the same spot.
#[derive(Default)]
struct Spot {
    moves: Mutex<Moves>,
}

/// Every move that has been tried from a spot
#[derive(Default)]
struct Moves {
    list: Vec<Move>,
    /// Where each move is in the list, sorted by move so it's quick to find. When the opponent's deck is a guess, one
    /// spot can have thousands of moves.
    positions: Vec<(u32, u32)>,
}

/// A move that has been tried from a spot, and the spot it leads to once a second iteration goes that way
struct Move {
    action: Action,
    visits: u32,
    wins: f64,
    available: u32,
    next: Option<Arc<Spot>>,
}

/// A finished tree
pub struct SharedTree {
    root: Arc<Spot>,
}

impl SharedTree {
    /// How often each move was tried
    pub fn votes(&self) -> Vec<(Action, u32)> {
        lock(&self.root).list.iter().map(|tried| (tried.action, tried.visits)).collect()
    }

    /// The same tree in the form the normal search uses, so its depth can be measured
    pub fn to_nodes(&self) -> Vec<Node> {
        let mut nodes = vec![Node::new(None, 0)];
        let mut waiting = vec![(self.root.clone(), 0)];
        while let Some((spot, position)) = waiting.pop() {
            for tried in lock(&spot).list.iter() {
                let child = nodes.len();
                let mut node = Node::new(Some(position), 0);
                node.visits = tried.visits;
                nodes.push(node);
                nodes[position].children.push((tried.action, child));
                if let Some(next) = &tried.next {
                    waiting.push((next.clone(), child));
                }
            }
        }
        nodes
    }
}

/// Grow one tree with every core
pub fn search_together(workers: Vec<IsmctsAgent>, state: &GameState, cards: &[Card]) -> SharedTree {
    let start = Instant::now();
    let root = Arc::new(Spot::default());
    let started = AtomicU32::new(0);

    // The scope waits here until every core is done
    thread::scope(|scope| {
        for mut worker in workers {
            let (root, started) = (&root, &started);
            scope.spawn(move || {
                while keep_searching(worker.budget, started.fetch_add(1, Ordering::Relaxed), start) {
                    run_iteration(root, &mut worker, state, cards);
                }
            });
        }
    });

    SharedTree { root }
}

/// The iterations are for the whole tree, so the cores share one count of how many were started
fn keep_searching(budget: Budget, started: u32, start: Instant) -> bool {
    match budget {
        Budget::Iterations(iterations) => started < iterations,
        Budget::Seconds(seconds) => started == 0 || start.elapsed().as_secs_f64() < seconds,
    }
}

fn run_iteration(root: &Arc<Spot>, worker: &mut IsmctsAgent, state: &GameState, cards: &[Card]) {
    let mut world = determinize(state, cards, state.current_player, worker.guesser.as_deref(), &mut worker.rng);
    let mut spot = root.clone();
    let mut path = Vec::new();

    while world.winner.is_none() {
        let actions = legal_actions(&world, cards);
        let (position, action, next) = choose_move(&mut lock(&spot), actions, worker);
        path.push((spot, position, world.current_player));
        apply_action(&mut world, cards, action);
        match next {
            Some(next) => spot = next,
            None => break,
        }
    }

    let score = worker.playout_score(&mut world, cards);
    for (spot, position, mover) in path {
        lock(&spot).list[position].wins += if mover == 0 { score } else { 1.0 - score };
    }
}

/// Pick a move and count the visit right away, before knowing who wins. Until the result is in it looks like a loss,
/// which steers the other cores toward different moves. This is called virtual loss.
/// A move that was never tried before leads nowhere yet, so the iteration leaves the tree there.
fn choose_move(moves: &mut Moves, actions: Vec<Action>, worker: &mut IsmctsAgent) -> (usize, Action, Option<Arc<Spot>>) {
    let mut best = None;
    let mut best_value = f64::NEG_INFINITY;
    let mut untried = Vec::new();
    for action in actions {
        let Ok(place) = moves.positions.binary_search_by_key(&action.number(), |&(number, _)| number) else {
            untried.push(action);
            continue;
        };
        let position = moves.positions[place].1 as usize;
        let tried = &mut moves.list[position];
        tried.available += 1;
        let value = uct(tried.wins, tried.visits, tried.available, worker.exploration);
        if value > best_value {
            best = Some(position);
            best_value = value;
        }
    }

    if !untried.is_empty() {
        let action = untried[worker.rng.below(untried.len())];
        let position = moves.list.len();
        let place = moves.positions.partition_point(|&(number, _)| number < action.number());
        moves.positions.insert(place, (action.number(), position as u32));
        moves.list.push(Move { action, visits: 1, wins: 0.0, available: 1, next: None });
        return (position, action, None);
    }

    let position = best.expect("there is always a legal move");
    let chosen = &mut moves.list[position];
    chosen.visits += 1;
    let next = chosen.next.get_or_insert_default().clone();
    (position, chosen.action, Some(next))
}

fn lock(spot: &Spot) -> MutexGuard<'_, Moves> {
    // Another core is only here for a moment, so keep checking instead of going to sleep, which is much slower
    for _ in 0..10_000 {
        if let Ok(moves) = spot.moves.try_lock() {
            return moves;
        }
        std::hint::spin_loop();
    }
    spot.moves.lock().unwrap()
}
