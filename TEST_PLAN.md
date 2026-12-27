# Test plan

What we want to find out about the Rust AI, what we know so far, and what to run next.
Every match is Rust against Rust with the Swarm deck. All but match 1 play six games at a time, one core per game.

## Thinking time

The limit is **70 seconds per turn**. For a turn that takes 70 seconds on average, on one core:

| Measured | Iterations per action |
|---|---|
| Dec 25, before mimalloc, random playouts | about 1,300,000 (we used 1,080,000, which averaged 58 seconds) |
| Dec 25, with mimalloc, smart playouts | **about 1,500,000** |

- Six cores do about 5.8 times as much work as one with root voting, and about 4.5 times with a shared tree.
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

## What matters most

1. **Compare the two kinds of tree first,** root voting against the shared tree, both with the default C of 1.4.
2. **Then find the best C for each kind.** The best value may not be the same for both. A low C might help voting more,
   because each of its trees is smaller and the other trees can outvote a mistake.
3. **If the first comparison was close, play it again** with each kind using its own best C.

## To run tonight (Dec 25)

About 8 hours in all, in this order. A is the first agent. With 400 games the result can be off by about 5 points, and
with 200 by 7.

| # | A | B | Games | Time | Question |
|---|---|---|---|---|---|
| 1 | shared tree, 6 cores | 6 trees, 6 cores | 200 | 1 h 15 min | Which kind of tree is better with the same thinking time? |
| 2 | smart playouts | random playouts | 400 | 25 min | Should smart be the default? |
| 3 | 6 trees of 43,200 | 1 tree of 43,200 | 400 | 1 h 20 min | How much do six cores help? |
| 4 | 6 trees of 43,200 | 1 tree of 259,200 | 400 | 2 h 15 min | How good could a shared tree be with no waiting? |
| 5 | C = 0.35, 6 trees | C = 1.4, 6 trees | 200 | 1 h 10 min | Does a low C suit voting? |
| 6 | C = 0.7, 6 trees | C = 1.4, 6 trees | 200 | 1 h 10 min | Same, with a milder value |
| 7 | 6 trees | 1 tree | 400 at each size | 30 min | Does voting help less as trees get bigger? |

- Match 1 gives both sides 0.55 seconds per action, which is about 43,200 iterations per tree for voting. It plays one
  game at a time with all six cores, so nothing else should be running.
- Match 2 is at 43,200 iterations. Matches 5 and 6 are at 43,200 per tree.
- Match 7 is at 1,000, 4,320 and 10,800, and match 3 adds the 43,200 point.
- Every match except 2 uses smart playouts, so they assume smart wins match 2.

Match 1 is:

```
.venv-pypy/bin/python -m harness.tournament rust rust --trees-b 6 --exploration 1.4 --deck swarm --cores 6 --seconds 0.55 --playout smart --games 200 --out rust_shared.csv
```

The others all start with this:

```
.venv-pypy/bin/python -m harness.tournament rust rust --exploration 1.4 --deck swarm --jobs 6
```

and then add:

| # | Options |
|---|---|
| 2 | `--iterations 43200 --playout-a smart --playout-b random --games 400 --out rust_playouts.csv` |
| 3 | `--iterations 43200 --trees-a 6 --playout smart --games 400 --out rust_voting.csv` |
| 4 | `--iterations-a 43200 --trees-a 6 --iterations-b 259200 --playout smart --games 400 --out rust_voting.csv` |
| 5 | `--iterations 43200 --trees 6 --exploration-a 0.35 --exploration-b 1.4 --playout smart --games 200 --out rust_voting_c.csv` |
| 6 | `--iterations 43200 --trees 6 --exploration-a 0.7 --exploration-b 1.4 --playout smart --games 200 --out rust_voting_c.csv` |
| 7 | `--iterations 1000 --trees-a 6 --playout smart --games 400 --out rust_voting.csv`, then again with 4320 and 10800 |

## To run later

- **More C values for root voting.** Tonight only covers 0.35 and 0.7. Try values like 0.2, 0.5, 1.0 and 2.0 too, then
  play more games around whichever does best.
- **The best C for the shared tree.** Test the same values. One big tree of 259,200 on one core can stand in for it, so
  six games can run at once. Check the winner on the real shared tree.
- **Voting at the full 70 seconds.** If match 7 shows voting fading, check 6 trees against 1 at about 200,000 per tree
  (200 games, about 3 hours) before the full 1,500,000 (100 games, about 11 hours).
- **Smart playouts at the full 70 seconds.** They won by less at 10,800 iterations than at 1,400 in Python.
- **C again after the full card set.** New cards could change the best value.
- **Games against strong players.** This is the only real test of how strong it is.

## Results so far

| Match | Games | A won |
|---|---|---|
| 1,080,000 vs 43,200 iterations | 200 | 65% ± 7% |
| C = 0.35 vs 1.4, one tree of 1,080,000, smart playouts | 200 | 59% ± 7% |
| C = 0.35 vs 1.4, one tree of 43,200 | 400 | 54% ± 5% |
| C = 0.7 vs 1.4, one tree of 43,200 | 400 | 53% ± 5% |
| C = 2.8 vs 1.4, one tree of 43,200 | 400 | 44% ± 5% |
| Smart vs random playouts, 4,320 | 60 | 68% ± 12% |
| 6 trees vs 1, 1,000 per tree | 240 | 65% ± 6% |
| 6 trees vs 1, 4,320 per tree | 96 | 47% ± 10% |
| Shared tree vs 6 trees, 0.1 seconds, 6 cores each | 30 | 47% ± 18% |

The C matches at 43,200 used random playouts. The last four were quick trials and weren't saved to a file.

How far ahead the search looks, in actions, at C = 1.4 with random playouts (`experiments/rust_tree_depth.py`):

| Iterations | Total | AI's turn | Opponent's reply | AI's next turn |
|---|---|---|---|---|
| 43,200 | 4.9 | 3.3 | 1.6 | 0.1 |
| 1,080,000 | 6.5 | 3.5 | 2.6 | 0.4 |

### Shared tree against root voting

With the same thinking time on six cores and smart playouts, averaged over 6 positions. Each voting tree is a normal tree,
so voting is only as deep as one of its trees. The shared tree gets fewer iterations than six voting trees put together,
because its cores have to wait for each other.

| Thinking time | C | One voting tree | Shared tree |
|---|---|---|---|
| Short | 0.35 | 6.0 | 6.9 |
| | 0.7 | 5.6 | 6.4 |
| | 1.4 | 5.2 | 6.1 |
| Long | 0.35 | 8.3 | 9.9 |
| | 0.7 | 7.3 | 8.1 |
| | 1.4 | 7.0 | 6.9 |

- Short is 43,200 iterations per voting tree and 205,000 for the shared tree. Long is 1,080,000 and 5,100,000.
- The last row is low because of one late-game position, where a bigger search spreads out over more moves instead of
  going deeper. A normal tree of 5,100,000 does the same. Without the late positions it's 6.7 against 7.6.
- On four positions, a shared tree and a normal tree of the same size were within half an action of each other, so
  one big tree is a good stand-in for a shared tree.
