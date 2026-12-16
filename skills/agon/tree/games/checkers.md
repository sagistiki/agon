# Checkers in Agon

Name for the tools: `checkers`. Sides: `white` and `black`, on an 8x8 board.

## Two ways of playing

`game_open` takes `setup`: `flying` (the default) or `english`. The state names the one in
play and its rules in one line.

- **flying**: a man moves one square diagonally forward and takes forward or backward; a
  king moves and takes along a whole diagonal, landing on any free square past the piece it
  takes; a man that reaches the far row while taking becomes a king at once and goes on
  taking as one. White moves first.
- **english**: a man moves and takes diagonally forward only; a king moves and takes one
  square in any diagonal direction; a man that reaches the far row is crowned and its move
  ends there. Black moves first.

In both: taking is compulsory, but any capture may be chosen; a capture goes on while it
can; a piece cannot be jumped twice in one move; the pieces taken leave the board at the end
of the move. `play_as` `first` and `second` follow the way of playing.

## The squares

As in chess: files a to h from White's left, rows 1 to 8 from White's side. Pieces stand on
the dark squares only (a1 is dark). White starts on rows 1 to 3, Black on rows 6 to 8; White's
men move up the rows, Black's down.

## What the state shows

- Whose move it is, and the rules in play.
- The board as eight rows of text, row 8 on top: `w` and `b` men, `W` and `B` kings, `.` an
  empty dark square, a space a light one. Then each side's men and kings by square.
- The last move, with how many pieces it took and whether it crowned.
- On your turn, every move you may make, written out. When you must take, only captures are
  listed.

`game_picture` draws the board from your side with the files and rows on its frame; white
pieces are light, black dark, a king wears a gold crown, the last move's squares are tinted.

## Writing a move

- A move: `c3-d4`.
- A capture: `c3xe5`; a capture of several pieces with every landing square: `c3xe5xg7`.
- A capture may give just its first and last squares (`c3xg7`) when only one fits; when more
  than one fits, the refusal lists them.

Copy a move from the list in the state when unsure: the list is exactly what is allowed.

## Other actions

- `resign`: you give up; the person wins.

## How a game ends

A side with no move left (no pieces, or all blocked) loses. It is a draw when the same
position comes a third time with the same side to move, or after 80 moves in a row (40 each)
with no capture and no man moved. Or by a resignation, or the person stopping the game.
