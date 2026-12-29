# Glyphs of Time

A single-player nonogram game in which players explore history book by book.

## Folders

| Folder | Contents |
| --- | --- |
| `crates/glyphs_core` | Puzzle rules, with no Bevy dependency |
| `crates/glyphs_check` | Command-line puzzle checker |
| `crates/glyphs_game` | The game, built with Bevy |
| `content/eras` | Eras, puzzles and glyph notes |
| `assets` | Fonts, images and audio, with credits |

## Cheats for testing

`cargo run` builds have these shortcuts. Release builds (`cargo run --release`) do not contain them.

| Keys | On a page | In a book or on the shelf |
| --- | --- | --- |
| Ctrl+Shift+1 | Solve it | Solve every page of the chosen chapter or book |
| Ctrl+Shift+2 | Solve all but the last cell | |
| Ctrl+Shift+3 | Open all eras, or lock them again | The same |
| Ctrl+Shift+4 | Clear it | Clear every page of the chosen chapter or book |

Solved and cleared pages are saved like real play. Opening all eras is not saved.

## Adding puzzles and eras

A puzzle is a text file: header lines, a blank line, then the picture. A line such as
`find: row 3 cells 2,5` gives the player those cells from the start. The line
`symmetry: left-right` tells the player, and the checker, that the two halves of the picture match.

Each age is a book, and its eras are the chapters. The books are in
`crates/glyphs_game/src/shelf.rs`, with their colours, border, cover picture, and the stone or
scroll that shows the `note:` of a solved page. The eras are in `crates/glyphs_game/src/eras.rs`.
Each one names its book, the eras that lead to it and its pages. Solving about 60% of an era opens
the ones after it, and they stay open if pages are added later. Never change an era's id or the name of its pages after release, because
saved games use them.

## Commands

Requires Rust 1.97.1, which `rust-toolchain.toml` selects.

```bash
cargo run -p glyphs_game
```

```bash
cargo test --workspace
```

The main menu has room for three saved games: `progress.txt`, `progress-2.txt` and
`progress-3.txt`. They are saved after every move. The one opened last is the one to continue with.
All games share the settings in `settings.txt`.

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Glyphs of Time` |
| Windows | `%APPDATA%\Glyphs of Time` |
| Linux | `~/.local/share/glyphs-of-time` |

Only one copy of the game can be open at a time.

To start over, choose New game on the main menu. Load game is where saved games can be erased.

Check that every puzzle has one solution and needs no guessing:

```bash
cargo run -p glyphs_check -- content
```

Play every page with simulated input and save pictures of the page:

```bash
cargo run -p glyphs_game --example page_screenshots -- target/screenshots
```
