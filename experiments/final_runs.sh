#!/bin/bash
# Every remaining experiment for the report. Short runs first (about 1 hour), then the 70-second anchor (about 7.5 hours).
# 1400 iterations is about 2.3 s per turn; 43200 is about 70 s per turn.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament "$@" --games 100 --deck swarm --jobs 6 --cores 1
}

# Baselines: does each agent beat the simpler ones?
run greedy random --out baselines.csv
run mcts greedy --iterations 1400 --out baselines.csv
run ismcts greedy --iterations 1400 --out baselines.csv
run ismcts random --iterations 1400 --out baselines.csv

# Hidden information: one guessed world against an ensemble of guesses
run mcts mcts --iterations 1400 --worlds-a 1 --out hidden_info.csv
run ismcts mcts --iterations 1400 --worlds-b 1 --out hidden_info.csv

# Rollout policy: random playouts against smart and against cutoff 4
run ismcts ismcts --iterations 1400 --playout-b smart --out playouts.csv
run ismcts ismcts --iterations 1400 --cutoff-b 4 --out playouts.csv

# Thinking time against the 70-second anchor
run ismcts ismcts --iterations-a 2700 --iterations-b 43200 --out thinking_time.csv
run ismcts ismcts --iterations-a 5400 --iterations-b 43200 --out thinking_time.csv
run ismcts ismcts --iterations-a 10800 --iterations-b 43200 --out thinking_time.csv
run ismcts ismcts --iterations-a 700 --iterations-b 43200 --out thinking_time.csv
