# Hex in Agon: design

Sagi, 2026-12-15. Picked from a page of classic thinking games (with Dots and Boxes and Bulls
and Cows); look B "Ceramic tiles" chosen from three rendered mockups
(`.superpowers/brainstorm/84423-1797348206/content/hex-looks-v1.html`).

## Intent

An eleventh game in Agon: the person against a model on a rhombus of hexagons, each trying to
join their two sides of the board with an unbroken chain. It is chosen because it tests a
model's spatial reasoning and planning: there are no captures and no draws, every stone
stays, and a good player thinks in bridges and blocks well ahead. The board must feel like a
real object: raised ceramic tiles that take a glaze.

## Goals

- Hex as it is played today: an n by n rhombus, two colours, the swap rule.
- The person plays by clicking a tile; the model plays through Agon's tools.
- The ceramic look exactly as the picked mockup, at Agon's level of finish: flat and 3D,
  motion, sound, the seat pill, records, the skill page, the home tile.

## Non-goals and anti-goals

- No hints, no "winning path" shown before the end, no evaluation.
- No other board shapes (no Y, no Havannah).
- Failure even if it works: a win missed or declared wrongly (the chain must touch both
  sides); a click that glazes a tile next to the one meant; the colours' sides unclear; a
  look that drifts from the mockup.

## Rules

- A rhombus of n by n hexagons: 11 by 11 by default; the setup takes 9, 11 or 13
  (`setup: "13"`). (My call: 11 is the classic size; 9 for a short game, 13 for a long one.)
- Red joins top and bottom; blue joins left and right. The person is red and the model blue,
  always (my call: the colour tells whose stones they are; who moves first is chosen apart).
- On a turn a player glazes one empty tile in their colour. Tiles never change after that.
- The swap rule (on by default; the popover can turn it off for the game, `setup: "11 noswap"`):
  after the first move, the second player may answer `swap` instead of a move. The first tile
  then becomes the second player's, mirrored across the long diagonal (the tile at row r,
  column c becomes the second player's tile at row c, column r), and the first player moves
  next. This keeps the first move from being too strong. (My call; it is the rule used in
  every serious game of Hex.)
- The first to join their two sides with a chain of their own tiles (neighbours share an
  edge) wins. There are no draws; the board cannot fill without a winner.
- Who moves first: chosen in the new game popover (you, the model, either, "either" drawn
  with `game_luck::coin()` each game); `play_as` for the model (`first`, `second`, `random`).
- Either side may resign; the person may end with no result (as the other games).
- Take back, as the other open games: against the model, the person's last move and the
  model's move after it (a swap is a move); against a person, the last move.
- Against a model or a person (as the other open games): with a person, both sides play with
  the pointer at one screen, red joins top and bottom and blue left and right as always, and
  the cards are named "Red" and "Blue"; the model has no side and its state says so. (My
  call, following those games; the builder check asked.)

## The model's side (MCP)

- Game id `hex`, title "Hex".
- `game_open {"game": "hex", "play_as": …, "setup": "11", "name": …}`.
- A tile is written by its column letter and row number, row 1 at the top, column `a` at the
  left: `f6`, `k11`. `swap` when allowed. Spaces and capitals forgiven.
- `game_state`, as words:
  - whose turn; whether `swap` is allowed now;
  - which colour the model is and which sides it joins ("You are blue (B): join the left side,
    column a, to the right side, the last column");
  - the board as text, each row shifted right half a tile more than the one above, `R`, `B`,
    `.`, with column letters on top and row numbers on the left;
  - the last move of each side; the number of empty tiles. (Not every empty tile listed: on
    11 by 11 that is over a hundred, and any empty tile may be played.)
- `game_picture`: the rhombus as a PNG, with letters and numbers, the edges tinted, the last
  move marked.
- `game_wait`: until it is the model's turn or the game is over.
- `game_action`: resign.
- Record: open while playing (nothing is hidden). `moves` in order: `ply`, `by`, `move`
  (`f6` or `swap`), `seconds`, `reason`; the board size; whether the swap rule was on; at the
  end the winning chain: the shortest path of the winner's tiles from one of their sides to
  the other (top first for red, left first for blue), not the whole group with its dead ends.
  (My call; the builder check asked.) `docs/record-format.md` gets a section; the skill
  tree gets `tree/games/hex.md` (how tiles are named, the swap rule, what the state shows; no
  strategy).

## Look B, Ceramic tiles (build exactly as the mockup)

- The board: raised hexagonal tiles, pointy-top, in a rhombus, light ceramic (`#fbf8f1` to
  `#e4ded0` from top to bottom), a fine darker seam (`#d6cfbf`), a soft shadow under each tile.
- A move adds no stone: the tile itself takes a glossy glaze, red (`#ef6a5a` to `#b42c22`) or
  blue (`#5b93f0` to `#2253b4`), with a darker rim and a light highlight in its upper left.
- The edges: a ring of tiles round the board, tinted pale red (`#e9a39b`) along the top and
  bottom rows and pale blue (`#a9c3ef`) along the left and right, so each side's goal is
  plain.
- The last move: a small white dot on its tile.
- On the person's turn, the empty tile under the pointer shows a faint red glaze (30 %).
- The end: the winning chain's tiles brighten in turn from one side to the other.
- Labels: none on the board, as the mockup. The moves list uses the notation, and hovering a
  tile shows its name beside the pointer (my call, so the list and the board can be matched).
- The side panel: the two players with their goals ("Joins top to bottom", "Joins left to
  right") and their colour, the moves so far in a list. The cards as the other open games
  (mancala): the time each side has used, and on the model's card the eye toggle with its
  last reason under it (Sagi, 15.12: reasons stay in every game but Flash).
- Night mode: the tiles stay ceramic (an object on the table); the room around them darkens.

## 3D

- Every Agon board has a 3D view, one icon to switch (`crates/game-3d`): the tiles as short
  hexagonal prisms with a bevelled top, the edge ring the same, glaze as a glossier material.
- From straight above the flat board fades in over the 3D set (as every game); tilted, the
  isometric view can be turned.

## Motion and sound

- A move: the glaze flows into the tile from its centre outwards and the tile gives a small
  press-and-rise, about 0.13 s for the person's, 0.2 s for the model's. A swap: the first
  tile's glaze clears and the mirrored tile glazes in the other colour.
- The win: the chain (the path above) lights up tile by tile from one side to the other.
- Sounds made with Tymbal, quiet: a small ceramic "tink" for each glaze (a little lower for
  the model's), a soft chord for the win. Shared mute. `reduced_motion` shows at once.

## Input

- Pointer: the tile under the pointer (hit-tested on the hexagon, not its bounding box);
  click glazes it. Taken tiles are not offered.
- A "Swap" button appears in the side panel when the person may swap (my call: the mockup
  has no swap control; a button is plainer than clicking the model's tile).

## Window

- Toolbar as every game: home, the game's icon, "Hex", the seat pill, 2D/3D, save, end
  (stop / resign), mute, day/night, "New game" popover: who moves first (you, the model,
  either), against (a model, a person), the size (9, 11, 13), the swap rule (on, off). Take
  back in the toolbar, as the other open games.
- The home tile: the ceramic rhombus mid-game, drawn in code.
- Seats: keep the person's move behind the same session call a model would use, so a second
  model can take the person's side later.

## Approaches considered

1. **Like every Agon game (chosen):** `games/hex/core` (rules, the chain check, no UI) and
   `games/hex/app` (session, live game for the hub, picture, motion, flat screen, 3D set),
   wired into the app as the others are.
2. A shared grid-game crate with Dots and Boxes: they share little; more than either needs.

## Left to the builder

File layout inside the two crates; how the chain is found (a search from one side, or a
union of neighbours as tiles are placed); the exact tile geometry within the mockup's
proportions; motion timings within the shared rules; test names; the 3D meshes.

## Tests

- Rules: neighbours of a tile on every edge and corner; a chain that touches both sides wins
  and one that touches one does not; the swap mirrors the tile and gives the turn back; swap
  only as the second player's first move and only with the rule on; refusals; take back
  (a swap included); the winning chain is the shortest side-to-side path; two people at one
  screen.
- A whole game through the tools, with a swap.
- Input: the tile under the pointer is the one glazed (near edges and seams), through egui
  input as sea battle's placing tests.
- Screens through benthic-check: the start, mid-game, the end with the chain, a small window,
  9 by 9 and 13 by 13, day and night.
