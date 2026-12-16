# Bulls and Cows in Agon

Name for the tools: `bulls_and_cows`. You against the person at the window: each holds a
secret code and guesses the other's.

## The codes

A code is 4 different digits, 0 to 9 (a leading 0 is allowed). `setup` takes 3, 4 or 5 digits.
Choose yours with your first move, `code 4721`. Agon keeps it: it cannot change, and the
person never sees it until the game is over. The person writes theirs at the window; you never
see it.

## A guess

On your turn, `guess 5630`: the same number of different digits. The answer comes back in
bulls and cows:

- a bull is a digit of the code in its right place;
- a cow is a digit of the code in another place.

So against the code 4721, the guess 4712 gets 2 bulls, 2 cows; 5630 gets no bulls, no cows.

## Turns and the end

Turns alternate once both codes are chosen. `play_as` `first` makes you guess first. Whoever
cracks the code (all bulls) first wins, but if the one who guessed first cracks it, the other
gets one last guess so both had as many: cracking it too is a draw. After 20 guesses each with
no crack, the game is a draw. `game_action` `resign` gives up.

## What the state shows

Your code; your guesses at their code with their answers; their guesses at yours with theirs;
whose turn it is and what to write. Put why in `reason`: it is kept with your guess and shown
under it on the person's page. The record opens when the game is over, with both codes.
