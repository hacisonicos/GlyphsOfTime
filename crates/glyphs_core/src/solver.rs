//! A solver that reasons about one line at a time, as a player does.

use crate::{
    Block, Cell, Colour, Puzzle,
    line::{Options, clue_fits, mirrored_clue_fits},
};

/// Solves the puzzle one line at a time, without guessing.
///
/// A result means the puzzle has exactly one solution. `None` means it has several, has none,
/// or needs more than single-line reasoning.
pub fn solve_by_lines(puzzle: &Puzzle) -> Option<Vec<Vec<Cell>>> {
    let kinds: Vec<(Options, Cell)> = std::iter::once((Options::BLANK, Cell::Crossed))
        .chain((0..puzzle.colours.len()).map(|colour| {
            let colour = colour as Colour;
            (Options::colour(colour), Cell::Filled(colour))
        }))
        .collect();
    let everything = kinds
        .iter()
        .fold(Options::NONE, |all, (option, _)| all.with(*option));
    let mut grid = vec![vec![everything; puzzle.width()]; puzzle.height()];
    for &(x, y, colour) in &puzzle.finds {
        grid[y][x] = Options::colour(colour);
    }
    // In a symmetrical picture, both halves of each row belong together.
    let row_fits = if puzzle.mirrored {
        mirrored_clue_fits
    } else {
        clue_fits
    };
    loop {
        let before = grid.clone();
        for (row, clue) in grid.iter_mut().zip(&puzzle.row_clues) {
            narrow(row, clue, &kinds, row_fits)?;
        }
        for (x, clue) in puzzle.column_clues.iter().enumerate() {
            let mut column: Vec<Options> = grid.iter().map(|row| row[x]).collect();
            narrow(&mut column, clue, &kinds, clue_fits)?;
            for (row, cell) in grid.iter_mut().zip(column) {
                row[x] = cell;
            }
        }
        if grid == before {
            // Solved only if every cell is down to a single option.
            let settle = |cell: &Options| {
                kinds
                    .iter()
                    .find(|(option, _)| option == cell)
                    .map(|(_, settled)| *settled)
            };
            return grid
                .iter()
                .map(|row| row.iter().map(settle).collect())
                .collect();
        }
    }
}

/// Removes every option that cannot work in this line. `None` means the line is contradictory.
fn narrow(
    line: &mut [Options],
    clue: &[Block],
    kinds: &[(Options, Cell)],
    fits: fn(&[Options], &[Block]) -> bool,
) -> Option<()> {
    for i in 0..line.len() {
        let current = line[i];
        let mut left = Options::NONE;
        for &(option, _) in kinds.iter().filter(|(option, _)| current.allows(*option)) {
            line[i] = option;
            if fits(line, clue) {
                left = left.with(option);
            }
        }
        if left == Options::NONE {
            return None;
        }
        line[i] = left;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(text: &str) -> Option<Vec<Vec<Cell>>> {
        solve_by_lines(&Puzzle::parse(text).unwrap())
    }

    #[test]
    fn solves_a_fair_puzzle() {
        let grid = solve("name: T\n\n###\n.#.\n.#.\n").unwrap();
        assert_eq!(grid[0], [Cell::Filled(0); 3]);
        assert_eq!(grid[1], [Cell::Crossed, Cell::Filled(0), Cell::Crossed]);
    }

    #[test]
    fn solves_a_colour_puzzle() {
        let header = "name: T\ncolour: a one 000000\ncolour: b two ffffff\n\n";
        let grid = solve(&format!("{header}ab\nbb\n")).unwrap();
        assert_eq!(grid[0], [Cell::Filled(0), Cell::Filled(1)]);
        assert_eq!(grid[1], [Cell::Filled(1); 2]);
    }

    #[test]
    fn rejects_a_puzzle_with_two_solutions() {
        assert_eq!(solve("name: T\n\n#.\n.#\n"), None);
        // A find settles it.
        assert!(solve("name: T\nfind: row 1 cells 1\n\n#.\n.#\n").is_some());
    }
}
