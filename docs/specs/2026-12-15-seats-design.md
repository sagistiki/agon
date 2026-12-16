# Seats in Agon: design

Sagi, 2026-12-15 (in chat): "a feature to connect two agents at two different addresses: the
main one, as now, plays against the person; the second one we connect replaces the person and
can play in their place, so two models can play each other. At least one is the AI side."
And: "make it comfortable and clear what I am choosing when I connect." Then (15.12): "finish
everything, including the seats and connecting more than one agent at once".

## Intent

Let two models play each other at the person's board, with the person watching, or let a
model take the person's seat for a while and give it back. The point of Agon is seeing how
models think: two models against each other show it twice over, and the records then hold
both sides' reasons.

## Goals

- A second address for the person's side, next to the one that exists:
  - against you: `http://127.0.0.1:7878/mcp` (as now);
  - for you: `http://127.0.0.1:7878/mcp/you` (new).
- Connecting says plainly which seat a model is taking: the Connect popover offers both
  seats, each with its own message for the model and its own one-time command.
- Both seats in the bar, each labelled: the model against you and the model playing for you,
  each with its ✕ (with a confirmation, as now). The second ✕ gives the person their seat back.
- While a model sits in the person's seat, the board does not take the person's clicks (a
  quiet line says whose seat it is), and the person can watch at a pace they can follow:
  each move shows for at least a moment before the next side's tools answer.
- Each seat sees only its own side: in the games with hidden things (sea battle, poker, durak,
  Bulls and Cows), the model for you sees the person's fleet, hand or code and never the
  other's, exactly as the model against you sees only its own.
- The record names both models, and each move carries its own model's reason.

## Non-goals

- Not two people at two computers.
- Not more than two models in one game yet (that is the next piece, durak and poker for 3 to 4
  players).
- No new tools: the same `game_*` tools at the second address, answering for the person's side.

## How the person's seat plays

- The model for you calls `game_open` for the game that is open (or for a new one, which
  opens it as the person would), then `game_state`, `game_move`, `game_wait` as the model
  against you does. Its state says "You play for the person, as red (or white, first…)".
- `game_open` from the seat for you never restarts a game in progress: it sits down at it.
- If no model sits against the person, the model for you plays against the person's
  opponent seat left empty: the game waits for a model at the other address (its state says
  so), as games wait now for a model to connect.
- The pace: when both seats are models, each answer to `game_move` waits until the screen has
  shown the move (the motion queue is idle) and at least 0.6 s more, so the person sees every
  move.

## The screen

- The bar: the pill against you, then (when taken) the pill for you, marked "for you" so the
  two never mix; each with its own ✕. Narrow windows show the faces only.
- The Connect popover: two choices, "Against you" and "For you", each opening its message and
  command; the address for you is shown only under "For you".
- The board while the seat for you is taken: no hover, no clicks; a small line over the board
  "<name> is playing for you" with "Take my seat back" (the same as the ✕).
- The look (Sagi's pick 15.12, option C "two labelled seats" of
  `.superpowers/brainstorm/84423-1797348206/content/seats-looks-v1.html`): a small muted word
  before each seat in the bar, "Against" and "For you"; each seat is its pill (face, name, ✕)
  when taken, or its own "Connect" when empty, so both seats always show and say what they
  are. Each seat's Connect popover holds only that seat's message and command ("A model to
  play for you … It plays your side; the board waits while it does").
- Narrow windows: the words go, the faces and the Connects stay.

## Approaches considered

1. **A seat on the hub, the same tools at a second path (chosen):** the HTTP server answers
   `/mcp/you` with a second host over the same hub, whose tools act for the person's side; each
   game gains the person's side of its tools (`state_for`, `play_for`, `wait_for`) next to the
   model's, mostly by giving its describe a side to speak to.
2. A second server on another port: two ports to remember, two commands; no gain.
3. A "seat" argument on every tool: a model could switch sides by mistake; rejected.

## Order of work

1. The hub and the second path; the Connect popover's two choices; the second pill; the board
   holding still; the pace.
2. The person's side of the tools, game by game: the open games first (chess, checkers, four in
   a row, mancala, backgammon, Dots and Boxes, Hex), then the hidden ones (sea battle, Bulls and
   Cows, poker, durak), each with a test that its state never shows the other side's hidden
   things.

## Left to the builder

The exact pace; the wording of the line over the board; file layout.

## Tests

- Two clients at the two addresses play a whole game of mancala to the end through the tools,
  each seeing its own side; the record names both models with their reasons.
- For each hidden game: the seat for you never sees the opponent's hidden things, and the seat
  against you never sees the person's.
- The board refuses clicks while the seat for you is taken, and takes them again after its ✕.
