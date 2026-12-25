#!/bin/bash
# ISMCTS against MCTS with the same iterations: at the plateau (1400, about 2.3 s per turn) and high (21600, about 35 s per turn).
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament ismcts mcts --games 100 --deck swarm --jobs 6 --cores 1 --out ismcts.csv --iterations $1
}

run 1400
run 21600
