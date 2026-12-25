# Test plan

What we want to find out about the Rust AI, what we know so far, and what to run next.
Every match is Rust against Rust with the Swarm deck, six games at a time, one core per game.

## Thinking time

The limit is **70 seconds per turn**. For a turn that takes 70 seconds on average, on one core:

| Measured | Iterations per action |
|---|---|
| Dec 25, before mimalloc, random playouts | about 1,300,000 (we used 1,080,000, which averaged 58 seconds) |
| Dec 25, with mimalloc, smart playouts | **about 1,500,000** |

- Six cores do about 5.8 times as much work as one.
- That's an average. At 1,500,000, about 1 turn in 10 would take over 100 seconds, and the longest about 145. Real games
  need a clock for the whole turn, because Stormbound's turn timer is 90 seconds.

### How the 1,500,000 was measured

This is an estimate, scaled up from smaller searches:

- 18 games of the Rust AI against itself, at 108,000 iterations per action with smart playouts, six games at a time.
- 294 turns, with 3.9 actions per turn, counting ending the turn. The average turn took 4.6 seconds, 1 in 10 took over
  6.6, and the longest took 9.5.
- Bigger trees are a bit slower. On 12 positions, speed went from 70,000 iterations per second at 108,000 iterations to
  64,000 at 1,350,000, so the estimate allows for that.

### More timing work to do

- **Measure 1,500,000 directly** in a few full games, instead of scaling up.
- **Measure six cores on one move** in full games. The 5.8 times came from three positions.
- **Find out which turns are slow,** early or late in a game, and why. It matters for splitting up the time in a turn.
- **Compare smart and random playouts in full games.** The old and new numbers above used different playouts, so they
  don't show how much mimalloc alone helped.
- **Decide how a whole-turn clock should work.** The AI doesn't know ahead of time how many actions a turn will have.

## To run tonight (Dec 25)

About 6.5 hours in all. A is the first agent. With 400 games the result can be off by about 5 points, and with 200 by 7.

| # | A | B | Games | Time | Question |
|---|---|---|---|---|---|
| 1 | smart playouts | random playouts | 400 | 25 min | Should smart be the default? |
| 2 | 6 trees of 43,200 | 1 tree of 43,200 | 400 | 1 h 20 min | How much do six cores help? |
| 3 | 6 trees of 43,200 | 1 tree of 259,200 | 400 | 2 h 15 min | How good could a shared tree be? |
| 4 | C = 0.35, 6 trees | C = 1.4, 6 trees | 200 | 1 h 10 min | Does a low C suit voting? |
| 5 | C = 0.7, 6 trees | C = 1.4, 6 trees | 200 | 1 h 10 min | Same, with a milder value |
| 6 | 6 trees | 1 tree | 400 at each size | 30 min | Does voting help less as trees get bigger? |

Match 1 is at 43,200 iterations. Matches 4 and 5 are at 43,200 per tree. Match 6 is at 1,000, 4,320 and 10,800, and match 2
adds the 43,200 point. Matches 2 to 6 use smart playouts, so they assume smart wins match 1.

Every command starts with this:

```
.venv-pypy/bin/python -m harness.tournament rust rust --deck swarm --jobs 6
```

and then adds:

| # | Options |
|---|---|
| 1 | `--iterations 43200 --playout-a smart --playout-b random --games 400 --out rust_playouts.csv` |
| 2 | `--iterations 43200 --trees-a 6 --playout smart --games 400 --out rust_voting.csv` |
| 3 | `--iterations-a 43200 --trees-a 6 --iterations-b 259200 --playout smart --games 400 --out rust_voting.csv` |
| 4 | `--iterations 43200 --trees 6 --exploration-a 0.35 --exploration-b 1.4 --playout smart --games 200 --out rust_voting_c.csv` |
| 5 | `--iterations 43200 --trees 6 --exploration-a 0.7 --exploration-b 1.4 --playout smart --games 200 --out rust_voting_c.csv` |
| 6 | `--iterations 1000 --trees-a 6 --playout smart --games 400 --out rust_voting.csv`, then again with 4320 and 10800 |

## To run later

- **Voting at the full 70 seconds.** If match 6 shows voting fading, check 6 trees against 1 at about 200,000 per tree
  (200 games, about 3 hours) before the full 1,500,000 (100 games, about 11 hours).
- **Smart playouts at the full 70 seconds.** They won by less at 10,800 iterations than at 1,400 in Python.
- **The shared tree, once it's built.** Play it against root voting with the same thinking time, each with its best C.
- **C again after the full card set.** New cards could change the best value.
- **Games against strong players.** This is the only real test of how strong it is.

## Results so far

| Match | Games | A won |
|---|---|---|
| 1,080,000 vs 43,200 iterations | 200 | 65% ± 7% |
| C = 0.35 vs 1.4, one tree of 43,200 | 400 | 54% ± 5% |
| C = 0.7 vs 1.4, one tree of 43,200 | 400 | 53% ± 5% |
| C = 2.8 vs 1.4, one tree of 43,200 | 400 | 44% ± 5% |
| Smart vs random playouts, 4,320 | 60 | 68% ± 12% |
| 6 trees vs 1, 1,000 per tree | 240 | 65% ± 6% |
| 6 trees vs 1, 4,320 per tree | 96 | 47% ± 10% |

The C matches used random playouts. The last three were quick trials and weren't saved to a file.

How far ahead the search looks, in actions, at C = 1.4 with random playouts (`experiments/rust_tree_depth.py`):

| Iterations | Total | AI's turn | Opponent's reply | AI's next turn |
|---|---|---|---|---|
| 43,200 | 4.9 | 3.3 | 1.6 | 0.1 |
| 1,080,000 | 6.5 | 3.5 | 2.6 | 0.4 |
