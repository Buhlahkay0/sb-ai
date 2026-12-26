#!/bin/bash
# Is one shared tree or six voting trees stronger, with 1080000 iterations per action in total? About 7.5 hours.
# A is the shared tree, run as one normal tree on one core. It searches about the same way, and six games fit at once.
# B is voting, with 180000 iterations for each of its six trees.
# Two halves of 100 games with different seeds, so the first half is saved if the second gets stopped.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations-a 1080000 --trees-a 1 \
        --iterations-b 180000 --trees-b 6 --exploration 0.35 --playout smart \
        --games 100 --deck swarm --jobs 6 --out rust_shared_vs_voting.csv "$@"
}

run --first-seed 0
run --first-seed 100
