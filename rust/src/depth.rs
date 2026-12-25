//! How far ahead a finished search tree looks, as the number of actions it plans in each turn.
//! Every list here has 4 numbers: the turn being played now, the opponent's reply, the player's next turn, and later.
//! Ending the turn counts as an action.
use serde_json::{Value, json};

use crate::actions::Action;
use crate::ismcts::Node;

/// The main line follows the most tried move at every step, until a move was tried fewer times than this
const MAIN_LINE_VISITS: u32 = 100;

/// A path through the tree: how many actions it has in each turn, and the turn its next action is made in
#[derive(Clone, Copy)]
struct Path {
    actions: [u32; 4],
    turn: usize,
}

impl Path {
    fn new() -> Path {
        Path { actions: [0; 4], turn: 0 }
    }

    fn add(&mut self, action: Action) {
        self.actions[self.turn] += 1;
        if action == Action::EndTurn {
            self.turn = (self.turn + 1).min(3);
        }
    }

    fn length(&self) -> u32 {
        self.actions.iter().sum()
    }
}

pub fn measure_depth(tree: &[Node]) -> Value {
    let mut iterations = 0.0;
    let mut total = [0.0; 4];
    let mut ended_in = [0.0; 4];
    let mut deepest = Path::new();

    let mut waiting = vec![(0, Path::new())];
    while let Some((position, path)) = waiting.pop() {
        for &(action, child) in &tree[position].children {
            let mut longer = path;
            longer.add(action);

            // The iterations that stopped here instead of going deeper, so random moves took over
            let mut stopped = tree[child].visits;
            for &(_, grandchild) in &tree[child].children {
                stopped -= tree[grandchild].visits;
            }
            let stopped = stopped as f64;
            iterations += stopped;
            ended_in[path.turn] += stopped;
            for turn in 0..4 {
                total[turn] += stopped * longer.actions[turn] as f64;
            }
            if longer.length() > deepest.length() {
                deepest = longer;
            }
            waiting.push((child, longer));
        }
    }

    json!({
        "average": total.map(|actions| actions / iterations),
        "main_line": main_line(tree).actions,
        "deepest": deepest.actions,
        "ended_in": ended_in.map(|count| count / iterations),
    })
}

fn main_line(tree: &[Node]) -> Path {
    let mut path = Path::new();
    let mut position = 0;
    while let Some(&(action, child)) = tree[position].children.iter().max_by_key(|child| tree[child.1].visits) {
        if tree[child].visits < MAIN_LINE_VISITS {
            break;
        }
        path.add(action);
        position = child;
    }
    path
}
