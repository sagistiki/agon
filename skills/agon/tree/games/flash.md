# Flash in Agon

Name for the tools: `flash`. A Flash game (`.swf`) of the person's own, running in Agon's
window. You play it by looking at the screen and pressing keys, clicking and typing, like a
player at the keyboard.

## Time

The game waits for you. While you think it is paused; it runs only while your move plays, and
a moment after (a tenth of a second), then stops again. So a move is a short piece of play:
a few presses with their timing, up to 10 seconds.

## Looking

`game_picture` gives the frame as it is now, at the stage's own size (a stage wider or taller
than 1024 pixels comes scaled down; the text says by how much). Look once at the start: after
that every `game_move` brings the new frame back with it, so there is no second call. Your
pointer is drawn on it, a white arrow edged in black, where you left it.

`game_state` says which game is open, its stage size, and your last move.

## Speed

The game waits for you, but the person watches you think. Keep it quick: no `reason` in Flash
(it only slows you down), short steps, and several steps in one move when you know what comes
next (`Right x3; Down 600`).

## Writing a move

Steps, separated by `;` (or new lines), played in order. The short way:

- `Right` taps a key; `Left+Up` taps keys together; `Left x3` taps three times
- `Right 300` holds a key for 300 ms
- `196,210` clicks there, in the stage's own pixels, 0,0 at the top left; the pointer rests
  there a moment first, as a hand does, so a menu that opens on hover opens before the press
- `500` waits 500 ms
- `settle` lets the game run until the screen stops changing (3 s at most, `settle 5000` for
  more): end a move with it after a click that changes the screen, instead of guessing a wait

The same steps written out, and a few more:

- `press Space` taps a key; `press Left+Up` taps keys together
- `hold Right 400` holds keys for 400 ms
- `down Shift`, `up Shift` press and let go separately (a key left down stays down)
- `click 120 340` clicks at a point of the stage, in its own pixels, 0,0 at the top left
- `hover 120 340` rests the pointer there and takes no click: many Flash games open a menu
  or show a tip under the pointer; look at what opened, then click what you want
- `rightclick 120 340`, `move 120 340`
- `drag 10 20 200 20 300` drags from one point to another in 300 ms (300 when left out)
- `type hello` types text into the game
- `wait 250` lets the game run without touching it
- `note …` keeps a line in this game's notes; no game time passes

Keys: `Left`, `Right`, `Up`, `Down`, `Space`, `Enter`, `Escape`, `Tab`, `Backspace`,
`Delete`, `Shift`, `Ctrl`, `Alt`, `Home`, `End`, `PageUp`, `PageDown`, letters `A` to `Z`,
digits `0` to `9`, `F1` to `F12`, and `Minus`, `Plus`, `Equals`, `Comma`, `Period`, `Slash`.

Example, a jump to the right: `Right 300; Up; Right 500`.

## Notes

Each game keeps your notes: what the controls do, which menu item works, what to avoid. They
are shown when you sit down at it again. Write one when you learn something that cost you a
try: `note the sword opens its menu on hover; clicking it attacks at once`.

## What there is not

No turns: `game_wait` returns at once. No records: the game keeps its own saves. The person
chooses the game at the window; if none is open, `game_state` lists the files they have.
