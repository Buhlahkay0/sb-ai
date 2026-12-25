#!/bin/bash
# Rollout, hidden information and cheater comparisons at the main budget: 10800 iterations, about 17.5 s per turn.
# Each match takes about an hour, so about 5 hours in all.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament "$@" --games 100 --deck swarm --jobs 6 --cores 1
}

# Rollout policy. Smart runs at about the same speed as random, so equal iterations is equal time.
run ismcts ismcts --iterations 10800 --playout-b smart --out playouts.csv

# Cutoff 4 is about 1.2 times faster than random, so both sides get the same time limit instead of the same iterations.
# 8 seconds per action is about 12000 iterations for random playouts with 6 games running at once.
run ismcts ismcts --seconds 8 --cutoff-b 4 --out playouts.csv

# Hidden information: 1 world (one deep tree) against 27 worlds of 400 iterations each
run mcts mcts --iterations 10800 --worlds-a 1 --worlds-b 27 --out hidden_info.csv
run ismcts mcts --iterations 10800 --worlds-b 1 --out hidden_info.csv

# Cheater: ISMCTS that sees the opponent's real hand, against normal ISMCTS. The gap is what the hidden cards cost.
run cheater ismcts --iterations 10800 --out cheating.csv
