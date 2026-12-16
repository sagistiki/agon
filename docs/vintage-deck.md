# Vintage deck: plan

Status (15.12): style B (Art Nouveau, gilded) picked. The 8K run hung 15 minutes and was cancelled; a 4K run (96 s, B draft as reference, room for corner letters) is the master: `art/cards/sheet/b-art-nouveau-4k.png`. Cut into 18 cards of 672 x 984 (`art/cards/cut/`), the whole deck finished in `art/cards/deck/` (number cards on the cleared aces, pips lifted from the courts, Playfair Display letters). Overview `docs/looks/cards-vintage-deck.jpg`; waiting for his approval before it goes into the app.

## What the model makes

`google/nano-banana-3` on Replicate, `transparent_background: true` (PNG with alpha), aspect 4:3.

One sheet, 6 columns by 3 rows, every card the same size, gaps between them, no shadows:

| | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| row 1 | K♠ | K♥ | K♦ | K♣ | A♠ | A♥ |
| row 2 | Q♠ | Q♥ | Q♦ | Q♣ | A♦ | A♣ |
| row 3 | J♠ | J♥ | J♦ | J♣ | back | blank face |

- Court cards double-headed (his pick, A).
- The back: deep red lattice with a central medallion (his pick, B), very detailed, the same when turned upside down.
- The blank face: paper and frame only, the template for the number cards.
- Corners left empty: the letters are added in code, so all 52 cards carry the same letters.

Sketch: `docs/looks/cards-vintage-sheet-plan.png`.

## Runs

1. Three drafts at 2K, one per vintage direction (Victorian engraving, gilded Art Nouveau, French Belle Époque). He picks one.
2. The picked direction at 8K (8192 x 6144), the draft as a reference so the figures stay. At most one more 8K run if something is wrong.

Created without `Prefer: wait` and polled (a timed-out call is retried by the connector and billed again).

Cost, from third-party pages quoting Replicate: 2K about $0.05, 8K about $0.34. Whole plan at most about $0.85.

## Cutting and the rest of the deck

- The transparent sheet is cut by its islands of pixels: 18 islands expected, sorted into the grid, each one checked for size and proportion, then scaled to one card size.
- The 8K sheet and the full-size cards are kept in `art/cards/`; the app gets 500 x 700 copies in `crates/game-cards/assets/`.
- Number cards 2 to 10 drawn in code on the blank face: exact pip layouts, pips as vector shapes in the sheet's red and black, corner letters in an open-licence vintage serif.
