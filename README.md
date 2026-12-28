# Glyphs of Time

A single-player nonogram game in which players explore a branching tree of history.

## Folders

| Folder | Contents |
| --- | --- |
| `crates/glyphs_core` | Puzzle rules, with no Bevy dependency |
| `crates/glyphs_check` | Command-line puzzle checker (not implemented yet) |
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
