# The game record

One JSON file per game, format `mcp-games.record/1`. Written when a game ends, when a new
game replaces it, when the save button is pressed, and by `game_record`.

```json
{
  "format": "mcp-games.record/1",
  "game": "chess",
  "id": "2026-12-14T22-04-34Z",
  "started": "2026-12-14T22:04:34Z",
  "saved": "2026-12-14T22:06:10Z",
  "players": {
    "white": {"kind": "person", "name": "Person"},
    "black": {"kind": "model", "name": "Quiet Rook", "model": "Claude Opus 5.5", "client": "claude-code 2.1.334"}
  },
  "status": "finished",
  "result": "1/2-1/2",
  "ending": "draw by agreement",
  "winner": null,
  "start_fen": "...",
  "final_fen": "...",
  "seconds_used": {"white": 8, "black": 24},
  "takebacks": 0,
  "moves": [
    {
      "ply": 2, "number": 1, "side": "black", "by": "model",
      "move": "e5", "uci": "e7e5", "piece": "pawn",
      "captured": null, "promotion": null, "castle": false, "check": false,
      "seconds": 2.1,
      "reason": "Claiming an equal share of the center and opening lines for my bishop and queen.",
      "legal_moves": 20,
      "fen_before": "...", "fen_after": "...",
      "material": 0
    }
  ],
  "pgn": "...",
  "analysis": null
}
```

- `players`: a model's `name` is the one it chose to go by at the board (`name` in
  `game_open`), else its model's name; `model` is the model it said it is, when it said.
- `status`: `in progress`, `finished`, or `stopped` (ended in the middle with no result; `result` is `*`).
- `by`: `person`, `model`, or `model for you` (a model at the second address, `/mcp/you`, playing
  in the person's seat). `reason` is what the model gave with its move; a person's is null.
  While the game is in play and a model sits on each side, `game_record` gives each model its
  own reasons only: the other's are null until the game is over.
- `players`: when a model played for the person, the person's entry gains `played_for_by`, the
  name of that model.
- `seconds`: how long that side thought before the move. `legal_moves`: how many it chose from.
- `material`: White's material minus Black's after the move, in pawns.
- `takebacks`: how many times a move was taken back (the moves taken back are not in the record).

`analysis`, once a model writes it with `game_analysis`:

```json
{
  "summary": "...",
  "person_level": "About 900-1100: ...",
  "model_level": "About 1600-1800: ...",
  "moves": [{"ply": 15, "quality": "blunder", "comment": "...", "better": "Bxf6 or Bh4"}],
  "written": "2026-12-14T22:06:40Z",
  "by": "Claude Opus 5.5"
}
```

Sea battle adds `laid_out.for_you` (`own`, `random` or `kept`) and `for_you_reason` when the
model playing for the person laid out the person's fleet.

Shared by every game of the series: `format`, `game`, `id`, `started`, `saved`, `players`,
`status`, `result`, `moves[]` with `ply`, `by`, `move`, `seconds`, `reason`, and `analysis`.
The rest is the game's own.

## Backgammon

The shared fields as above (`game` is `backgammon`), and its own:

```json
{
  "result": "0-2",
  "ending": "black wins a gammon (double)",
  "winner": "black",
  "points": 2,
  "dice_seed": 42,
  "opening_rolls": [[3, 3], [1, 6]],
  "final_board": "white 6:3 bar:0 off:12 | black bar:0 off:15",
  "pips": {"white": 18, "black": 0},
  "moves": [
    {
      "ply": 1,
      "side": "black",
      "by": "model",
      "dice": [1, 6],
      "move": "13/7 8/7",
      "hits": 0,
      "seconds": 12.4,
      "reason": "...",
      "first_steps_allowed": 6,
      "pips_before": {"white": 167, "black": 167},
      "board_before": "white 24:2 13:5 8:3 6:5 bar:0 off:0 | black 24:2 13:5 8:3 6:5 bar:0 off:0"
    }
  ]
}
```

- A move is a whole turn: every step made with one roll, written in the mover's own point
  numbers (24 down to 1), `no move` when the roll allowed nothing.
- `result` is White's points, then Black's: one for a win, two for a gammon, three for a backgammon.
- `dice_seed` gives the same rolls again (`game_open` with `setup`). `opening_rolls` are the
  rolls for who starts, ties included; the last one is the first turn's roll.
- `board_before` and `final_board`: each side's checkers as `point:count` in that side's own
  numbers, then its bar and how many it has borne off.
- `first_steps_allowed`: how many first steps the roll gave to choose from.

## Checkers

The shared fields as above (`game` is `checkers`), and its own:

```json
{
  "rules": "flying",
  "result": "0-1",
  "ending": "black wins: white has no move left",
  "winner": "black",
  "start": "white a1 c1 e1 g1 b2 d2 f2 h2 a3 c3 e3 g3 | black b6 d6 f6 h6 a7 c7 e7 g7 b8 d8 f8 h8",
  "first": "white",
  "final_board": "white | black Kd4 f6",
  "pieces": {"white": {"men": 0, "kings": 0}, "black": {"men": 1, "kings": 1}},
  "moves": [
    {
      "ply": 1, "side": "white", "by": "person", "move": "c3-d4", "took": 0, "crowned": false,
      "seconds": 4.1, "reason": null, "moves_allowed": 7,
      "board_before": "white a1 c1 ... | black b6 ..."
    }
  ]
}
```

- `rules`: `flying` (flying kings, the default) or `english`.
- `move`: squares as in chess, `-` for a move, `x` between every landing of a capture.
- `took`: how many pieces the move took. `crowned`: whether it ended a king.
- `board_before`, `start`, `final_board`: each side's pieces by square, a `K` before a king.
- `result`: `1-0`, `0-1`, `1/2-1/2` for a draw (a third repetition, or 80 moves in a row
  with no capture and no man moved), `*` when not finished.

## Sea battle

The shared fields as above (`game` is `sea_battle`); its players are `person` and `model`
rather than colours, and a move is a shot:

```json
{
  "fleet": "classic",
  "first": "person",
  "result": "model",
  "ending": "the model sank the person's whole fleet",
  "winner": "model",
  "seed": 1234,
  "laid_out": {"model": "own", "model_reason": "Kept apart, away from the edges."},
  "fleets": {
    "person": [{"ship": "carrier", "length": 5, "squares": ["a1", "b1", "c1", "d1", "e1"]}],
    "model": [{"ship": "carrier", "length": 5, "squares": ["c3", "c4", "c5", "c6", "c7"]}]
  },
  "stats": {"person": {"shots": 52, "hits": 14}, "model": {"shots": 53, "hits": 17}},
  "moves": [
    {"ply": 1, "by": "person", "move": "e5", "result": "miss", "sunk": null,
     "seconds": 2.4, "reason": null, "open_squares": 100}
  ]
}
```

- `fleet`: `classic` (five ships, one shot a turn) or `ten` (ten ships that do not touch, a
  hit earns another shot).
- `fleets`: both fleets as they lay, kept for the review; during the game each side sees
  only its own.
- `laid_out`: how the model's fleet came to lie there: `own` (it wrote it with `fleet`),
  `random` (`fleet random`, or its first shot kept the layout it was given), or `null` before
  it is laid out; `model_reason` what it said as it laid it out.
- `result`: a shot's `miss`, `hit` or `sunk`, with the ship it sank. `open_squares`: how many
  squares of the other side's waters were still unshot.

## Four in a row

The shared fields as above (`game` is `four_in_a_row`), its players `first` (red, `X`) and
`second` (yellow, `O`):

```json
{
  "result": "1-0",
  "ending": "first made four in a line",
  "winner": "first",
  "line": ["1-1", "2-1", "3-1", "4-1"],
  "final_board": [".......", ".......", ".......", ".......", "OOO....", "XXXX..."],
  "moves": [
    {"ply": 1, "side": "first", "by": "model", "move": "4", "row": 1, "seconds": 3.2,
     "reason": "...", "open_columns": 7, "board_before": [".......", "...", "......."]}
  ]
}
```

- `move`: the column, 1 to 7 from the left; `row`: where the disc landed, 1 to 6 from the bottom.
- `line`: the four cells as column-row. `board_before` and `final_board`: six rows, the top first.
- `result`: `1-0`, `0-1`, `1/2-1/2` for a full frame with no line, `*` when not finished.

## Poker

The shared fields, with players `person` and `model` heads-up; at a table of three to six the
seats are `person` and `model 1` to `model 5`, listed in `seats` in table order, with `out`
naming those who left with no chips, in order, and each hand's `result.pots` giving every pot
(the main one first) with its `amount` and `winners`. The record shows every hand with both
players' cards, so it stays closed to the model while the match is played (`game_record`
answers only once it is over).

```json
{
  "game": "poker",
  "status": "finished",
  "result": "model",
  "winner": "model",
  "ending": "the model won every chip",
  "seed": 1234,
  "settings": {"stack": 1000, "small_blind": 10, "blinds_double_every": 10},
  "stacks": {"person": 0, "model": 2000},
  "hands": [
    {"hand": 1, "button": "person", "blinds": [10, 20],
     "cards": {"person": "Ah Kh", "model": "7d 6s"}, "board": "2c 7h 2s Jd 9c",
     "actions": [{"hand": 1, "street": "preflop", "by": "person", "move": "call", "put_in": 10,
                  "seconds": 2.1, "reason": null}],
     "result": {"winner": "model", "pot": 120, "by_fold": false,
                "shown": {"one": {"hand": "a pair of twos", "cards": "..."}, "two": {"hand": "two pair, sevens and twos", "cards": "..."}}}}
  ],
  "moves": ["every action of every hand, in order, as in `actions`"]
}
```

- Cards are written rank then suit: `A K Q J T 9 ... 2` and `s h d c`.
- `move`: `fold`, `check`, `call`, or `to N` (a bet or raise to N chips for the round).
- `put_in`: the chips the action added. `shown`: each side's best five at a showdown
  (`one` dealt the first hand's button).

## Durak

The shared fields, with players `person` and `model` for two; at a table of three or four the
players are `person`, `left`, `across` and `right`, each with its `seat`. Moves carry `side`,
`seat` at a table of three or four, and `passed_to` on a pass; the record adds `fool` and `out`
(those who went out, in order). The record shows both hands as dealt and
every card played, so it stays closed to the model while the game is played.

```json
{
  "game": "durak",
  "variant": "throw-in",
  "status": "finished",
  "result": "person",
  "winner": "person",
  "ending": "the model was left holding cards: the fool",
  "seed": 1234,
  "trump": "6d",
  "dealt": {"person": "7c 9c Qh 6s Ks Ad", "model": "8c Tc Jh 9s Ts Kd"},
  "moves": [
    {"ply": 1, "by": "person", "side": "person", "move": "7c", "seconds": 2.4, "reason": null},
    {"ply": 2, "by": "model", "side": "model", "move": "Tc on 7c", "seconds": 4.1, "reason": "..."},
    {"ply": 3, "by": "table", "side": "person", "move": "done", "seconds": null, "reason": null}
  ]
}
```

- `move`: a card laid (`7c`), a card beaten (`Tc on 7c`), `take`, `transfer 7s`, `done`.
- `by`: who made it; `table` for a done the table made because nothing could be thrown in.
- `result`: the winner (`person`, `model`), `draw` when both ran out together, `*` unfinished.

## Mancala

The shared fields, with players `first` and `second` (the first moves first). Nothing is
hidden, so the record is open while the game is played.

```json
{
  "game": "mancala",
  "stones": 4,
  "result": "1-0",
  "ending": "stores 26 to 22",
  "winner": "first",
  "final_board": {"first": [0, 0, 0, 0, 0, 0], "second": [0, 0, 0, 0, 0, 0], "stores": {"first": 26, "second": 22}},
  "moves": [
    {"ply": 1, "side": "first", "by": "model", "move": "3", "stones": 4, "again": true,
     "capture": null, "seconds": 3.1, "reason": "...",
     "board_before": {"first": [4, 4, 4, 4, 4, 4], "second": [4, 4, 4, 4, 4, 4], "stores": {"first": 0, "second": 0}}}
  ]
}
```

- `move`: the pit sown, 1 to 6 from the mover's own left. `stones`: how many were sown.
- `again`: the last stone fell in the mover's store, so they moved again.
- `capture`: the stones taken into the store by a capture (the last stone and the pit opposite).
- `board_before` and `final_board`: each side's pits from its own left, and the stores.

## Bulls and Cows

`game: "bulls_and_cows"`. `digits` (3 to 5), `first` (`person` or `model`), `codes` (`person`,
`model`: each `null` until the game is over, so no saved or analysed record holds a code while
it is played), `winner` (`person`, `model` or `null`), `result` from the person's side
(`1-0` the person won), `ending`, and `moves` in order, as in every game: `ply`, `by`, `move`
(`guess 5630`), `bulls`, `cows`, `seconds`, `reason` (the model's, kept on one line). Choosing
a code is not a move: the codes are secret until the end.

## Dots and Boxes

`game: "dots_and_boxes"`, players `first` and `second` (each with its `kind` and `colour`,
`blue` or `red`), `size` (boxes a side, 3 to 7), `first`, `score` (`first`, `second`),
`boxes` (every box by name, `b1`, with its owner `first`, `second` or `null`), `result` from
the first side's view, `ending` (`boxes 13 to 12`, or who resigned), `winner`, and `moves`
in order: `ply`, `side`, `by` (`person` or `model`), `move` (`a1-b1`), `boxes` (the boxes it
closed, often none), `again` (it closed a box, so the same side drew next), `seconds`,
`reason`. Nothing is hidden in this game: the record is open while it is played.

## Hex

`game: "hex"`, players `red` and `blue` (each with its `kind` and the sides it `joins`),
`size` (9, 11 or 13), `swap_rule`, `first` (`red` or `blue`), `result` from red's view,
`ending`, `winner` (`red` or `blue`), `chain` (once won: the winning chain as the shortest
path of the winner's tiles from its first side, top for red and left for blue, to the other),
and `moves` in order: `ply`, `colour`, `by` (`person` or `model`), `move` (`f6` or `swap`),
`seconds`, `reason`. Nothing is hidden: the record is open while the game is played.

## Go

`game: "go"`, players `black` and `white` (each with its `kind`), `size` (9, 13 or 19),
`handicap` (0, or 2 to 9 black stones on the star points), `komi` (7.5, or 0.5 with a
handicap), `rules` (Chinese: area scoring, positional superko, no suicide), `first` (`black`,
or `white` after a handicap), `result` as Go writes it (`B+3.5` Black wins by 3.5 points,
`W+R` White wins by resignation, `*` while it is played), `ending` (`counted: Black 41,
White 40 + 7.5`, or who resigned), `winner`, `captures` (stones each side took), `count`
(once play stopped: `dead`, every stone marked dead; `proposed`, what the program proposed;
`accepted` by `black` and `white`; `score`, each side's area and the komi), `count_steps`
(each marking, acceptance or resume in order: `ply`, `colour`, `by`, `step` such as
`dead D4`), `resumed` (how many moves had been played each time play went on after a count),
and `moves` in order: `ply`, `colour`, `by` (`person`, `model` or `model for you`), `move`
(`D4` or `pass`), `captured` (the points of the stones it took), `seconds`, `reason`. `sgf`
holds the whole game in SGF (FF[4]): the handicap stones, every move, the result, and once
counted each side's area (`TB`, `TW`), so it opens in any Go program. Nothing is hidden: the
record is open while the game is played.
