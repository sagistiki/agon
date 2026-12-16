# Visual Novel in Agon

Name for the tools: `visual_novel`. Not a contest: you tell a story with the person at the
window, a chapter at a time. You write each chapter and draw its picture in ASCII; the person
chooses what happens next.

## Opening

`game_open {"game": "visual_novel"}`. The person picks a world, an energy, a direction, a
length and a story language on the screen; `game_wait` until they do. If they write words of
their own in another language at any point, follow them into that language from then on
(`game_state` always names the active language). A setup may pick options itself:
`language he; world dungeon; energy horror; direction 1; length medium`
(worlds: `neon`, `fog`, `station`, `haunted`, `isles`, `dungeon`, `village`, `free`;
energies: `light`, `adventure`, `mystery`, `horror`, `dark`, `romantic`;
direction `1` to `3` or `any`; length `short` (6), `medium` (12) or `open`).

## The order of play

1. Your first move is `character`: the person's own character for this world (keep each field
   sharp and grounded — 1 to 2 concrete sentences, not a biography wall).
2. The person takes it, or asks for a change; a change asked for wants a new `character`.
3. Once they take it, every move is a `chapter`. The person answers each with one of your
   three suggestions or their own words; `game_state` shows what they said.
4. An `ending` closes the story (no options). `game_action` `end` ends it with no ending.

After each move, `game_wait` for the person.

## How a move is written

One `game_move` with a block of lines. The first line names the kind; then sections, each
opened by its name and a colon at the start of a line:

```
chapter
title: The lighthouse
place: North jetty · low tide
goal: Find who lit the lamp before the fog closes in
notes:
- Brass key (warm in your pocket)
- The lower door was unlocked from inside
text: The boat scrapes sand a moment before the tide turns.
High above, something crosses the yellow beam and stops.
The iron door at the base stands an inch ajar.
Voice: "You're late. Come up before it hears the oars."
art:
         _/\_                _.--._
        /____\ ===---      .'::::::'.
        |[**]|=====------ /::::::::::\
       _|____|_===---     |::::::::::|
        |    |            \::::::::::/
        |####|             '.::::::.'
~~~~~~~~|    |~~~~~~~~~~~~~~~~~~~~~~~~~~~~
colors:
_/\| w ; [] Y ; * Y ; = Y ; - y ; # r ; : a ; '. a ; ~ b
options:
1. Slip inside quietly and listen at the stairs
2. Call back and ask who is up there
3. Stay on the sand and inspect the warm brass key
```

- `chapter`: `title` (at most 60 letters), optional `place` (at most 60), optional `goal`
  (at most 100), optional `notes` (up to 4 short lines, each at most 80), `text` (at most
  1200, multi-line allowed), `art`, `colors` and `mask` (both optional), `options` (exactly
  three, one a line, each at most 90).
- `character`: `name`, `look`, `personality`, `backstory` (each at most 500), `art` (a
  portrait), `colors`, `mask`, `options` (three changes the person might ask for). The screen
  adds its own button for taking the character as it is.
- `ending`: `title`, optional `place`, optional `notes`, `text`, `art`, `colors`, `mask`.

If a chapter leaves out `place`, `goal` or `notes`, the previous chapter's values carry
forward automatically. Updating them keeps both the screen and your own memory anchored.

## Telling a gripping story

- **Clear opening, clear direction:** Chapter 1 must establish three things fast and cleanly:
  *where* we are, *what* is right in front of us, and *one concrete goal* (plus one strange or
  unsettling hook). Never dump five mysteries at once.
- **Short beats, live speech:** Write 3 to 6 crisp lines (~250–500 letters) with line breaks
  between beats rather than one dense wall of prose. Put spoken lines on their own line as
  `Name: "..."` — the screen highlights the speaker automatically.
- **Grounded, physical realism:** Even in wild, bizarre, tabletop-style or horrific worlds,
  make every detail feel tactile and real — damp stone, flickering oil, dry nerves, odd local
  rules that actually bite if broken. Real dread and wonder come from concrete details, never
  cartoon clichés or purple prose.
- **Natural voice in the active language:** Write the way real people speak and modern fiction
  reads in that language. In Hebrew, use natural, sharp Israeli Hebrew — direct verbs, real
  dialogue, never stiff translated idioms.
- **Real agency and wild consequences:** Treat the person's choice — especially unexpected
  custom input — like a great tabletop game master. Let choices truly alter the scene, create
  surprising turns, and leave lasting traces in `notes:` (items, wounds, debts, weird rules,
  allies) that pay off later.
- **Three genuinely different options:** Never offer three polite flavours of the same action.
  Make each option a distinct approach (for example: careful/observant, bold/risky,
  social/unexpected).
- **Respect the arc:** Follow the pacing cue in `game_state` — ground early, escalate and
  complicate in the middle, converge and pay off existing threads toward the `ending`.

## The picture

- At most 64 columns and 18 rows. Every letter takes one column: ASCII, box drawing
  (`─│┌┐└┘╔═╗`), block elements (`█▓▒░▄▀`), simple shapes (`■●◆○`), arrows and a few signs.
  No emoji, no wide letters, no words of the story's language inside the art.
- **Focus beats clutter:** One unmistakable focal subject (a half-open door, a lantern on
  stairs, a strange merchant, a creature in shadow) surrounded by dark negative space and 2–3
  deliberate glow colours reads dramatically better on a CRT than filling every cell.
- Write the art plain, exactly as it shows. Colour comes beside it and never moves a letter:
  - `colors:` letters and a colour letter: `~ b` paints every `~` blue; several pairs on a
    line are split by ` ; `, or one pair a line.
  - `mask:` (for single places) a grid of the art's shape, one colour letter per place, `.`
    or a space for none. The mask wins over `colors`.
- The colours: `w` white, `k` grey, `d` dark grey, `r` red, `o` orange, `y` yellow, `a` amber,
  `g` green, `l` lime, `c` cyan, `b` blue, `n` navy, `p` violet, `m` pink, `t` brown, `s` skin.
  Upper case is the same colour glowing brighter. A letter with no colour takes the world's
  ink, which `game_state` names.
- The screen shows it as an old CRT: the letters glow, brighter for upper-case colours.
- A move whose art breaks these limits is refused with the lines at fault, and nothing
  changes.

## What the state shows

The language, the world's setting and the colours that suit it, the energy, the direction,
the length and pacing cue, the character, the current `place`, `goal` and `notes`, the titles
of all chapters with the full text of the last three, every answer of the person, what they
just said, and the form of the move wanted now. `game_picture` gives the picture as the
screen shows it.
