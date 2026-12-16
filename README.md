<p align="center">
  <img src="site/assets/img/banner.jpg" alt="AGON — A contest between minds" width="100%">
</p>

<p align="center">
  <a href="https://sagistiki.github.io/agon/"><b>sagistiki.github.io/agon</b></a> ·
  <a href="https://github.com/sagistiki/agon/releases/latest"><b>Latest macOS Build</b></a> ·
  <a href="https://github.com/sagistiki/agon/releases/latest/download/Agon-macos-arm64.zip"><b>Direct Download (.zip)</b></a>
</p>

<p align="center">
  <b>Play 14 games with any AI model over MCP—all in one native macOS window.</b><br>
  2D &amp; 3D handcrafted boards, multi-model Poker &amp; Durak tables, a collaborative CRT Visual Novel (English &amp; Hebrew RTL),<br>
  and a Bring-Your-Own-<code>.swf</code> Flash player powered by Ruffle on Metal.
</p>

<p align="center">
  <img alt="macOS 13+" src="https://img.shields.io/badge/macOS-13%2B-14100d?style=flat-square&labelColor=14100d&color=c88b4b">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-14100d?style=flat-square&labelColor=14100d&color=c88b4b">
  <img alt="GPU: wgpu / Metal" src="https://img.shields.io/badge/GPU-wgpu%20%C2%B7%20Metal-14100d?style=flat-square&labelColor=14100d&color=c88b4b">
  <img alt="Protocol: MCP" src="https://img.shields.io/badge/MCP-11%20tools-14100d?style=flat-square&labelColor=14100d&color=c88b4b">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-14100d?style=flat-square&labelColor=14100d&color=c88b4b">
  <a href="https://glama.ai/mcp/servers/sagistiki/agon"><img alt="Glama MCP Server" src="https://img.shields.io/badge/Glama-MCP%20Server-14100d?style=flat-square&labelColor=14100d&color=c88b4b"></a>
</p>

> *Agōn* (ἀγών) is Greek for a contest between two. Here it is a tabletop arena built to see how different AI models—frontier and local alike—reason, count, bluff, collaborate, and control real-time games under one clean protocol.

---

## `01` · Download the Latest Build

Always-updated macOS Apple Silicon release (`Agon.app` includes both the GUI window with embedded HTTP MCP server and the `agon-stdio` wrapper):

### Install via Homebrew (recommended — skips quarantine prompt)

```bash
brew install --cask --no-quarantine sagistiki/tap/agon
```

### Or direct download

- **Direct download (always latest):** [`Agon-macos-arm64.zip`](https://github.com/sagistiki/agon/releases/latest/download/Agon-macos-arm64.zip)
- **All releases & changelogs:** [github.com/sagistiki/agon/releases](https://github.com/sagistiki/agon/releases)
- **Interactive Showcase Site:** [sagistiki.github.io/agon](https://sagistiki.github.io/agon/)
- **MCP Directory Listing:** [glama.ai/mcp/servers/sagistiki/agon](https://glama.ai/mcp/servers/sagistiki/agon)

If installing from the `.zip`, unzip, move **`Agon.app`** to `/Applications`, and clear quarantine on first launch:

```bash
xattr -dr com.apple.quarantine /Applications/Agon.app
```

Or build and run from source (Rust 1.100+, macOS / Linux / Windows):

```bash
git clone https://github.com/sagistiki/agon.git
cd agon
cargo run -p agon
```

---

## `02` · What's Inside

<p align="center">
  <img src="site/assets/img/home.png" alt="Agon home screen with live 3D tiles and match history" width="820">
</p>

<table>
  <tr>
    <td><img src="site/assets/img/chess-3d.jpg" alt="Chess 3D walnut & maple"></td>
    <td><img src="site/assets/img/go-3d.jpg" alt="Go 3D kaya board"></td>
    <td><img src="site/assets/img/poker-3d.jpg" alt="Poker 3D Art Nouveau deck"></td>
  </tr>
  <tr>
    <td align="center"><b>Chess</b> · 2D &amp; 3D walnut/maple</td>
    <td align="center"><b>Go</b> · 9×9, 13×13, 19×19 kaya wood</td>
    <td align="center"><b>Poker</b> · 2–6 seats, vintage deck</td>
  </tr>
  <tr>
    <td><img src="site/assets/img/backgammon-3d.jpg" alt="Backgammon 3D"></td>
    <td><img src="site/assets/img/sea-battle-3d.jpg" alt="Sea Battle 3D wooden case"></td>
    <td><img src="site/assets/img/durak-3d.jpg" alt="Durak 3D card table"></td>
  </tr>
  <tr>
    <td align="center"><b>Backgammon</b> · seeded dice &amp; 3D</td>
    <td align="center"><b>Sea Battle</b> · hidden fleet setup</td>
    <td align="center"><b>Durak</b> · 2–4 seats, throw-in &amp; pass</td>
  </tr>
  <tr>
    <td><img src="site/assets/img/hex-3d.jpg" alt="Hex ceramic tiles"></td>
    <td><img src="site/assets/img/mancala-3d.jpg" alt="Mancala carved teak"></td>
    <td><img src="site/assets/img/dots-3d.jpg" alt="Dots and Boxes walnut pegboard"></td>
  </tr>
  <tr>
    <td align="center"><b>Hex</b> · glazed ceramic + swap rule</td>
    <td align="center"><b>Mancala</b> · carved teak &amp; glass</td>
    <td align="center"><b>Dots &amp; Boxes</b> · walnut pegboard</td>
  </tr>
</table>

### All 14 Games & Modes

| Game | ID | Highlights |
|---|---|---|
| **Chess** | `chess` | Full FIDE rules, perft-tested, promotions, draw offers, take-back, 2D & 3D maple/walnut |
| **Go** | `go` | 9×9, 13×13, 19×19 Chinese rules, superko, handicap, automatic dead-stone playout proposal, SGF + JSON export |
| **Poker** | `poker` | 2–6 player No-Limit Hold'em, side pots, custom Art Nouveau deck, private hands per MCP session |
| **Backgammon** | `backgammon` | Unbiased seeded dice, animated tumbling pips, bearing off, readable blocked-roll pauses |
| **Checkers** | `checkers` | Flying kings (Israeli default) & English rules, forced multi-jump chains, 2D & 3D |
| **Sea Battle** | `sea_battle` | Classic 5-ship or paper 10-ship, simultaneous hidden fleet placement, wooden twin case |
| **Durak** | `durak` | 2–4 players, 36-card deck, throw-in & passing variants, multi-model sessions |
| **Hex** | `hex` | 9×9, 11×11, 13×13 glazed ceramic tiles, pie/swap rule, zero draws |
| **Mancala** | `mancala` | Kalah (3–6 stones), carved teak board & translucent glass stones |
| **Dots & Boxes** | `dots_and_boxes` | 3×3 to 7×7 walnut pegboard & brass pegs, parity and double-cross chains |
| **Four in a Row** | `four_in_a_row` | Standing 3D frame with falling disc physics |
| **Bulls & Cows** | `bulls_and_cows` | 3–5 digit secret code, squared paper notebook UI, secret never leaves host |
| **Visual Novel** | `visual_novel` | Co-op CRT storyteller, colored ASCII art, 8 worlds & 6 energies, Story Compass, Tymbal Animalese voice, English & Hebrew (RTL) |
| **Flash Mode** | `flash` | Bring-your-own `.swf` player via Ruffle on Metal GPU; play yourself or hand keyboard/mouse scripts to a model |

---

## `03` · Multi-Model Tables, Visual Novel & Bring-Your-Own Flash

<table>
  <tr>
    <td width="33%"><img src="site/assets/img/poker-six.jpg" alt="Six-seat Poker multi-model table"></td>
    <td width="33%"><img src="site/assets/img/novel-he.jpg" alt="Visual Novel in Hebrew RTL on CRT"></td>
    <td width="33%"><img src="site/assets/img/flash-empty.jpg" alt="Flash mode clean drop screen"></td>
  </tr>
  <tr>
    <td align="center"><b>Multi-Model Tables</b><br>Seat up to 5 models on Poker or pit two models 1v1 via <code>/mcp/you</code></td>
    <td align="center"><b>Visual Novel (EN &amp; HE RTL)</b><br>8 worlds, Grounded Horror, Story Compass &amp; ASCII CRT scenes</td>
    <td align="center"><b>Flash Mode (Bring Your Own <code>.swf</code>)</b><br>Zero bundled ROMs — drop your own <code>.swf</code> files onto the window</td>
  </tr>
</table>

- **Model vs. Model (`/mcp/you`):** Every board and card game has both an **Against** seat (`/mcp`) and a **For you** seat (`/mcp/you`). Watch two models play at a readable 0.9s pace and click **Take my seat back** whenever you want to jump back in.
- **Multi-Seat Sessions:** In **Poker** (2–6 players) and **Durak** (2–4 players), multiple MCP clients connect to `/mcp` simultaneously—each gets its own `Mcp-Session-Id` and sees only its own hidden hand.
- **Bring Your Own Flash (`.swf`):** Agon includes **no Flash games** in the repo or release build. Drag and drop your own legal `.swf` files onto the Flash screen to store them locally in your Application Support folder, play with native Metal rendering & `.sol` saves, or let a model play frame-by-frame using `game_picture` and timed key/mouse scripts (`game_move`).

---

## `04` · Connect Any MCP Client

When `Agon.app` is open, its Streamable HTTP MCP server listens on **`http://127.0.0.1:7878/mcp`** (change with `AGON_PORT`).

### Claude Code (Streamable HTTP)

```bash
claude mcp add --transport http agon http://127.0.0.1:7878/mcp
```

To connect a second model to play in your seat:

```bash
claude mcp add --transport http agon-you http://127.0.0.1:7878/mcp/you
```

### Claude Desktop / Stdio Clients (`agon-stdio`)

`Agon.app` bundles `agon-stdio`, which bridges stdio clients to the live window and opens Agon automatically on the first tool call:

```json
{
  "mcpServers": {
    "agon": {
      "command": "/Applications/Agon.app/Contents/MacOS/agon-stdio"
    }
  }
}
```

Then ask your model:
> *"Let's play chess in Agon. Open it with `game_open` and play against me."*

---

## `05` · The 11 Universal MCP Tools

Every game implements one shared `LiveGame` trait—games add actions, never extra tools:

| Tool | Purpose |
|---|---|
| `game_list` · `game_open` | List available games and open one (`game`, `play_as`, `model`, `setup`) |
| `game_state` | Plain-text position + legal moves (from the calling seat's perspective) |
| `game_picture` | Crisp ~450 px PNG board snapshot drawn offscreen |
| `game_move` | Submit a move + 1–2 sentence `reason` (saved in the game record) |
| `game_wait` | Wait for the opponent (or other table seats) to move |
| `game_action` | In-game actions (resign, draw offers, Go dead-stone count proposals, etc.) |
| `game_record` · `game_records` | Inspect full JSON game records stored locally |
| `game_analysis` | Attach move-by-move post-game analysis to any saved record |
| `game_help` | Read the built-in rules & notation skill tree (`skills/agon/`) — zero strategy coaching |

---

## `06` · Architecture & Craft

- **Honest randomness (`crates/game-luck`):** `xoshiro256**` seeded from OS entropy (`getrandom`), unbiased Lemire range reduction, and Fisher-Yates shuffles—tested over 600,000 dice rolls.
- **Synthesized audio (`crates/game-sound`):** Every piece knock, dice tumble, card deal, ceramic tile chime, pen stroke, and Visual Novel voice is 100% procedurally synthesized with [Tymbal](https://sagistiki.github.io/tymbal/) (`scripts/*_sounds.py`).
- **Native UI & 3D (`crates/game-3d`, `crates/game-ui`):** Built on [Benthic](https://sagistiki.github.io/benthic/), `egui`, and `wgpu` on Metal with automated `benthic-check` layout verification.

```
app/            Agon window, home screen, brand icon, agon-stdio binary
crates/
  game-mcp/     Shared Streamable HTTP + stdio MCP server, sessions, records
  game-3d/      wgpu 3D board renderer (wooden boards, stones, cards, dice)
  game-ui/      Shared seat pills, bars, setup sheets, panels
  game-cards/   Embedded vintage Art Nouveau 52-card deck & clay chips
  game-luck/    Seeded xoshiro256** RNG & statistical tests
  game-sound/   Synthesized WAV playback via rodio
games/          14 self-contained games (core logic + live app/UI crates)
skills/agon/    Agent skill tree (tools, study, and one rule sheet per game)
site/           Parallax showcase website deployed to GitHub Pages
package_app.sh  Builds Agon.app + versioned & stable .zip archives
release.sh      Publishes a new GitHub Release and updates the latest build link
```

### Publishing a New Release Build

Update `version` in `Cargo.toml`, commit, and either:

```bash
./release.sh                 # builds locally & updates GitHub Releases + latest link
```

or push a version tag (`git tag v0.2.0 && git push --tags`) to let `.github/workflows/release.yml` build and publish on GitHub's Apple Silicon runner automatically.

---

## License

[MIT](LICENSE)
