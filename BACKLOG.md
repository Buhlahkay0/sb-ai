# Backlog

Ideas and loose ends to come back to. Not in any particular order within a section.

## AI

- **Information Set MCTS (ISMCTS).** One tree, a fresh guessed world every iteration, so likely worlds get searched more often. A good comparison agent against the current determinize-and-vote MCTS.
- **Merge duplicate worlds.** When several guessed worlds have the same opponent hand, search them once with the combined budget.
- **Adaptive world count.** Early in a game the opponent's hand is uncertain, so more worlds help; later, fewer are needed.
- **Tune iterations per world for long thinking times.** `ITERATIONS_PER_WORLD = 200` was tuned at about 0.5 seconds per move. At 90 seconds it might be better to give each world more iterations instead of just adding worlds.
- **Turn-based time budget like Stormbound (90 seconds per turn).** The current setting is per move, and a turn is several moves. Split a per-turn budget across the turn's decisions.
- **Smarter playouts.** Random playouts are noisy. Short playouts scored by `evaluate` did worse in a quick test, but other playout policies could still help.
- **Faster `clone()`.** Share data that never changes (cards, deck lists) instead of deep-copying it.
- **Better guesses for our own never-drawn cards.** Use what we've drawn so far as evidence about the hidden opening shuffle.
- **Particle filter for the opponent's hand.** Keep many full guesses and drop the ones that can't explain what the opponent did.
- **AI thinking panel** in the web interface (top moves, visits, win chances).
- **Flat Monte Carlo agent** (about 15 lines on top of MCTS) if the report needs it.

## Engine and cards

- Real 12-card deck: structures, spells with targeting, on-play abilities, death triggers, vitality.
- Questions still open:
  - Call for Aid: name and unit type of the spawned units.
  - Vitality: does it last the rest of the game (nothing in the deck poisons)?
  - Green Prototypes: "random enemy unit" means units only, and nothing happens if there are none?
- Fuzz test: hundreds of random games, checking rules that must always hold after every move.

## Interface

- A played card lingers in the hand while its animation plays.
- The cost circle overlaps card names in the hand.
- Bigger frontend redesign.

## Housekeeping

- Card rule decisions and the real 12-card list only exist in chat notes. Put them in the repo.
- `stormbound-rules.md` says played cards return at weight 0. It's 1, matching Kitty's simulator.
- `README.md` is empty.
- Review the hidden-information commit (`f02be79`).
