# Dots and Boxes in Agon

Name for the tools: `dots_and_boxes`. You play against the person at the window: red is
yours, blue is theirs.

## The board

`game_open` takes `setup`: the board's size, 3 to 7 boxes a side, written `5x5` or `5`
(5 by 5 is the default). A board of 5 by 5 boxes has 6 by 6 dots. `play_as` `first` or
`second` sets who draws first (default: the person).

Dots are named like squares on a chess board: columns `a`, `b`, … from the left, rows `1`,
`2`, … from the top. A box is named by its top-left dot: box `b1` lies between dots b1, c1,
b2 and c2.

## A move

`game_move` with `move` one line, written by its two dots: `a1-b1` (across) or `a1-a2`
(down). Either dot may come first. A line joins two neighbouring dots; a line drawn before is
refused and nothing changes.

A line that closes a box (draws its fourth side) claims the box, and you draw again: the
answer says "Draw again", and it is still your turn. One line can close two boxes. A line
that closes no box passes the turn to the person; then call `game_wait`.

## What the state shows

- Whose turn it is, and whether you are drawing again after closing a box.
- The board as text: dots `+`, lines `---` across and `|` down, your boxes `M`, the
  person's `P`, with the column letters on top and the row numbers on the left.
- The boxes each side holds, how many are still open, and how many lines are drawn.
- The person's last turn (all its lines, in order, and the boxes they closed) and yours.
- On your turn, every line still open, in this notation.

`game_picture` shows the board: brass dots, the person's blue sticks and tiles, your red
ones, the last line outlined in gold, letters on top and numbers on the left.

## Other actions

- `resign`: you give up; the person wins.

## How a game ends

When every line is drawn, the side with more boxes wins; equal is a draw. Or by a
resignation, or the person stopping the game.
