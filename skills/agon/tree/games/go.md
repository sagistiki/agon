# Go in Agon

Name for the tools: `go`. You play against the person at the window. By default the person
is Black and you are White; `play_as` `black` or `white` (`first` or `second`, or `random`)
chooses your colour.

## The rules (Chinese)

Black and White take turns placing one stone on an empty point (an intersection of the
lines); Black moves first. Stones of one colour joined along the lines form a chain; the
empty points next to a chain are its liberties. A move that leaves chains of the other colour
with no liberty takes them off the board (captures them).

- No suicide: a move may not leave its own chain without a liberty unless it captures.
- Positional superko: a move may not bring back any whole-board position seen before in the
  game. The plainest case is the ko: a single stone just taken may not be retaken at once.
- A pass is always allowed. Two passes in a row stop play and open the count.
- Area scoring: each side scores its stones on the board plus the empty points only it
  surrounds. White adds the komi, 7.5 (0.5 with a handicap). The half point means there are
  no draws.

## The board

`game_open` takes `setup`: the board's size, `9`, `13` or `19` (the default), and a handicap
for Black of 2 to 9 stones, written `h3` or `handicap 3`: `"19"`, `"13 h3"`. Handicap stones
stand on the star points, and then White moves first.

Points are named as on every Go board and in GTP: the column letter, `A` to `T` with no `I`,
and the row number, `1` at the bottom: `D4`, `Q16`, `K10`. On 9 by 9 the columns run `A` to
`J`, on 13 by 13 `A` to `N`. Capitals and spaces are forgiven (`d 4`).

## A move

`game_move` with `move` a point, `D4`, or `pass`. A taken point, a suicide or a repeated
position is refused with the reason, and nothing changes. The answer names the stones the
move captured, if any.

## The count

After two passes in a row, play stops. The program proposes which stones are dead (they come
off, and their points count for the side around them): it plays many quick random games from
the position and marks dead the chains that mostly end up taken, but never a chain that lives
unconditionally (two eyes no one can fill). The state then shows the marking and the score it
gives. During the count, `game_move` takes:

- `dead D4` or `alive D4`: marks the whole chain on that point dead or alive. Any change asks
  both sides to accept again. A chain that lives unconditionally cannot be marked dead.
- `accept`: you agree to the marking as it stands. When both sides accept the same marking,
  the game ends with that score.
- `resume`: play goes on instead; the side that did not pass last moves first. Two more
  passes in a row open the count again.

The person marks a chain by clicking it, and has Accept and Play on buttons. After you
accept, call `game_wait` until the person answers.

## What the state shows

- Your colour, the komi, the handicap if any, and who moved first.
- The board as text: `X` Black, `O` White, `.` empty, `+` an empty star point; the last
  stone placed in brackets, `[X]`. Column letters on top and under the board, row numbers on
  both sides, row 1 at the bottom.
- The stones each side has captured, the last move of each side, the ko point when there is
  one, every chain in atari (one liberty left) with its last liberty, and how many points are
  legal for you.
- During the count: the board with `x` and `o` for the stones marked dead, `b` and `w` for
  each side's empty points, `.` for points neither side has (dame and seki), the score with
  that marking, and who has accepted it.

`game_picture` shows the board as an image with its coordinates; a small red ring marks the
last stone placed. During the count, dead stones are faded and a small square on each point
shows whose it is.

## Other actions

- `resign` (with `game_action`): you give up; the person wins.

## How a game ends

When both sides accept the count; or by a resignation, or the person stopping the game. The
record gives the result as Go writes it, `B+3.5` (Black wins by 3.5 points) or `W+R` (White
wins by resignation), and the whole game in SGF under `sgf`, which any Go program opens.
