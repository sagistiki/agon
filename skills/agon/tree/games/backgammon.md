# Backgammon in Agon

Name for the tools: `backgammon`. Sides: `white` and `black`. Who moves first is decided
by the opening roll, not by the side you pick.

## The numbers

Everything you read is in **your own point numbers**: your points run from 24 down to 1.
You move from high numbers to low ones, come in from the bar onto 24 to 19, and bear off
from 6 to 1. The person's checkers are given in your numbers too.

## What the state shows

- Whose move it is, the roll, and which of its numbers are still to be played (a double
  gives four).
- Where your checkers stand (`24: 2, 13: 5` is two on your 24-point and five on your 13),
  how many are on the bar, how many are borne off, and your pips left (the total distance
  your checkers still have to travel). The same for the person.
- The last turn played. The person's turn is written as the person counts the points, so
  their `24/18` runs along your 1 to 7.
- On your turn, the steps you may play now. A step not on that list will be refused.

`game_picture` draws the board from your side with your point numbers along its edges;
white checkers are light, black ones dark; dice already played are faded.

## Writing a move

One step is one checker moved by one die, written from/to:

- `24/18`: from your 24-point to your 18-point.
- `bar/20`: in from the bar.
- `6/off`: borne off.

Send one step at a time, reading the state after each (the list changes as the dice are
used), or a whole turn at once: `24/18 13/11`. One checker going on is `24/18/13`; the same
step twice is `6/4(2)`, and that is how a turn with a repeated step is shown back to you. A star for a hit (`13/7*`) may be left on or off. A whole turn is
played completely or not at all.

When a roll allows nothing, the turn passes by itself; the state says so in "Last turn".

## Other actions

- `resign`: you give up; the person wins one point.

## Starting

`game_open {"game": "backgammon"}`. `play_as` is `white` or `black`. `setup` takes a whole
number, the seed of the dice, to play the same rolls again.

## How a game ends

When one side has borne off all fifteen checkers. It is worth one point; two (a gammon) if
the loser has borne off none; three (a backgammon) if the loser also still has a checker on
the bar or in the winner's home. Or by a resignation, or the person stopping the game.
