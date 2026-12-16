# Visual Novel in Agon: design

Sagi, 2026-12-16. Asked for in chat; look A "Terminal" picked from three mockups
(`.superpowers/brainstorm/28125-1797375555/content/vn-looks-v2.html`), every option in coloured,
detailed ASCII, with a CRT glow rather than a screen frame. Sounds with Tymbal, the interface with
Benthic. After the look he asked to stop planning and build the whole game: everything below that
is not his is the builder's call, marked *(call)*.

## Intent

A game unlike Agon's others: not a contest but a story the person and one model tell together.
The model is the storyteller and the artist. It makes the person's character first (backstory,
personality, look), then writes the story a chapter at a time: each chapter a numbered paragraph
with one ASCII picture of that moment, which the model draws and colours itself, and three
suggestions for what happens next. The person picks one or writes their own. The text types out
fast, as if being written, with an Animalese voice (Animal Crossing's babble) made of syllables.

## Goals

- One model at a time, over the same tools as every game (`game_move` carries a chapter).
- The story in the person's language, Hebrew first-class (right to left, its own font), the
  language the model and the person speak in their conversation; the model follows the person
  if they switch.
- Fixed sets to start from: worlds, energies and story directions on buttons; inside the world
  the model does what it likes.
- The screen split in two: the chapter's picture on top as a glowing CRT, the chapter's text
  under it, three suggestions floating over a text field with an up-arrow send button.
- A record of the whole story (setup, character, every chapter with its art, every choice).

## Non-goals and anti-goals

- No images from a generator: the picture is the model's own ASCII.
- No screen bezel or frame drawn around the picture (Sagi): the CRT is in the light, not a box.
- No scoring, winner or levels.
- Failure even if it works: art that breaks the grid or overflows; Hebrew drawn backwards or
  wrapped wrong; a typewriter that re-wraps lines as it types; a voice that drowns the reading;
  a model that cannot tell how to write a chapter from `game_state` alone.

## Flow

1. **Seat.** The person enters from the home tile: the screen asks them to connect a model (the
   seat's Connect, as every game). A model opens it with `game_open {"game": "visual_novel",
   "setup": "language he"}`. The `setup` names the language the person writes in *(call: the
   game holds no language of its own; it takes the model's word)*. The screen's own words are
   always English (Sagi, 16.12): only the story is in its language, which the person may change
   on the setup screen (Hebrew, English, or the one the model opened with). A setup may also name the world, energy,
   direction and length to skip the choosing (`setup: "language he; world neon; energy mystery"`).
2. **Choosing (the person).** A setup screen in the terminal look: world (seven buttons, each with
   a small coloured ASCII emblem), energy (five), direction (three per world and "surprise me"),
   length (short 6 chapters, medium 12, open), and an optional line "something about your
   character". "Begin" starts the story. Meanwhile the model's `game_wait` waits.
3. **The character (the model).** The model's first move is `character`: name, look,
   personality, backstory, a portrait in ASCII, three suggestions. The screen shows it as
   "Your character" with the typewriter. The person can take it ("This is me, begin", a fixed
   button) or ask for changes (a suggestion or their own words); a change asked for brings a new
   `character`.
4. **Chapters.** Chapter 1 on. Each `chapter` has a title, one paragraph of text (at most 1200
   letters), the art, and three suggestions. The person answers with a suggestion (a click sends
   it at once *(call)*) or their own line (Enter or the up arrow). The model reads the answer in
   `game_state` and writes the next chapter.
5. **The end.** The model writes `ending` (a last chapter, no suggestions) when the story reaches
   its end: near the chosen length, or when the person asks. The person may also end it from the
   bar. An open-length story goes on until one of them ends it.

## The model's side (MCP)

- Game id `visual_novel`, title "Visual Novel", one model seat, no seat for the person *(call: a
  model telling the story to a model is not the game)*.
- `game_move` takes one move as a block of lines *(call: not JSON, since ASCII art is full of
  backslashes and quotes that break JSON escaping)*. The first line is `character`, `chapter` or
  `ending`; then sections, each opened by its name and a colon at the start of a line:

  ```
  chapter
  title: The lighthouse
  text: Noa's boat touched the sand a moment before the tide turned...
  art:
           _/\_            .'::::::'.
          /____\ ===---   /::::::::::\
  ...
  colors:
  _/\| w ; [] Y ; = Y ; - y ; : a ; ~ b
  options:
  1. Climb the stairs quietly
  2. Call out to the shadow
  3. Ask why the key is warm
  ```

  `character` has `name:`, `look:`, `personality:`, `backstory:`, `art:` and `options:`.
  `ending` has `title:`, `text:` and `art:`. Each may add `colors:` and `mask:`.
- **The art** *(call)*: at most 64 columns and 18 rows; every letter one column (ASCII, box
  drawing, block elements, some shapes and signs, each one Hack, the terminal's face, has; no
  emoji, no wide letters, no letters of the story's language). The art is written plain, exactly
  as it shows, and colour comes beside it so it can never move a letter: `colors:` paints letters
  wherever they stand (`~ b`: every `~` blue; pairs split by ` ; ` or one a line), and an optional
  `mask:` paints single places, a grid of the art's shape with one colour letter per place (`.`
  or a space for none), winning over `colors`. Sixteen colours by letter, lower case as it is,
  upper case glowing brighter: `w` white, `k` grey, `d` dark grey, `r` red, `o` orange,
  `y` yellow, `a` amber, `g` green, `l` lime, `c` cyan, `b` blue, `n` navy, `p` violet, `m` pink,
  `t` brown, `s` skin. A letter with neither takes the world's ink. *(16.12: inline colour tags
  were tried first; Sagi saw the sample drawn with them come out misaligned, since tags hide
  where the columns are. A misplaced mask only miscolours; it never breaks the drawing.)* A move
  that breaks the limits is refused with the lines at fault, and nothing changes.
- `game_state`: the phase, whose turn, the language, the world's brief (setting, mood, its ink and
  the colours that suit it), the energy, the direction, the length and the chapter count, the
  character, the titles of all chapters, the full text of the last three, every choice of the
  person, what the person just said, and how to write the next move.
- `game_picture`: the current picture as the CRT shows it (without the scanlines), with its title.
- `game_action`: `end` (the model ends the story with no ending chapter).
- The skill page `skills/agon/tree/games/visual_novel.md`: the format, the limits, the colours.
  No advice on how to write.

## The screen (look A "Terminal")

- Agon's bar: home, icon, "Visual Novel", the seat, a status ("your turn", "<model> is writing
  chapter 4"), save, end, sound, day and night, "New story".
- **The picture**: the art on a dark ground, each letter in its colour, with a CRT glow: a bloom
  around bright letters (stronger for upper-case colours), a slight red and blue fringe, fine
  scanlines, a soft vignette, a faint flicker and a slow rolling band (none of these move under
  reduced motion). No bezel. A new picture is drawn in from top to bottom with a bright leading
  line while the old one fades like phosphor *(call)*.
- Over the picture, a line in the terminal's face: "Chapter 03 · The lighthouse" at the reading
  end, and the chapter dots to look back at earlier chapters *(call)*.
- **The text**: the paragraph in Benthic's face (Assistant for Hebrew), set from the right for a
  right-to-left language, wrapped once and then typed into its places so no line moves. About 45
  letters a second, a pause at sentence ends. A click or Space shows it whole.
- **The voice** *(call)*: a syllable for every second letter, chosen by the letter (Hebrew and
  Latin letters each map to a consonant kind and a vowel), sped up like Animalese; the narrator
  lower, words inside quotation marks higher; each world its own pitch.
- **The suggestions**: three chips floating over the field, shown once the text has typed out.
- **The field**: Benthic's text field (right to left as typed), hint "or write what happens
  now…", and a round up-arrow button.
- While the model writes: the picture dims, and "<model> is writing chapter N…" blinks.

## Worlds, energies, directions *(call)*

Seven worlds, each with an ink colour, a voice pitch, an emblem and three directions:

| id | Hebrew | English | ink | directions |
|---|---|---|---|---|
| `neon` | עיר הניאון | Neon City | cyan | a heist gone wrong; a memory that is not yours; an AI asks for help |
| `fog` | ממלכת הערפל | Kingdom of Fog | amber | a dragon's last egg; a crown no one wants; the forest is moving |
| `station` | התחנה האחרונה | The Last Station | blue | the signal from Earth stopped; a stowaway; the station is waking up |
| `haunted` | העיירה הרדופה | The Haunted Town | red | a letter from the dead; the bells ring at night; a house that remembers |
| `isles` | איי הפיראטים | Pirate Isles | lime | half a map; a mutiny at dawn; the sea witch's bargain |
| `village` | כפר החיות | Animal Village | pink | a new neighbour; the festival is in danger; the old tree's secret |
| `free` | עולם חופשי | Your own world | white | the person writes the world in a line |

Energies: light and funny, sweeping adventure, mysterious and tense, dark and emotional, romantic.
Lengths: short (6 chapters), medium (12), open.

## Sounds (Tymbal)

`scripts/story_sounds.py`: 30 syllables (six consonant kinds by five vowels), a chapter's
arrival on the CRT, and the send key. `docs/voice-preview.wav` to listen to.

## The record

The shared format: `moves[]` with `ply`, `by`, `move`, `seconds`, `reason`: the model's moves
are its chapters ("chapter 3: The lighthouse"), the person's their choices. Beside it the story
itself: `setup`, `character`, and `chapters[]` with number, kind, title, text, art (as written,
tags and all), options, and the person's answer.

## Left to the builder

The exact colours of the palette, the glow's strength, the typewriter's pace, the voice's
pitches, the emblems' art.
