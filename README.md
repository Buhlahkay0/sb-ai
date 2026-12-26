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

### Decks

Each JSON file in `data/decks` shows up in the menu. A deck is any 12 finished cards from `data/all_cards.json`, and it
can set levels for its cards:

```json
{
    "name": "My deck",
    "cards": ["doppelbocks:3", "gifted_recruits", "..."]
}
```

Here Doppelbocks is always level 3, and Gifted Recruits uses the card level picked in the menu. The Python engine only
has the cards in `data/cards.json`, so decks with other cards don't work in the tournament.

## Speed switches

Both can be turned off on their own. These are for the tournament, and the web game only uses Rust.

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

```bash
.venv/bin/python -m harness.tournament mcts mcts --games 100 --worlds 12 --iterations-a 2000 --iterations-b 4000 --deck swarm --jobs 6 --out results.csv
```

- `--iterations`, `--seconds`, `--worlds` and `--deck` set both agents. Add `-a` or `-b` to set just one.
- `--jobs 6` plays 6 games at once, with the same results as one at a time. It needs `--cores 1`.
- `--out` adds the match's results as a row in a CSV file.
- `--playout`, `--greedy-chance`, `--cutoff` and `--exploration` change how `ismcts` searches (also with `-a` or `-b`).
  `rust` only has `--exploration` (0.35 unless you set it) and the `smart` (default) and `random` playouts.
- With `--cores 6`, the same seed can give different `rust` moves, because it depends on which core gets somewhere
  first.
- `--trees 6` makes 6 separate `rust` trees vote on each move instead, and `--iterations` is then for each tree. The
  move is the same however many cores build them, so `--trees 6 --cores 1 --jobs 6` tests six-core voting.
