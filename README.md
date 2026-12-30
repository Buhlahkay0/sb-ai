# SB-AI

## Running

The web game runs on the Rust engine, so build that first, and again whenever the Rust code changes:

```bash
cargo build --release --manifest-path rust/Cargo.toml
```

Then start the game server and the web interface in two terminals, and open http://localhost:5173.

```bash
.venv/bin/python server.py
npm --prefix web run dev
```

Each AI thinks about an action for either a number of seconds or a number of iterations, picked in the menu. Two AIs can
have different limits, like 1 second against 300,000 iterations. During a game, the AI thinking box shows both numbers
for every action.

### Decks

Each JSON file in `data/decks` shows up in the menu. A deck is any 12 finished cards from `data/all_cards.json`, and it
can set levels for its cards:

```json
{
    "name": "My deck",
    "cards": ["doppelbocks:3", "gifted_recruits", "..."]
}
```

Here Doppelbocks is always level 3, and Gifted Recruits uses the card level picked in the menu. The same decks work in
the tournament, where `--card-level` sets the level.

## Speed switches

The first two are for the older AIs, which are only in Python. Both can be turned off on their own.

**PyPy** (about 2x faster once warmed up). Use `.venv-pypy/bin/python` instead of `.venv/bin/python`. Nothing in the
code changes. To set PyPy up again:

```bash
uv venv .venv-pypy --python pypy3.11
uv pip install --python .venv-pypy/bin/python -r requirements.txt
```

**Multiprocessing** (about 5.5x faster with 6 cores). Set `--cores`. Leaving it out means 1, which
searches in a single process.

**Rust** (about 28x faster than PyPy on one core). Choose the `rust` AI, which is `ismcts` written in Rust.
All the cores grow one tree together, with smart playouts and C = 0.35. It needs the same build as the web game.

## Tournament

Plays agent A against agent B (`random`, `greedy`, `mcts`, `ismcts`, `cheater` or `rust`), swapping seats each game. `--help` lists every option.

Matches between `rust` and `random` are played by the Rust engine, the same one the web game uses, so they can use every
finished card. The other AIs only exist in Python, so their matches use the Python engine. It only has the cards in
`data/cards.json`, which are the Starter cards at level 1 and the Swarm cards at level 5.

```bash
.venv/bin/python -m harness.tournament rust rust --games 100 --iterations 43200 --exploration-b 1.4 --deck swarm --jobs 6 --out results.csv
.venv/bin/python -m harness.tournament mcts mcts --games 100 --worlds 12 --iterations-a 2000 --iterations-b 4000 --deck swarm --jobs 6 --out results.csv
```

- `--iterations`, `--seconds`, `--worlds` and `--deck` set both agents. Add `-a` or `-b` to set just one.
- `--card-level` (default 5) is for cards that don't have a level in the deck file, and `--base-health` (default 20) is
  what both bases start with. Both are the same for each side, and only work in the Rust engine.
- `--jobs 6` plays 6 games at once, with the same results as one at a time. It needs `--cores 1`.
- `--out` adds the match's results as a row in a CSV file.
- `--playout`, `--greedy-chance`, `--cutoff` and `--exploration` change how `ismcts` searches (also with `-a` or `-b`).
  `rust` only has `--exploration` (0.35 unless you set it) and the `smart` (default) and `random` playouts.
- `--guess-deck` hides the opponent's deck list from `rust`, so it only sees their faction and has to guess the cards
  they haven't played. Add `-a` or `-b` for just one side. The settings are in `data/deck_guess.json`: which mana curve
  to use, how much each card they play takes off it, and how popular each card is.
- `--guess-level 4` is the level `rust` expects for the cards it guesses. Leave it out to use the match's card level.
  Cards they have already played always use their real level.
- With `--cores 6`, the same seed can give different `rust` moves, because it depends on which core gets somewhere
  first.
- `--trees 6` makes 6 separate `rust` trees vote on each move instead, and `--iterations` is then for each tree. The
  move is the same however many cores build them, so `--trees 6 --cores 1 --jobs 6` tests six-core voting.

## Real game

`real_game/` is the start of a program that plays the real Stormbound. So far it recognizes which screen the game is
on, when a match starts, both factions, whether the game history is open, both players' mana and base health, the cards
in our hand, and when it's ready for the next move. When a card is open, it reads which card it is, whose it is,
its level, its strength and its status effects. It can also read the whole board by clicking each tile that has
something on it, and keep track of the cards the opponent has played from the game
history. It can play or cycle a card and end the turn when you tell it to.

```bash
.venv/bin/python -m real_game.watch
.venv/bin/python -m real_game.play
.venv/bin/python -m real_game.board
.venv/bin/python -m real_game.history
.venv/bin/python -m real_game.moves play doppelbocks 4 1
.venv/bin/python -m real_game.moves cycle doppelbocks
.venv/bin/python -m real_game.moves end
.venv/bin/python -m real_game.think --deck pillar
```

- `watch` prints what it sees and never clicks.
- `play` uses the real mouse. So far it only waits for a match, reads the factions and opens the game history. To stop
  it, press Ctrl+C or push the mouse into a corner of the main screen.
- `board` uses the real mouse to read the board once and print it. It has to be your turn.
- `history` uses the real mouse to read the opponent's cards in the game history once and print them. It has to be your
  turn.
- `moves` uses the real mouse to play a card on a row and column, cycle a card or end the turn. Row 0 is the enemy's
  side.
- `think` uses the real mouse to read everything, and prints the move the AI would make without making it. `--deck` has
  to be the deck you're playing.

Run the game in fullscreen on a 1920x1080 monitor. On a Mac, the app you run this from needs permission in System
Settings > Privacy & Security: Screen Recording for all of them, and Accessibility for everything except
`watch`.
