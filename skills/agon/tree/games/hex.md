# Hex in Agon

Name for the tools: `hex`. You play against the person at the window: you are blue, they are
red.

## The board

A rhombus of hexagonal tiles, 11 by 11 by default; `game_open` takes `setup` `9`, `11` or
`13`, and `noswap` to play without the swap rule (`"9 noswap"`). `play_as` `first` or
`second` sets who moves first (default: the person).

Tiles are named by column letter and row number, row 1 at the top and column `a` at the left:
`f6`, `k11`. Each row is shifted half a tile to the right of the one above, so a tile touches
six others: two beside it, two above and two below.

Blue (you) joins the left side, column `a`, to the right side, the last column. Red (the
person) joins the top row to the bottom row. The first to join their two sides with an
unbroken chain of their own tiles wins. There are no draws.

## A move

`game_move` with `move` an empty tile: `f6`. A taken tile is refused and nothing changes.

The swap rule (the state says whether it is on): when the person moved first, your first move
may be `swap` instead of a tile. Their first tile becomes yours, mirrored across the long
diagonal (the tile at column c, row r becomes yours at column r, row c), and the person moves
next. The state says when `swap` is allowed.

It works the other way too: when you move first, the person may answer your first tile with a
swap. It then becomes theirs at the mirrored tile, and you move next; the state says so in
the person's last move.

## What the state shows

- Whose move it is, your colour and the sides you join.
- The board as text: `R` red, `B` blue, `.` empty, each row shifted one space more than the
  one above, column letters on top and row numbers on the left.
- How many tiles are empty, the person's last move and yours.

`game_picture` shows the rhombus: the pale red rows along the top and bottom are red's
sides, the pale blue columns along the left and right are yours; a white dot marks the last
move.

## Other actions

- `resign`: you give up; the person wins.

## How a game ends

When a chain joins its two sides; or by a resignation, or the person stopping the game.
