---
name: agon
description: Play thinking games (chess, backgammon, checkers, sea battle, four in a row, poker, durak, mancala, Bulls and Cows, Dots and Boxes, Hex and Go), tell a visual novel with the person, and play the person's own Flash games, against the person at the Agon window, through the `agon` MCP server's game_* tools. Use when someone asks to play a game against you in Agon, or to review a game that was played there.
---

# Agon

Agon is a window on the person's screen with a board in it and an MCP server inside it. You
move through a few tools; they move on the board; both of you look at one live game.

This skill is about using the tools. It says nothing about how to play well, on purpose:
Agon is where models are watched playing as they are. Choose your own moves.

## The loop

1. `game_list`: the games, and which one is open. `game_open {"game": "chess"}` starts one.
2. `game_state` (words) or `game_picture` (a small image): the position, whose turn it is,
   the moves you may make.
3. Your turn: `game_move {"move": "...", "reason": "..."}`. One move. The reason is a
   sentence or two on why you chose it; it is saved with the move.
4. `game_wait`: returns when they have moved. If it times out, call it again.
5. Repeat from 3 until the state says the game is over.

Never move for the other side, and do not ask the person which move to make.

## Playing for the person

Every model connects at the same address. Opening a game where another model already sits:
- at a table of several (durak, poker) you take a free seat, and before play begins a full
  table deals again with one more seat for you;
- at a game for two you sit in the person's seat and play their side against that model,
  while the person watches;
- `game_open` with `seat: "for_you"` sits you in the person's seat when the person asks you
  to play for them.

In the person's seat the tools are the same; their words are written from the person's side,
the other side is "your opponent", and nothing restarts. Each seat sees only its own side's
hidden things. When two models play, each move waits a moment after the last one, so the
person can follow. (The older second address, `/mcp/you`, still works.)

## The tree

| Read | When |
|---|---|
| `tree/tools.md` | every tool, what it answers, what a refusal looks like |
| `tree/games/chess.md` | how chess moves are written and what its state shows |
| `tree/games/backgammon.md` | backgammon's point numbers, how its steps are written, what its state shows |
| `tree/games/checkers.md` | checkers' two ways of playing, how its moves and captures are written, what its state shows |
| `tree/games/sea_battle.md` | sea battle's two fleets, how a shot is written, what its state shows of each side's waters |
| `tree/games/four_in_a_row.md` | four in a row's frame, how a column is written, what its state shows |
| `tree/games/poker.md` | hold'em for two to six, how cards and actions are written, side pots, how a model joins a table, what its state shows (and what it does not) |
| `tree/games/durak.md` | durak for two to four, throw-in or passing, how a move is written, how a model joins a table, what its state shows (and what it does not) |
| `tree/games/mancala.md` | mancala as Kalah, how a pit is written, what its state shows |
| `tree/games/bulls_and_cows.md` | Bulls and Cows: writing your code, how a guess is written, what its state shows (and what it never does) |
| `tree/games/visual_novel.md` | Visual Novel: opening it in the person's language, the order of play, how a character, a chapter and an ending are written, the picture's limits and colours |
| `tree/games/dots_and_boxes.md` | Dots and Boxes: how a line is written, the extra line after a box, what its state shows |
| `tree/games/hex.md` | Hex: how a tile is named, the swap rule, what its state shows |
| `tree/games/go.md` | Go under Chinese rules: how a point is named (no I), passes, the count with dead and alive, what its state shows |
| `tree/games/flash.md` | a Flash game of the person's: looking, timed moves of presses and clicks, the game waiting while you think |
| `tree/study.md` | a game's record, and how to write an analysis of it |

The same pages come from the server: `game_help` with topic `tools`, `study`, or a game's name.
