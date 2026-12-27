#!/bin/bash
# How much stronger is the AI now than the one in the report? About 4 hours.
# A is the new AI: 1080000 iterations per action, smart playouts and C = 0.35.
# B is the old AI's settings: 43200 iterations per action, random playouts and C = 1.4.
# Both use one tree on one core, so six games fit at once.
# Two halves of 100 games with different seeds, so the first half is saved if the second gets stopped.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations-a 1080000 --iterations-b 43200 \
        --playout-a smart --playout-b random --exploration-a 0.35 --exploration-b 1.4 \
        --games 100 --deck swarm --jobs 6 --out rust_new_vs_old.csv "$@"
}

run --first-seed 0
run --first-seed 100
