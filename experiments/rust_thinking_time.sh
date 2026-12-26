#!/bin/bash
# Does 25 times more thinking make the Rust AI stronger? About 4.5 hours.
# 43200 iterations is about 70 s per turn in PyPy, and 1080000 is about 70 s per turn in Rust, both on one core.
# Two halves of 100 games with different seeds, so the first half is saved if the second gets stopped.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations-a 43200 --iterations-b 1080000 \
        --exploration 1.4 --playout random --games 100 --deck swarm --jobs 6 --out rust_thinking_time.csv "$@"
}

run --first-seed 0
run --first-seed 100
