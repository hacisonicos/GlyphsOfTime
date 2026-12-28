//! The puzzle book: its pages, which one is open, and how the player likes to use it.

use bevy::prelude::*;
use glyphs_core::{Board, Colour, Goal, Puzzle, SavedBoard, Seen, Step};

/// The era starts with small lessons in black and white, then adds colour, then size.
/// Saved games find pages by the names on the left, so those must never change.
const PAGES: [(&str, &str); 8] = [
    (
        "ice-age-caves/spear-point",
        include_str!("../../../content/eras/ice-age-caves/01-spear-point.txt"),
    ),
    (
        "ice-age-caves/bone",
        include_str!("../../../content/eras/ice-age-caves/02-bone.txt"),
    ),
    (
        "ice-age-caves/fish",
        include_str!("../../../content/eras/ice-age-caves/03-fish.txt"),
    ),
    (
        "ice-age-caves/mammoth",
        include_str!("../../../content/eras/ice-age-caves/04-mammoth.txt"),
    ),
    (
        "ice-age-caves/campfire",
        include_str!("../../../content/eras/ice-age-caves/05-campfire.txt"),
    ),
    (
        "ice-age-caves/horse",
        include_str!("../../../content/eras/ice-age-caves/06-horse.txt"),
    ),
    (
        "ice-age-caves/hand",
        include_str!("../../../content/eras/ice-age-caves/07-hand.txt"),
    ),
    (
        "ice-age-caves/bison",
        include_str!("../../../content/eras/ice-age-caves/08-bison.txt"),
    ),
];

/// What to do about lines whose clue allows only one arrangement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObviousLines {
    Leave,
    /// Show a button that fills them.
    #[default]
    Offer,
    /// Fill them when a new page is opened.
    Fill,
}

impl ObviousLines {
    /// The name used in saved games.
    fn name(self) -> &'static str {
        match self {
            Self::Leave => "leave",
            Self::Offer => "offer",
            Self::Fill => "fill",
        }
    }
}

/// Change the number when old saves can no longer be read.
const SAVE_HEADER: &str = "glyphs-of-time save 1";

/// Which part of a large puzzle is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// 1 shows the whole puzzle. `None` picks a comfortable size.
    pub zoom: Option<f32>,
    /// The first column and row shown.
    pub first: (usize, usize),
}

struct PageState {
    id: String,
    board: Board,
    view: View,
    pencil: Colour,
    opened: bool,
}

/// Every page keeps its marks while the game is open.
#[derive(Resource)]
pub struct Book {
    pages: Vec<PageState>,
    open: usize,
    seen: Seen,
    auto_cross: bool,
    obvious_lines: ObviousLines,
    pub settings_open: bool,
    /// Whether the game is asking if this finished page should really be started again.
    asks_to_restart: bool,
    /// Whether the last attempt to save the game failed.
    pub save_failed: bool,
}

impl Book {
    /// Takes the pages in order, each with the name it is saved under.
    pub fn new(puzzles: Vec<(String, Puzzle)>) -> Self {
        assert!(!puzzles.is_empty(), "a book needs at least one page");
        let page = |(id, puzzle)| {
            let mut board = Board::new(puzzle);
            board.auto_cross = true;
            PageState {
                id,
                board,
                view: View::default(),
                pencil: 0,
                opened: false,
            }
        };
        let mut book = Self {
            pages: puzzles.into_iter().map(page).collect(),
            open: 0,
            seen: Seen::default(),
            auto_cross: true,
            obvious_lines: ObviousLines::default(),
            settings_open: false,
            asks_to_restart: false,
            save_failed: false,
        };
        book.open_page(0);
        book
    }

    pub fn ice_age_caves() -> Self {
        let parse = |(id, text): (&str, &str)| {
            let puzzle = Puzzle::parse(text).expect("the built-in puzzles are valid");
            (id.to_string(), puzzle)
        };
        Self::new(PAGES.into_iter().map(parse).collect())
    }

    /// The whole game as text: settings, then every page that has been opened.
    pub fn save(&self) -> String {
        let mut text = format!(
            "{SAVE_HEADER}\nopen {}\nauto-cross {}\nobvious-lines {}\n",
            self.pages[self.open].id,
            if self.auto_cross { "on" } else { "off" },
            self.obvious_lines.name(),
        );
        for page in self.pages.iter().filter(|page| page.opened) {
            let saved = page.board.save();
            text += &format!(
                "\npage {}\nstep {}\npencil {}\n",
                page.id,
                saved.step,
                page.pencil + 1
            );
            for row in saved.marks {
                text += &format!("marks {row}\n");
            }
            for row in saved.under_tracing {
                text += &format!("under {row}\n");
            }
        }
        text
    }

    /// Continues a saved game. If the text cannot be read, nothing changes. A page whose puzzle
    /// was changed or removed since then is skipped. Returns the names of the skipped pages.
    pub fn load(&mut self, text: &str) -> Result<Vec<String>, String> {
        let mut lines = text.lines();
        if lines.next() != Some(SAVE_HEADER) {
            return Err("it is not a save file of this version".into());
        }
        let (mut open, mut auto_cross, mut obvious_lines) = (None, None, None);
        let mut pages: Vec<(&str, SavedBoard, Colour)> = Vec::new();
        for line in lines.filter(|line| !line.is_empty()) {
            let bad = || format!("this line makes no sense: {line}");
            let (key, value) = line.split_once(' ').ok_or_else(bad)?;
            match (key, pages.last_mut()) {
                ("open", None) => open = Some(value),
                ("auto-cross", None) => {
                    auto_cross = Some(match value {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad()),
                    });
                }
                ("obvious-lines", None) => {
                    let all = [ObviousLines::Leave, ObviousLines::Offer, ObviousLines::Fill];
                    let found = all.into_iter().find(|choice| choice.name() == value);
                    obvious_lines = Some(found.ok_or_else(bad)?);
                }
                ("page", _) => pages.push((value, SavedBoard::default(), 0)),
                ("step", Some((_, page, _))) => page.step = value.parse().map_err(|_| bad())?,
                ("pencil", Some((_, _, pencil))) => {
                    let number = value.parse::<Colour>().ok();
                    *pencil = number.and_then(|n| n.checked_sub(1)).ok_or_else(bad)?;
                }
                ("marks", Some((_, page, _))) => page.marks.push(value.into()),
                ("under", Some((_, page, _))) => page.under_tracing.push(value.into()),
                _ => return Err(bad()),
            }
        }
        let (Some(open), Some(auto_cross), Some(obvious_lines)) = (open, auto_cross, obvious_lines)
        else {
            return Err("it is not complete".into());
        };

        self.auto_cross = auto_cross;
        self.obvious_lines = obvious_lines;
        let mut skipped = Vec::new();
        for (id, saved, pencil) in pages {
            if let Some(page) = self.pages.iter_mut().find(|page| page.id == id)
                && let Some(board) = Board::restore(page.board.puzzle().clone(), &saved)
            {
                page.board = board;
                if usize::from(pencil) < page.board.puzzle().colours.len() {
                    page.pencil = pencil;
                }
                page.opened = true;
            } else {
                skipped.push(id.into());
            }
        }
        for page in &mut self.pages {
            page.board.auto_cross = auto_cross;
        }
        let open = self.pages.iter().position(|page| page.id == open);
        self.open_page(open.unwrap_or(0));
        Ok(skipped)
    }

    pub fn board(&self) -> &Board {
        &self.pages[self.open].board
    }

    pub fn board_mut(&mut self) -> &mut Board {
        &mut self.pages[self.open].board
    }

    pub fn puzzle(&self) -> &Puzzle {
        self.board().puzzle()
    }

    pub fn view(&self) -> View {
        self.pages[self.open].view
    }

    pub fn set_zoom(&mut self, zoom: f32, first: (usize, usize)) {
        self.pages[self.open].view = View {
            zoom: Some(zoom),
            first,
        };
        self.seen.zoomed = true;
    }

    /// Shows another part of the page.
    pub fn look_from(&mut self, first: (usize, usize)) {
        self.pages[self.open].view.first = first;
        self.seen.looked_around = true;
    }

    /// A finished page stays as it is until the player starts it again.
    pub fn is_solved(&self) -> bool {
        !self.board().is_drawing() && self.board().is_complete()
    }

    pub fn ask_to_restart(&mut self, ask: bool) {
        self.asks_to_restart = ask;
    }

    pub fn asks_to_restart(&self) -> bool {
        self.asks_to_restart
    }

    pub fn start_again(&mut self) {
        let puzzle = self.puzzle().clone();
        *self.board_mut() = Board::new(puzzle);
        self.board_mut().auto_cross = self.auto_cross;
        self.pages[self.open].pencil = 0;
        self.pages[self.open].opened = false;
        self.open_page(self.open);
    }

    pub fn pencil(&self) -> Colour {
        self.pages[self.open].pencil
    }

    /// Ignores colours this page does not have.
    pub fn pick_pencil(&mut self, colour: Colour) {
        if usize::from(colour) < self.puzzle().colours.len() {
            self.pages[self.open].pencil = colour;
        }
    }

    /// The number of the open page, counting from 1.
    pub fn page_number(&self) -> usize {
        self.open + 1
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Pages can be turned at any time, so players who know the rules can skip the lessons.
    pub fn next_page(&mut self) {
        if self.page_number() < self.page_count() {
            self.open_page(self.open + 1);
        }
    }

    pub fn previous_page(&mut self) {
        if self.open > 0 {
            self.open_page(self.open - 1);
        }
    }

    fn open_page(&mut self, page: usize) {
        self.board_mut().end_stroke();
        self.open = page;
        self.seen = Seen::default();
        self.asks_to_restart = false;
        let first_time = !std::mem::replace(&mut self.pages[page].opened, true);
        if first_time && self.obvious_lines == ObviousLines::Fill && !self.is_guided() {
            self.board_mut().fill_obvious_lines();
        }
    }

    /// The lesson step to show, until the page is solved.
    pub fn step(&self) -> Option<&Step> {
        self.board().step().filter(|_| !self.is_solved())
    }

    /// Returns whether the lesson moved on.
    pub fn advance_lesson(&mut self) -> bool {
        let seen = Seen {
            pencil: self.pencil(),
            ..self.seen
        };
        self.board_mut().advance_lesson(seen)
    }

    /// Whether this page teaches how to fill lines, which the game should not do for the player.
    fn is_guided(&self) -> bool {
        self.puzzle()
            .steps
            .iter()
            .any(|step| matches!(step.goal, Goal::Mark { .. }))
    }

    pub fn offers_obvious_lines(&self) -> bool {
        self.obvious_lines == ObviousLines::Offer
            && !self.is_guided()
            && !self.is_solved()
            && !self.board().is_tracing()
            && self.board().has_obvious_lines()
    }

    /// Tracing paper waits until the first lessons are over, so beginners have less to take in.
    pub fn offers_tracing(&self) -> bool {
        !self.is_guided() && !self.is_solved() && !self.board().is_tracing()
    }

    pub fn auto_cross(&self) -> bool {
        self.auto_cross
    }

    pub fn toggle_auto_cross(&mut self) {
        self.auto_cross = !self.auto_cross;
        for page in &mut self.pages {
            page.board.auto_cross = self.auto_cross;
        }
    }

    pub fn obvious_lines(&self) -> ObviousLines {
        self.obvious_lines
    }

    pub fn change_obvious_lines(&mut self) {
        self.obvious_lines = match self.obvious_lines {
            ObviousLines::Leave => ObviousLines::Offer,
            ObviousLines::Offer => ObviousLines::Fill,
            ObviousLines::Fill => ObviousLines::Leave,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glyphs_core::{Cell, Mark, solve_by_lines};

    #[test]
    fn every_page_can_be_solved_without_guessing() {
        for page in Book::ice_age_caves().pages {
            let puzzle = page.board.puzzle();
            assert!(
                solve_by_lines(puzzle).is_some(),
                "{} is not fair",
                puzzle.name
            );
        }
    }

    #[test]
    fn black_and_white_comes_before_colour_and_small_before_big() {
        let book = Book::ice_age_caves();
        let puzzles: Vec<&Puzzle> = book.pages.iter().map(|page| page.board.puzzle()).collect();
        assert!(puzzles[..4].iter().all(|puzzle| puzzle.colours.len() == 1));
        assert!(puzzles[4].colours.len() > 1);
        let areas: Vec<usize> = puzzles[5..]
            .iter()
            .map(|p| p.width() * p.height())
            .collect();
        assert!(areas.is_sorted());
    }

    #[test]
    fn a_saved_book_opens_where_it_was() {
        let mut book = Book::ice_age_caves();
        book.toggle_auto_cross();
        book.change_obvious_lines();
        (0..6).for_each(|_| book.next_page());
        book.board_mut().start_tracing();
        book.board_mut().begin_stroke(3, 7, Mark::Fill(0));
        book.board_mut().extend_stroke(13, 7);
        book.board_mut().end_stroke();
        book.advance_lesson();
        let text = book.save();

        let mut again = Book::ice_age_caves();
        again.load(&text).unwrap();
        assert_eq!(again.save(), text);
        assert_eq!(again.page_number(), 7);
        assert!(!again.auto_cross() && !again.board().auto_cross);
        assert_eq!(again.obvious_lines(), ObviousLines::Fill);
        assert!(again.board().is_tracing());
        assert_eq!(again.step(), book.step());
    }

    #[test]
    fn a_damaged_save_changes_nothing() {
        let mut book = Book::ice_age_caves();
        let text = book.save();
        let fresh = text.clone();
        for bad in [
            "",
            "hello",
            SAVE_HEADER,
            &text.replace("save 1", "save 2"),
            &text.replace("offer", "maybe"),
            &text.replace("step 0", "step ?"),
            &text.replace("page ", "pag"),
        ] {
            assert!(book.load(bad).is_err(), "{bad}");
            assert_eq!(book.save(), fresh);
        }
        // A page that no longer fits its puzzle is skipped without losing the rest.
        let changed = text.replace("marks .....\n", "marks ......\n");
        assert!(changed != text && book.load(&changed).is_ok());
        assert_eq!(book.save(), fresh);
    }

    #[test]
    fn turning_pages_stops_at_the_covers_and_keeps_each_pencil() {
        let mut book = Book::ice_age_caves();
        book.previous_page();
        assert_eq!(book.page_number(), 1);
        book.pick_pencil(1);
        assert_eq!(book.pencil(), 0, "a black-and-white page has one pencil");
        (0..20).for_each(|_| book.next_page());
        assert_eq!(book.page_number(), book.page_count());
        book.pick_pencil(2);
        assert_eq!(book.pencil(), 2);
        book.previous_page();
        assert_eq!(book.pencil(), 0);
        book.next_page();
        assert_eq!(book.pencil(), 2);

        // The pencil is saved too. Saves from before that start with the first one.
        let text = book.save();
        let mut again = Book::ice_age_caves();
        again.load(&text).unwrap();
        assert_eq!(again.pencil(), 2);
        let mut again = Book::ice_age_caves();
        let old: String = text
            .lines()
            .filter(|line| !line.starts_with("pencil"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert!(again.load(&old).unwrap().is_empty());
        assert_eq!(again.pencil(), 0);
    }

    #[test]
    fn obvious_lines_are_never_filled_during_a_lesson() {
        let mut book = Book::ice_age_caves();
        assert!(!book.offers_obvious_lines());
        book.change_obvious_lines();
        assert_eq!(book.obvious_lines(), ObviousLines::Fill);
        book.next_page();
        assert_eq!(book.board().cell(0, 1), Cell::Empty);
        book.next_page();
        book.next_page();
        assert_eq!(book.puzzle().name, "Mammoth");
        assert_eq!(book.board().cell(0, 3), Cell::Filled(0));
        assert!(!book.is_solved());
    }
}
