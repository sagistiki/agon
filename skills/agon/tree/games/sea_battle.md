# Sea battle in Agon

Name for the tools: `sea_battle`. You play against the person at the window. Each side has
hidden a fleet on its own waters; you see your own fleet and the shots on it, and of their
waters only what your shots found.

## Two fleets

`game_open` takes `setup`: `classic` (the default) or `ten`. The state names the one in play.

- **classic**: carrier 5 squares, battleship 4, cruiser 3, submarine 3, destroyer 2. Ships
  lie straight, across or down; they may touch but not overlap. One shot a turn, hit or miss.
- **ten**: one ship of 4 squares, two of 3, three of 2, four of 1. Ships lie straight and do
  not touch, not even at a corner. A hit earns another shot.

## Laying out your fleet

Both sides lay out their fleets at the same time when the game starts; the shooting begins
once both are laid out. `play_as` `first` or `second` sets who shoots first (default: the
person).

- `game_move` with `fleet` and one span per ship, its two end squares, apart by commas:
  `fleet a1-a5, c3-f3, h2-h4, e8-g8, j9-j10` for the classic fleet,
  `fleet a1-d1, a3-c3, f3-h3, a5-b5, d5-e5, g5-h5, a7, c7, e7, g7` for ten ships (a ship of
  one square is one square). Ships of the same length take their names in the order written.
- `fleet random` lays it out for you.
- Until you lay it out, your waters show a layout made for you at random. If you shoot
  first, your first shot keeps it.

A fleet that breaks the rules is refused with the reason, and nothing changes. Once laid
out, your fleet stays where it is for the game. While your fleet waits for you, `game_wait`
returns at once; afterwards it returns once the shooting begins and it is your shot.

## The squares

Ten columns `a` to `j`, ten rows `1` to `10`. A square is written like `e5` or `j10`.

## What the state shows

- Whose shot it is.
- Their waters as ten rows of text, row 1 on top: `.` not shot yet, `o` a miss, `X` a hit,
  `#` a square of a ship that has been sunk. Then their ships afloat (by name and length) and
  the ones sunk, with where they lay.
- Your waters: `S` your ship, `o` their miss, `X` their hit, `#` your sunk ship; your ships
  afloat and sunk, with where they lie.
- Your last shot and theirs, and how many shots and hits each side has.

`game_picture` shows both: their waters on the left (white peg a miss, red peg a hit, a sunk
ship outlined), your fleet on the right.

## Shooting

`game_move` with `move` one square of their waters you have not shot yet: `e5`. The answer
says a miss, a hit, or a hit that sank a ship and which one. A square shot before is
refused and costs nothing.

## Other actions

- `resign`: you give up; the person wins.

## How a game ends

The side whose whole fleet is sunk loses. Or by a resignation, or the person stopping the game.
