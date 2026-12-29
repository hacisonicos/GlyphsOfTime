//! The puzzle book: its pages, which one is open, and how the player likes to use it.

use bevy::prelude::*;
use glyphs_core::{Board, Colour, Goal, Puzzle, SavedBoard, Seen, Step};

use crate::eras::{ERAS, Era};

#[cfg(debug_assertions)]
pub(crate) mod cheats;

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
    /// The first column and row shown. `None` until the player looks around.
    pub first: Option<(usize, usize)>,
}

struct PageState {
    id: String,
    era: usize,
    board: Board,
    view: View,
    pencil: Colour,
    opened: bool,
    /// Solved at some time before the player started it again.
    solved_before: bool,
}

impl PageState {
    fn is_solved(&self) -> bool {
        self.solved_before || !self.board.is_drawing() && self.board.is_complete()
    }
}

/// A page as it was read from a saved game.
#[derive(Default)]
struct SavedPage<'a> {
    id: &'a str,
    board: SavedBoard,
    pencil: Colour,
    solved: bool,
}

/// Every page keeps its marks while the game is open.
#[derive(Resource)]
pub struct Book {
    pages: Vec<PageState>,
    open: usize,
    seen: Seen,
    /// Whether the history tree is shown instead of a page.
    tree_open: bool,
    /// The era that is chosen on the tree.
    chosen: usize,
    /// The eras that were open in the saved game. They stay open even if pages are added later,
    /// which raises the number that must be solved.
    opened_eras: Vec<usize>,
    /// Whether a development cheat has opened every era. Not saved.
    all_open: bool,
    auto_cross: bool,
    obvious_lines: ObviousLines,
    pub settings_open: bool,
    /// Whether the game is asking if this finished page should really be started again.
    asks_to_restart: bool,
    /// Whether the last attempt to save the game failed.
    pub save_failed: bool,
}

impl Book {
    /// A book of one era. Takes the pages in order, each with the name it is saved under.
    pub fn new(puzzles: Vec<(String, Puzzle)>) -> Self {
        let mut book = Self::closed(puzzles.into_iter().map(|(id, puzzle)| (0, id, puzzle)));
        book.enter_era(0);
        book
    }

    fn closed(puzzles: impl Iterator<Item = (usize, String, Puzzle)>) -> Self {
        let page = |(era, id, puzzle)| {
            let mut board = Board::new(puzzle);
            board.auto_cross = true;
            PageState {
                id,
                era,
                board,
                view: View::default(),
                pencil: 0,
                opened: false,
                solved_before: false,
            }
        };
        let book = Self {
            pages: puzzles.map(page).collect(),
            open: 0,
            seen: Seen::default(),
            tree_open: true,
            chosen: 0,
            opened_eras: Vec::new(),
            all_open: false,
            auto_cross: true,
            obvious_lines: ObviousLines::default(),
            settings_open: false,
            asks_to_restart: false,
            save_failed: false,
        };
        assert!(!book.pages.is_empty(), "a book needs at least one page");
        book
    }

    /// The whole game, with the tree open.
    pub fn history() -> Self {
        let pages = ERAS.iter().enumerate().flat_map(|(era, content)| {
            content.pages.iter().map(move |(id, text)| {
                let puzzle = Puzzle::parse(text).expect("the built-in puzzles are valid");
                (era, id.to_string(), puzzle)
            })
        });
        Self::closed(pages)
    }

    /// The whole game, opened at its first page.
    pub fn ice_age_caves() -> Self {
        let mut book = Self::history();
        book.enter_era(0);
        book
    }

    /// The whole game as text: settings, then every page that has been opened.
    pub fn save(&self) -> String {
        let mut text = format!(
            "{SAVE_HEADER}\nopen {}\nshow {}\nauto-cross {}\nobvious-lines {}\n",
            self.pages[self.open].id,
            if self.tree_open { "tree" } else { "page" },
            if self.auto_cross { "on" } else { "off" },
            self.obvious_lines.name(),
        );
        for (era, content) in ERAS.iter().enumerate() {
            if self.has_opened(era) {
                text += &format!("opened {}\n", content.id);
            }
        }
        for page in self.pages.iter().filter(|page| page.opened) {
            let saved = page.board.save();
            text += &format!(
                "\npage {}\nstep {}\npencil {}\n",
                page.id,
                saved.step,
                page.pencil + 1
            );
            if page.is_solved() {
                text += "solved yes\n";
            }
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
        // Saves from before the tree do not have this, and open at a page.
        let mut tree_open = false;
        let mut opened_eras = Vec::new();
        let mut pages: Vec<SavedPage> = Vec::new();
        for line in lines.filter(|line| !line.is_empty()) {
            let bad = || format!("this line makes no sense: {line}");
            let (key, value) = line.split_once(' ').ok_or_else(bad)?;
            match (key, pages.last_mut()) {
                ("open", None) => open = Some(value),
                ("show", None) => {
                    tree_open = match value {
                        "tree" => true,
                        "page" => false,
                        _ => return Err(bad()),
                    };
                }
                ("opened", None) => {
                    opened_eras.extend(ERAS.iter().position(|era| era.id == value));
                }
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
                ("page", _) => pages.push(SavedPage {
                    id: value,
                    ..default()
                }),
                ("step", Some(page)) => page.board.step = value.parse().map_err(|_| bad())?,
                ("pencil", Some(page)) => {
                    let number = value.parse::<Colour>().ok();
                    page.pencil = number.and_then(|n| n.checked_sub(1)).ok_or_else(bad)?;
                }
                ("solved", Some(page)) if value == "yes" => page.solved = true,
                ("marks", Some(page)) => page.board.marks.push(value.into()),
                ("under", Some(page)) => page.board.under_tracing.push(value.into()),
                _ => return Err(bad()),
            }
        }
        let (Some(open), Some(auto_cross), Some(obvious_lines)) = (open, auto_cross, obvious_lines)
        else {
            return Err("it is not complete".into());
        };

        self.auto_cross = auto_cross;
        self.obvious_lines = obvious_lines;
        self.opened_eras = opened_eras;
        let mut skipped = Vec::new();
        for SavedPage {
            id,
            board: saved,
            pencil,
            solved,
        } in pages
        {
            let mut page = self.pages.iter_mut().find(|page| page.id == id);
            if solved && let Some(page) = &mut page {
                // This counts even if the marks no longer fit, so that no era is locked again.
                page.solved_before = true;
                page.opened = true;
            }
            if let Some(page) = page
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
        let open = open.unwrap_or(0);
        if tree_open {
            self.open = open;
            self.show_tree();
        } else {
            self.open_page(open);
        }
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
            first: Some(first),
        };
        self.seen.zoomed = true;
    }

    /// Shows another part of the page.
    pub fn look_from(&mut self, first: (usize, usize)) {
        self.pages[self.open].view.first = Some(first);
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
        // What this page has opened on the tree stays open.
        self.pages[self.open].solved_before |= self.is_solved();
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

    pub fn tree_open(&self) -> bool {
        self.tree_open
    }

    /// Goes to the tree, with the era of the open page chosen.
    pub fn show_tree(&mut self) {
        self.board_mut().end_stroke();
        self.asks_to_restart = false;
        self.tree_open = true;
        self.chosen = self.pages[self.open].era;
    }

    /// Whether there is a page to return to from the tree.
    pub fn can_go_back(&self) -> bool {
        self.tree_open && self.pages[self.open].opened
    }

    pub fn leave_tree(&mut self) {
        if self.can_go_back() {
            self.open_page(self.open);
        }
    }

    pub fn chosen_era(&self) -> usize {
        self.chosen
    }

    pub fn choose_era(&mut self, era: usize) {
        self.chosen = era;
    }

    /// The era of the open page.
    pub fn era(&self) -> &'static Era {
        &ERAS[self.pages[self.open].era]
    }

    /// Whether each page of an era has been solved, in order.
    pub fn solved_pages(&self, era: usize) -> Vec<bool> {
        let pages = self.pages.iter().filter(|page| page.era == era);
        pages.map(PageState::is_solved).collect()
    }

    fn solved_count(&self, era: usize) -> usize {
        self.solved_pages(era)
            .into_iter()
            .filter(|solved| *solved)
            .count()
    }

    /// Whether enough has been solved to play this era. Nothing ever closes an era again.
    pub fn is_unlocked(&self, era: usize) -> bool {
        self.all_open || ERAS[era].after.is_empty() || self.has_opened(era)
    }

    /// Whether the player has opened this era by solving pages, now or in the saved game.
    fn has_opened(&self, era: usize) -> bool {
        self.opened_eras.contains(&era)
            || ERAS[era].parents().any(|parent| {
                let needed = ERAS[parent].needed();
                needed > 0 && self.solved_count(parent) >= needed
            })
    }

    /// Opens an era at the page the player was on, or else at the first unsolved page. Does
    /// nothing if the era is locked or has no pages yet.
    pub fn enter_era(&mut self, era: usize) {
        let mut pages = (0..self.pages.len()).filter(|&page| self.pages[page].era == era);
        let Some(first) = pages.clone().next().filter(|_| self.is_unlocked(era)) else {
            return;
        };
        let page = if self.pages[self.open].era == era {
            self.open
        } else {
            pages
                .find(|&page| !self.pages[page].is_solved())
                .unwrap_or(first)
        };
        self.open_page(page);
    }

    /// What to say about an era on the tree.
    pub fn about_era(&self, era: usize) -> String {
        let content = &ERAS[era];
        if content.pages.is_empty() {
            return format!("{} This era is still being made.", content.about);
        }
        if self.is_unlocked(era) {
            return content.about.into();
        }
        let ways: Vec<String> = content
            .parents()
            .map(|parent| {
                let (needed, done) = (ERAS[parent].needed(), self.solved_count(parent));
                format!("{needed} pages of {} ({done} so far)", ERAS[parent].name)
            })
            .collect();
        format!("Locked. Solve {} to open it.", ways.join(", or "))
    }

    /// The names of the eras this page's era has opened that the player has not visited yet.
    pub fn new_eras(&self) -> Vec<&'static str> {
        let here = self.pages[self.open].era;
        let is_new = |&(era, content): &(usize, &Era)| {
            content.parents().any(|parent| parent == here)
                && !content.pages.is_empty()
                && self.is_unlocked(era)
                && !self.pages.iter().any(|page| page.era == era && page.opened)
        };
        let eras = ERAS.iter().enumerate().filter(is_new);
        eras.map(|(_, content)| content.name).collect()
    }

    /// The pages of the open era.
    fn era_pages(&self) -> std::ops::Range<usize> {
        let era = self.pages[self.open].era;
        let start = self.pages.partition_point(|page| page.era < era);
        start..self.pages.partition_point(|page| page.era <= era)
    }

    /// The number of the open page in its era, counting from 1.
    pub fn page_number(&self) -> usize {
        self.open - self.era_pages().start + 1
    }

    /// The number of pages in the open era.
    pub fn page_count(&self) -> usize {
        self.era_pages().len()
    }

    /// Pages can be turned at any time, so players who know the rules can skip the lessons.
    pub fn next_page(&mut self) {
        if self.page_number() < self.page_count() {
            self.open_page(self.open + 1);
        }
    }

    pub fn previous_page(&mut self) {
        if self.page_number() > 1 {
            self.open_page(self.open - 1);
        }
    }

    #[cfg(test)]
    pub fn total_pages(&self) -> usize {
        self.pages.len()
    }

    /// Opens a page by its place in the whole book.
    pub(crate) fn open_page(&mut self, page: usize) {
        self.board_mut().end_stroke();
        self.open = page;
        self.tree_open = false;
        self.chosen = self.pages[page].era;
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
        let era = book.pages.iter().filter(|page| page.era == 0);
        let puzzles: Vec<&Puzzle> = era.map(|page| page.board.puzzle()).collect();
        assert!(puzzles[..4].iter().all(|puzzle| puzzle.colours.len() == 1));
        assert!(puzzles[4].colours.len() > 1);
        let areas: Vec<usize> = puzzles[5..]
            .iter()
            .map(|p| p.width() * p.height())
            .collect();
        assert!(areas.is_sorted());
    }

    /// Solves the open page.
    fn solve(book: &mut Book) {
        let answer = solve_by_lines(book.puzzle()).unwrap();
        for (y, row) in answer.iter().enumerate() {
            for (x, &cell) in row.iter().enumerate() {
                if let Cell::Filled(colour) = cell {
                    book.board_mut().begin_stroke(x, y, Mark::Fill(colour));
                }
            }
        }
        book.board_mut().end_stroke();
        assert!(book.is_solved());
    }

    #[test]
    fn solving_enough_pages_opens_the_next_era_for_good() {
        let mut book = Book::history();
        assert!(book.tree_open());
        assert!(book.is_unlocked(0) && !book.is_unlocked(1) && !book.is_unlocked(2));
        book.enter_era(1);
        assert!(book.tree_open(), "a locked era stays closed");
        assert!(
            book.about_era(1)
                .contains("5 pages of Ice Age caves (0 so far)")
        );

        book.enter_era(0);
        for page in 1..=5 {
            assert!(!book.is_unlocked(1), "page {page}");
            assert!(book.new_eras().is_empty());
            book.next_page();
            solve(&mut book);
        }
        assert!(book.is_unlocked(1));
        assert_eq!(book.new_eras(), ["First farmers"]);

        // Starting a page again does not lock anything, also not after a restart.
        book.start_again();
        assert!(!book.is_solved() && book.is_unlocked(1));
        let mut again = Book::history();
        again.load(&book.save()).unwrap();
        assert!(!again.is_solved() && again.is_unlocked(1));
        assert_eq!(again.save(), book.save());

        // Each era has its own pages and covers.
        book.enter_era(1);
        assert_eq!((book.page_number(), book.page_count()), (1, 4));
        book.previous_page();
        assert_eq!(book.era().name, "First farmers");
        assert!(book.new_eras().is_empty());
        (0..9).for_each(|_| book.next_page());
        assert_eq!(book.page_number(), 4);
        book.enter_era(2);
        assert_eq!(book.era().name, "First farmers", "that era is locked");
        // The first page of the caves was skipped above.
        book.enter_era(0);
        assert_eq!((book.era().name, book.page_number()), ("Ice Age caves", 1));
    }

    #[test]
    fn the_tree_is_remembered_and_old_saves_open_at_their_page() {
        let mut book = Book::ice_age_caves();
        book.next_page();
        solve(&mut book);
        book.show_tree();
        let text = book.save();
        let mut again = Book::history();
        again.load(&text).unwrap();
        assert!(again.tree_open());
        assert_eq!(again.save(), text);

        // Before the tree, saves did not say what was shown or which pages were solved.
        let old = text.replace("show tree\n", "").replace("solved yes\n", "");
        let mut again = Book::history();
        again.load(&old).unwrap();
        assert!(!again.tree_open());
        assert_eq!(again.page_number(), 2);
        assert!(again.solved_pages(0)[1]);
    }

    #[test]
    fn symmetry_is_needed_on_every_page_that_has_it() {
        let book = Book::history();
        let mut count = 0;
        for page in book.pages.iter() {
            let mut puzzle = page.board.puzzle().clone();
            if std::mem::take(&mut puzzle.mirrored) {
                count += 1;
                assert!(solve_by_lines(&puzzle).is_none(), "{}", puzzle.name);
            }
        }
        assert_eq!(count, 5);
    }

    #[test]
    fn finds_are_needed_on_every_page_that_has_them() {
        let book = Book::history();
        for page in book.pages.iter().filter(|page| page.era == 1) {
            let mut puzzle = page.board.puzzle().clone();
            puzzle.finds.clear();
            assert!(solve_by_lines(&puzzle).is_none(), "{}", puzzle.name);
        }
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
    fn a_solved_page_that_no_longer_fits_keeps_its_era_open() {
        let mut book = Book::history();
        book.enter_era(0);
        for _ in 0..5 {
            solve(&mut book);
            book.next_page();
        }
        assert!(book.is_unlocked(1));
        // The first puzzle was redrawn in another size after this game was saved.
        let changed = book.save().replacen("marks ", "marks .", 1);
        let mut again = Book::history();
        assert_eq!(again.load(&changed).unwrap(), ["ice-age-caves/spear-point"]);
        assert!(again.is_unlocked(1));
        // It stays open after the next save, and the page itself starts empty.
        let mut later = Book::history();
        assert!(later.load(&again.save()).unwrap().is_empty());
        assert!(later.is_unlocked(1));
        later.open_page(0);
        assert!(!later.is_solved());
    }

    #[test]
    fn an_era_stays_open_when_more_pages_are_needed_later() {
        let mut book = Book::history();
        book.enter_era(0);
        for _ in 0..5 {
            solve(&mut book);
            book.next_page();
        }
        let text = book.save();
        // Too few pages are solved now, as if the caves had grown since this game was saved.
        let last = text.rfind("solved yes").unwrap();
        let first_pages = &text[..text[..last].rfind("\npage ").unwrap()];
        let mut again = Book::history();
        again.load(first_pages).unwrap();
        assert_eq!(again.solved_count(0), 4);
        assert!(again.is_unlocked(1) && !again.is_unlocked(2));
        let mut later = Book::history();
        later.load(&again.save()).unwrap();
        assert!(later.is_unlocked(1));

        // Saves from before this was kept count the solved pages.
        let old = text.replace("opened first-farmers\n", "");
        assert_ne!(old, text);
        let mut again = Book::history();
        again.load(&old).unwrap();
        assert!(again.is_unlocked(1));
        assert_eq!(again.save(), text);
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
