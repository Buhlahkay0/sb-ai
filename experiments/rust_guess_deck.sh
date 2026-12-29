#!/bin/bash
# How much does the AI lose when it has to guess the opponent's deck? About 8 hours.
# A only sees the opponent's faction and guesses the rest with data/deck_guess.json. B knows the deck list.
# Both are the default AI at 1080000 iterations per action, on one core, so six games fit at once.
# Each deck plays against itself and is saved when it finishes, so stopping early only loses the current deck.
caffeinate -i -w $$ &

for deck in swarm ironclad command stolen_emerald; do
    .venv-pypy/bin/python -m harness.tournament rust rust --guess-deck-a --iterations 1080000 \
        --games 50 --deck $deck --jobs 6 --out rust_guess_deck.csv "$@"
done
