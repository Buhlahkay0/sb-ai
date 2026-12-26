#!/bin/bash
# Which exploration constant (C) is strongest for the Rust AI at 43200 iterations? About 2 hours.
# Each value plays 400 games against the default, 1.4. A is the value being tested.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations 43200 --exploration-a "$1" --exploration-b 1.4 \
        --playout random --games 400 --deck swarm --jobs 6 --out rust_c_values.csv
}

run 0.35
run 0.7
run 2.8
