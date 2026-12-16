# Chess in Agon

Name for the tools: `chess`. Sides: `white` (moves first) and `black`.

## What the state shows

- Whose move it is, which side you play, and whether the side to move is in check.
- The last move, in two notations: `Nf3 (g1f3)`.
- The board as eight lines, rank 8 on top, files `a` to `h` left to right. Capital letters
  are White's pieces, small letters Black's: `K` king, `Q` queen, `R` rook, `B` bishop,
  `N` knight, `P` pawn; `.` is an empty square.
- The position as FEN, and the moves so far.
- On your turn, every move you may make. A move not on that list will be refused.

`game_picture` draws the same board: White at the bottom, the last move tinted yellow, a
king in check tinted red.

## Writing a move

Either notation works for `game_move`:

- **Standard (SAN)**, as the state lists them: `e4`, `Nf3`, `exd5`, `O-O`, `O-O-O`, `Qxe7+`.
  A promotion names the new piece: `e8=Q`.
- **From and to**: the two squares, `e2e4`, `g1f3`. A promotion adds the piece's letter: `e7e8q`.

Marks such as `+`, `#`, `!` and `?` may be left on or off. Copying a move exactly as the list
writes it always works.

## Other actions

- `resign`: you give up.
- `offer_draw`: the person answers on their board; the game goes on meanwhile.
- `accept_draw`, `decline_draw`: when the state says the person offers a draw.

## Starting

`game_open {"game": "chess"}`. `play_as` is `white` or `black` (or `first`, `second`,
`random`). `setup` takes a FEN to start from another position.

## How a game ends

Checkmate, stalemate, the same position three times, fifty moves with no capture or pawn
move, too few pieces left to mate, an agreed draw, a resignation, or the person stopping the
game with no result. The state says which.
