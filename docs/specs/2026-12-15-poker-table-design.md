# Poker for 3 to 6 players (rules and look decided 15.12)

The next piece after the seats, with durak for 3 to 4 (`2026-12-15-durak-table-design.md`): a
no-limit Texas hold'em table where the person sits with several models, everyone for himself.
Today's poker is heads-up (`games/poker/core`).

## Who sits where

- Three to six seats around the table: the person at the bottom, the others clockwise from
  their left. The person's seat is the person or a model playing for them; every other seat is
  a model against them. Each seat sees its own two cards only, and others' at a showdown as
  the rules show them.

## The rules

- A match starts with equal stacks. The button moves one seat clockwise each hand; the seat on
  its left posts the small blind, the next the big blind. With three or more players the button
  does not post a blind (heads-up, as today, the button posts the small one).
- Before the flop the seat left of the big blind acts first; after it, the first seat still in
  left of the button.
- A bet or raise is written as the total put in during the round, as today; a raise is at least
  the last raise.
- All-in for less makes side pots: each pot goes to the best hand among those who put into it;
  a tie splits it, an odd chip to the first winner left of the button.
- A player with no chips leaves the table; the match ends when one player holds every chip.
  The blinds double every so many hands, as today.

## The rules engine

`games/poker/core/src/ring.rs` (`Ring`), built 15.12: heads-up it plays hand by hand as `Match`
(tested over 300 matches), side pots by the levels the players still in put in, players out of
chips leave the table in order.

## The look (Sagi's pick 15.12: A, cards and tag by the rim, of three)

Board: `.superpowers/brainstorm/84423-1797348206/content/poker-table-looks-v1.html`, option A.
- Today's oval felt and wooden rim; the person's two cards at the bottom with the dealer
  button beside the button's seat; the board's five places in the middle, and under them one
  line "Pot 1,240 · Side pot 400".
- Each opponent by the rim, around the table clockwise from the person's left: two small
  card backs above a name tag (face, name, stack); the one to act has a gold outline; all-in
  shows "All-in" in gold on the tag; a fold takes the cards away, dims the tag and says
  "Folded" under it. Each bet lies on the felt between the seat and the middle: chips and a
  number.
- The panel lists everyone from the button, the one to act outlined gold, each with state
  ("Button · called 120", "To act", "Folded", "All-in") and stack.
- The hint line under the table: whose turn, or the person's actions as today.

## How each model connects

As Durak's table: one address `/mcp`, a seat per MCP session; the seat for the person at
`/mcp/you`.