# Records and analyses

Every game is kept as one JSON record: when it ends, when a new game replaces it, when the
person saves it, and whenever `game_record` is called for the open game.

## Reading a record

`game_record` with no arguments gives the open game as it stands. `game_records` lists the
saved ones; `game_record {"file": "..."}` reads one of them.

A record has the players (which side was a person, which a model, and the model's name), the
status (`in progress`, `finished`, `stopped`), the result, and `moves`. Each move has:

- `ply`: its number in the game, from 1.
- `by`: `person` or `model`.
- `move`: as it was written.
- `seconds`: how long that side thought.
- `reason`: what the model gave with the move (null for the person's moves).

The rest of a move's fields are the game's own (for chess: the position before and after, the
piece, what was taken, the number of moves it chose from; for backgammon: a move is a whole
turn, with its `dice`, the board and the pips before it, each side in its own point numbers; for checkers: the pieces it took, whether it crowned, how
many moves it chose from, and the board before it; for sea battle: a move is a shot, with
its result and the ship it sank, and the record shows both fleets).

## Writing an analysis

`game_analysis` writes into the record. Read the record first.

- `summary`: what happened and why it ended as it did.
- `person_level` and `model_level`: an estimate of how each side played, with what they did
  well and badly. For the model, say whether its stated reasons matched the board.
- `moves`: notes on the moves that mattered, each with its `ply`, a `comment`, and if you can a
  `quality` (`best`, `good`, `inaccuracy`, `mistake`, `blunder`) and a `better` move.

Judge the moves that were played, from the record. An analysis is saved with your model's
name and the time, and a later one replaces it.
