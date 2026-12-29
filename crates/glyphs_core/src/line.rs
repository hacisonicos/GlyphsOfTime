//! Rules for a single row or column.

/// A position in the puzzle's list of colours.
pub type Colour = u8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cell {
    #[default]
    Empty,
    Filled(Colour),
    Crossed,
}

/// One number of a clue: a run of cells in a single colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Block {
    pub length: usize,
    pub colour: Colour,
}

/// The blocks in a line. Blocks of different colours may touch.
pub fn blocks(cells: &[Cell]) -> Vec<Block> {
    cells
        .chunk_by(|a, b| a == b)
        .filter_map(|run| match run[0] {
            Cell::Filled(colour) => Some(Block {
                length: run.len(),
                colour,
            }),
            _ => None,
        })
        .collect()
}

/// Whether the filled cells match the clue exactly. Crosses are only notes, so they do not count.
pub fn line_satisfied(cells: &[Cell], clue: &[Block]) -> bool {
    blocks(cells) == clue
}

/// Whether at least one arrangement of the clue fits the cells already filled or crossed out.
///
/// This looks at one line on its own. Checking the whole grid instead would reveal the answer,
/// because a puzzle with one solution can only be continued from correct moves.
pub fn line_possible(cells: &[Cell], clue: &[Block]) -> bool {
    let options: Vec<Options> = cells.iter().copied().map(Options::from).collect();
    clue_fits(&options, clue)
}

/// Like `line_possible`, for a line whose right half mirrors its left half.
///
/// This still looks at one line only: both halves are in it.
pub fn mirrored_line_possible(cells: &[Cell], clue: &[Block]) -> bool {
    let options: Vec<Options> = cells.iter().copied().map(Options::from).collect();
    mirrored_clue_fits(&options, clue)
}

/// Whether the marks so far are the same on both sides. Crosses are only notes.
pub fn is_mirrored(cells: &[Cell]) -> bool {
    let filled = |cell: &Cell| match cell {
        Cell::Filled(colour) => Some(*colour),
        _ => None,
    };
    cells.iter().map(filled).eq(cells.iter().rev().map(filled))
}

/// Everything a cell could still turn out to be: blank, or one of the colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Options(u32);

impl From<Cell> for Options {
    fn from(cell: Cell) -> Self {
        match cell {
            Cell::Empty => Self::ANY,
            Cell::Filled(colour) => Self::colour(colour),
            Cell::Crossed => Self::BLANK,
        }
    }
}

impl Options {
    pub(crate) const ANY: Self = Self(u32::MAX);
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const BLANK: Self = Self(1);

    pub(crate) fn colour(colour: Colour) -> Self {
        Self(2 << colour)
    }

    pub(crate) fn allows(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub(crate) fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Whether the clue can be placed so that every cell is one of its options.
pub(crate) fn clue_fits(cells: &[Options], clue: &[Block]) -> bool {
    placements(cells, clue)[clue.len()][cells.len()]
}

/// Whether the clue can be placed so that the line reads the same from both ends.
///
/// With an odd number of blocks, the middle one lies exactly on the fold. The others are shared
/// equally between the two sides, so it is enough to place the first half.
pub(crate) fn mirrored_clue_fits(cells: &[Options], clue: &[Block]) -> bool {
    if !clue.iter().eq(clue.iter().rev()) {
        return false;
    }
    let both: Vec<Options> = cells
        .iter()
        .zip(cells.iter().rev())
        .map(|(a, b)| a.and(*b))
        .collect();
    let (len, before) = (cells.len(), &clue[..clue.len() / 2]);
    let (mut side, needs_gap) = if clue.len() % 2 == 1 {
        let middle = clue[clue.len() / 2];
        if middle.length > len || (len - middle.length) % 2 == 1 {
            return false;
        }
        let start = (len - middle.length) / 2;
        if !block_fits(&both, middle, start) {
            return false;
        }
        let same = before.last().is_some_and(|b| b.colour == middle.colour);
        (both[..start].to_vec(), same)
    } else {
        // The two blocks next to the fold have the same colour, so they cannot touch.
        (both[..len.div_ceil(2)].to_vec(), !clue.is_empty())
    };
    if needs_gap {
        match side.last_mut() {
            Some(last) if last.allows(Options::BLANK) => *last = Options::BLANK,
            _ => return false,
        }
    }
    clue_fits(&side, before)
}

/// `placements[k][i]`: the first `k` blocks can be placed within the first `i` cells,
/// leaving the rest of those cells blank.
fn placements(cells: &[Options], clue: &[Block]) -> Vec<Vec<bool>> {
    let len = cells.len();
    let blank = |i: usize| cells[i].allows(Options::BLANK);
    let mut fits = vec![false; len + 1];
    fits[0] = true;
    for i in 0..len {
        fits[i + 1] = fits[i] && blank(i);
    }

    let mut table = vec![fits];
    for (k, block) in clue.iter().enumerate() {
        let mut fits = vec![false; len + 1];
        for end in 1..=len {
            fits[end] = fits[end - 1] && blank(end - 1)
                || end >= block.length
                    && block_fits(cells, *block, end - block.length)
                    && room_before(cells, clue, &table, k, end - block.length);
        }
        table.push(fits);
    }
    table
}

fn block_fits(cells: &[Options], block: Block, start: usize) -> bool {
    cells[start..start + block.length]
        .iter()
        .all(|cell| cell.allows(Options::colour(block.colour)))
}

/// Whether the blocks before block `k` fit when it begins at `start`.
/// Blocks of the same colour need a blank cell between them.
fn room_before(
    cells: &[Options],
    clue: &[Block],
    table: &[Vec<bool>],
    k: usize,
    start: usize,
) -> bool {
    if k > 0 && clue[k - 1].colour == clue[k].colour {
        start > 0 && cells[start - 1].allows(Options::BLANK) && table[k][start - 1]
    } else {
        table[k][start]
    }
}

/// Which numbers of a clue are done: every cell of the block is filled, and nowhere else in the
/// line would work for it. Like the line check, this uses nothing beyond the line itself, so it
/// never reveals whether a mark is right.
pub fn finished_blocks(cells: &[Cell], clue: &[Block]) -> Vec<bool> {
    let len = cells.len();
    let mut options: Vec<Options> = cells.iter().copied().map(Options::from).collect();
    let forwards = placements(&options, clue);
    if !forwards[clue.len()][len] {
        return vec![false; clue.len()];
    }
    options.reverse();
    let mirrored: Vec<Block> = clue.iter().rev().copied().collect();
    let backwards = placements(&options, &mirrored);
    let mirrored_options = options.clone();
    options.reverse();

    clue.iter()
        .enumerate()
        .map(|(k, &block)| {
            let mut starts = (0..=len.saturating_sub(block.length)).filter(|&start| {
                let end = start + block.length;
                block_fits(&options, block, start)
                    && room_before(&options, clue, &forwards, k, start)
                    && room_before(
                        &mirrored_options,
                        &mirrored,
                        &backwards,
                        clue.len() - 1 - k,
                        len - end,
                    )
            });
            let (Some(start), None) = (starts.next(), starts.next()) else {
                return false;
            };
            cells[start..start + block.length]
                .iter()
                .all(|&c| c == Cell::Filled(block.colour))
        })
        .collect()
}

/// The finished line, if the clue alone leaves only one way to fill it: nothing at all, or
/// blocks that take up every cell.
pub fn obvious_line(len: usize, clue: &[Block]) -> Option<Vec<Cell>> {
    if clue.is_empty() {
        return Some(vec![Cell::Crossed; len]);
    }
    let mut line = Vec::new();
    let mut previous = None;
    for block in clue {
        if previous == Some(block.colour) {
            line.push(Cell::Crossed);
        }
        line.extend(vec![Cell::Filled(block.colour); block.length]);
        previous = Some(block.colour);
    }
    (line.len() == len).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Vec<Cell> {
        text.chars()
            .map(|c| match c {
                '#' => Cell::Filled(0),
                'r' => Cell::Filled(1),
                'x' => Cell::Crossed,
                _ => Cell::Empty,
            })
            .collect()
    }

    /// Reads a clue such as "3 1r": a block of three, then one of the second colour.
    fn clue(text: &str) -> Vec<Block> {
        text.split_whitespace()
            .map(|number| Block {
                length: number.trim_end_matches('r').parse().unwrap(),
                colour: number.ends_with('r').into(),
            })
            .collect()
    }

    #[test]
    fn examples_from_the_design_document() {
        assert!(line_possible(&line("#...."), &clue("3")));
        assert!(!line_possible(&line("#...#"), &clue("3")));
    }

    #[test]
    fn crosses_can_make_a_line_impossible() {
        assert!(line_possible(&line("x...."), &clue("3")));
        assert!(!line_possible(&line("..x.."), &clue("3")));
    }

    #[test]
    fn only_blocks_of_the_same_colour_need_a_gap() {
        assert!(line_possible(&line("....."), &clue("2 2")));
        assert!(!line_possible(&line("...."), &clue("2 2")));
        assert!(line_possible(&line("...."), &clue("2 2r")));
        assert!(!line_possible(&line("..."), &clue("2 2r")));
    }

    #[test]
    fn colours_must_fit_the_clue() {
        assert!(line_possible(&line("..r.."), &clue("2 2r")));
        assert!(!line_possible(&line("r...."), &clue("2 2r")));
        assert!(!line_possible(&line("r...."), &clue("3")));
        assert!(!line_satisfied(&line("##r.."), &clue("3")));
        assert!(line_satisfied(&line("##r.."), &clue("2 1r")));
    }

    #[test]
    fn empty_clue_allows_no_filled_cells() {
        assert!(line_possible(&line("..x"), &[]));
        assert!(!line_possible(&line("#.."), &[]));
        assert!(line_satisfied(&line("x.."), &[]));
    }

    #[test]
    fn satisfied_ignores_crosses() {
        assert!(line_satisfied(&line("##x#."), &clue("2 1")));
        assert!(!line_satisfied(&line("##.#."), &clue("1 2")));
    }

    /// Every line of `len` cells where each cell is one of `kinds`.
    fn every_line(len: u32, kinds: &[Cell]) -> Vec<Vec<Cell>> {
        let n = kinds.len();
        (0..n.pow(len))
            .map(|i| (0..len).map(|p| kinds[i / n.pow(p) % n]).collect())
            .collect()
    }

    fn block_starts(cells: &[Cell]) -> Vec<usize> {
        (0..cells.len())
            .filter(|&i| cells[i] != Cell::Empty && (i == 0 || cells[i - 1] != cells[i]))
            .collect()
    }

    #[test]
    fn numbers_are_finished_only_when_there_is_no_doubt() {
        assert_eq!(finished_blocks(&line("#...."), &clue("1 1")), [true, false]);
        assert_eq!(
            finished_blocks(&line("..#.."), &clue("1 1")),
            [false, false]
        );
        assert_eq!(finished_blocks(&line("##..."), &clue("3")), [false]);
        assert_eq!(finished_blocks(&line("##r.."), &clue("2 1r")), [true, true]);
        assert_eq!(finished_blocks(&line("#...#"), &clue("3")), [false]);
    }

    #[test]
    fn obvious_lines_take_up_every_cell() {
        assert_eq!(obvious_line(5, &clue("2 2")), Some(line("##x##")));
        assert_eq!(obvious_line(5, &clue("3 2r")), Some(line("###rr")));
        assert_eq!(obvious_line(3, &[]), Some(line("xxx")));
        assert_eq!(obvious_line(5, &clue("4")), None);
    }

    /// Compares the checks with brute force for every possible line and every clue.
    fn compare_with_brute_force(max_len: u32, colours: &[Cell]) {
        let answers = [&[Cell::Empty], colours].concat();
        let marks = [&[Cell::Empty, Cell::Crossed], colours].concat();
        for len in 1..=max_len {
            let arrangements = every_line(len, &answers);
            let mut clues: Vec<_> = arrangements.iter().map(|a| blocks(a)).collect();
            clues.sort();
            clues.dedup();
            for cells in every_line(len, &marks) {
                for clue in &clues {
                    let mut fitting = arrangements.iter().filter(|answer| {
                        blocks(answer) == *clue
                            && answer
                                .iter()
                                .zip(&cells)
                                .all(|(&answer, &cell)| match cell {
                                    Cell::Empty => true,
                                    Cell::Filled(_) => answer == cell,
                                    Cell::Crossed => answer == Cell::Empty,
                                })
                    });
                    let starts: Vec<Vec<usize>> =
                        fitting.by_ref().map(|a| block_starts(a)).collect();
                    let context = format!("{cells:?} {clue:?}");
                    assert_eq!(line_possible(&cells, clue), !starts.is_empty(), "{context}");
                    let finished: Vec<bool> = (0..clue.len())
                        .map(|k| {
                            starts.first().is_some_and(|first| {
                                starts.iter().all(|s| s[k] == first[k])
                                    && (first[k]..first[k] + clue[k].length)
                                        .all(|i| cells[i] == Cell::Filled(clue[k].colour))
                            })
                        })
                        .collect();
                    assert_eq!(finished_blocks(&cells, clue), finished, "{context}");
                }
            }
        }
    }

    #[test]
    fn matches_brute_force_in_one_colour() {
        compare_with_brute_force(7, &[Cell::Filled(0)]);
    }

    #[test]
    fn matches_brute_force_in_two_colours() {
        compare_with_brute_force(4, &[Cell::Filled(0), Cell::Filled(1)]);
    }

    #[test]
    fn a_mirrored_line_puts_its_middle_block_on_the_fold() {
        assert!(mirrored_line_possible(&line("..#.."), &clue("3")));
        assert!(line_possible(&line("#...."), &clue("3")));
        assert!(!mirrored_line_possible(&line("#...."), &clue("3")));
        assert!(!mirrored_line_possible(&line("....."), &clue("2")));
        // Marks on one side also count for the other.
        assert!(!mirrored_line_possible(&line("#...x"), &clue("1 1")));
        assert!(!mirrored_line_possible(&line("..#.."), &clue("1 1")));
    }

    #[test]
    fn mirrored_lines_agree_with_trying_everything() {
        let kinds = [Cell::Crossed, Cell::Filled(0), Cell::Filled(1)];
        let marks = [Cell::Empty, Cell::Crossed, Cell::Filled(0), Cell::Filled(1)];
        let all = |kinds: &[Cell], len: usize| -> Vec<Vec<Cell>> {
            (0..kinds.len().pow(len as u32))
                .map(|n| {
                    (0..len as u32)
                        .map(|i| kinds[n / kinds.len().pow(i) % kinds.len()])
                        .collect()
                })
                .collect()
        };
        for len in 1..=6 {
            let answers: Vec<_> = all(&kinds, len)
                .into_iter()
                .filter(|line| is_mirrored(line))
                .collect();
            let mut clues: Vec<_> = answers.iter().map(|line| blocks(line)).collect();
            clues.sort();
            clues.dedup();
            for marked in all(&marks, len) {
                let agrees = |line: &&Vec<Cell>| {
                    let mut pairs = marked.iter().zip(line.iter());
                    pairs.all(|(mark, cell)| *mark == Cell::Empty || mark == cell)
                };
                let possible: Vec<_> = answers.iter().filter(agrees).map(|l| blocks(l)).collect();
                for clue in &clues {
                    assert_eq!(
                        mirrored_line_possible(&marked, clue),
                        possible.contains(clue),
                        "{marked:?} {clue:?}"
                    );
                }
            }
        }
    }
}
