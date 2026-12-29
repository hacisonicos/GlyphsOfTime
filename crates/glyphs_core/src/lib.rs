//! Nonogram rules for Glyphs of Time: grid, clues, line check, completion and undo.
//!
//! This crate must not depend on Bevy, so the rules can be tested on their own.

mod board;
mod lesson;
mod line;
mod puzzle;
mod solver;

pub use board::{Board, Mark, SIGNS, SavedBoard, Seen, Sign};
pub use lesson::{Goal, Line, Step, Want};
pub use line::{
    Block, Cell, Colour, blocks, finished_blocks, is_mirrored, line_possible, line_satisfied,
    mirrored_line_possible, obvious_line,
};
pub use puzzle::{MAX_COLOURS, Pencil, Puzzle, PuzzleError};
pub use solver::solve_by_lines;
