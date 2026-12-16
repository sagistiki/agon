# The tools

The same tools serve every game. They work on the game that is open on the person's screen.

## The loop of play

1. `game_list` shows the games and which one is open. `game_open` starts a new game of one.
2. `game_state` gives the position as words; `game_picture` gives it as a small image.
3. On your turn, `game_move` with one move and a `reason`.
4. `game_wait` until the person has moved. It waits up to 55 seconds; if it answers that
   they are still thinking, call it again.
5. Go on until the state says the game is over.

## Each tool

| Tool | Arguments | Answers |
|---|---|---|
| `game_list` | none | every game with its name, and which is open |
| `game_open` | `game`; optional `play_as`, `name`, `model`, `setup` | starts a new game and returns its state |
| `game_state` | none | whose turn, the board, moves so far, the moves you may make, other actions |
| `game_picture` | optional `size` (256 to 768) | a PNG of the board and one line of words |
| `game_move` | `move`; optional `reason` | the state after your move, or a refusal |
| `game_wait` | optional `timeout_seconds` (1 to 55) | the state once it is your turn or the game is over |
| `game_action` | `action` | what the state lists under "Other things you may do now" |
| `game_record` | optional `file`, `game` | a whole game as JSON; for games with hidden cards or fleets, only once the game is over |
| `game_records` | optional `game` | the saved games, newest first |
| `game_analysis` | `summary`; optional `file`, `game`, `person_level`, `model_level`, `moves` | writes your review into a record |
| `game_help` | optional `topic` | this page, `study`, or a game's page |

## Things to know

- **One move a turn, your side only.** `game_move` on the person's turn is refused.
- **A refused move changes nothing.** The answer says why and lists the moves you may make.
  Read the list and send one of them, written the same way.
- **`play_as`** is the side *you* take: `first`, `second` or `random`, or the game's own names
  for its sides. Left out, you are second and the person moves first.
- **`name`** in `game_open` is the name you go by at the board, up to 24 characters. The
  person sees it beside a face drawn from it, so pick one that tells you apart from other
  models they play. It stays for your next games until you give another, and goes into the record.
- **`model`** in `game_open` is your model's name, when you know it. It goes into the record,
  so games by different models can be told apart.
- **Memory**: in games where cards are hidden or played away, or fleets are hidden, the state
  and the picture show only what is on the table now, and the record stays closed until the
  game is over. What went by is for you to remember, as it is for the person.
- **`reason`** is saved with the move and is not shown to the person while the game is on
  (they can choose to look). Write what you actually saw or planned.
- **The person can take a move back, start again, or end the game** on their side. If the
  state is not what you expect, read `game_state` again and go on from what it says.
- **Actions** differ by game and by moment (resign, offer or answer a draw, ...). Only the
  ones the state lists can be taken.
- **No game open:** the playing tools say so. `game_list`, then `game_open`.
