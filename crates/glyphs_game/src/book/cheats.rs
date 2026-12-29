//! Shortcuts for testing the game without playing it. Release builds do not contain this file.

use bevy::{input::keyboard::KeyboardInput, prelude::*};
use glyphs_core::{Cell, Mark, solve_by_lines};

use super::{Board, Book, View};
use crate::{Pointer, eras::ERAS, input::Hand};

pub const HELP: &str = "Ctrl+Shift+1 solve, 2 nearly solve, 3 open all eras, 4 clear";

/// Control and Shift with a number, because some keyboards need Shift to type digits or `+`. On the tree, solving and clearing apply to the whole chosen era.
pub fn cheat(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
    hand: Res<Hand>,
    mut book: ResMut<Book>,
    mut pointer: ResMut<Pointer>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let control = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if !shift || !control || *hand != Hand::Free || book.settings_open {
        return;
    }
    let cheats = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ];
    // Taking the key press keeps it from also choosing a pencil.
    let Some(key) = cheats.into_iter().find(|key| keys.clear_just_pressed(*key)) else {
        return;
    };
    // The same goes for what the key types, such as a `+` that would zoom.
    typed.clear();
    let pages: Vec<usize> = if book.tree_open {
        let chosen = book.chosen;
        (0..book.pages.len())
            .filter(|&page| book.pages[page].era == chosen)
            .collect()
    } else {
        vec![book.open]
    };
    let open = book.open;
    match key {
        KeyCode::Digit1 => pages.into_iter().for_each(|page| book.solve(page, false)),
        KeyCode::Digit2 if !book.tree_open => book.solve(open, true),
        KeyCode::Digit3 => book.all_open = !book.all_open,
        KeyCode::Digit4 => {
            pages.into_iter().for_each(|page| book.clear(page));
            if !book.tree_open {
                book.open_page(open);
            }
            pointer.0 = None;
        }
        _ => {}
    }
}

impl Book {
    /// Marks the solution, or all of it but the last cell.
    fn solve(&mut self, page: usize, nearly: bool) {
        let state = &mut self.pages[page];
        let board = &mut state.board;
        if board.is_tracing() {
            board.discard_tracing();
        }
        let solution = solve_by_lines(board.puzzle()).expect("every page can be solved");
        let cells = |(y, row): (usize, Vec<Cell>)| {
            let cells = row.into_iter().enumerate();
            cells.map(move |(x, cell)| (x, y, cell))
        };
        let solution: Vec<_> = solution.into_iter().enumerate().flat_map(cells).collect();
        let last = solution
            .iter()
            .rposition(|&(x, y, cell)| matches!(cell, Cell::Filled(_)) && !board.is_find(x, y))
            .filter(|_| nearly);
        for (i, (x, y, wanted)) in solution.into_iter().enumerate() {
            let mark = match (board.cell(x, y), wanted) {
                // Drawing the same mark again erases it.
                (Cell::Filled(colour), _) if last == Some(i) => Mark::Fill(colour),
                (Cell::Crossed, _) if last == Some(i) => Mark::Cross,
                _ if last == Some(i) => continue,
                (now, Cell::Filled(colour)) if now != wanted => Mark::Fill(colour),
                (Cell::Filled(_), Cell::Crossed) => Mark::Cross,
                _ => continue,
            };
            board.begin_stroke(x, y, mark);
        }
        board.end_stroke();
        state.opened = true;
        self.asks_to_restart = false;
    }

    /// Makes a page as new, and forgets that it was ever solved and which eras it helped to open.
    fn clear(&mut self, page: usize) {
        let state = &mut self.pages[page];
        state.board = Board::new(state.board.puzzle().clone());
        state.board.auto_cross = self.auto_cross;
        state.view = View::default();
        state.pencil = 0;
        state.opened = false;
        state.solved_before = false;
        let era = state.era;
        self.opened_eras
            .retain(|&later| ERAS[later].parents().all(|parent| parent != era));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(Book::history())
            .init_resource::<Hand>()
            .init_resource::<Pointer>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_systems(Update, cheat);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::ShiftLeft);
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        assert!(!keys.just_pressed(key), "the key would also pick a pencil");
        keys.reset_all();
    }

    fn book(app: &mut App) -> Mut<'_, Book> {
        app.world_mut().resource_mut::<Book>()
    }

    #[test]
    fn an_era_can_be_solved_and_cleared_from_the_tree() {
        let mut app = app();
        press(&mut app, KeyCode::Digit1);
        assert_eq!(book(&mut app).solved_pages(0), [true; 8]);
        assert!(book(&mut app).tree_open() && book(&mut app).is_unlocked(1));
        // Clearing also closes an era that the saved game remembers as open.
        let saved = book(&mut app).save();
        book(&mut app).load(&saved).unwrap();
        press(&mut app, KeyCode::Digit4);
        assert_eq!(book(&mut app).solved_pages(0), [false; 8]);
        assert!(!book(&mut app).is_unlocked(1));

        press(&mut app, KeyCode::Digit3);
        book(&mut app).enter_era(1);
        assert_eq!(book(&mut app).era().name, "First farmers");
        press(&mut app, KeyCode::Digit3);
        assert!(!book(&mut app).is_unlocked(1));
    }

    #[test]
    fn every_page_can_be_solved_nearly_solved_and_cleared() {
        let mut app = app();
        for page in 0..book(&mut app).pages.len() {
            let mut open = book(&mut app);
            open.open_page(page);
            // Wrong marks and tracing paper must not get in the way.
            open.board_mut().start_tracing();
            open.board_mut().begin_stroke(0, 0, Mark::Fill(0));
            open.board_mut().keep_tracing();
            open.board_mut().start_tracing();

            press(&mut app, KeyCode::Digit2);
            assert!(!book(&mut app).is_solved(), "page {page}");
            press(&mut app, KeyCode::Digit1);
            assert!(book(&mut app).is_solved(), "page {page}");
            press(&mut app, KeyCode::Digit2);
            assert!(!book(&mut app).is_solved(), "page {page}");
            press(&mut app, KeyCode::Digit4);
            let blank = Board::new(book(&mut app).puzzle().clone()).save();
            assert_eq!(book(&mut app).board().save(), blank);
        }
    }

    #[test]
    fn a_nearly_solved_page_no_longer_asks_to_be_erased() {
        let mut app = app();
        book(&mut app).enter_era(0);
        press(&mut app, KeyCode::Digit1);
        book(&mut app).ask_to_restart(true);
        press(&mut app, KeyCode::Digit2);
        assert!(!book(&mut app).is_solved());
        assert!(!book(&mut app).asks_to_restart());
    }
}
