#!/bin/bash
# ISMCTS against itself with double the thinking.
# Seconds per turn is about iterations * 0.0016: 700 is 1.1 s, 1400 is 2.3 s, 2700 is 4.4 s, 5400 is 8.8 s, 10800 is 17.5 s, 21600 is 35 s.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament ismcts ismcts --games 100 --deck swarm --jobs 6 --cores 1 --out thinking_time.csv --iterations-a $1 --iterations-b $2
}

run 700 1400
run 1400 2700
run 2700 5400
run 5400 10800
run 10800 21600
