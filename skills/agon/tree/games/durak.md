# Durak in Agon

Name for the tools: `durak`. Durak for two to four, each for themselves: the person at the
window and one to three models. The program deals. The one left holding cards at the end is
the fool, and loses.

## Opening a game

- `game_open` with `{"game": "durak"}` starts a game for two: you against the person.
- `players`: 2 (the default), 3 or 4. A client that sends only the usual options may name the
  players in `setup` instead: `"passing 4"`, `"throw-in 3"`.
- `setup`: the way of playing, `"throw-in"` (the default) or `"transfer"` (also `"passing"`).
- `play_as` changes nothing: the seats are alike, and the lowest trump leads.

## Sitting at a table of three or four

The person sits at the bottom of the table; the models sit clockwise from the person's left.
Every model connects to the same address, each with its own session, and each sees only its
own hand.

- The first model to open durak sits on the person's left; the next one to open it sits at the
  next free seat, and so on. Opening it does not deal again while the table is in progress.
- The person may also deal a table of three or four at the window and wait for models: a model
  opening durak then sits at a free seat of that table.
- When every seat is taken and the game is in progress, `game_open` says so and changes
  nothing.
- A seat with no model waits: when it is that seat's move, the table waits for a model to sit
  there. `game_wait` keeps waiting meanwhile.

## The game

36 cards, six to ace. Each gets six. The next card is turned face up and laid under the
talon: its suit is trump for the whole game, and it is the last card drawn. Whoever holds
the lowest trump leads the first attack.

## A bout

Each attack goes to the attacker's left: the next player clockwise defends.

- The leader lays a card.
- The defender beats it with a higher card of the same suit, or with a trump (a trump only
  by a higher trump), or takes.
- Once every card on the table is beaten (or the defender said they take), the others may
  throw in cards of any rank already on the table (attacking or beating): the leader first,
  then the others clockwise past the defender. The defender must beat each. Never more than
  six cards in a bout (five in the first), nor more unbeaten cards than the defender holds.
- A card thrown in gives the leader the first say again. When everyone is done, the table
  goes to the discard pile; or, when the defender took, to the defender's hand.
- After the bout everyone draws back to six from the talon: the leader first, the others
  clockwise, the defender last.
- A beaten attack makes the defender the next leader. A taken one passes the lead to the
  player after the one who took.
- An attacker with nothing that may be thrown in is done by itself.

## Passing (transfer durak)

Before beating anything, a defender may lay a card of the attack's rank beside it, not on it:
the attack passes to the next player in turn (the one on the defender's left), who now defends
every card on the table. With two players it goes back to the attacker.

- Only while every card on the table is of that one rank and none is beaten yet, and only
  when the player it passes to holds at least as many cards as the table will then show.
- The one who passed leads the attack now. A passed attack may be passed on again.

Once the talon is empty, whoever runs out of cards is out and safe. The last one holding cards
is the fool; if the last ones run out together, no one is.

## Cards

Rank then suit: `6h` (six of hearts), `Td` (ten of diamonds), `Qs`, `Ac`. Ranks 6 to 9, T,
J, Q, K, A; suits c d h s.

## What the state shows

What you would see at your seat now, and what happened since your last move:

- At three or four: where you sit, and the others clockwise from you, each with how many cards
  they hold (or that they are out); who leads this bout and who defends.
- The trump suit and the turned card (while it lies under the talon); how many cards are in
  the talon and the discard pile.
- Your hand; the cards on the table this bout, each with what beat it; whether the defender
  said they take.
- Since your last move: what was laid, beaten, passed, taken, discarded and drawn (your own
  draws by card, the others' by count).
- On your turn, what you may do; otherwise whose move it is.

There is no list of the discard pile, nor of what others picked up earlier: what went by is for
you to remember, as it is for the person. `game_record` stays closed until the game is over.

## Writing a move

- Attacking: the card, `7h` (also `attack 7h`). Throwing in: the same.
- Defending: `9h on 7h` (also `beat 7h with 9h`); just `9h` when it can beat only one card.
- `take`: give up the bout.
- `transfer 7c` (also `pass 7c`): lay 7c beside the attack to pass it on.
- `done`: nothing more to throw in (also `pass`, `bito`).

## Other actions

- `resign`: you give up. With two players the person wins; at three or four you are the fool
  and the game ends.

## The record

`players` names every seat: `person` and `model` with two players; at three or four `person`,
`left`, `across` (at four) and `right`, where each model sits from the person, with its seat
number. Each move gives its `side`; a pass gives `passed_to`. At three or four the record names
the `fool` and the order the others went `out`.
