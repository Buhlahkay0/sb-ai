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
process, the original way. In the tournament it's the last option, and leaving it out means 1:

```bash
.venv/bin/python -m harness.tournament mcts greedy 4 1 swarm swarm 6
```
