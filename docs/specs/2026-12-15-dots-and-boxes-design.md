# Dots and Boxes in Agon: design

Sagi, 2026-12-15. Picked from a page of classic thinking games (with Hex and Bulls and Cows);
look B "Wooden pegboard" chosen from three rendered mockups
(`.superpowers/brainstorm/84423-1797348206/content/dots-looks-v1.html`).

## Intent

A tenth game in Agon: the person against a model, taking turns drawing lines between dots
and claiming the boxes they close. It is chosen because it tests a model's counting and
look-ahead: the middle of the game is about not giving away boxes, the end about long chains
and who is forced to open them. It must feel like a real wooden board on a table.

## Goals

- The classic game as it is played on paper, on a board of dots.
- The person plays by pointing at a line and clicking; the model plays through Agon's tools.
- The pegboard look exactly as the picked mockup, at Agon's level of finish: flat and 3D,
  motion, sound, the seat pill, records, the skill page, the home tile.

## Non-goals and anti-goals

- No hints, no "safe moves" or chain counts shown: the board shows the lines and the boxes.
- No variants beyond the board size (no "swap", no misère, no handicap).
- Failure even if it works: a line drawn where the person did not mean (a click near a corner
  taking the wrong side); a box claimed without its owner's colour showing; a model left
  unsure whether it must draw again; a look that drifts from the mockup.

## Rules

- A board of boxes, square: 5 by 5 by default (6 by 6 dots). The setup takes 3 to 7
  (`setup: "4x4"`, or `"4"`). (My call: 5 is the size most play; odd sizes cannot draw.)
- On a turn a player draws one line between two neighbouring dots, across or down, where no
  line is yet.
- A line that closes a box (its fourth side) claims it for the player who drew it; one line
  can close two boxes. A player who closes a box must draw again. A line that closes nothing
  ends the turn.
- The game ends when every line is drawn. Most boxes wins; equal is a draw (even sizes only).
- Who draws first: chosen in the new game popover (you, the model, either, "either" drawn
  with `game_luck::coin()` each game); `play_as` for the model (`first`, `second`, `random`).
- Either side may resign; the person may end with no result (as the other games).
- Take back, as the other open games (mancala, chess, four in a row): against the model, the
  person's last turn (all its lines) and the model's turn after it; against a person, the
  last turn.
- Against a model or a person (as the other open games): with a person, both sides draw with
  the pointer at one screen, the first to draw is blue and the second red, and the cards are
  named "Blue" and "Red"; the model has no side and its state says so. (My call, following
  those games; the builder check asked.)
- Boxes are named by their top-left dot: box `b1` lies between dots b1, c1, b2 and c2.

## The model's side (MCP)

- Game id `dots_and_boxes`, title "Dots and Boxes".
- `game_open {"game": "dots_and_boxes", "play_as": …, "setup": "5x5", "name": …}`.
- Dots are named like squares on a chess board: columns `a` to the last letter, rows `1` to
  the last number, row 1 at the top (as the picture shows it). A line is written by its two
  dots: `a1-b1` across, `a1-a2` down; either end first, spaces and capitals forgiven.
- A move is one line. When it closes a box the reply says so and that the model draws again
  ("b1-b2: closes b1 (yours, 3 now). Draw again."). A refused move says why (not neighbours,
  already drawn, not your turn, not a line) and nothing changes.
- `game_state`, as words:
  - whose turn, and whether this is a "draw again";
  - the board as text: dots `+`, lines `---` and `|`, boxes marked `M` (the model's) or `P`
    (the person's), with column letters and row numbers round it;
  - the score, boxes left, lines left;
  - every line still open, in notation (at most 112 on a 7 by 7 board; the state lists what
    may be played, as chess does);
  - the person's last turn (all its lines, in order) and the model's own last turn.
- `game_picture`: the board as a PNG, labelled with letters and numbers, the last line marked.
- `game_wait`: until it is the model's turn (to draw, or to draw again after the person's
  last box was closed and the turn passed) or the game is over.
- `game_action`: resign.
- Record: open while playing (nothing is hidden in this game, as mancala). `moves` in order:
  `ply`, `by`, `move` (`a1-b1`), `boxes` (the boxes it closed, e.g. `["b1"]`, or empty),
  `again` (true when it closed a box), `seconds`, `reason`. Also the board size and the final
  owner of every box. `docs/record-format.md` gets a section; the skill tree gets
  `tree/games/dots_and_boxes.md` (how a line is written, what the state shows, the rule that
  a box earns another line; no strategy).

## Look B, Wooden pegboard (build exactly as the mockup)

- The board: a walnut slab (the sea battle and chess walnut, `#6c432a` to `#4a2c1b`, with
  faint grain), rounded corners, a dark edge.
- The dots: brass pegs, a radial highlight from the upper left (`#f2d59a` to `#7d5a22`), a
  soft shadow down and right.
- A line: a painted stick laid between two pegs, stopping short of each peg, with a thin
  darker rim and a shadow under it. The person's sticks blue (`#3d7be0`, rim `#24508f`), the
  model's red (`#e0503d`, rim `#97261b`), as the mockup ("blue is you, red the model").
- A claimed box: a wooden tile of the owner's colour set inside the four sticks, slightly
  translucent so the grain shows, with a light sheen across its top.
- The last line: a pale gold outline (`#ffe7a8`) round its stick.
- On the person's turn, the line nearest the pointer shows as a faint blue stick (35 %)
  before the click.
- Around the board: the work area as the other games (the sea battle ground); the side panel
  with the two players and their box counts as large numbers, and the lines so far in a list
  (as the other games' move lists), each turn's lines grouped.
- The player cards as the other open games (mancala): the time each side has used, and on the
  model's card the eye toggle with its last reason under it (Sagi, 15.12: reasons stay in
  every game but Flash).
- Labels: none on the board, as the mockup (the model's picture has them). The lines list uses
  the notation, and hovering a line shows its name beside the pointer (my call, so the list and
  the board can be matched).
- Night mode: the board stays wood (it is an object on the table); the room around it darkens
  as the other games' rooms do.

## 3D

- Every Agon board has a 3D view, one icon to switch (`crates/game-3d`, as mancala and sea
  battle): the slab, the pegs as short brass cylinders with domed tops, the sticks as rounded
  bars lying on the slab, the tiles as thin raised squares.
- From straight above the flat board fades in over the 3D set (as every game); tilted, the
  isometric view can be turned.

## Motion and sound

- A stick is laid down: carried in from just above its place and set down (`carry`), about
  0.13 s for the person's, 0.2 s for the model's.
- A claimed box: its tile drops in after the stick lands and settles, a little after the
  stick.
- A model's turn of several lines is shown line by line in order (the `Shown` line every game
  uses), so the person sees each one.
- The end: the winner's tiles brighten once, in the order they were claimed.
- Sounds made with Tymbal, quiet and wooden: a light knock when a stick lands, a deeper
  "clack" when a tile drops in, a short ending. Shared mute. `reduced_motion` shows at once.

## Input

- Pointer: the line nearest the pointer inside the board (within the box under it, the
  nearest of its four sides; on the outer rim, the nearest edge line), shown as the faint
  stick; click draws it. When that nearest line is already drawn, nothing is offered: a
  click never jumps to another side, so a stray click in the endgame cannot open a chain.
  Near a peg (within about a fifth of a box) nothing is offered either, since two lines meet
  there. (My call; the builder check asked.)
- No keyboard moves (builder's call: pointing is how the game is played).

## Window

- Toolbar as every game: home, the game's icon, "Dots and Boxes", the seat pill, 2D/3D,
  save, end (stop / resign), mute, day/night, "New game" popover: who draws first (you, the
  model, either), against (a model, a person), the board size (3 to 7). Take back in the
  toolbar, as the other open games.
- The home tile: the pegboard mid-game, drawn in code.
- Seats: keep the person's drawing behind the same session call a model would use, so a
  second model can take the person's side later.

## Approaches considered

1. **Like every Agon game (chosen):** `games/dots-and-boxes/core` (rules, no UI) and
   `games/dots-and-boxes/app` (session, live game for the hub, picture, motion, flat screen,
   3D set), wired into the app as the others are.
2. A shared grid-game crate for Dots and Boxes and Hex: they share little beyond a grid;
   more than either needs.

## Left to the builder

File layout inside the two crates; the exact geometry of sticks, pegs and tiles within the
mockup's proportions; motion timings within the shared rules; test names; how the 3D bars
and tiles are meshed.

## Tests

- Rules: a line closing one and two boxes; the extra turn; the turn passing on a line that
  closes nothing; the end and the count; a draw on an even board; notation both ways round;
  refusals; take back of a turn of several lines; two people at one screen.
- A whole game through the tools (as the other games' tests), including a model's turn of
  several lines.
- Input: the line nearest the pointer is the one drawn (corners, edges), through egui input
  as sea battle's placing tests.
- Screens through benthic-check: the start, mid-game, the end, a small window, 3 by 3 and
  7 by 7, day and night.
