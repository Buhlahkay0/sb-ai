#!/bin/bash
# How much do six voting trees add over one tree of the same size, at 43200 iterations per tree? About 1 hour.
# A is the six trees and B is the single tree, so A does six times the work.
# Random playouts and C = 1.4 match the web game's Python AI on six cores, at about 30 seconds per action in PyPy.
# Two halves of 100 games with different seeds, so the first half is saved if the second gets stopped.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament rust rust --iterations 43200 --trees-a 6 --trees-b 1 \
        --exploration 1.4 --playout random \
        --games 100 --deck swarm --jobs 6 --out rust_voting.csv "$@"
}

run --first-seed 0
run --first-seed 100
