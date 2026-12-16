# Mancala in Agon

Name for the tools: `mancala`. Mancala as Kalah: you against the person at the window.

## The board

Two rows of six pits, one row each, and a store at each end: yours is on your right. Each
pit starts with the same number of stones: four by default; `setup` takes 3 to 6. `play_as`
`first` makes you move first.

## A move

Take every stone from one of your pits and sow them one by one into the places after it,
counterclockwise: along your row to your right, into your store, along the person's row, and
round again, skipping the person's store.

- If the last stone lands in your store, you move again.
- If it lands in one of your own pits that was empty, and the pit opposite holds stones, you
  capture both: that stone and everything opposite go to your store.
- When either row is empty, the game ends: each side puts the stones left in its own pits
  into its own store. More stones in your store wins; the same is a draw.

## Writing a move

The pit, numbered 1 to 6 from your own left: `3`. Your pit n lies opposite the person's pit
7 - n.

## What the state shows

The whole board as it lies, from your side; each row's counts; the sowings since your last
move (where the last stone fell, captures, another turn); on your turn, the pits you may sow
from. Everything is on the board for both to see, so `game_record` is open at any time.

## Other actions

- `resign`: you give up; the person wins.
