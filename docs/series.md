# The series: what every game shares

The aim is to watch how models think and play: weak local ones and the strongest ones, on
the same games, with the same few tools. So the tools stay simple, and every game keeps a
record that can be studied and compared.

From the idea (Sagi, 2026-12-14 and 15): small competitive games against whatever model is
connected (Claude, a local model, any MCP client); chess first, then backgammon and other
thinking games; a game can be ended in the middle; the whole game can be saved as JSON at any
time; a model can then analyse how the person and the model played, move by move, so levels
can be rated and the system improved.

## One window, one server

- Agon is one window: a home screen and the games inside it. The person plays on the board.
- Inside it runs one MCP server on loopback (Streamable HTTP). A small stdio program beside
  it serves clients that start a command, and opens the window at the first tool call.
- `crates/game-mcp` is that server. A game gives its hub a `LiveGame` (its state in words
  and as a picture, how a move is made, what else may be done now, its record) and gets the
  general tools, both transports and the record store.

## The same tools for every game

General, not named after a game; they work on the game that is open:

| Tool | Every game |
|---|---|
| `game_list`, `game_open` | the games; start one (`game`, `play_as`, `model`, `setup`) |
| `game_state` | everything the model needs to choose a move, as plain text, the allowed moves included |
| `game_picture` | the same position as a small PNG (about 450 px, tens of KB), drawn without the window |
| `game_move` | `move` in the game's own notation, and `reason`: why, in a sentence or two (kept in the record) |
| `game_wait` | waits for the person |
| `game_action` | the game's small actions, listed in the state when they can be taken (chess: resign, offer, accept or decline a draw; the others: resign; backgammon's dice roll themselves and it has no doubling cube yet) |
| `game_record`, `game_records`, `game_analysis` | the JSON record, the list, the review |
| `game_help` | the skill tree: the tools, a game's notation, records |

Rules for the tools: one job each, few arguments, an answer a small model can read, and a
refused move answers with the allowed ones. A game adds actions, never new tools.

## Who sits at a game

A model sits at the game it opened with `game_open`, and only there: the tools that act on
the open game refuse it anywhere else and tell it to open that game. When the person enters
a game from the home menu, its seat is empty and the screen offers to connect a model again
(a message to send the model, and the one-time command to connect Agon); a new game started
on the game's own screen keeps the model seated. (Sagi, 2026-12-15.)


The seat is in every game's top bar, right after its name (Sagi's pick 15.12, look B of three,
`game_ui::seat`): "Connect" while it is empty, opening the message and the one-time command;
once a model sits there, a pill with its face, its name and an ✕. The ✕ asks "Disconnect the
model?" and then empties the seat (`Hub::unseat`): the game stays on the screen, the model's
next call is refused, and a model that connects again starts a new game. Below 900 points the
pill keeps the face and the ✕ (the name on hover) and "Connect" is its plug. Wherever a model
shows as connected, it carries this ✕. Flash gets the same seat with the model's side.

The seat for the person (15.12, look C of three, `game_ui::seats`; spec
`docs/specs/2026-12-15-seats-design.md`): a second model at `/mcp/you` plays in the person's
place. The bar shows both seats, each after a small word, "Against" and "For you"; an empty one
keeps its own Connect with its own message and address; below 900 points the words go and "New
game" is its plus alone. While a model plays for the person the board takes no hand and a line
over it says "<name> is playing for you" with "Take my seat back". The hub answers the second
address with a twin host (`Seat::ForYou`) that calls each game's `your_*` methods; a game words
its state from the person's side (`describe_from`, `game_mcp::seat::reword`), and its record
marks those moves `"model for you"`. When both seats are models a move waits 0.9 s after the
last (`hub::PACE`). Every game but Flash has the seat.

A table of three or four (durak, 15.12; spec `docs/specs/2026-12-15-durak-table-design.md`):
several models play the same game at once, each against everyone, all at the one address
`/mcp`. The server gives each client a session at `initialize` (`Mcp-Session-Id`), and the hub
keeps which model seat each session sits in; a game with more than one model seat says so
(`LiveGame::model_seats`) and answers each tool from the asking seat (`state_at`, `play_at`,
`wait_at`, ...), so no tool is added. The first model to open the game starts it or sits at
the person's table; each next one sits at the next free seat (`LiveGame::join`) without a new
deal. The person sets the number of players at New game; an empty seat shows its own Connect on
its name tag, and when it is that seat's turn the table waits for a model. Each seat sees only
its own hand, a move out of turn is refused, and the record names every seat. The seat for the
person stays at `/mcp/you`.

Poker at a table of two to six (15.12; spec `docs/specs/2026-12-15-poker-table-design.md`):
no-limit hold'em, everyone for himself, on `poker_core::Ring`, connected as durak's table is:
each model its own session at `/mcp`, the first to open poker starting the match (`players`
2 to 6, else the count the person set at New match) and each next one sitting at the next free
seat. With three or more the two seats after the button post the blinds; an all-in for less
makes side pots, each won by the best hand among those who paid into it; a player out of chips
leaves the table (its tag dimmed, "Out") and is skipped, and the last one holding chips wins.
Each seat reads its own two cards, every seat's stack, bet and state, the pots and the actions
since its own; the record names every seat (`person`, `model 1` to `model 5`) with every pot
and its winners. Look A: each model by the rim with two small cards above its name tag, the one
to act outlined gold, bets on the felt toward the middle, "Pot 1,240 · Side pot 400" under the
board, the panel listing everyone from the button; an empty seat's tag is its Connect.
Heads-up plays hand by hand as before.

## The skill tree

`skills/agon/`: `SKILL.md`, `tree/tools.md`, `tree/study.md`, and one page a game under
`tree/games/`. The same pages come from `game_help`. They teach how to use the tools and how
a game's moves are written. They never say how to play well: no strategy, no advice on
moves. Models are tested as they are, and a test checks the pages for coaching words.

## The games (picked by Sagi, 2026-12-15)

Chess, backgammon, checkers, sea battle with its hidden fleets, four in a row, poker, durak
and mancala, all built; Taki is kept aside for later. Added the same day: Bulls and Cows
(built, look A notebook), Dots and Boxes (built, look B wooden pegboard), Hex (built, look B
ceramic tiles) and Go (built, look A kaya wood, under Chinese rules with an automatic
dead-stone proposal at the count). Between them they test different things in a model:
looking ahead, counting, risk with dice, reasoning from hidden information, and in Go reading
life, death and territory with no material count to lean on.

## How every game looks

- Designed, not default: the board and its pieces are drawn for the game, in Benthic's frame.
- Two views of the same board, one icon to switch: flat from above (2D, the convenient one),
  and 3D. The 3D view starts from above and tilts into an isometric view that can be turned.
  Backgammon has it; the others get the 3D view too. From above the flat board fades in
  over the 3D set, since models seen from straight above are hard to tell apart.
- A home screen opens first and leads to the games.

## How every game moves

Nothing on a board jumps. Every change is shown as a short, crisp motion, the same in the
flat view and in 3D, so the person sees what happened (`crates/game-motion`):

- A piece is carried to its place in an arc: off at once, set down sharply (`carry`).
  About 0.13 s for the person's own move, 0.2 s for the other side's, a little longer when
  something is taken.
- A taken piece stays until the taker comes down on it, then fades (flat) or sinks into the
  board (3D). A take-back carries the piece back and the taken piece returns.
- Dice are thrown in from the roller's side, bounce and turn, and land on their faces;
  a double parts into four.
- Everything the game does in one instant (a model's whole turn, the next roll) waits in a
  line and is shown in order; a long line plays faster so the board never falls behind.
- The sound of a piece comes when it lands. Reduced motion turns it all off;
  `AGON_SLOW=8` slows it down to look at closely.

## Adding a game

1. `games/<name>/core`: the rules, with no interface, tested on their own.
2. `games/<name>/app`: a session (the shared live game), a `LiveGame` for the hub, the
   screen in Benthic (flat and 3D, the 3D set from `crates/game-3d`), the sounds from a
   Tymbal script, a small picture for `game_picture`.
3. The record in the shared format (`docs/record-format.md`): `moves[]` with `ply`, `by`,
   `move`, `seconds`, `reason`.
4. A page in `skills/agon/tree/games/`, a tile on the home screen (`app/src/lib.rs`).

Chess is the worked example for each step.

## The visual novel (16.12)

A game of another kind: one model tells a story with the person (spec
`docs/specs/2026-12-16-visual-novel-design.md`). It keeps the same tools: a chapter is one
`game_move` (a block of sections: title, text, art, colors, mask, options), the person's answer
comes back through `game_wait`, and the whole story is kept in the record. One model seat, no
seat for the person. Its picture is ASCII the model draws, shown as a glowing CRT, and its text
is typed out with a voice.

## Luck (15.12)

Every die, deck and random pick comes from `crates/game-luck`: each game's seed from the
system's own randomness (`getrandom`), never the clock; xoshiro256** from the seed; unbiased
picks (Lemire); Fisher and Yates for decks. The same seed gives the same game, so records that
keep a seed still replay. Its tests run chi-squared over 600 000 dice, 720 000 pairs and
240 000 shuffles. Luck is never steered: streaks happen, as with real dice. Sagi asked for it
to feel more random and real; before, dice and decks were a xorshift seeded by the clock.

## Pauses a person can follow (15.12)

A backgammon roll that allows nothing stays on the board 2.4 s with its dice, and the note
says whose roll it was and that it has no open point (it was 0.45 s, and Sagi did not see why
his turn passed). A moving checker in backgammon and checkers is lifted as little as a chess
piece (8 % of a place, 10 % larger), so it slides rather than jumps; a backgammon step takes a
little longer for each pip it travels.

## Kept for later, or begun

- **Taki**, the card game.
- **Flash mode** (Sagi, 2026-12-15): load Flash games (`.swf`) into Agon and play them in good
  quality; the person can play, or hand control to a model. The model gets quick screenshots
  of the game and presses keys and moves and clicks the mouse like a player, and the window
  shows live what it is pressing and doing. The aim is to teach it to answer as close to real
  time as it can; how fast it really is depends on the model chosen. Ruffle is the base: the
  open Flash player in Rust on wgpu (MIT or Apache 2.0). The research and the plan in nine
  steps: `docs/research/reports/מצב פלאש לאגון עם Ruffle.md`. Sagi went with its
  recommendations (15.12): files he brings, none bundled or downloaded; the model's default is
  the game frozen while it thinks; H.264 video off; a fork for `getTimer` only if the test
  games need it; a model and the person in one game waits until after step 9.
  - Begun 15.12 (`games/flash/app`): Ruffle pinned to commit `f9325c1`, one wgpu (30.0.2) in
    the build, the movie drawn into a texture on the window's own device and shown by egui
    as it is (sRGB bytes, premultiplied); keys (Shift, Control and Alt too), typed text, the
    text-field keys, clicks, the wheel; pause, start again, close; files dropped on the window
    are kept in `<data>/flash/games`. It is a screen of its own outside the hub until models
    play it. Also 15.12: sound through Agon's own output (rodio, half of Agon's level, the
    window's one mute), saves as `.sol` files in `<data>/flash/saves`, the window's GPU device
    asks for what Ruffle draws with (without it a game asking for 2x anti-aliasing stopped
    Ruffle), and a game that stops Ruffle closes with a note instead of taking Agon down.
    Sagi's first four games (2048, Swords and Sandals 2, Doom, Tetris; AS2 and AS3) open and
    draw; `cargo run -p agon-flash --example probe -- <out> <files>` tries files offscreen.
    The model's side, 15.12: Flash is a game of the hub (`flash`); the model looks with
    `game_picture` (the stage at its own size) and plays a move with `game_move`, a few steps
    in time (`press`, `hold`, `click`, `drag`, `type`, `wait`, up to 10 s; skill page
    `games/flash.md`). Ruffle lives on the window's thread, so a look or a move is queued in
    the session and the window's pilot answers it frame by frame; the game is paused while the
    model thinks and runs only while its move plays (and a tenth of a second after). The seat
    pill is in Flash's top bar; under the game a line shows the move step by step, or that the
    model thinks. Moves ride on `game_move` (one move in the game's notation) rather than a new
    tool. Not yet: real time as a choice, the look of the line (to be chosen from options),
    measuring each model's speed.
    Speed, 15.12 (Sagi: the model was slow, writing a reason each move): every Flash move comes
    back with the new frame (`LiveGame::picture_after_move`), so a round is one call, not two;
    after a move the state is one short line; Flash asks for no `reason`; and moves have a short
    form (`Right`, `Right 300`, `500`, `196,210`, `Left x3`). Agon's side of a round, move and
    picture, measured 0.6 to 0.9 s on 2048 and Tetris; the rest is the model thinking. The
    window gives Ruffle the stage's own scale, so games that draw at a fixed size fill it.
    After Gemini's report on Swords and Sandals 2 (15.12): Ruffle runs on Flash's own thread
    (`runner.rs`), so the model is answered while the window is hidden or behind others (it
    once waited minutes); a click rests the pointer 80 ms first and `hover X Y` rests it only,
    so menus that open on hover open; the model's pointer is drawn in its picture; `settle`
    runs until the screen stops changing (3 s, at most 5); `note …` keeps lines per game in
    `<data>/flash/notes/<name>.md`, shown when the model sits down again. A Benthic dialog
    could end up under its own dimmed page after a click on the page (Sagi: the disconnect
    question was dim and deaf); `game_ui::on_top` keeps every open question on top.
