//! The saved games to choose from on the main menu. `save.rs` keeps each one in its own file.

use std::time::Duration;

use super::{Book, Screen};
use crate::layout::Button;

pub const SLOTS: usize = 3;

/// What is known about a saved game without opening it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    #[default]
    Empty,
    Game(Summary),
    /// Its file cannot be used now. It may still hold progress, so nothing may replace it.
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The chapter the player was in.
    pub chapter: &'static str,
    pub solved: usize,
    pub pages: usize,
    /// How long the player has worked on all pages together.
    pub time: Duration,
}

/// Something the player asked for that needs more than the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Open(usize),
    Erase(usize),
    Quit,
}

impl Book {
    /// The whole game, at the main menu, with the game that was played last if there is one.
    pub(crate) fn at_menu(slots: [Slot; SLOTS], last: Option<(usize, Book)>) -> Self {
        let slot = last.as_ref().map(|(slot, _)| *slot);
        let mut book = last.map_or_else(Self::history, |(_, book)| book);
        book.slots = slots;
        book.slot = slot;
        book.resume = book.screen;
        book.screen = Screen::Menu;
        book.show_main_menu();
        book
    }

    /// Shows the doors before the main menu, unless nothing should move.
    pub(crate) fn show_title(&mut self) {
        if self.screen == Screen::Menu && self.turns_pages() {
            self.screen = Screen::Title;
        }
    }

    /// Goes on from the doors to the main menu.
    pub(crate) fn leave_title(&mut self) {
        if self.screen == Screen::Title {
            self.screen = Screen::Menu;
        }
    }

    /// Goes to the main menu. From there the game goes on at the page that was played last.
    pub fn show_menu(&mut self) {
        self.board_mut().end_stroke();
        self.show_panel(None);
        self.resume = if self.pages[self.open].opened {
            Screen::Page
        } else {
            Screen::Shelf
        };
        self.screen = Screen::Menu;
        self.show_main_menu();
    }

    pub(super) fn show_main_menu(&mut self) {
        self.shows_games = false;
        self.menu_choice = if self.can_resume() {
            Button::Continue
        } else {
            Button::NewGame
        };
    }

    /// Shows the saved games on the main menu.
    pub fn show_games(&mut self) {
        self.shows_games = true;
        self.menu_choice = Button::Slot(self.slot.unwrap_or(0));
    }

    pub fn shows_games(&self) -> bool {
        self.shows_games
    }

    /// Whether there is anything among the saved games, even if it cannot be opened.
    pub fn has_games(&self) -> bool {
        (0..SLOTS).any(|slot| self.slot(slot) != Slot::Empty)
    }

    fn empty_slot(&self) -> Option<usize> {
        (0..SLOTS).find(|&slot| self.slot(slot) == Slot::Empty)
    }

    /// Whether there is no room for a new game.
    pub fn is_full(&self) -> bool {
        self.empty_slot().is_none()
    }

    /// Starts a new game, or shows the saved ones if one of them has to make room.
    pub fn new_game(&mut self) {
        match self.empty_slot() {
            Some(slot) => self.pick_slot(slot),
            None => self.show_games(),
        }
    }

    /// Leaves the main menu for the game that is open.
    pub fn resume(&mut self) {
        match self.resume {
            Screen::Page => self.open_page(self.open),
            screen => self.screen = screen,
        }
    }

    /// The game that is open, if any. Its number starts at 0.
    pub fn open_slot(&self) -> Option<usize> {
        self.slot
    }

    pub fn slot(&self, slot: usize) -> Slot {
        if self.slot == Some(slot) {
            self.summary()
        } else {
            self.slots[slot]
        }
    }

    /// Whether there is a game to go on with.
    pub fn can_resume(&self) -> bool {
        self.slot.is_some() && self.summary() != Slot::Empty
    }

    pub(crate) fn summary(&self) -> Slot {
        if !self.pages.iter().any(|page| page.opened) {
            return Slot::Empty;
        }
        Slot::Game(Summary {
            chapter: self.era().name,
            solved: self.pages.iter().filter(|page| page.is_solved()).count(),
            pages: self.pages.len(),
            time: self.pages.iter().map(|page| page.time).sum(),
        })
    }

    pub(crate) fn set_slot(&mut self, slot: usize, content: Slot) {
        self.slots[slot] = content;
    }

    /// Opens a game, or a new one if there is none yet.
    pub fn pick_slot(&mut self, slot: usize) {
        if self.slot == Some(slot) {
            self.resume();
        } else {
            self.wish = Some(Wish::Open(slot));
        }
    }

    pub fn wish_for(&mut self, wish: Wish) {
        self.wish = Some(wish);
    }

    pub fn wish(&self) -> Option<Wish> {
        self.wish
    }

    pub(crate) fn forget_wish(&mut self) {
        self.wish = None;
    }

    /// Continues with another game. The settings belong to the player and not to the game, so
    /// they stay as they are.
    pub(crate) fn switch_to(&mut self, slot: usize, game: Book) {
        self.replace(Some(slot), game);
    }

    /// Forgets a game whose file is gone.
    pub(crate) fn forget(&mut self, slot: usize) {
        if self.slot == Some(slot) {
            self.replace(None, Self::history());
            self.screen = Screen::Menu;
            self.shows_games = true;
        }
        self.slots[slot] = Slot::Empty;
        self.show_panel(None);
        self.menu_choice = Button::Slot(slot);
    }

    fn replace(&mut self, slot: Option<usize>, game: Book) {
        if let Some(old) = self.slot {
            self.slots[old] = self.summary();
        }
        let old = std::mem::replace(self, game);
        self.slots = old.slots;
        self.slot = slot;
        self.take_settings(&old);
    }

    /// What Enter does on the main menu.
    pub fn menu_choice(&self) -> Button {
        self.menu_choice
    }

    pub fn choose_on_menu(&mut self, button: Button) {
        self.menu_choice = button;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_goes_on_where_the_player_was() {
        let mut book = Book::history();
        book.show_menu();
        assert!(!book.can_resume(), "nothing was played yet");
        assert_eq!(book.menu_choice(), Button::NewGame);
        assert!(!book.can_press(Button::LoadGame));
        book.new_game();
        assert_eq!((book.screen(), book.wish()), (Screen::Shelf, None));

        book.open_page(2);
        book.show_menu();
        assert_eq!(book.menu_choice(), Button::Continue);
        // Closing the game here opens the page next time.
        let mut again = Book::history();
        again.load(&book.save()).unwrap();
        assert_eq!((again.screen(), again.page_number()), (Screen::Page, 3));
        book.resume();
        assert_eq!((book.screen(), book.page_number()), (Screen::Page, 3));

        // At the start of the game it is the screen that was open when it closed.
        book.go_back();
        let mut again = Book::history();
        again.load(&book.save()).unwrap();
        let mut again = Book::at_menu([Slot::Empty; SLOTS], Some((1, again)));
        assert_eq!((again.screen(), again.open_slot()), (Screen::Menu, Some(1)));
        assert_eq!(again.save(), book.save());
        again.resume();
        assert_eq!(again.screen(), Screen::Chapters);
    }

    #[test]
    fn a_new_game_takes_the_first_free_place() {
        let mut book = Book::ice_age_caves();
        book.show_menu();
        book.new_game();
        assert_eq!(book.wish(), Some(Wish::Open(1)));
        // When all are taken, the player can erase one.
        book.forget_wish();
        book.switch_to(1, Book::ice_age_caves());
        book.switch_to(2, Book::ice_age_caves());
        book.show_menu();
        assert!(book.is_full());
        book.new_game();
        assert_eq!((book.wish(), book.shows_games()), (None, true));
        book.forget(2);
        assert!(book.shows_games() && !book.is_full());
        book.go_back();
        assert!(!book.shows_games() && book.screen() == Screen::Menu);
        book.new_game();
        assert_eq!(book.wish(), Some(Wish::Open(2)));
    }

    #[test]
    fn games_are_separate_but_share_the_settings() {
        let mut book = Book::ice_age_caves();
        book.toggle_auto_cross();
        book.toggle_turning();
        let first = book.slot(0);
        assert!(matches!(first, Slot::Game(Summary { solved: 0, .. })));
        book.switch_to(1, Book::history());
        assert_eq!((book.slot(0), book.slot(1)), (first, Slot::Empty));
        assert!(!book.auto_cross() && !book.board().auto_cross && !book.turns_pages());

        book.enter_era(0);
        book.show_menu();
        book.forget(0);
        assert_eq!(book.open_slot(), Some(1), "the other game stays open");
        book.forget(1);
        assert_eq!((book.open_slot(), book.screen()), (None, Screen::Menu));
        assert!((0..SLOTS).all(|slot| book.slot(slot) == Slot::Empty));
        assert!(!book.can_resume() && !book.auto_cross());
    }
}
