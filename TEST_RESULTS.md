# Test results

What we've tested so far, all AI against AI with the Swarm deck. What to run next is in [TEST_PLAN.md](TEST_PLAN.md).

- **A won** shows how far off it could be from luck alone. **Clear?** is Yes when 50% is outside that range.
- Sizes are iterations per action. "6 x 43,200" is six voting trees of 43,200 each.
- Unless it says otherwise: random playouts, C = 1.4, one tree, and the same size for both sides.
- Everything up to Dec 26 was played before Demotivating Strike (now 8 damage) and Razor-Sharp Lynxes (now 6 strength,
  gains 3) were updated. Matches from Dec 27 on use the new cards and are played completely by the Rust engine.

## What we've learned

- **ISMCTS is our best search.** It beats MCTS, Greedy and Random.
- **More iterations help, but slowly.** 25 times more, from 43,200 to 1,080,000, won 65% of games.
- **Smart playouts beat random ones.**
- **A low C is better.** 0.35 beat 1.4 at full size, and 2.8 lost to 1.4.
- **Six voting trees beat one tree of the same size,** but it takes six times the work.
- **One big tree beats six voting trees** with the same total iterations.
- **Going second is better.** The first player won only about 36% of the 1,800 saved Rust games.

## Rust AI

### Shared tree or voting? (Dec 26)

Smart playouts and C = 0.35. The shared tree was played as one normal tree on one core.

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| Shared, 1,080,000 | Voting, 6 x 180,000 | 200 | 59% ± 7% | Yes |

**Could voting's extra speed make up the difference?** On six real cores, voting gets about 28% more iterations in the
same time, and this match didn't give it those. It could close some of the gap, but probably not all of it. In the
[thinking test](#does-more-thinking-help-dec-25), 25 times more iterations only won 65% of games, so 28% more should be
worth about 1 point. That's a rough guess, because that test used random playouts and C = 1.4. To check it, play the
shared tree at 1,080,000 against voting at 6 x 230,000.

### Do six voting trees beat one tree of the same size?

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 6 x 43,200 | 43,200 | 200 | 59% ± 7% | Yes |
| 6 x 4,320 | 4,320 | 96 | 47% ± 10% | No |
| 6 x 1,000 | 1,000 | 240 | 65% ± 6% | Yes |

The first is from Dec 26 and matches the web game's Python AI on six cores. The last two were quick trials with smart
playouts, and weren't saved to a file.

### Which C is best? (Dec 25 to 27)

At 1,080,000 iterations with smart playouts:

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 0.35 | 1.4 | 200 | 59% ± 7% | Yes |

It was played in two halves of 100 games, and 0.35 won 65 and then 53.

At 43,200 iterations with random playouts:

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 0.35 | 1.4 | 400 | 54% ± 5% | No |
| 0.7 | 1.4 | 400 | 53% ± 5% | No |
| 2.8 | 1.4 | 400 | 44% ± 5% | Yes |

### Does more thinking help? (Dec 25)

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 1,080,000 | 43,200 | 200 | 65% ± 7% | Yes |

### How much faster are six cores? (Dec 26)

At 1,080,000 iterations per core with smart playouts, averaged over three positions.

| | One core | Six cores | Speedup |
|---|---|---|---|
| Voting | 61,700 per second | 307,500 per second | 5.0x |
| Shared tree | 61,200 per second | 239,700 per second | 3.9x |

An earlier check on three positions gave 5.8x and 4.5x.

## Python AI

### Is each AI better than the simpler ones? (Dec 15)

At 1,400 iterations. Greedy and Random don't search.

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| Greedy | Random | 100 | 93% ± 5% | Yes |
| MCTS | Greedy | 100 | 84% ± 7% | Yes |
| ISMCTS | Greedy | 100 | 87% ± 7% | Yes |
| ISMCTS | Random | 100 | 100% | Yes |

### ISMCTS or MCTS? (Dec 12 to 17)

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| ISMCTS, 1,400 | MCTS | 100 | 52% ± 10% | No |
| ISMCTS, 10,800 | MCTS | 100 | 60% ± 10% | Yes |
| ISMCTS, 21,600 | MCTS | 100 | 55% ± 10% | No |
| **ISMCTS, all three** | **MCTS** | 300 | 56% ± 6% | Yes |
| ISMCTS, 1,400 and 10,800 | MCTS with 1 world | 200 | 62% ± 7% | Yes |

### Does more thinking help? (Dec 12 to 16)

Each size against 43,200:

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 43,200 | 700 | 100 | 81% ± 8% | Yes |
| 43,200 | 1,400 | 100 | 74% ± 9% | Yes |
| 43,200 | 2,700 | 100 | 69% ± 9% | Yes |
| 43,200 | 5,400 | 100 | 54% ± 10% | No |
| 43,200 | 10,800 | 100 | 60% ± 10% | Yes |
| 43,200 | 21,600 | 100 | 58% ± 10% | No |

Doubling the size, one step at a time:

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| 1,400 | 700 | 100 | 70% ± 9% | Yes |
| 2,700 | 1,400 | 100 | 53% ± 10% | No |
| 5,400 | 2,700 | 100 | 50% ± 10% | No |
| 10,800 | 5,400 | 100 | 52% ± 10% | No |
| 21,600 | 10,800 | 100 | 42% ± 10% | No |
| 43,200 | 21,600 | 100 | 58% ± 10% | No |

One doubling is usually too small a gain to see in 100 games, but the gains add up.

### Which playouts are best? (Dec 15 to 17)

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| Smart, 1,400 | Random | 100 | 62% ± 10% | Yes |
| Smart, 10,800 | Random | 100 | 56% ± 10% | No |
| **Smart, both** | **Random** | 200 | 59% ± 7% | Yes |
| Stop after 4 turns, 1,400 | Play to the end | 100 | 50% ± 10% | No |
| Stop after 4 turns, 8 seconds | Play to the end | 100 | 51% ± 10% | No |

The Rust AI's smart playouts also won 68% ± 12% of a quick 60-game trial at 4,320.

### Does guessing the hidden cards matter? (Dec 15 to 17)

| A | B | Games | A won | Clear? |
|---|---|---|---|---|
| MCTS with 1 world, 1,400 | MCTS with 7 worlds | 100 | 56% ± 10% | No |
| MCTS with 1 world, 10,800 | MCTS with 27 worlds | 100 | 47% ± 10% | No |
| ISMCTS that sees the opponent's hand, 10,800 | ISMCTS | 100 | 55% ± 10% | No |

## Where the numbers come from

The saved matches are in the CSV files in this folder. Three trials of 10 to 30 games are left out, because they're too
short to say anything.
