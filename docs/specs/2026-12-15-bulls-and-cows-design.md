# Bulls and Cows in Agon: design

Sagi, 2026-12-15. Picked from a page of ten classic thinking games (with Hex and Dots and Boxes,
which follow); rules and look settled in chat; look A "Notebook" chosen from three rendered
mockups (`.superpowers/brainstorm/84423-1797348206/content/bulls-looks-v7.html`).

## Intent

A ninth game in Agon: the person against a model, each holding a secret code and guessing the
other's. It is chosen because it shows a model's reasoning step by step: every guess narrows
what the code can be, and the model writes why. It must feel like the game played at home on
squared paper.

## Goals

- The classic game as Sagi knows it: codes of different digits, bulls and cows.
- He types his own code; the model chooses its own through its tools; Agon holds both.
- Fair: the model never learns the person's code, and cannot change its own once set.
- The notebook look exactly as the picked mockup, at Agon's level of finish (motion, sound,
  the seat pill, records, the skill page, the home tile).

## Non-goals and anti-goals

- No 3D view: a notebook is flat (builder's call, stated to Sagi).
- No hints, no solver, no "possible codes left" counter: the game shows what the players wrote.
- Not Mastermind: no coloured pegs, no pegboard; digits only.
- Failure even if it works: a code that leaks to the model (state, picture, record, errors,
  timing); a look that drifts from the mockup; a guess accepted that breaks the rules.

## Rules

- A code is n different digits, 0 to 9, a leading 0 allowed. n is 4 by default; the setup
  takes 3, 4 or 5 (`setup: "3 digits"`).
- Guesses follow the same rule (n different digits): the keypad greys digits already in the
  guess being written.
- Answer to a guess: bulls = digits in the right place; cows = digits in the code in another
  place.
- Both codes are set before any guess. The person writes theirs on the screen; the model sets
  its own with its first move, `code 4721`.
- Turns alternate. Who guesses first: chosen in the new game popover (you, the model, either,
  "either" drawn at random each game); `play_as` for the model (`first`, `second`, `random`).
  There is no series or running score.
- The end: the side that cracks the code (n bulls) first wins, except that when the starter
  cracks it, the other side gets one last guess, so both had as many: if that guess also
  cracks it, the game is a draw. After 20 guesses each with no crack, a draw.
- Either side may resign; the person may end with no result (as the other games).
- No take-backs: a guess written is written.

## The model's side (MCP)

- Game id `bulls_and_cows`, title "Bulls and Cows".
- `game_open {"game": "bulls_and_cows", "play_as": …, "setup": "4 digits", "name": …}`.
- Moves: `code 4721` (once, first), then `guess 5630`. A refused move says why and what is
  allowed (length, different digits, whose turn, code not set yet).
- `game_state`, as words: n; whose turn; the model's own code ("Your code: 4721, only you know
  it"); both columns in order with their answers ("1) 1234: 1 bull, 1 cow"); the person's
  guesses at the model's code are shown too, as on the paper; how a move is written. Never the
  person's code, nothing derived from it beyond the answers already given.
- `game_picture`: the notebook page as a small PNG, both columns and the answers, the
  person's code never drawn (it is drawn blank on the model's picture).
- `game_wait`: until it is the model's turn (to set its code or to guess) or the game is over.
- `game_action`: resign.
- Record: closed while the game is played (as poker), then every guess with its answer, who
  wrote it, the time, the model's reasons, and both codes. The person's code is not written
  into any record (saved or analysed) until the game is over. "Never leaks" means through
  Agon's tools, as in poker and sea battle; the person's own screen shows their code. `docs/record-format.md` gets a
  section; the skill tree gets `tree/games/bulls_and_cows.md` (how moves are written, what
  the state shows; no strategy).

## Look A, Notebook (build exactly as the mockup)

- The page: off-white paper `#fbfaf4` with a light blue grid `#cfe0ef`, squares of a fixed
  size (the mockup's, enlarged as it was shown); a bigger window shows more of the page.
- The bar: Agon's usual toolbar on paper colour, a 2-point red line `#e07a7a` under it;
  "Bulls and Cows" as the title, the seat pill after it (`game_ui::seat`), whose turn at the
  right in red handwriting.
- Two columns: headings in Chalkboard SE, red `#8a2f2f`: "Your guesses at its code", "Its
  guesses at your code". Under each heading the side's latest guess written large, with its
  answer (Sagi, 15.12: "the big number of each side is the latest"); below it the earlier
  guesses at the normal size, newest first, the column scrolling when they do not fit.
  Guesses in Bradley Hand Bold, blue `#22336b`.
- Answers at the column's right: a filled green dot per bull (`#2e8b57`, Sagi: "in green what
  is good"), a blue ring per cow. Only the counts: no digit is marked, since the game never
  tells which digits are right. A guess that cracks the code is written all in green.
- The model's reason under each of its guesses, Bradley Hand, `#5b6b9a`, in quotes: in full
  under the latest; up to two lines under the earlier ones, the whole on hover. (Sagi, 15.12:
  reasons stay in every game but Flash; they show the model's thinking and its record.)
- The bottom line: "your code" (Chalkboard SE, red) and the person's code in red handwriting,
  underlined; the guess being written on n pen underlines; the keypad 0 to 9 as small boxed
  digits (Chalkboard SE, blue, 1.2-point box), used digits faded to a quarter.
- Fonts are read from the Mac (`/System/Library/Fonts/Supplemental/Bradley Hand Bold.ttf`,
  `ChalkboardSE.ttc`), not bundled; where they are missing, egui's own font stands in.
- Before the codes: the page asks "Write your secret code" with the n underlines and the
  keypad; then "Waiting for <model> to choose its code".
- The end: the winning row circled by hand in red; both codes written out; a line saying who
  cracked it in how many; "New game".
- Night mode: the same paper, dimmed (builder's call; the mockup is by day only).

## Motion and sound

- A guess is written digit by digit, as by pen (each digit fading and settling in about a
  tenth of a second), then its marks are drawn one by one. The model's guesses play the same
  way, a moment behind (the `Shown` line every game uses).
- The win: the circle is drawn round the row.
- Sounds made with Tymbal, quiet: a pencil scratch per digit, a tap per mark, a short ending.
  Shared mute as every game. `reduced_motion` writes at once.

## Input

- Keys 0 to 9 write, Backspace erases, Enter sends; the keypad does the same with clicks.
- Sending: Enter, or a red handwritten "guess ✓" that appears beside the underlines once all n
  digits are written (builder's call: the mockup has no send control).

## Window

- No side panel (the mockup has none): the two columns are the history.
- New game popover: who guesses first (you, the model, either), 3, 4 or 5 digits.
- The home tile: a small notebook page with a few guesses.
- Seats: the pill as every game. The coming seats work (a second model playing for the person)
  must be able to take the person's side later: keep the person's code entry and guess input
  behind the same session calls a model would use.

## Approaches considered

1. **Like every Agon game (chosen):** `games/bulls-and-cows/core` (rules, no UI) and
   `games/bulls-and-cows/app` (session, live game for the hub, picture, motion, screen),
   wired into the app as the others are. Reuses the hub, records, seat, sounds, motion.
2. A shared deduction-game engine for future code-breaking games: more than this game needs.
3. A web view for the notebook: Agon is egui throughout; rejected.

## Left to the builder

The exact motion timings within the "about a tenth of a second" feel; the picture's drawing of
digits (a small built-in pixel font is fine); file layout inside the two crates; test names.

## Tests

- Rules: answers for many codes and guesses; validation; the starter's last-guess rule, the
  draw after 20 each; resign.
- Fairness: the model's state, picture, errors and (while playing) record never contain the
  person's code.
- A whole game through the tools (as the other games' tests).
- Screens through benthic-check: before the codes, mid-game, the end, a small window.
