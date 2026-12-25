# SB-AI

## Running

Start the game server and the web interface in two terminals, then open http://localhost:5173.

```bash
.venv/bin/python server.py
npm --prefix web run dev
```

## Speed switches

Both can be turned off on their own.

**PyPy** (about 2x faster once warmed up). Start the server with the PyPy environment instead:

```bash
.venv-pypy/bin/python server.py
```

To go back, start it with `.venv/bin/python` again. Nothing in the code changes. To set PyPy up again:

```bash
uv venv .venv-pypy --python pypy3.11
uv pip install --python .venv-pypy/bin/python -r requirements.txt
```

**Multiprocessing** (about 5.5x faster with 6 cores). Set **Cores** in the menu. 1 searches in a single
process, the original way. In the tournament it's `--cores` (leaving it out means 1).

**Rust** (about 28x faster than PyPy on one core). Choose the `rust` AI, which is `ismcts` written in Rust. It only
knows the Swarm deck so far. With more than one core, each core builds its own tree and the trees vote on the move.
`rust_shared` is the same AI, but all the cores grow one tree together. Build it first, and again whenever the Rust code changes:

```bash
cargo build --release --manifest-path rust/Cargo.toml
```

## Tournament

Plays agent A against agent B (`random`, `greedy`, `mcts`, `ismcts`, `cheater`, `rust` or `rust_shared`), swapping seats each game. `--help` lists every option.

```bash
.venv/bin/python -m harness.tournament mcts mcts --games 100 --worlds 12 --iterations-a 2000 --iterations-b 4000 --deck swarm --jobs 6 --out results.csv
```

- `--iterations`, `--seconds`, `--worlds` and `--deck` set both agents. Add `-a` or `-b` to set just one.
- `--jobs 6` plays 6 games at once, with the same results as one at a time. It needs `--cores 1`.
- `--out` adds the match's results as a row in a CSV file.
- `--playout`, `--greedy-chance`, `--cutoff` and `--exploration` change how `ismcts` searches (also with `-a` or `-b`).
  `rust` only has `--exploration` and the `random` and `smart` playouts.
- `--trees 6` makes 6 separate `rust` trees vote on each move, and `--iterations` is then for each tree. The move is the
  same however many cores build them, so `--trees 6 --cores 1 --jobs 6` tests six-core strength.
- `rust_shared` needs the real cores, so test it with `--cores 6 --jobs 1`, and use `--seconds` for a fair comparison.
  The same seed can give different moves, because it depends on which core gets somewhere first.
