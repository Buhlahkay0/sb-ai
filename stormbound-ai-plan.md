# Stormbound AI — Project Game Plan

Nov 13, 2026 · @Blake Gabriel

## Summary

The project compares search agents on a two-player game that follows Stormbound's rules, with both players using the same 12-card deck at max level. It has two workstreams: the engine (a fast, correct simulator) and the AI (agents that search it).

**Research question:** how much do hidden hands and random draws cost a search agent, and does the cost grow as the deck gets more complex?

Decisions so far:

- **Mirror match.** Both players use one fixed 12-card deck at max level, so only 12 cards need implementing and win-rate differences come from the agents.
- **MCTS first.** Expectiminimax is added afterward as a classical comparison.
- **Two decks.** A simple deck validates the engine and agents; a complex deck is the showcase and the "new problem" for the experiments.
- **Engine built with Claude from source data.** Rules text and card data are pasted in, never recalled, and every card gets a unit test.

## Engine

The engine is a headless, seeded simulator of the core battle rules plus the 12 cards in the deck, and nothing else. Leveling, collections, the turn timer, Brawl modifiers, and any mechanic the 12 cards don't use are out of scope.

### Rules to implement

| Rule | Value |
| --- | --- |
| Board | 4 columns by 5 rows (from play; the rulebook page doesn't state it) |
| Win condition | Opponent's base health reaches 0 |
| Base health | 20 each, the maximum, to match max-level cards (proposed) |
| Mana | First player starts at 3, second player at 4; plus 1 each turn |
| Hand | 4 cards, refilled to 4 at end of turn |
| Cycle | Once per turn, swap one hand card for a draw from the deck |
| Plays per turn | Any cards the mana covers, up to 4 |
| Start of turn | Structures resolve, then units move forward one tile or attack the enemy in front |
| Placement | On or behind the frontline, the furthest row holding a friendly unit or structure |
| Played cards | Go back into the deck with their draw weight reset |

Source: [Stormbound-Kitty rulebook](https://stormbound-kitty-6jouhuujn-stormbound.vercel.app/rulebook). It also fixes the resolution orders (movement top-to-bottom and left-to-right, defender effects first), which the engine must copy exactly.

### Design

- **State.** Board grid, both base healths, mana, turn number, each player's hand, each player's deck weights, whether the cycle is used, and the random seed. Cloning it must be cheap, because search clones it constantly.
- **Atomic actions.** `play(card, tile)`, `cycle(card)`, and `end_turn`. A turn is a chain of these by the same player. This is what makes multi-card turns searchable (see AI).
- **Cards as data.** Each card is a record (cost, strength, movement, type) plus a list of effect primitives such as spawn, damage, buff, and push. The second deck is then a data file.
- **Seeded randomness.** Every random event (draws, random-target abilities) pulls from a generator stored in the state, so any game replays exactly from its seed.
- **Interface for agents.** `legal_actions()`, `apply(action)`, `is_terminal()`, `winner()`, `observation(player)`, and `determinize(player, rng)`. The last two are how agents deal with hidden hands.
- **Tests.** One unit test per card and per rule in the table, hand-checked against the real game. A fuzz test plays thousands of random games and checks invariants: mana never negative, hand never above 4, every game ends.

## Draw model

Draws are a weighted random pick where a card's weight grows every time another card is played, so cards come back in a rough cycle. The engine implements this exactly; the agent uses it to estimate hands.

```latex
w_{\text{new}} = 1.6\, w_{\text{current}} + 100
```

### How it works

1. At match start the deck is shuffled. The first card gets weight 1, and each next card gets the previous weight put through the formula: 1, 101.6, 262.56, and so on.
2. Four cards are drawn by weighted random for the opening hand.
3. Each time a card is played, every card still in the deck is put through the formula.
4. A drawn or played card has its weight reset to the minimum, so it is very unlikely to return right away.
5. Cycling is a discard into the deck followed by a draw, and it reweighs the deck like a play does.

Source: [Stormbound-Kitty drawing guide](https://stormbound-kitty-mm26dikel-stormbound.vercel.app/guides/drawing). The guide doesn't state the pick probability; the plan assumes the standard one, a card's weight divided by the total weight in the deck.

The growth is steep. A card that has sat in the deck through five plays has weight about 1,591, against 1 for a card just played. That is why the order is nearly a cycle but never guaranteed.

### What the agent can know

- **Its own hand:** exactly.
- **Any card after its first play:** its weight exactly. The reset and every later reweigh follow from public events, namely how many cards that player has played and cycled.
- **Cards not yet played:** only a distribution, because the opening shuffle is hidden.
- **The opponent's hand:** a distribution. Cards the opponent just played are almost certainly not in hand; cards unseen for a long time almost certainly are.

Uncertainty therefore shrinks as the game goes on, and the agent's hand estimates get sharp after the first pass through the deck.

### Belief tracking, in two versions

1. **Simple (build first).** Sample the opponent's hand from their 12 cards, weighted by how long ago each was last played. Cheap, roughly right.
2. **Particle filter (stretch).** Keep a few hundred candidate hidden states, each a full guess at the opponent's hand and weights. After every opponent action, drop the candidates that couldn't have produced it and resample. This uses the draw function exactly.

Comparing the two is an experiment in itself: does modeling the draw function precisely win more games?

## AI

The main agent is MCTS over atomic actions, run on several sampled versions of the hidden information, with the results combined by vote.

### How multi-card turns work

The tree doesn't treat a whole turn as one move. Each node is one decision, and the same player keeps deciding until they choose `end_turn`. Mana lives in the state, so the legal actions at any node are the cards still affordable, on each legal tile, plus the unused cycle, plus `end_turn`.

Example with 6 mana and a hand costing 2, 3, 4, and 5:

1. Root, my move, 6 mana. Options include playing the 2-cost on any legal tile.
2. I play the 2-cost. Still my move, 4 mana. The 5-cost is no longer legal.
3. I play the 4-cost. Still my move, 0 mana. Only cycle and `end_turn` remain.
4. I end the turn. Now the node belongs to the opponent, and their turn unfolds the same way.

The search finds combinations and play order by itself, because every sequence is a path in the tree. Each node records whose move it is, and selection maximizes for that player instead of flipping sides every level. The opponent's turn is searched the same way, using their sampled hand and their real mana.

The agent commits to one atomic action at a time and searches again after each, so a cycle's draw or a random ability result is used as soon as it is known.

### Handling hidden hands and randomness

1. **Sample a world.** Use the belief tracker to fix the opponent's hand, the unknown deck weights, and a seed for future random events. The game is now fully determined.
2. **Run ordinary MCTS** in that world for a share of the move's budget.
3. **Repeat** for 20 to 40 worlds.
4. **Vote.** Add up the visit counts for each root action across worlds and play the most visited.

One known weakness: inside a single world the agent "knows" future draws, so it undervalues hedging. Averaging over many worlds limits this, and the cheating agent below measures what is left.

### Details to settle while building

- **Rollouts.** Start with random play to the end of the game. If games run long, cut rollouts off after a fixed number of turns and score the position with the evaluation function.
- **Evaluation function.** Base health difference, total strength on board, and how far units have advanced. Shared by the greedy agent, rollout cutoffs, and expectiminimax.
- **Branching.** A full hand on an open board can mean dozens of actions per node. Measure it first. If it hurts, treat plays that don't interact as order-independent and search only one ordering.
- **Budget.** Fix iterations per decision, not seconds, so results reproduce across machines. Report seconds as well.

## Agents and experiments

Six agents share one interface, so every experiment is the same tournament harness with different entrants.

| Agent | What it does | Why it's in |
| --- | --- | --- |
| Random | Picks a legal action uniformly | Floor, and the fuzz tester |
| Greedy | Takes the action with the best evaluation score, one step ahead | Cheap baseline with game knowledge |
| Flat Monte Carlo | Random rollouts per action, no tree | Shows what the tree adds |
| Expectiminimax | Depth-limited search with chance nodes, on sampled worlds | Classical-search comparison from class |
| MCTS | Sampled worlds plus voting, as above | Main agent |
| Cheating MCTS | Same search, but sees the true hidden state | Upper bound; the gap to MCTS is the cost of hidden information |

### Experiments

1. **Round-robin.** Every pairing, both seats, a few hundred games each, win rates with confidence intervals.
2. **Search budget.** MCTS win rate against a fixed opponent as iterations per decision grow.
3. **Cost of hidden information.** MCTS against cheating MCTS.
4. **Belief model.** Simple sampler against particle filter, if the stretch is built.
5. **Deck complexity.** Experiments 1 to 3 again on the complex deck. Does the ranking hold, and do the gaps widen?
6. **First-player advantage.** Same agent in both seats, to check the 3-versus-4 starting mana is balanced in this setup.

## Build order and hours

The order below gives a complete, reportable project at step 5; everything after it is upside. The budget totals the 50 hours the assignment expects.

1. **Proposal (3 h).** Research question, the mirror-match setup, the agent list.
2. **Engine with the simple deck (10 h).** Core rules, draw model, 12 cards, unit tests, fuzz test.
3. **Random and greedy agents, tournament harness (3 h).** First end-to-end results; also the first real test of the engine.
4. **Literature review (8 h).** Six to eight papers: MCTS and UCT, determinization, information-set MCTS, expectiminimax, card-game AI.
5. **MCTS with the simple belief sampler, plus cheating MCTS and flat Monte Carlo (7 h).** Experiments 1 to 3 on the simple deck.
6. **Expectiminimax (3 h).**
7. **Complex deck and full experiment runs (6 h).** New cards as data, their tests, then experiments 5 and 6.
8. **Final report (10 h).**

Stretch, only with hours to spare: the particle-filter belief model, then information-set MCTS.

## Open questions

- [ ] When are the proposal, literature review, and final report due?
- [ ] Which 12 cards make up the simple deck? And a first guess at the complex deck?
- [ ] Does a drawn or played card reset to weight 0 or 1, and is the constant 100?

  Versions of the drawing guide disagree (one says reset to 0 and plus 1). The plan uses your formula and a reset to 1 until checked against the current guide.
- [ ] When the opponent cycles, can you see which card they discarded?

  This decides how much the belief tracker learns from a cycle.
- [ ] Is 20 base health right for the setup, and is the board 4 by 5?
- [ ] Python for the engine and agents, or something faster?
- [ ] Solo or with a partner?
