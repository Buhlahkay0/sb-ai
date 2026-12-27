#!/bin/bash
# Is C = 0.35 better than C = 1.4 at 1080000 iterations per action? About 7.5 hours.
# A is 0.35 and B is 1.4. Both use smart playouts and one tree on one core, so six games fit at once.
# Two halves of 100 games with different seeds, so the first half is saved if the second gets stopped.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations 1080000 --exploration-a 0.35 --exploration-b 1.4 \
        --playout smart --games 100 --deck swarm --jobs 6 --out rust_c_full_size.csv "$@"
}

run --first-seed 0
run --first-seed 100
