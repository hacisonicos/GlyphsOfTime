//! A puzzle being played: the player's marks, strokes, undo history and place in the lesson.

use crate::{
    Cell, Colour, Goal, Puzzle, Step, Want, finished_blocks, is_mirrored, line_possible,
    line_satisfied, mirrored_line_possible, obvious_line,
};

/// A sign the player can put on an empty tile as a note to themself, by its place in `SIGNS`.
/// Signs mean nothing to the rules.
pub type Sign = u8;

/// Saved games store the place of a sign in this list, so only add to the end.
pub const SIGNS: [&str; 4] = ["O", "?", "A", "B"];

/// What the player is drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Fill(Colour),
    Cross,
    Sign(Sign),
}

/// What a stroke looks for on a tile, and what it puts there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Cell(Cell),
    /// An empty tile with this sign, or with none.
    Sign(Option<Sign>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Slot {
    cell: Cell,
    /// Stays under a cross that the game drew, in case the game takes that away again.
    sign: Option<Sign>,
    /// The game drew this cross itself, so it may also take it away.
    automatic: bool,
    /// The player erased a cross here from a finished line, so the game must not draw it again.
    erased: bool,
}

impl Slot {
    fn looks_like(&self, look: Look) -> bool {
        match look {
            Look::Cell(cell) => self.cell == cell,
            Look::Sign(sign) => self.cell == Cell::Empty && self.sign == sign,
        }
    }

    /// The sign that can be seen.
    fn shown_sign(&self) -> Option<Sign> {
        self.sign.filter(|_| self.cell == Cell::Empty)
    }
}

#[derive(Clone, Copy, Debug)]
struct Change {
    index: usize,
    from: Slot,
    to: Slot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Row,
    Column,
}

/// One press of the pencil, from touching the page to lifting off.
#[derive(Clone, Debug)]
struct Stroke {
    start: (usize, usize),
    axis: Option<Axis>,
    from: Look,
    to: Look,
    changes: Vec<Change>,
    /// The cell the drag has reached.
    end: (usize, usize),
}

/// The page as it was when the tracing paper was laid on it.
#[derive(Clone, Debug)]
struct Tracing {
    slots: Vec<Slot>,
    undo_steps: usize,
}

/// A board in a form that can be written to a file. Each row of marks is a line of text:
/// `.` empty, `x` crossed, `+` crossed by the game, `-` a cross the player
/// erased from a finished line, and `1` to `4` for the colours.
/// The undo history is not included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedBoard {
    pub step: usize,
    pub marks: Vec<String>,
    /// The page under the tracing paper, or empty if there is no tracing paper.
    pub under_tracing: Vec<String>,
    /// Rows of `.` and the numbers of the signs. Empty if there are none.
    pub signs: Vec<String>,
    pub signs_under_tracing: Vec<String>,
    pub moves: usize,
}

/// What the player is doing outside the grid, for lessons that ask about it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    pub pencil: Colour,
    pub zoomed: bool,
    pub looked_around: bool,
}

#[derive(Clone, Debug)]
pub struct Board {
    puzzle: Puzzle,
    slots: Vec<Slot>,
    stroke: Option<Stroke>,
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
    step: usize,
    tracing: Option<Tracing>,
    moves: usize,
    /// Cross out the empty cells of a line as soon as its clue is met.
    pub auto_cross: bool,
}

impl Board {
    pub fn new(puzzle: Puzzle) -> Self {
        let mut slots = vec![Slot::default(); puzzle.width() * puzzle.height()];
        place_finds(&puzzle, &mut slots);
        Self {
            puzzle,
            slots,
            stroke: None,
            undo: Vec::new(),
            redo: Vec::new(),
            step: 0,
            tracing: None,
            moves: 0,
            auto_cross: false,
        }
    }

    pub fn save(&self) -> SavedBoard {
        let rows = |slots: &[Slot]| {
            let letter = |slot: &Slot| match slot.cell {
                Cell::Empty if slot.erased => '-',
                Cell::Empty => '.',
                Cell::Crossed if slot.automatic => '+',
                Cell::Crossed => 'x',
                Cell::Filled(colour) => char::from(b'1' + colour),
            };
            slots
                .chunks(self.puzzle.width())
                .map(|row| row.iter().map(letter).collect())
                .collect()
        };
        let signs = |slots: &[Slot]| {
            if slots.iter().all(|slot| slot.sign.is_none()) {
                return Vec::new();
            }
            let letter = |slot: &Slot| slot.sign.map_or('.', |sign| char::from(b'1' + sign));
            slots
                .chunks(self.puzzle.width())
                .map(|row| row.iter().map(letter).collect())
                .collect()
        };
        let under = self.tracing.as_ref().map(|tracing| &tracing.slots);
        SavedBoard {
            step: self.step,
            marks: rows(&self.slots),
            under_tracing: under.map_or(Vec::new(), |slots| rows(slots)),
            signs: signs(&self.slots),
            signs_under_tracing: under.map_or(Vec::new(), |slots| signs(slots)),
            moves: self.moves,
        }
    }

    /// Continues a saved board. Returns nothing if the marks do not fit the puzzle, which can
    /// happen when a puzzle was changed after the game was saved.
    pub fn restore(puzzle: Puzzle, saved: &SavedBoard) -> Option<Self> {
        let mut board = Self::new(puzzle);
        board.slots = board.read_marks(&saved.marks, &saved.signs)?;
        if !saved.under_tracing.is_empty() {
            board.tracing = Some(Tracing {
                slots: board.read_marks(&saved.under_tracing, &saved.signs_under_tracing)?,
                undo_steps: 0,
            });
        }
        board.step = saved.step.min(board.puzzle.steps.len());
        board.moves = saved.moves;
        Some(board)
    }

    fn read_marks(&self, rows: &[String], signs: &[String]) -> Option<Vec<Slot>> {
        let (width, height) = (self.puzzle.width(), self.puzzle.height());
        let fits = |rows: &[String]| {
            rows.len() == height && rows.iter().all(|row| row.chars().count() == width)
        };
        if !fits(rows) || !signs.is_empty() && !fits(signs) {
            return None;
        }
        let slot = |letter| {
            let cell = match letter {
                '.' | '-' => Cell::Empty,
                'x' | '+' => Cell::Crossed,
                '1'..='9' => {
                    let colour = letter as u8 - b'1';
                    if usize::from(colour) >= self.puzzle.colours.len() {
                        return None;
                    }
                    Cell::Filled(colour)
                }
                _ => return None,
            };
            Some(Slot {
                cell,
                sign: None,
                automatic: letter == '+',
                erased: letter == '-',
            })
        };
        let mut slots: Vec<Slot> = rows
            .iter()
            .flat_map(|row| row.chars())
            .map(slot)
            .collect::<Option<_>>()?;
        let letters = signs.iter().flat_map(|row| row.chars());
        for (slot, letter) in slots.iter_mut().zip(letters) {
            slot.sign = match letter {
                '.' => None,
                '1'..='9' => Some(letter as u8 - b'1').filter(|&s| usize::from(s) < SIGNS.len()),
                _ => return None,
            };
        }
        place_finds(&self.puzzle, &mut slots);
        Some(slots)
    }

    /// Whether this cell was filled in from the start. Finds cannot be changed.
    pub fn is_find(&self, x: usize, y: usize) -> bool {
        self.puzzle
            .finds
            .iter()
            .any(|find| (find.0, find.1) == (x, y))
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }

    fn index(&self, x: usize, y: usize) -> usize {
        y * self.puzzle.width() + x
    }

    pub fn cell(&self, x: usize, y: usize) -> Cell {
        self.slots[self.index(x, y)].cell
    }

    /// The sign the player sees on this tile.
    pub fn sign(&self, x: usize, y: usize) -> Option<Sign> {
        self.slots[self.index(x, y)].shown_sign()
    }

    pub fn has_signs(&self) -> bool {
        self.slots.iter().any(|slot| slot.shown_sign().is_some())
    }

    /// Takes every sign off the page, as one undo step.
    pub fn clear_signs(&mut self) {
        self.end_stroke();
        let mut changes = Vec::new();
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.sign.is_some() {
                let to = Slot {
                    sign: None,
                    ..*slot
                };
                changes.push(Change {
                    index,
                    from: *slot,
                    to,
                });
                *slot = to;
            }
        }
        if !changes.is_empty() {
            self.record(changes);
        }
    }

    /// How many times the player has filled, crossed out or erased something. A drag is one
    /// move. Signs are only thoughts, so they are not counted, and undo takes nothing back.
    pub fn moves(&self) -> usize {
        self.moves
    }

    /// Whether starting again would change anything.
    pub fn is_started(&self) -> bool {
        self.moves > 0 || self.step > 0 || self.is_tracing() || {
            let mut fresh = vec![Slot::default(); self.slots.len()];
            place_finds(&self.puzzle, &mut fresh);
            self.slots != fresh
        }
    }

    fn row(&self, y: usize) -> Vec<Cell> {
        (0..self.puzzle.width()).map(|x| self.cell(x, y)).collect()
    }

    fn column(&self, x: usize) -> Vec<Cell> {
        (0..self.puzzle.height()).map(|y| self.cell(x, y)).collect()
    }

    pub fn row_possible(&self, y: usize) -> bool {
        let possible = if self.puzzle.mirrored {
            mirrored_line_possible
        } else {
            line_possible
        };
        possible(&self.row(y), &self.puzzle.row_clues[y])
    }

    pub fn column_possible(&self, x: usize) -> bool {
        line_possible(&self.column(x), &self.puzzle.column_clues[x])
    }

    /// Which numbers of the row's clue can be crossed out.
    pub fn row_finished(&self, y: usize) -> Vec<bool> {
        if !self.row_possible(y) {
            // Only the fold may rule the row out, which `finished_blocks` does not know about.
            return vec![false; self.puzzle.row_clues[y].len()];
        }
        finished_blocks(&self.row(y), &self.puzzle.row_clues[y])
    }

    /// Which numbers of the column's clue can be crossed out.
    pub fn column_finished(&self, x: usize) -> Vec<bool> {
        finished_blocks(&self.column(x), &self.puzzle.column_clues[x])
    }

    fn row_met(&self, y: usize) -> bool {
        let row = self.row(y);
        line_satisfied(&row, &self.puzzle.row_clues[y])
            && (!self.puzzle.mirrored || is_mirrored(&row))
    }

    fn column_met(&self, x: usize) -> bool {
        line_satisfied(&self.column(x), &self.puzzle.column_clues[x])
    }

    /// Whether every clue is satisfied, on both sides alike if the puzzle says so. The marks are never compared with a stored picture.
    pub fn is_complete(&self) -> bool {
        (0..self.puzzle.height()).all(|y| self.row_met(y))
            && (0..self.puzzle.width()).all(|x| self.column_met(x))
    }

    pub fn is_drawing(&self) -> bool {
        self.stroke.is_some()
    }

    /// Puts the pencil down on a cell. Marking a cell that already has the same mark erases it.
    pub fn begin_stroke(&mut self, x: usize, y: usize, mark: Mark) {
        self.end_stroke();
        // A stroke that starts on a find leaves it alone and marks the empty cells after it.
        let cell = if self.is_find(x, y) {
            Cell::Empty
        } else {
            self.cell(x, y)
        };
        let (from, to) = match mark {
            Mark::Fill(colour) if cell == Cell::Filled(colour) => {
                (Look::Cell(cell), Look::Cell(Cell::Empty))
            }
            Mark::Fill(colour) => (Look::Cell(cell), Look::Cell(Cell::Filled(colour))),
            Mark::Cross if cell == Cell::Crossed => (Look::Cell(cell), Look::Cell(Cell::Empty)),
            Mark::Cross => (Look::Cell(cell), Look::Cell(Cell::Crossed)),
            // Signs never replace real marks: such a stroke only reaches the empty tiles.
            Mark::Sign(sign) => {
                let now = self.sign(x, y);
                let to = (now != Some(sign)).then_some(sign);
                (Look::Sign(now), Look::Sign(to))
            }
        };
        self.stroke = Some(Stroke {
            start: (x, y),
            axis: None,
            from,
            to,
            end: (x, y),
            changes: Vec::new(),
        });
        self.draw(x, y);
    }

    /// Drags to a cell. A stroke stays in the row or column it first moves along, and only
    /// changes cells that looked like the first one. Returns whether anything changed.
    pub fn extend_stroke(&mut self, x: usize, y: usize) -> bool {
        let Some(stroke) = &mut self.stroke else {
            return false;
        };
        let (start_x, start_y) = stroke.start;
        if stroke.axis.is_none() && (x, y) != stroke.start {
            let wider = x.abs_diff(start_x) >= y.abs_diff(start_y);
            stroke.axis = Some(if wider { Axis::Row } else { Axis::Column });
        }
        // Draw the whole way from the start, so a fast drag leaves no gaps.
        let axis = stroke.axis;
        let before = (stroke.changes.len(), stroke.end);
        stroke.end = match axis {
            None => stroke.start,
            Some(Axis::Row) => (x, start_y),
            Some(Axis::Column) => (start_x, y),
        };
        match axis {
            None => {}
            Some(Axis::Row) => {
                (start_x.min(x)..=start_x.max(x)).for_each(|x| self.draw(x, start_y));
            }
            Some(Axis::Column) => {
                (start_y.min(y)..=start_y.max(y)).for_each(|y| self.draw(start_x, y));
            }
        }
        self.stroke
            .as_ref()
            .is_some_and(|stroke| (stroke.changes.len(), stroke.end) != before)
    }

    /// The cell a drag has reached and a count to show beside it: the length of the block being
    /// filled, with any cells it joins, or the number of cells crossed out or erased.
    pub fn drag_count(&self) -> Option<((usize, usize), usize)> {
        let stroke = self.stroke.as_ref()?;
        let (x, y) = stroke.start;
        let (line, start, end) = match stroke.axis? {
            Axis::Row => (
                (0..self.puzzle.width()).map(|x| (x, y)).collect(),
                x,
                stroke.end.0,
            ),
            Axis::Column => {
                let cells: Vec<_> = (0..self.puzzle.height()).map(|y| (x, y)).collect();
                (cells, y, stroke.end.1)
            }
        };
        let same: Vec<bool> = line
            .into_iter()
            .map(|(x, y)| self.slots[self.index(x, y)].looks_like(stroke.to))
            .collect();
        // A find of another colour, where the stroke may start, is not part of the block.
        let at = if same[start] { start } else { end };
        let is_block = matches!(stroke.to, Look::Cell(Cell::Filled(_)) | Look::Sign(Some(_)));
        let count = if same[at] && is_block {
            let before = same[..at].iter().rev().take_while(|same| **same).count();
            before + same[at..].iter().take_while(|same| **same).count()
        } else {
            stroke.changes.len()
        };
        Some((stroke.end, count))
    }

    /// The closest cell that the current stroke can reach.
    pub fn along_stroke(&self, (x, y): (usize, usize)) -> (usize, usize) {
        match &self.stroke {
            Some(Stroke {
                axis: Some(Axis::Row),
                start,
                ..
            }) => (x, start.1),
            Some(Stroke {
                axis: Some(Axis::Column),
                start,
                ..
            }) => (start.0, y),
            _ => (x, y),
        }
    }

    /// Lifts the pencil. The whole stroke becomes one undo step.
    pub fn end_stroke(&mut self) {
        if let Some(stroke) = self.stroke.take()
            && !stroke.changes.is_empty()
        {
            self.record(stroke.changes);
        }
    }

    fn draw(&mut self, x: usize, y: usize) {
        if self.is_find(x, y) {
            return;
        }
        let index = self.index(x, y);
        let slot = &mut self.slots[index];
        if let Some(stroke) = &mut self.stroke
            && slot.looks_like(stroke.from)
        {
            let to = match stroke.to {
                Look::Cell(cell) => Slot {
                    cell,
                    sign: None,
                    automatic: false,
                    erased: (slot.cell, cell) == (Cell::Crossed, Cell::Empty),
                },
                Look::Sign(sign) => Slot { sign, ..*slot },
            };
            stroke.changes.push(Change {
                index,
                from: *slot,
                to,
            });
            *slot = to;
        }
    }

    /// Saves the player's changes, with any automatic crosses, as one undo step.
    fn record(&mut self, mut changes: Vec<Change>) {
        let width = self.puzzle.width();
        let rows: Vec<bool> = (0..self.puzzle.height()).map(|y| self.row_met(y)).collect();
        let columns: Vec<bool> = (0..width).map(|x| self.column_met(x)).collect();
        let (mut row_touched, mut column_touched) =
            (vec![false; rows.len()], vec![false; columns.len()]);
        let real = |change: &&Change| change.from.cell != change.to.cell;
        for change in changes.iter().filter(real) {
            row_touched[change.index / width] = true;
            column_touched[change.index % width] = true;
        }
        self.moves += usize::from(changes.iter().any(|change| real(&change)));
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let (x, y) = (index % width, index / width);
            let to = if (slot.automatic || slot.erased) && !rows[y] && !columns[x] {
                // The line is not finished, so nothing about its automatic crosses applies.
                Slot {
                    sign: slot.sign,
                    ..Slot::default()
                }
            } else if self.auto_cross
                && slot.cell == Cell::Empty
                && !slot.erased
                && (rows[y] && row_touched[y] || columns[x] && column_touched[x])
            {
                Slot {
                    cell: Cell::Crossed,
                    sign: slot.sign,
                    automatic: true,
                    erased: false,
                }
            } else {
                continue;
            };
            changes.push(Change {
                index,
                from: *slot,
                to,
            });
            *slot = to;
        }
        self.undo.push(changes);
        self.redo.clear();
        self.keep_if_complete();
    }

    /// A solved page needs no more testing, so the tracing paper comes off.
    fn keep_if_complete(&mut self) {
        if self.is_tracing() && self.is_complete() {
            self.tracing = None;
        }
    }

    pub fn is_tracing(&self) -> bool {
        self.tracing.is_some()
    }

    /// Whether this cell was changed on the tracing paper.
    pub fn is_traced(&self, x: usize, y: usize) -> bool {
        let index = self.index(x, y);
        self.tracing.as_ref().is_some_and(|tracing| {
            let (old, new) = (tracing.slots[index], self.slots[index]);
            (old.cell, old.shown_sign()) != (new.cell, new.shown_sign())
        })
    }

    /// Lays tracing paper on the page. Marks work as usual until it is kept or discarded.
    pub fn start_tracing(&mut self) {
        self.end_stroke();
        if self.tracing.is_none() {
            self.redo.clear();
            self.tracing = Some(Tracing {
                slots: self.slots.clone(),
                undo_steps: self.undo.len(),
            });
        }
    }

    /// Copies the traced marks onto the page. They can still be undone one by one.
    pub fn keep_tracing(&mut self) {
        self.end_stroke();
        self.tracing = None;
    }

    /// Takes the tracing paper away with everything on it. Redo brings the marks back, in case
    /// it was a slip.
    pub fn discard_tracing(&mut self) {
        self.end_stroke();
        let Some(tracing) = self.tracing.take() else {
            return;
        };
        let changes: Vec<Change> = tracing
            .slots
            .iter()
            .zip(&self.slots)
            .enumerate()
            .filter(|(_, (from, to))| from != to)
            .map(|(index, (&from, &to))| Change { index, from, to })
            .collect();
        self.slots = tracing.slots;
        self.undo.truncate(tracing.undo_steps);
        self.redo.clear();
        if !changes.is_empty() {
            self.redo.push(changes);
        }
    }

    /// The marks that follow from the clue alone, for lines with only one arrangement.
    fn obvious_marks(&self) -> Vec<(usize, Cell)> {
        let (width, height) = (self.puzzle.width(), self.puzzle.height());
        let rows = self
            .puzzle
            .row_clues
            .iter()
            .enumerate()
            .filter_map(|(y, clue)| {
                let line = obvious_line(width, clue)?;
                Some(
                    line.into_iter()
                        .enumerate()
                        .map(|(x, c)| (self.index(x, y), c))
                        .collect::<Vec<_>>(),
                )
            });
        let columns = self
            .puzzle
            .column_clues
            .iter()
            .enumerate()
            .filter_map(|(x, clue)| {
                let line = obvious_line(height, clue)?;
                Some(
                    line.into_iter()
                        .enumerate()
                        .map(|(y, c)| (self.index(x, y), c))
                        .collect::<Vec<_>>(),
                )
            });
        let mut marks: Vec<(usize, Cell)> = rows.chain(columns).flatten().collect();
        marks.retain(|&(index, _)| self.slots[index].cell == Cell::Empty);
        marks
    }

    pub fn has_obvious_lines(&self) -> bool {
        !self.obvious_marks().is_empty()
    }

    /// Fills every line that has only one arrangement, as one undo step. Marks the player has
    /// already made are kept.
    pub fn fill_obvious_lines(&mut self) {
        self.end_stroke();
        let mut changes = Vec::new();
        for (index, cell) in self.obvious_marks() {
            let to = Slot {
                cell,
                ..Slot::default()
            };
            changes.push(Change {
                index,
                from: self.slots[index],
                to,
            });
            self.slots[index] = to;
        }
        if !changes.is_empty() {
            self.record(changes);
        }
    }

    /// The same for a new page. The game does this, so it is not a move of the player.
    pub fn start_with_obvious_lines(&mut self) {
        let moves = self.moves;
        self.fill_obvious_lines();
        self.moves = moves;
    }

    pub fn can_undo(&self) -> bool {
        let kept = self.tracing.as_ref().map_or(0, |t| t.undo_steps);
        self.undo.len() > kept
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Returns whether there was anything to undo. On tracing paper, only traced marks are undone.
    pub fn undo(&mut self) -> bool {
        self.end_stroke();
        if !self.can_undo() {
            return false;
        }
        let Some(changes) = self.undo.pop() else {
            return false;
        };
        // Backwards, because one step can change a cell twice.
        for change in changes.iter().rev() {
            self.slots[change.index] = change.from;
        }
        self.redo.push(changes);
        true
    }

    /// Returns whether there was anything to redo.
    pub fn redo(&mut self) -> bool {
        self.end_stroke();
        let Some(changes) = self.redo.pop() else {
            return false;
        };
        for change in &changes {
            self.slots[change.index] = change.to;
        }
        self.undo.push(changes);
        self.keep_if_complete();
        true
    }

    /// The step the lesson is waiting for, if this page has one.
    pub fn step(&self) -> Option<&Step> {
        self.puzzle.steps.get(self.step)
    }

    /// Moves the lesson past every step that is done. Returns whether it moved.
    pub fn advance_lesson(&mut self, seen: Seen) -> bool {
        let before = self.step;
        while self
            .step()
            .is_some_and(|step| self.reached(&step.goal, seen))
        {
            self.step += 1;
        }
        self.step != before
    }

    fn reached(&self, goal: &Goal, seen: Seen) -> bool {
        if self.is_drawing() {
            return false;
        }
        match goal {
            Goal::Mark { cells, want, .. } => {
                let mut found = cells.iter().map(|&(x, y)| self.cell(x, y));
                match want {
                    Want::Filled(colours) => {
                        found.eq(colours.iter().map(|&colour| Cell::Filled(colour)))
                    }
                    Want::Crossed => found.all(|cell| cell == Cell::Crossed),
                    Want::NotFilled => found.all(|cell| !matches!(cell, Cell::Filled(_))),
                }
            }
            Goal::Pencil(colour) => seen.pencil == *colour,
            Goal::Zoom => seen.zoomed,
            Goal::LookAround => seen.looked_around,
            Goal::Trace => self.is_tracing(),
            Goal::Sign => self.has_signs(),
            Goal::Finish => false,
        }
    }
}

fn place_finds(puzzle: &Puzzle, slots: &mut [Slot]) {
    for &(x, y, colour) in &puzzle.finds {
        slots[y * puzzle.width() + x] = Slot {
            cell: Cell::Filled(colour),
            ..Slot::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        Board::new(Puzzle::parse("name: T\n\n###\n.#.\n.#.\n").unwrap())
    }

    fn tap(board: &mut Board, x: usize, y: usize, mark: Mark) {
        board.begin_stroke(x, y, mark);
        board.end_stroke();
    }

    #[test]
    fn tapping_twice_erases() {
        let mut board = board();
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert_eq!(board.cell(0, 0), Cell::Empty);
        tap(&mut board, 0, 0, Mark::Cross);
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
    }

    #[test]
    fn another_colour_replaces_the_first() {
        let mut board = board();
        tap(&mut board, 0, 0, Mark::Fill(0));
        tap(&mut board, 0, 0, Mark::Fill(1));
        assert_eq!(board.cell(0, 0), Cell::Filled(1));
        board.undo();
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
    }

    #[test]
    fn a_fast_drag_leaves_no_gaps_and_stays_in_its_line() {
        let mut board = board();
        board.begin_stroke(0, 0, Mark::Fill(0));
        assert!(board.extend_stroke(2, 1));
        assert!(!board.extend_stroke(2, 2));
        board.end_stroke();
        assert_eq!(board.row(0), [Cell::Filled(0); 3]);
        assert_eq!(board.row(1), [Cell::Empty; 3]);
    }

    #[test]
    fn a_drag_counts_the_whole_block() {
        let mut board = Board::new(Puzzle::parse("name: T\n\n######\n").unwrap());
        tap(&mut board, 0, 0, Mark::Fill(0));
        tap(&mut board, 1, 0, Mark::Fill(0));
        tap(&mut board, 5, 0, Mark::Cross);
        board.begin_stroke(2, 0, Mark::Fill(0));
        assert_eq!(board.drag_count(), None, "a tap needs no count");
        board.extend_stroke(3, 0);
        assert_eq!(board.drag_count(), Some(((3, 0), 4)));
        board.extend_stroke(5, 0);
        assert_eq!(board.drag_count(), Some(((5, 0), 5)));
        board.end_stroke();
        assert_eq!(board.drag_count(), None);

        // Erasing counts only the cells that were erased.
        board.begin_stroke(4, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        assert_eq!(board.drag_count(), Some(((2, 0), 3)));
    }

    #[test]
    fn discarded_tracing_leaves_the_page_as_it_was() {
        let mut board = board();
        board.auto_cross = true;
        tap(&mut board, 0, 0, Mark::Fill(0));
        let before = board.slots.clone();
        board.start_tracing();
        assert!(!board.undo(), "marks under the paper are safe");
        tap(&mut board, 1, 1, Mark::Fill(0));
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert!(board.is_traced(1, 1) && board.is_traced(0, 0) && !board.is_traced(2, 2));
        board.discard_tracing();
        assert!(!board.is_tracing());
        assert_eq!(board.slots, before);

        // A discard by mistake can be taken back, and older marks can still be undone.
        assert!(board.redo());
        assert_eq!(board.cell(1, 1), Cell::Filled(0));
        assert!(board.undo() && board.undo());
        assert_eq!(board.row(0), [Cell::Empty; 3]);
    }

    #[test]
    fn signs_are_notes_that_the_rules_never_see() {
        let text = "name: T\n\n##..\n#.##\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        board.auto_cross = true;
        // Two rows of four signs would break every clue if they counted.
        for y in 0..2 {
            board.begin_stroke(0, y, Mark::Sign(1));
            board.extend_stroke(3, y);
            assert_eq!(board.drag_count(), Some(((3, y), 4)));
            board.end_stroke();
        }
        assert_eq!(board.sign(2, 0), Some(1));
        assert!((0..2).all(|y| board.row_possible(y) && board.row(y) == [Cell::Empty; 4]));
        assert!((0..4).all(|x| board.column_possible(x)));
        assert_eq!(board.moves(), 0, "thinking is free");

        // Marks cover signs, and signs leave marks alone.
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert_eq!((board.sign(0, 0), board.moves()), (None, 1));
        board.begin_stroke(0, 0, Mark::Sign(0));
        board.extend_stroke(3, 0);
        board.end_stroke();
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
        assert_eq!(board.sign(1, 0), Some(1), "only free tiles take a new sign");

        // Finishing the row crosses out its signs, and undo brings them back.
        tap(&mut board, 1, 0, Mark::Fill(0));
        assert_eq!((board.cell(2, 0), board.sign(2, 0)), (Cell::Crossed, None));
        tap(&mut board, 1, 0, Mark::Fill(0));
        assert_eq!((board.cell(2, 0), board.sign(2, 0)), (Cell::Empty, Some(1)));
        board.undo();
        board.undo();
        assert_eq!(board.sign(1, 0), Some(1));

        // The same sign again erases it, another one replaces it.
        tap(&mut board, 3, 1, Mark::Sign(1));
        tap(&mut board, 2, 1, Mark::Sign(3));
        assert_eq!((board.sign(3, 1), board.sign(2, 1)), (None, Some(3)));
        board.clear_signs();
        assert!(!board.has_signs());
        board.undo();
        assert_eq!(board.sign(2, 1), Some(3));

        // They do not stand in the way of a solution.
        for (x, y) in [(1, 0), (0, 1), (2, 1), (3, 1)] {
            tap(&mut board, x, y, Mark::Fill(0));
        }
        assert!(board.is_complete());
    }

    #[test]
    fn signs_and_moves_are_saved_also_under_tracing_paper() {
        let mut board = board();
        assert!(!board.is_started());
        tap(&mut board, 0, 1, Mark::Sign(2));
        assert!(board.is_started());
        tap(&mut board, 1, 1, Mark::Fill(0));
        board.start_tracing();
        tap(&mut board, 2, 1, Mark::Sign(3));
        assert!(board.is_traced(2, 1) && !board.is_traced(0, 1));
        let saved = board.save();
        assert_eq!(saved.signs, ["...", "3.4", "..."]);
        assert_eq!(saved.signs_under_tracing, ["...", "3..", "..."]);
        let mut again = Board::restore(board.puzzle().clone(), &saved).unwrap();
        assert_eq!(again.save(), saved);
        assert_eq!(again.moves(), 1);
        again.discard_tracing();
        assert_eq!((again.sign(0, 1), again.sign(2, 1)), (Some(2), None));

        for bad in ["x..", ".."] {
            let mut saved = saved.clone();
            saved.signs[0] = bad.into();
            assert!(Board::restore(board.puzzle().clone(), &saved).is_none());
        }
    }

    #[test]
    fn a_drag_is_one_move_and_undo_takes_none_back() {
        let mut board = board();
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        board.end_stroke();
        tap(&mut board, 0, 1, Mark::Cross);
        assert_eq!(board.moves(), 2);
        board.undo();
        assert_eq!(board.moves(), 2);
    }

    #[test]
    fn finds_are_there_from_the_start_and_cannot_be_changed() {
        let text = "name: T\nfind: row 1 cells 1\n\n###\n.#.\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
        tap(&mut board, 0, 0, Mark::Fill(0));
        tap(&mut board, 0, 0, Mark::Cross);
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
        assert!(
            !board.undo(),
            "nothing happened, so there is nothing to undo"
        );

        // A drag can start on a find, and counts it.
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        assert_eq!(board.drag_count(), Some(((2, 0), 3)));
        board.end_stroke();
        assert_eq!(board.row(0), [Cell::Filled(0); 3]);
        board.undo();
        assert_eq!(board.row(0), [Cell::Filled(0), Cell::Empty, Cell::Empty]);

        // A save that lost the find gets it back.
        let mut saved = board.save();
        saved.marks[0] = "...".into();
        let restored = Board::restore(board.puzzle().clone(), &saved).unwrap();
        assert_eq!(restored.cell(0, 0), Cell::Filled(0));
    }

    #[test]
    fn a_symmetrical_row_is_only_done_when_both_sides_match() {
        let text = "name: T\nsymmetry: left-right\n\n.#.\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert!(!board.row_possible(0) && !board.is_complete());
        board.undo();
        tap(&mut board, 1, 0, Mark::Fill(0));
        assert!(board.row_possible(0) && board.is_complete());
    }

    /// Tries every way to mark some symmetrical rows, so that no state is left unexplained.
    #[test]
    fn symmetrical_rows_always_agree_with_their_clue() {
        for picture in [
            "..a..", "a...a", "ab.ba", "aabaa", ".aa.", "a..a", "....", "a",
        ] {
            let mut colours = "colour: a red ff0000\n".to_string();
            if picture.contains('b') {
                colours += "colour: b blue 0000ff\n";
            }
            // A second row, which stays empty, makes sure that the first colour is used.
            let (width, below) = (picture.len(), "a".repeat(picture.len()));
            let text = format!("name: T\nsymmetry: left-right\n{colours}\n{picture}\n{below}\n");
            let puzzle = Puzzle::parse(&text).unwrap();
            let letters = &['.', 'x', '1', '2'][..2 + puzzle.colours.len()];
            for n in 0..letters.len().pow(width as u32) {
                let marks: String = (0..width as u32)
                    .map(|i| letters[n / letters.len().pow(i) % letters.len()])
                    .collect();
                let saved = SavedBoard {
                    marks: vec![marks.clone(), ".".repeat(width)],
                    ..SavedBoard::default()
                };
                let board = Board::restore(puzzle.clone(), &saved).unwrap();
                let context = format!("{marks} for {picture}");
                let clue_met = line_satisfied(&board.row(0), &board.puzzle.row_clues[0]);
                assert!(
                    !clue_met || board.row_met(0) != !board.row_possible(0),
                    "{context}"
                );
                let finished = board.row_finished(0);
                assert!(
                    board.row_possible(0) || !finished.contains(&true),
                    "{context}"
                );
                assert!(!board.row_met(0) || !finished.contains(&false), "{context}");
            }
        }
    }

    #[test]
    fn a_drag_from_a_find_of_another_colour_counts_the_new_block() {
        let text =
            "name: T\ncolour: a one 000000\ncolour: b two ffffff\nfind: row 1 cells 1\n\nabbb\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        tap(&mut board, 3, 0, Mark::Fill(1));
        board.begin_stroke(0, 0, Mark::Fill(1));
        board.extend_stroke(2, 0);
        assert_eq!(board.drag_count(), Some(((2, 0), 3)));
        board.end_stroke();
        assert_eq!(board.cell(0, 0), Cell::Filled(0));
        assert!(board.is_complete());
    }

    #[test]
    fn a_saved_board_continues_where_it_was() {
        let mut board = board();
        board.auto_cross = true;
        tap(&mut board, 0, 0, Mark::Fill(0));
        tap(&mut board, 2, 2, Mark::Cross);
        board.start_tracing();
        tap(&mut board, 1, 1, Mark::Fill(0));
        let saved = board.save();
        assert_eq!(saved.marks, ["1..", "+1+", "+.x"]);

        let mut restored = Board::restore(board.puzzle().clone(), &saved).unwrap();
        assert_eq!(restored.save(), saved);
        assert_eq!(restored.slots, board.slots);
        assert!(restored.is_traced(1, 1) && !restored.undo());
        restored.discard_tracing();
        board.discard_tracing();
        assert_eq!(restored.slots, board.slots);
    }

    #[test]
    fn marks_that_do_not_fit_are_refused() {
        let puzzle = board().puzzle().clone();
        for marks in [
            vec!["..."; 2],
            vec!["...."; 3],
            vec!["2.."; 3],
            vec!["?.."; 3],
        ] {
            let marks = marks.into_iter().map(String::from).collect();
            let saved = SavedBoard {
                marks,
                ..Default::default()
            };
            assert!(
                Board::restore(puzzle.clone(), &saved).is_none(),
                "{saved:?}"
            );
        }
    }

    #[test]
    fn kept_tracing_becomes_ordinary_marks() {
        let mut board = board();
        board.start_tracing();
        tap(&mut board, 0, 0, Mark::Fill(0));
        tap(&mut board, 1, 0, Mark::Fill(0));
        board.keep_tracing();
        assert!(!board.is_traced(0, 0));
        assert!(board.undo());
        assert_eq!(board.row(0), [Cell::Filled(0), Cell::Empty, Cell::Empty]);
    }

    #[test]
    fn solving_on_tracing_paper_keeps_it() {
        let mut board = board();
        board.start_tracing();
        board.fill_obvious_lines();
        assert!(board.is_complete() && !board.is_tracing());
    }

    #[test]
    fn dragging_does_not_overwrite_other_marks() {
        let mut board = board();
        tap(&mut board, 1, 0, Mark::Cross);
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        assert_eq!(
            board.row(0),
            [Cell::Filled(0), Cell::Crossed, Cell::Filled(0)]
        );
    }

    #[test]
    fn a_drag_is_one_undo_step() {
        let mut board = board();
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        board.end_stroke();
        assert!(board.undo());
        assert_eq!(board.row(0), [Cell::Empty; 3]);
        assert!(!board.undo());
        assert!(board.redo());
        assert_eq!(board.row(0), [Cell::Filled(0); 3]);
        assert!(!board.redo());
    }

    #[test]
    fn a_new_stroke_clears_redo() {
        let mut board = board();
        tap(&mut board, 0, 0, Mark::Fill(0));
        board.undo();
        tap(&mut board, 1, 1, Mark::Fill(0));
        assert!(!board.redo());
    }

    #[test]
    fn impossible_moves_are_flagged_but_allowed() {
        let mut board = board();
        tap(&mut board, 0, 1, Mark::Fill(0));
        // Wrong, but each line on its own still works.
        assert!(board.row_possible(1) && board.column_possible(0));
        tap(&mut board, 2, 1, Mark::Fill(0));
        assert_eq!(board.cell(2, 1), Cell::Filled(0));
        assert!(!board.row_possible(1));
        assert!(board.column_possible(2));
    }

    #[test]
    fn completes_when_every_clue_is_met() {
        let mut board = board();
        for (x, y) in [(0, 0), (1, 0), (2, 0), (1, 1)] {
            tap(&mut board, x, y, Mark::Fill(0));
        }
        assert!(!board.is_complete());
        tap(&mut board, 0, 2, Mark::Cross);
        tap(&mut board, 1, 2, Mark::Fill(0));
        assert!(board.is_complete());
        board.undo();
        assert!(!board.is_complete());
    }

    #[test]
    fn a_colour_puzzle_needs_the_right_colours() {
        let text = "name: T\ncolour: a one 000000\ncolour: b two ffffff\n\nab\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(1, 0);
        board.end_stroke();
        assert!(!board.is_complete() && !board.row_possible(0));
        tap(&mut board, 1, 0, Mark::Fill(1));
        assert!(board.is_complete());
    }

    #[test]
    fn auto_cross_follows_the_line_and_undoes_with_the_stroke() {
        let mut board = board();
        board.auto_cross = true;
        tap(&mut board, 1, 1, Mark::Fill(0));
        assert_eq!(
            board.row(1),
            [Cell::Crossed, Cell::Filled(0), Cell::Crossed]
        );
        board.undo();
        assert_eq!(board.row(1), [Cell::Empty; 3]);
        board.redo();

        // Erasing the mark takes the automatic crosses away, but not the player's own.
        tap(&mut board, 0, 2, Mark::Cross);
        tap(&mut board, 1, 1, Mark::Fill(0));
        assert_eq!(board.row(1), [Cell::Empty; 3]);
        assert_eq!(board.cell(0, 2), Cell::Crossed);
    }

    #[test]
    fn obvious_lines_fill_in_one_step_and_keep_marks() {
        let mut board = board();
        tap(&mut board, 0, 0, Mark::Cross);
        assert!(board.has_obvious_lines());
        board.fill_obvious_lines();
        assert_eq!(
            board.row(0),
            [Cell::Crossed, Cell::Filled(0), Cell::Filled(0)]
        );
        assert_eq!(board.column(1), [Cell::Filled(0); 3]);
        assert!(!board.has_obvious_lines());
        board.undo();
        assert_eq!(board.column(1), [Cell::Empty; 3]);
    }

    #[test]
    fn a_keyboard_drag_can_stay_on_its_line() {
        let mut board = board();
        board.begin_stroke(0, 0, Mark::Fill(0));
        assert_eq!(board.along_stroke((0, 1)), (0, 1));
        board.extend_stroke(1, 0);
        assert_eq!(board.along_stroke((1, 1)), (1, 0));
    }

    #[test]
    fn a_lesson_waits_for_each_move() {
        let text = "name: T\nstep: fill row 1 | A.\nstep: fill row 2 cells 1 | Mistake.\n\
                    step: clear row 2 cells 1 | Undo.\nstep: finish | Go.\n\n###\n.#.\n";
        let mut board = Board::new(Puzzle::parse(text).unwrap());
        let seen = Seen::default();
        let text = |board: &Board| board.step().unwrap().text.clone();
        assert!(!board.advance_lesson(seen));
        board.begin_stroke(0, 0, Mark::Fill(0));
        board.extend_stroke(2, 0);
        assert!(
            !board.advance_lesson(seen),
            "wait until the pencil is lifted"
        );
        board.end_stroke();
        assert!(board.advance_lesson(seen));
        assert_eq!(text(&board), "Mistake.");
        tap(&mut board, 0, 1, Mark::Fill(0));
        board.advance_lesson(seen);
        assert_eq!(text(&board), "Undo.");
        board.undo();
        board.advance_lesson(seen);
        assert_eq!(text(&board), "Go.");
    }

    #[test]
    fn an_automatic_cross_can_be_erased_for_good() {
        let mut board = board();
        board.auto_cross = true;
        tap(&mut board, 1, 1, Mark::Fill(0));
        tap(&mut board, 0, 1, Mark::Cross);
        assert_eq!(board.cell(0, 1), Cell::Empty);
        // Finishing the column that crosses the row does not bring it back, nor does a new start.
        tap(&mut board, 0, 0, Mark::Fill(0));
        assert_eq!(board.save().marks, ["1..", "-1+", "+.."]);
        let mut again = Board::restore(board.puzzle().clone(), &board.save()).unwrap();
        assert_eq!(again.slots, board.slots);
        again.auto_cross = true;
        tap(&mut again, 0, 2, Mark::Cross);
        assert_eq!(again.cell(0, 1), Cell::Empty);

        assert!(board.undo() && board.undo());
        assert_eq!(board.cell(0, 1), Cell::Crossed);

        // A cross erased from an unfinished line is still drawn when the line is finished.
        let mut board = self::board();
        board.auto_cross = true;
        tap(&mut board, 0, 1, Mark::Cross);
        tap(&mut board, 0, 1, Mark::Cross);
        tap(&mut board, 1, 1, Mark::Fill(0));
        assert_eq!(board.cell(0, 1), Cell::Crossed);
    }
}
