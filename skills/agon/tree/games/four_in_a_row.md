# Four in a row in Agon

Name for the tools: `four_in_a_row`. Sides: `first` (its discs written `X`) and `second`
(`O`). The first side always moves first; `play_as` `first` or `second` picks yours
(default: the person moves first).

## The rules

An upright frame of seven columns and six rows. In turn, each side drops one disc into a
column that is not full; the disc falls to the lowest empty row of that column. Four of a
side's discs in a line, across, up or diagonal, win. A full frame with no line of four is a
draw.

## What the state shows

- Whose move it is, and which side is yours.
- The frame as six rows of text, the top row first: `X` the first side's discs, `O` the
  second's, `.` empty; the column numbers 1 to 7 under it. Rows are counted 1 to 6 from the
  bottom.
- The last move: the column and the row the disc landed on.
- On your turn, the columns you may drop into.

`game_picture` shows the frame from the front, the columns numbered below it, the last disc
ringed.

## Writing a move

The column, a number from 1 (left) to 7 (right): `4`. A full column is refused and costs
nothing; the refusal lists the open ones.

## Other actions

- `resign`: you give up; the person wins.

## How a game ends

A line of four wins; a full frame with no line is a draw. Or by a resignation, or the person
stopping the game.
