# Durak for 3 to 4 players (rules and look decided 15.12)

Sagi, 15.12: durak at a table of three or four, everyone for himself (no pairs), with the
passing rule as an option. Built after the seats (`2026-12-15-seats-design.md`), since every
seat but the person's is a model.

## Who sits where

- Three or four seats around the table: the person at the bottom, the others clockwise from
  their left. The person's seat is the person or a model playing for them; every other seat is
  a model against them.
- Play goes clockwise: each attack is at the player on the attacker's left.

## The rules

- Six cards each, the trump from the talon's bottom card, laid across under it.
- The first attacker holds the lowest trump; after that, a beaten attack passes the lead to the
  one who defended, and a taken one to the player after the one who took.
- The main attacker leads; when they are done, the others may throw in, one after another
  clockwise, cards of ranks already on the table, as long as the bout holds no more than six
  attacks and no more than the defender holds.
- Refilling to six after a bout: the main attacker first, then the others clockwise, the
  defender last.
- A player with no cards when the talon is empty is out and safe; the last one holding cards is
  the fool.

## Passing (an option at the game's start, as "Transfer" is now for two)

- Before beating anything, the defender may lay a card of the attack's rank *beside* the
  attack, not on it: the attack passes to the next player in turn (the one on the defender's
  left), who now defends every card on the table. With two players it goes back to the attacker,
  as it does today.
- Only while every card on the table is of that one rank and none is beaten yet, and only when
  the player it passes to holds at least as many cards as the table will then show.
- The one who passed joins the attackers and may throw in. A passed attack may be passed on
  again, around the table.
- At the board: the card laid beside the attack, with its place marked while passing is
  possible; when the card could also beat, the person chooses on or beside.

## The look (Sagi's pick 15.12: A, around the table, of three)

For three or four players. With two, the table keeps today's look (the opponent across, the
old panel, "Pass it back"): Sagi's decision 15.12, after both were built.

Board: `.superpowers/brainstorm/84423-1797348206/content/durak-table-looks-v1.html`, option A.
- Today's felt with its wooden rim. Each opponent sits on their own side: on the left, across,
  on the right (with three players, left and right); their fan of backs faces the middle, and a
  name tag on the rim beside it: face, name, card count. The defender's tag glows gold with
  "Defends next"; the attacker's says "Attacking" in muted words.
- The talon with the trump across under it in the top left corner; the discard pile in the
  top right; the bout in the middle; the person's hand at the bottom, as today.
- A soft gold arrow shows where the attack goes. While passing is possible the place beside the
  attack is marked, dashed gold with "pass" and the name it goes to.
- The panel on the right lists everyone in turn order, the person first, each card with face,
  name, state and count; the defender's card outlined gold; then the trump, talon, discard and
  the rule ("Passing on").
- The hint line under the table: "Beat the 7♣, or lay a 7 beside it to pass the attack to
  Gemini", with Take.

## How each model connects (my call, 15.12)

One address for every model against the person, `/mcp`, as today: each model's MCP session gets
its own seat. The server gives each client a session id when it connects (`Mcp-Session-Id`, as
the MCP HTTP transport has it) and the hub keeps which seat each session sits in; the first to
open the table sits on the person's left, the next across, and so on. The person sets the number
of players at New game; an empty seat shows its own Connect on its name tag, with the same
message and command as today. The seat for the person stays at `/mcp/you`. (An address per
seat was the other way: every seat would need its own registration, and every model session
would see every seat's tools.)
