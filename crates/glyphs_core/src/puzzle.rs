//! A puzzle and its text format.

use std::{error::Error, fmt};

use crate::{
    lesson::{Goal, Step, parse_ranges, parse_step},
    line::{Block, Cell, Colour, blocks, is_mirrored},
};

/// Each colour also has its own symbol in the game, and there are only so many clear ones.
pub const MAX_COLOURS: usize = 4;

/// One of the colours a puzzle is drawn in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pencil {
    pub name: String,
    pub rgb: [u8; 3],
}

/// The clues of a puzzle. The picture itself is not kept, so the game cannot compare against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub name: String,
    pub note: String,
    /// Guided steps, for the pages that teach something.
    pub steps: Vec<Step>,
    pub colours: Vec<Pencil>,
    /// Cells that are filled in from the start: column, row and colour.
    pub finds: Vec<(usize, usize, Colour)>,
    /// Whether the right half mirrors the left half. The player is told, and may need it.
    pub mirrored: bool,
    pub row_clues: Vec<Vec<Block>>,
    pub column_clues: Vec<Vec<Block>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PuzzleError {
    MissingName,
    UnknownHeader(String),
    BadColour(String),
    TooManyColours,
    UnusedColour(String),
    BadStep(String),
    BadFind(String),
    BadSymmetry(String),
    NotSymmetrical { row: usize },
    EmptyPicture,
    UnevenRow { row: usize },
    UnknownSymbol { row: usize, symbol: char },
}

impl fmt::Display for PuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingName => write!(f, "the puzzle has no `name:` line"),
            Self::UnknownHeader(line) => write!(f, "unknown header line: {line}"),
            Self::BadColour(value) => write!(
                f,
                "bad colour {value:?}; write an unused symbol, a name and a hex colour, \
                 such as `r red a63a22`"
            ),
            Self::TooManyColours => write!(f, "a puzzle can have at most {MAX_COLOURS} colours"),
            Self::UnusedColour(name) => write!(f, "the picture never uses the colour {name}"),
            Self::BadStep(step) => write!(f, "this step does not work here: {step}"),
            Self::BadFind(find) => write!(
                f,
                "bad find {find:?}; write filled cells, such as `row 3 cells 2,5`"
            ),
            Self::BadSymmetry(value) => {
                write!(f, "unknown symmetry {value:?}; only `left-right` exists")
            }
            Self::NotSymmetrical { row } => {
                write!(f, "picture row {row} is not the same on both sides")
            }
            Self::EmptyPicture => write!(f, "the puzzle has no picture"),
            Self::UnevenRow { row } => write!(f, "picture row {row} has a different length"),
            Self::UnknownSymbol { row, symbol } => {
                write!(
                    f,
                    "picture row {row} contains {symbol:?}, which is not `.` or a colour"
                )
            }
        }
    }
}

impl Error for PuzzleError {}

impl Puzzle {
    /// Reads header lines, a blank line, then the picture.
    ///
    /// Headers are `name:`, and optionally `note:`, `step:` lines (see `parse_step`), `find:` lines with
    /// cells that are filled in from the start, `symmetry: left-right` if both halves match, and one `colour:` line per colour (symbol, name,
    /// hex value). In the picture `.` is blank and every other symbol is a colour.
    /// Without `colour:` lines the puzzle is black and white, drawn with `#`.
    pub fn parse(text: &str) -> Result<Self, PuzzleError> {
        let mut lines = text.lines().map(str::trim_end);
        let (mut name, mut note) = (String::new(), String::new());
        let mut steps = Vec::new();
        let mut finds = Vec::new();
        let mut mirrored = false;
        let mut symbols = Vec::new();
        let mut colours = Vec::new();
        for line in lines.by_ref().take_while(|line| !line.is_empty()) {
            match line.split_once(':') {
                Some(("name", value)) => name = value.trim().into(),
                Some(("note", value)) => note = value.trim().into(),
                Some(("step", value)) => steps.push(value.trim()),
                Some(("symmetry", value)) if value.trim() == "left-right" => mirrored = true,
                Some(("symmetry", value)) => {
                    return Err(PuzzleError::BadSymmetry(value.trim().into()));
                }
                Some(("find", value)) => finds.push(value.trim()),
                Some(("colour", value)) => {
                    let (symbol, pencil) = parse_colour(value)
                        .filter(|(symbol, _)| !symbols.contains(symbol))
                        .ok_or_else(|| PuzzleError::BadColour(value.trim().into()))?;
                    symbols.push(symbol);
                    colours.push(pencil);
                }
                _ => return Err(PuzzleError::UnknownHeader(line.into())),
            }
        }
        if name.is_empty() {
            return Err(PuzzleError::MissingName);
        }
        if colours.len() > MAX_COLOURS {
            return Err(PuzzleError::TooManyColours);
        }
        if colours.is_empty() {
            symbols.push('#');
            colours.push(Pencil {
                name: "charcoal".into(),
                rgb: [0x2b, 0x26, 0x22],
            });
        }

        let mut picture: Vec<Vec<Cell>> = Vec::new();
        for (index, line) in lines.filter(|line| !line.is_empty()).enumerate() {
            let row = index + 1;
            let cells = line
                .chars()
                .map(
                    |symbol| match symbols.iter().position(|&known| known == symbol) {
                        Some(colour) => Ok(Cell::Filled(colour as Colour)),
                        None if symbol == '.' => Ok(Cell::Empty),
                        None => Err(PuzzleError::UnknownSymbol { row, symbol }),
                    },
                )
                .collect::<Result<Vec<_>, _>>()?;
            if picture
                .first()
                .is_some_and(|first| first.len() != cells.len())
            {
                return Err(PuzzleError::UnevenRow { row });
            }
            picture.push(cells);
        }
        let width = picture.first().ok_or(PuzzleError::EmptyPicture)?.len();
        if mirrored && let Some(row) = picture.iter().position(|row| !is_mirrored(row)) {
            return Err(PuzzleError::NotSymmetrical { row: row + 1 });
        }
        for (index, pencil) in colours.iter().enumerate() {
            if !picture
                .iter()
                .flatten()
                .any(|&cell| cell == Cell::Filled(index as Colour))
            {
                return Err(PuzzleError::UnusedColour(pencil.name.clone()));
            }
        }

        let steps = steps
            .into_iter()
            .map(|step| {
                parse_step(step, &picture)
                    .filter(|step| {
                        !matches!(step.goal, Goal::Pencil(c) if usize::from(c) >= colours.len())
                    })
                    .ok_or_else(|| PuzzleError::BadStep(step.into()))
            })
            .collect::<Result<Vec<_>, _>>()?;

        let finds = finds
            .into_iter()
            .map(|find| parse_find(find, &picture).ok_or_else(|| PuzzleError::BadFind(find.into())))
            .collect::<Result<Vec<_>, _>>()?
            .concat();

        Ok(Self {
            name,
            note,
            steps,
            colours,
            finds,
            mirrored,
            row_clues: picture.iter().map(|row| blocks(row)).collect(),
            column_clues: (0..width)
                .map(|x| blocks(&picture.iter().map(|row| row[x]).collect::<Vec<_>>()))
                .collect(),
        })
    }

    pub fn width(&self) -> usize {
        self.column_clues.len()
    }

    pub fn height(&self) -> usize {
        self.row_clues.len()
    }
}

/// Reads cells such as `row 3 cells 2,5`, which must be filled in the picture.
fn parse_find(text: &str, picture: &[Vec<Cell>]) -> Option<Vec<(usize, usize, Colour)>> {
    let [_, row, _, cells] = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .try_into()
        .ok()
        .filter(|words: &[&str; 4]| words[0] == "row" && words[2] == "cells")?;
    let y = row.parse::<usize>().ok()?.checked_sub(1)?;
    parse_ranges(cells)?
        .into_iter()
        .map(|x| match picture.get(y)?.get(x)? {
            Cell::Filled(colour) => Some((x, y, *colour)),
            _ => None,
        })
        .collect()
}

/// Reads a symbol, a name and a hex value, such as `r red a63a22`.
fn parse_colour(text: &str) -> Option<(char, Pencil)> {
    let [symbol, name, hex] = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .try_into()
        .ok()?;
    let mut symbol = symbol.chars();
    let (Some(symbol), None) = (symbol.next(), symbol.next()) else {
        return None;
    };
    if symbol == '.' || hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some((
        symbol,
        Pencil {
            name: name.into(),
            rgb: [r, g, b],
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clues(lines: &[Vec<Block>]) -> Vec<Vec<(usize, Colour)>> {
        lines
            .iter()
            .map(|line| line.iter().map(|b| (b.length, b.colour)).collect())
            .collect()
    }

    #[test]
    fn reads_a_black_and_white_picture() {
        let text = "name: Test\nnote: A note.\nstep: finish | Try: it.\n\n##.#\n....\n#..#\n";
        let puzzle = Puzzle::parse(text).unwrap();
        assert_eq!((puzzle.width(), puzzle.height()), (4, 3));
        assert_eq!(
            (puzzle.note.as_str(), puzzle.steps[0].text.as_str()),
            ("A note.", "Try: it.")
        );
        assert_eq!(puzzle.colours.len(), 1);
        assert_eq!(
            clues(&puzzle.row_clues),
            [vec![(2, 0), (1, 0)], vec![], vec![(1, 0), (1, 0)]]
        );
    }

    #[test]
    fn reads_a_colour_picture() {
        let text = "name: T\ncolour: # black 000000\ncolour: r red a63a22\n\n#rr\n#.#\n";
        let puzzle = Puzzle::parse(text).unwrap();
        assert_eq!(
            puzzle.colours[1],
            Pencil {
                name: "red".into(),
                rgb: [0xa6, 0x3a, 0x22]
            }
        );
        assert_eq!(
            clues(&puzzle.row_clues),
            [vec![(1, 0), (2, 1)], vec![(1, 0), (1, 0)]]
        );
        assert_eq!(
            clues(&puzzle.column_clues),
            [vec![(2, 0)], vec![(1, 1)], vec![(1, 1), (1, 0)]]
        );
    }

    #[test]
    fn reports_mistakes_in_the_file() {
        let error = |text| Puzzle::parse(text).unwrap_err();
        assert_eq!(error("\n##\n"), PuzzleError::MissingName);
        assert_eq!(error("name: A\n\n"), PuzzleError::EmptyPicture);
        assert_eq!(
            error("name: A\n\n##\n#\n"),
            PuzzleError::UnevenRow { row: 2 }
        );
        assert_eq!(
            error("name: A\n\n#o\n"),
            PuzzleError::UnknownSymbol {
                row: 1,
                symbol: 'o'
            }
        );
        for bad in [
            "r red",
            "r red a63a2",
            "r red +63a22",
            "rr red a63a22",
            ". red a63a22",
        ] {
            let text = format!("name: A\ncolour: {bad}\n\nr\n");
            assert_eq!(
                Puzzle::parse(&text),
                Err(PuzzleError::BadColour(bad.into()))
            );
        }
        assert_eq!(
            error("name: A\ncolour: r red a63a22\ncolour: b blue 0000ff\n\nr\n"),
            PuzzleError::UnusedColour("blue".into())
        );
        // Nobody could ever pick up a pencil that the page does not have.
        assert_eq!(
            error("name: A\nstep: pencil 2 | Red.\n\n#\n"),
            PuzzleError::BadStep("pencil 2 | Red.".into())
        );
    }

    #[test]
    fn reads_finds_and_rejects_blank_ones() {
        let parse = |find: &str| Puzzle::parse(&format!("name: T\nfind: {find}\n\n##.\n.#.\n"));
        assert_eq!(
            parse("row 1 cells 1-2").unwrap().finds,
            [(0, 0, 0), (1, 0, 0)]
        );
        for bad in [
            "row 1 cells 3",
            "row 3 cells 1",
            "row 0 cells 1",
            "cells 1",
            "row 1 cells 9",
        ] {
            assert_eq!(parse(bad), Err(PuzzleError::BadFind(bad.into())));
        }
    }

    #[test]
    fn a_symmetrical_picture_must_be_the_same_on_both_sides() {
        let parse = |how: &str, row: &str| {
            Puzzle::parse(&format!("name: T\nsymmetry: {how}\n\n###\n{row}\n"))
        };
        assert!(parse("left-right", "#.#").unwrap().mirrored);
        assert_eq!(
            parse("left-right", "##."),
            Err(PuzzleError::NotSymmetrical { row: 2 })
        );
        assert_eq!(
            parse("up", "#.#"),
            Err(PuzzleError::BadSymmetry("up".into()))
        );
    }
}
