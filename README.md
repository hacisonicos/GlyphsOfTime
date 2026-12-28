# Glyphs of Time

A single-player nonogram game in which players explore a branching tree of history.

## Folders

| Folder | Contents |
| --- | --- |
| `crates/glyphs_core` | Puzzle rules, with no Bevy dependency |
| `crates/glyphs_check` | Command-line puzzle checker |
| `crates/glyphs_game` | The game, built with Bevy |
| `content/eras` | Eras, puzzles and glyph notes |
| `assets` | Fonts, images and audio, with credits |

## Commands

Requires Rust 1.97.1, which `rust-toolchain.toml` selects.

```bash
cargo run -p glyphs_game
```

```bash
cargo test --workspace
```

The game saves after every move, in `progress.txt`:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Glyphs of Time` |
| Windows | `%APPDATA%\Glyphs of Time` |
| Linux | `~/.local/share/glyphs-of-time` |

Only one copy of the game can be open at a time.

To start over, close the game and delete that file.

Check that every puzzle has one solution and needs no guessing:

```bash
cargo run -p glyphs_check -- content
```

Play every page with simulated input and save pictures of the page:

```bash
cargo run -p glyphs_game --example page_screenshots -- target/screenshots
```
