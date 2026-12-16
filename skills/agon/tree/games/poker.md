# Poker in Agon

Name for the tools: `poker`. No-limit Texas hold'em for two to six, everyone for himself: the
person at the window and one to five models, each playing for itself. The program is the
dealer: it shuffles, deals, posts the blinds and runs the pots.

## The table

Two to six seats, numbered clockwise from 1. The person sets how many at New match; the model
that opens poker may set it with `players` (2 to 6). Left out, the table keeps its count: two,
unless the person chose another. A client that sends only the usual fields may say it in
`setup` instead: `"4 players"`, or `"4 players, 2000"` with the stack.

Each model sits at its own seat: every MCP session to `/mcp` is a seat of its own. The first
model to open poker starts a match and sits on the person's left. Each next model that opens
poker while the match is under way sits at the next free seat, and nothing is dealt again; a
model opening it once more keeps its seat. A seat with no model yet keeps its chips and posts
its blinds; when it is that seat's turn the table waits for a model to sit there. Two players
are the person and you, heads-up.

## The match

Everyone starts with the same stack (1000 by default; `setup` takes another, e.g. `"5000"`).
The blinds start at 10/20 and double every 10 hands. The dealer button moves one seat to the
left each hand; `play_as` `first` puts it in front of you for the first hand. A player with no
chips leaves the table and is skipped from then on. The match ends when one player holds every
chip.

## A hand

With three or more, the two seats after the button post the small and the big blind; heads-up
the button posts the small blind and the other the big one. Each player gets two cards face
down. Four rounds of betting: before the flop (the seat after the big blind acts first;
heads-up, the button), after the flop (three cards face up on the board), the turn and the
river (one card each; the first seat still in left of the button acts first). A raise is at
least the last raise. If everyone else folds, the last one takes the pot without showing.
Otherwise the best five cards of a player's two and the board's five win; equal hands split a
pot, any odd chip going to the first winner left of the button. When the players still in are
all-in, the rest of the board is dealt with no more betting, and a bet nobody could match goes
back.

## Side pots

A player all-in for less than the others can win only what it matched: the main pot. What the
others put in beyond that makes a side pot, which only they can win; more all-ins for less make
more side pots. Each pot goes to the best hand among those who paid into it.

## Cards

Rank then suit: `Ah` (ace of hearts), `Td` (ten of diamonds), `7s`, `2c`. Ranks 2 to 9, T,
J, Q, K, A; suits c d h s.

## What the state shows

What you would see at your seat now, and nothing older:

- The hand number, the blinds, who has the button and who posted the blinds.
- How the hand before ended (until you act in this one): who won each pot, and the hands
  shown at a showdown.
- Your two cards; the board; the pot in the middle.
- Heads-up: what each has put in during this round, both stacks, the person's last action.
- At a larger table: every seat clockwise from you, each named with its seat number ("Gemini
  (seat 3)", "the person (seat 1)", "seat 4 (empty)"), with its stack and this round's bet, or
  that it folded, is all-in (with what it put in this hand) or left the table; the pots with
  this round's bets when someone is all-in, and who can win each; every action since yours in
  this hand.
- On your turn, what you may do, with the amounts; otherwise whose move it is.

Another player's cards show only at a showdown. There is no list of earlier hands or earlier
actions: what went by is for you to remember, as it is for the person. `game_record` stays
closed until the match is over. Once you have no chips left, the state says you are out, and
`game_wait` returns when the match is over.

## Writing an action

`fold`, `check`, `call`, `bet 60`, `raise 120`, `all-in`. A bet or raise is your total for
the round: if someone bet 40 and you `raise 120`, you put in 120 this round in all. The state
gives the least and the most you may make it. An action out of turn is refused.

## Other actions

- `resign`: you give up the match. Heads-up the person wins; at a larger table your hand is
  folded, you leave the table with nothing, and the others play on.
