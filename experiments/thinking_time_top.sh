#!/bin/bash
# The top of the thinking-time ladder, then the plateau (1400) against the top rung.
# Seconds per turn is about iterations * 0.0016: 1400 is 2.3 s, 10800 is 17.5 s, 21600 is 35 s, 43200 is 70 s.
caffeinate -i -w $$ &

run() {
    .venv-pypy/bin/python -m harness.tournament ismcts ismcts --games 100 --deck swarm --jobs 6 --cores 1 --out thinking_time.csv --iterations-a $1 --iterations-b $2
}

run 10800 21600
run 21600 43200
run 1400 43200
