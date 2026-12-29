//! The puzzle book: its pages, which one is open, and how the player likes to use it.

use std::time::Duration;

use bevy::prelude::*;
use glyphs_core::{Board, Colour, Goal, Mark, Puzzle, SIGNS, SavedBoard, Seen, Sign, Step};

use crate::{
    eras::{ERAS, Era},
    layout::Button,
    shelf::{Look, SHELF, VOLUMES, Volume, volume_of},
};

#[cfg(debug_assertions)]
pub(crate) mod cheats;
mod slots;

pub use slots::{SLOTS, Slot, Summary, Wish};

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

/// How often the time on a page is saved while the player only thinks.
const SAVE_TIME_EVERY: u64 = 30;

/// Where the player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Closed doors, for a moment when the game starts. They open to the main menu.
    Title,
    /// The main menu, with the saved games.
    Menu,
    /// All the books, one for each age.
    Shelf,
    /// One book, open at its chapters.
    Chapters,
    /// A page with a puzzle.
    Page,
}

/// A sheet that lies over the page until it is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Settings,
    /// How to play, with every shortcut.
    Help,
    /// The history behind the era and the picture.
    Details,
    /// Asks whether to start the page again.
    Restart,
    /// The page is solved: its picture and its story.
    Finished,
    /// Asks whether to erase a saved game.
    Erase(usize),
    /// Who made the game, and what it is made with.
    Credits,
}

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
    /// The sign that is drawn instead of the pencil, if the player picked one.
    sign: Option<Sign>,
    /// How long the player has worked on this page.
    time: Duration,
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
    seconds: u64,
    solved: bool,
}

/// Every page keeps its marks while the game is open.
#[derive(Resource)]
pub struct Book {
    pages: Vec<PageState>,
    open: usize,
    seen: Seen,
    screen: Screen,
    /// The book that is open, or chosen on the shelf.
    volume: usize,
    /// The era that is chosen among the chapters.
    chosen: usize,
    /// The page that is chosen in that chapter, by its place in the whole game.
    chosen_page: usize,
    /// The eras that were open in the saved game. They stay open even if pages are added later,
    /// which raises the number that must be solved.
    opened_eras: Vec<usize>,
    /// Whether a development cheat has opened every era. Not saved.
    all_open: bool,
    auto_cross: bool,
    obvious_lines: ObviousLines,
    shows_progress: bool,
    turns_pages: bool,
    panel: Option<Panel>,
    /// Whether the menu with the signs is open.
    notes_open: bool,
    /// Whether the tip is open.
    tip_open: bool,
    /// Whether the open page was solved when the player last did something.
    was_solved: bool,
    /// The saved games. What is known about the open one is old, so use `slot()`.
    slots: [Slot; SLOTS],
    /// The saved game that is open. Without a place to save there still is a first game.
    slot: Option<usize>,
    /// Where the open game goes on after the main menu.
    resume: Screen,
    menu_choice: Button,
    /// Whether the main menu shows the saved games.
    shows_games: bool,
    wish: Option<Wish>,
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
                sign: None,
                time: Duration::ZERO,
                opened: false,
                solved_before: false,
            }
        };
        let book = Self {
            pages: puzzles.map(page).collect(),
            open: 0,
            seen: Seen::default(),
            screen: Screen::Shelf,
            volume: 0,
            chosen: 0,
            chosen_page: 0,
            opened_eras: Vec::new(),
            all_open: false,
            auto_cross: true,
            obvious_lines: ObviousLines::default(),
            shows_progress: true,
            turns_pages: true,
            panel: None,
            notes_open: false,
            tip_open: false,
            was_solved: false,
            slots: [Slot::Empty; SLOTS],
            slot: Some(0),
            resume: Screen::Shelf,
            menu_choice: Button::NewGame,
            shows_games: false,
            wish: None,
            save_failed: false,
        };
        assert!(!book.pages.is_empty(), "a book needs at least one page");
        book
    }

    /// The whole game, in front of the shelf.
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
        let screen = match self.screen {
            Screen::Title | Screen::Menu => self.resume,
            screen => screen,
        };
        let mut text = format!(
            "{SAVE_HEADER}\nopen {}\nshow {}\n{}",
            self.pages[self.open].id,
            match screen {
                Screen::Title | Screen::Menu | Screen::Shelf => "shelf",
                Screen::Chapters => "chapters",
                Screen::Page => "page",
            },
            self.settings(),
        );
        if screen == Screen::Chapters {
            // This can be in another book than the open page.
            text += &format!("chapter {}\n", ERAS[self.chosen].id);
        }
        for (era, content) in ERAS.iter().enumerate() {
            if self.has_opened(era) {
                text += &format!("opened {}\n", content.id);
            }
        }
        for page in self.pages.iter().filter(|page| page.opened) {
            let saved = page.board.save();
            text += &format!(
                "\npage {}\nstep {}\npencil {}\nseconds {}\nmoves {}\n",
                page.id,
                saved.step,
                page.pencil + 1,
                page.time.as_secs(),
                saved.moves,
            );
            if page.is_solved() {
                text += "solved yes\n";
            }
            for (key, rows) in [
                ("marks", saved.marks),
                ("under", saved.under_tracing),
                ("signs", saved.signs),
                ("signs-under", saved.signs_under_tracing),
            ] {
                for row in rows {
                    text += &format!("{key} {row}\n");
                }
            }
        }
        text
    }

    fn settings(&self) -> String {
        format!(
            "auto-cross {}\nobvious-lines {}\ntime-and-moves {}\npage-turning {}\n",
            if self.auto_cross { "on" } else { "off" },
            self.obvious_lines.name(),
            if self.shows_progress { "on" } else { "off" },
            if self.turns_pages { "on" } else { "off" },
        )
    }

    /// Only the settings, as a game in which nothing was played.
    pub(crate) fn save_settings(&self) -> String {
        let first = &self.pages[0].id;
        format!(
            "{SAVE_HEADER}\nopen {first}\nshow shelf\n{}",
            self.settings()
        )
    }

    /// The settings belong to the player and not to the game.
    pub(crate) fn take_settings(&mut self, from: &Book) {
        self.obvious_lines = from.obvious_lines;
        self.shows_progress = from.shows_progress;
        self.turns_pages = from.turns_pages;
        self.set_auto_cross(from.auto_cross);
    }

    /// Continues a saved game. If the text cannot be read, nothing changes. A page whose puzzle
    /// was changed or removed since then is skipped. Returns the names of the skipped pages.
    pub fn load(&mut self, text: &str) -> Result<Vec<String>, String> {
        let mut lines = text.lines();
        if lines.next() != Some(SAVE_HEADER) {
            return Err("it is not a save file of this version".into());
        }
        let (mut open, mut auto_cross, mut obvious_lines) = (None, None, None);
        // The first saves do not have this, and open at a page.
        let mut screen = Screen::Page;
        let mut shows_progress = true;
        let mut turns_pages = true;
        let mut chapter = None;
        let mut opened_eras = Vec::new();
        let mut pages: Vec<SavedPage> = Vec::new();
        for line in lines.filter(|line| !line.is_empty()) {
            let bad = || format!("this line makes no sense: {line}");
            let (key, value) = line.split_once(' ').ok_or_else(bad)?;
            match (key, pages.last_mut()) {
                ("open", None) => open = Some(value),
                ("show", None) => {
                    screen = match value {
                        // Before there were books, the eras were on a tree.
                        "shelf" | "tree" => Screen::Shelf,
                        "chapters" => Screen::Chapters,
                        "page" => Screen::Page,
                        _ => return Err(bad()),
                    };
                }
                ("chapter", None) => chapter = ERAS.iter().position(|era| era.id == value),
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
                ("page-turning", None) => {
                    turns_pages = match value {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad()),
                    };
                }
                ("time-and-moves", None) => {
                    shows_progress = match value {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad()),
                    };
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
                ("seconds", Some(page)) => page.seconds = value.parse().map_err(|_| bad())?,
                ("moves", Some(page)) => page.board.moves = value.parse().map_err(|_| bad())?,
                ("signs", Some(page)) => page.board.signs.push(value.into()),
                ("signs-under", Some(page)) => {
                    page.board.signs_under_tracing.push(value.into());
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
        self.shows_progress = shows_progress;
        self.turns_pages = turns_pages;
        self.opened_eras = opened_eras;
        let mut skipped = Vec::new();
        for SavedPage {
            id,
            board: saved,
            pencil,
            seconds,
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
                page.time = Duration::from_secs(seconds);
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
        match screen {
            Screen::Page => self.open_page(open),
            Screen::Title | Screen::Menu | Screen::Shelf | Screen::Chapters => {
                self.open = open;
                self.show_shelf();
                self.screen = screen;
                if let Some(era) = chapter.filter(|&era| self.is_volume_open(volume_of(era))) {
                    self.choose_era(era);
                }
            }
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

    /// How long the player has worked on the open page.
    pub fn time(&self) -> Duration {
        self.pages[self.open].time
    }

    /// Counts time on the open page, unless it is solved or covered. Returns whether it is time
    /// to save.
    pub fn spend(&mut self, time: Duration) -> bool {
        if self.screen != Screen::Page || self.panel.is_some() || self.is_solved() {
            return false;
        }
        let total = &mut self.pages[self.open].time;
        let before = total.as_secs();
        *total += time;
        before / SAVE_TIME_EVERY != total.as_secs() / SAVE_TIME_EVERY
    }

    /// Whether the player wants to see the time and the number of moves.
    pub fn shows_progress(&self) -> bool {
        self.shows_progress
    }

    pub fn toggle_progress(&mut self) {
        self.shows_progress = !self.shows_progress;
    }

    /// Whether pages turn with a movement, which some people do not like to see.
    pub fn turns_pages(&self) -> bool {
        self.turns_pages
    }

    pub fn toggle_turning(&mut self) {
        self.turns_pages = !self.turns_pages;
    }

    /// The place of the open page in the whole game.
    pub fn open_place(&self) -> usize {
        self.open
    }

    /// A finished page stays as it is until the player starts it again.
    pub fn is_solved(&self) -> bool {
        !self.board().is_drawing() && self.board().is_complete()
    }

    pub fn panel(&self) -> Option<Panel> {
        self.panel
    }

    pub fn show_panel(&mut self, panel: Option<Panel>) {
        self.panel = panel;
        self.close_popups();
    }

    /// The story of the picture, and what solving it has opened.
    pub fn story(&self) -> String {
        let news = self.news().map(|news| format!("\n{news}"));
        format!("{}{}", self.puzzle().note, news.unwrap_or_default())
    }

    /// What can help on the open page now, until it is solved.
    pub fn tip(&self) -> Option<String> {
        if self.is_solved() {
            return None;
        }
        let puzzle = self.puzzle();
        if let Some(step) = self.step() {
            return Some(step.text.clone());
        }
        let tip = if self.board().is_tracing() {
            "You are drawing on tracing paper. Keep your idea, or discard it to go back."
        } else if puzzle.mirrored {
            "This glyph is symmetrical. The two sides of the dashed fold match."
        } else {
            return None;
        };
        Some(tip.into())
    }

    /// The tip, if it is open.
    pub fn open_tip(&self) -> Option<String> {
        self.tip().filter(|_| self.tip_open && !self.in_library())
    }

    pub fn show_tip(&mut self, open: bool) {
        self.tip_open = open;
    }

    /// Pages with a lesson have a place for tips. On others they lie over the page.
    pub fn has_lesson(&self) -> bool {
        !self.puzzle().steps.is_empty()
    }

    /// Whether a tip is open that goes away as soon as the player does something. Only a step
    /// that asks for certain marks stays until they are made.
    pub fn has_passing_tip(&self) -> bool {
        let stays = matches!(
            self.step(),
            Some(Step {
                goal: Goal::Mark { .. },
                ..
            })
        );
        !stays && self.open_tip().is_some()
    }

    pub fn close_popups(&mut self) {
        self.notes_open = false;
        self.tip_open &= !self.has_passing_tip();
    }

    pub fn notes_open(&self) -> bool {
        self.notes_open
    }

    pub fn show_notes(&mut self, open: bool) {
        self.notes_open = open && self.offers_signs();
    }

    pub fn start_again(&mut self) {
        // What this page has opened among the chapters stays open.
        self.pages[self.open].solved_before |= self.is_solved();
        let puzzle = self.puzzle().clone();
        *self.board_mut() = Board::new(puzzle);
        self.board_mut().auto_cross = self.auto_cross;
        let page = &mut self.pages[self.open];
        page.pencil = 0;
        page.sign = None;
        page.time = Duration::ZERO;
        page.opened = false;
        self.open_page(self.open);
    }

    pub fn pencil(&self) -> Colour {
        self.pages[self.open].pencil
    }

    /// Ignores colours this page does not have.
    pub fn pick_pencil(&mut self, colour: Colour) {
        if usize::from(colour) < self.puzzle().colours.len() {
            self.pages[self.open].pencil = colour;
            self.pages[self.open].sign = None;
        }
    }

    /// The sign the player is drawing with, if it is not the pencil.
    pub fn picked_sign(&self) -> Option<Sign> {
        self.pages[self.open].sign.filter(|_| self.offers_signs())
    }

    /// Picking the same sign again goes back to the pencil.
    pub fn pick_sign(&mut self, sign: Sign) {
        if self.offers_signs() && usize::from(sign) < SIGNS.len() {
            let again = self.picked_sign() == Some(sign);
            self.pages[self.open].sign = (!again).then_some(sign);
        }
    }

    /// What a left-click or F draws.
    pub fn mark(&self) -> Mark {
        self.picked_sign()
            .map_or(Mark::Fill(self.pencil()), Mark::Sign)
    }

    /// Like tracing paper, signs wait until the first lessons are over.
    pub fn offers_signs(&self) -> bool {
        !self.is_guided() && !self.is_solved()
    }

    /// Buttons keep their place on the page, so some of them have nothing to do at times.
    pub fn can_press(&self, button: Button) -> bool {
        match button {
            // A finished picture stays as it is.
            Button::Pencil(_) => !self.is_solved(),
            Button::Undo => self.board().can_undo() && !self.is_solved(),
            Button::Redo => self.board().can_redo() && !self.is_solved(),
            Button::Page(page) => self.is_unlocked(self.pages[page].era),
            Button::Play => self.chosen_page().is_some(),
            Button::Continue => self.can_resume(),
            Button::LoadGame => self.has_games(),
            Button::Slot(slot) => self.slot(slot) != Slot::Blocked,
            Button::Notes => self.offers_signs(),
            Button::Restart => self.board().is_started(),
            Button::ClearSigns => self.board().has_signs(),
            Button::Tip => self.is_solved() || self.tip().is_some(),
            Button::FillObvious => self.offers_obvious_lines(),
            Button::StartTracing => self.offers_tracing(),
            _ => true,
        }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Whether the player is choosing something to play.
    pub fn in_library(&self) -> bool {
        self.screen != Screen::Page
    }

    /// How everything looks here.
    pub fn look(&self) -> &'static Look {
        match self.screen {
            Screen::Title | Screen::Menu | Screen::Shelf => &SHELF,
            Screen::Chapters | Screen::Page => &VOLUMES[self.volume].look,
        }
    }

    /// Goes to the shelf, with the book and chapter of the open page chosen.
    pub fn show_shelf(&mut self) {
        self.board_mut().end_stroke();
        self.show_panel(None);
        self.screen = Screen::Shelf;
        self.choose_era(self.pages[self.open].era);
    }

    /// Goes from the page to the chapters, from there to the shelf, and then to the main menu.
    pub fn go_back(&mut self) {
        match self.screen {
            Screen::Page => {
                self.show_shelf();
                self.screen = Screen::Chapters;
            }
            Screen::Chapters => {
                self.screen = Screen::Shelf;
            }
            Screen::Shelf => self.show_menu(),
            Screen::Menu => self.show_main_menu(),
            Screen::Title => {}
        }
    }

    /// The book that is open.
    pub fn volume(&self) -> &'static Volume {
        &VOLUMES[self.volume]
    }

    pub fn chosen_volume(&self) -> usize {
        self.volume
    }

    pub fn choose_volume(&mut self, volume: usize) {
        self.volume = volume;
    }

    /// Whether at least one chapter of this book can be read.
    pub fn is_volume_open(&self, volume: usize) -> bool {
        VOLUMES[volume].chapters().any(|era| self.is_unlocked(era))
    }

    /// Opens a book at the chapter the player was in, or else at its first one.
    pub fn open_volume(&mut self, volume: usize) {
        self.volume = volume;
        if !self.is_volume_open(volume) {
            return;
        }
        let here = self.pages[self.open].era;
        let mut chapters = VOLUMES[volume].chapters();
        let first = chapters.clone().find(|&era| self.is_unlocked(era));
        let era = chapters.find(|&era| era == here).or(first);
        self.choose_era(era.unwrap_or(here));
        self.screen = Screen::Chapters;
    }

    /// How many pages of a book are solved, and how many it has.
    pub fn volume_progress(&self, volume: usize) -> (usize, usize) {
        let chapters = VOLUMES[volume].chapters();
        chapters.fold((0, 0), |(solved, all), era| {
            (solved + self.solved_count(era), all + ERAS[era].pages.len())
        })
    }

    /// What to say about a book on the shelf.
    pub fn about_volume(&self, volume: usize) -> String {
        let book = &VOLUMES[volume];
        match book.chapters().next() {
            Some(era) if !self.is_volume_open(volume) => self.about_era(era),
            _ => book.about.into(),
        }
    }

    pub fn chosen_era(&self) -> usize {
        self.chosen
    }

    /// Chooses a chapter, at the page the player was on, or else at the first unsolved page.
    pub fn choose_era(&mut self, era: usize) {
        self.volume = volume_of(era);
        self.chosen = era;
        let mut pages = self.pages_of(era);
        self.chosen_page = if pages.contains(&self.open) {
            self.open
        } else {
            let first = pages.start;
            pages
                .find(|&page| !self.pages[page].is_solved())
                .unwrap_or(first)
        };
    }

    /// The page chosen in the chosen chapter, if that chapter can be read.
    pub fn chosen_page(&self) -> Option<usize> {
        let is_there = self.pages_of(self.chosen).contains(&self.chosen_page);
        (is_there && self.is_unlocked(self.chosen)).then_some(self.chosen_page)
    }

    pub fn choose_page(&mut self, page: usize) {
        if self.pages_of(self.chosen).contains(&page) {
            self.chosen_page = page;
        }
    }

    pub fn board_of(&self, page: usize) -> &Board {
        &self.pages[page].board
    }

    pub fn is_page_solved(&self, page: usize) -> bool {
        self.pages[page].is_solved()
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
        if !self.is_unlocked(era) || self.pages_of(era).is_empty() {
            return;
        }
        self.choose_era(era);
        self.open_page(self.chosen_page);
    }

    /// What to say about an era among the chapters.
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
        format!("Locked. Solve {}.", ways.join(", or "))
    }

    /// What this page's era has opened that the player has not visited yet, such as a chapter or
    /// a whole book.
    pub fn news(&self) -> Option<String> {
        let here = volume_of(self.pages[self.open].era);
        let eras = self.new_eras();
        let name = |&era: &usize| {
            let volume = volume_of(era);
            if volume == here {
                format!("a new chapter, {}", ERAS[era].name)
            } else {
                format!("a new book, {}", VOLUMES[volume].name)
            }
        };
        let mut names: Vec<String> = eras.iter().map(name).collect();
        names.dedup();
        (!names.is_empty()).then(|| format!("You opened {}.", names.join(" and ")))
    }

    fn new_eras(&self) -> Vec<usize> {
        let here = self.pages[self.open].era;
        let is_new = |&(era, content): &(usize, &Era)| {
            content.parents().any(|parent| parent == here)
                && !content.pages.is_empty()
                && self.is_unlocked(era)
                && !self.pages.iter().any(|page| page.era == era && page.opened)
        };
        let eras = ERAS.iter().enumerate().filter(is_new);
        eras.map(|(era, _)| era).collect()
    }

    /// The pages of the open era.
    fn era_pages(&self) -> std::ops::Range<usize> {
        self.pages_of(self.pages[self.open].era)
    }

    /// The pages of an era, by their place in the whole game.
    pub fn pages_of(&self, era: usize) -> std::ops::Range<usize> {
        let start = self.pages.partition_point(|page| page.era < era);
        start..self.pages.partition_point(|page| page.era <= era)
    }

    /// Where to go from a finished page: on, or back to the book after the last one.
    pub fn way_on(&self) -> Button {
        if self.page_number() < self.page_count() {
            Button::NextPage
        } else {
            Button::Eras
        }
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
        self.screen = Screen::Page;
        self.choose_era(self.pages[page].era);
        self.seen = Seen::default();
        self.show_panel(None);
        let first_time = !std::mem::replace(&mut self.pages[page].opened, true);
        if first_time && self.obvious_lines == ObviousLines::Fill && !self.is_guided() {
            self.board_mut().start_with_obvious_lines();
        }
        self.tip_open = self.step().is_some();
        self.was_solved = self.is_solved();
    }

    /// The lesson step to show, until the page is solved.
    pub fn step(&self) -> Option<&Step> {
        self.board().step().filter(|_| !self.is_solved())
    }

    /// Moves the lesson on if the player did what it asks. A new step shows itself, and
    /// solving the page tells its story.
    pub fn advance_lesson(&mut self) {
        let seen = Seen {
            pencil: self.pencil(),
            ..self.seen
        };
        let moved = self.board_mut().advance_lesson(seen);
        let solved = self.is_solved();
        self.tip_open |= moved;
        if solved && !self.was_solved && !self.in_library() {
            self.show_panel(Some(Panel::Finished));
        }
        self.was_solved = solved;
    }

    /// Whether this page teaches how to fill lines, which the game should not do for the player.
    pub fn is_guided(&self) -> bool {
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
        self.set_auto_cross(!self.auto_cross);
    }

    fn set_auto_cross(&mut self, on: bool) {
        self.auto_cross = on;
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
    use glyphs_core::{Cell, solve_by_lines};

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
        assert!(book.in_library());
        assert!(book.is_unlocked(0) && !book.is_unlocked(1) && !book.is_unlocked(2));
        book.enter_era(1);
        assert!(book.in_library(), "a locked era stays closed");
        assert!(
            book.about_era(1)
                .contains("5 pages of Ice Age caves (0 so far)")
        );

        book.enter_era(0);
        for page in 1..=5 {
            assert!(!book.is_unlocked(1), "page {page}");
            assert!(book.news().is_none());
            book.next_page();
            solve(&mut book);
        }
        assert!(book.is_unlocked(1));
        assert_eq!(
            book.news().unwrap(),
            "You opened a new chapter, First farmers."
        );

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
        assert!(book.news().is_none());
        (0..9).for_each(|_| book.next_page());
        assert_eq!(book.page_number(), 4);
        book.enter_era(2);
        assert_eq!(book.era().name, "First farmers", "that era is locked");
        // The first page of the caves was skipped above.
        book.enter_era(0);
        assert_eq!((book.era().name, book.page_number()), ("Ice Age caves", 1));
    }

    #[test]
    fn the_screen_is_remembered_and_old_saves_open_at_their_page() {
        let mut book = Book::ice_age_caves();
        book.next_page();
        solve(&mut book);
        book.show_shelf();
        let text = book.save();
        let mut again = Book::history();
        again.load(&text).unwrap();
        assert!(again.in_library());
        assert_eq!(again.save(), text);

        // Before the shelf there was a tree.
        let mut again = Book::history();
        again
            .load(&text.replace("show shelf", "show tree"))
            .unwrap();
        assert_eq!(again.screen(), Screen::Shelf);
        let mut again = Book::history();
        again
            .load(&text.replace("show shelf", "show chapters"))
            .unwrap();
        assert_eq!((again.screen(), again.chosen_era()), (Screen::Chapters, 0));

        // The first saves did not say what was shown or which pages were solved.
        let old = text.replace("show shelf\n", "").replace("solved yes\n", "");
        let mut again = Book::history();
        again.load(&old).unwrap();
        assert!(!again.in_library());
        assert_eq!(again.page_number(), 2);
        assert!(again.solved_pages(0)[1]);
    }

    #[test]
    fn books_open_at_the_right_chapter_and_page() {
        let mut book = Book::history();
        assert!(book.is_volume_open(0) && !book.is_volume_open(1) && !book.is_volume_open(2));
        book.open_volume(1);
        assert_eq!(book.screen(), Screen::Shelf, "this book is still locked");
        assert!(book.about_volume(1).contains("First farmers"));

        book.open_volume(0);
        assert_eq!(book.screen(), Screen::Chapters);
        assert_eq!((book.chosen_era(), book.chosen_page()), (0, Some(0)));
        book.choose_era(1);
        assert_eq!(book.chosen_page(), None, "this chapter is still locked");
        book.open_page(3);
        solve(&mut book);
        assert_eq!(book.volume_progress(0), (1, 12));
        book.go_back();
        assert_eq!(
            (book.screen(), book.chosen_page()),
            (Screen::Chapters, Some(3))
        );
        book.go_back();
        assert_eq!(book.screen(), Screen::Shelf);
        book.go_back();
        assert_eq!(book.screen(), Screen::Menu);
        book.resume();
        assert_eq!((book.screen(), book.page_number()), (Screen::Page, 4));

        // Opening the second book is news in the first one.
        for page in 8..11 {
            book.open_page(page);
            solve(&mut book);
        }
        assert_eq!(
            book.news().unwrap(),
            "You opened a new book, Ancient World."
        );
        book.open_volume(1);
        assert_eq!((book.chosen_era(), book.chosen_page()), (2, Some(12)));
        // A chapter without pages can be chosen, but there is nothing to play.
        book.choose_era(3);
        assert_eq!(book.chosen_page(), None);
        assert!(!book.can_press(Button::Play));
    }

    #[test]
    fn the_game_opens_at_the_chapter_that_was_read() {
        let mut book = Book::history();
        for page in 0..11 {
            book.open_page(page);
            solve(&mut book);
        }
        book.open_page(3);
        // The open page is in the first book, but the player looks at the second one.
        book.open_volume(1);
        let text = book.save();
        let mut again = Book::history();
        again.load(&text).unwrap();
        assert_eq!(again.screen(), Screen::Chapters);
        assert_eq!((again.chosen_volume(), again.chosen_era()), (1, 2));
        assert_eq!(again.save(), text);

        // Without the line, as in earlier saves, or with a chapter that is gone.
        let line = format!("chapter {}\n", ERAS[2].id);
        for other in ["", "chapter atlantis\n"] {
            let mut again = Book::history();
            again.load(&text.replace(&line, other)).unwrap();
            assert_eq!((again.screen(), again.chosen_era()), (Screen::Chapters, 0));
        }
    }

    #[test]
    fn a_book_that_is_still_locked_does_not_open_from_a_save() {
        let mut book = Book::history();
        book.open_volume(0);
        let text = book.save();
        let line = format!("chapter {}\n", ERAS[0].id);
        let locked = text.replace(&line, &format!("chapter {}\n", ERAS[2].id));
        assert_ne!(locked, text);
        let mut again = Book::history();
        again.load(&locked).unwrap();
        assert_eq!((again.chosen_volume(), again.chosen_era()), (0, 0));
    }

    #[test]
    fn a_page_that_starts_again_keeps_its_story() {
        let mut book = Book::ice_age_caves();
        assert!(!book.is_page_solved(book.open_place()));
        solve(&mut book);
        book.start_again();
        assert!(!book.is_solved() && book.is_page_solved(book.open_place()));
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
    fn time_moves_and_signs_are_saved_and_reset() {
        let mut book = Book::ice_age_caves();
        assert!(!book.offers_signs(), "beginners have enough to take in");
        (0..5).for_each(|_| book.next_page());
        assert!(!book.can_press(Button::Restart));
        book.pick_sign(2);
        assert_eq!(book.mark(), Mark::Sign(2));
        let mark = book.mark();
        book.board_mut().begin_stroke(0, 0, mark);
        book.pick_sign(2);
        assert_eq!(
            book.mark(),
            Mark::Fill(0),
            "the same sign again puts it away"
        );
        book.board_mut().begin_stroke(1, 0, Mark::Cross);
        book.board_mut().end_stroke();
        assert!(!book.spend(Duration::from_secs(29)));
        assert!(book.spend(Duration::from_secs(2)));
        // Time stands still while the page is covered.
        book.show_panel(Some(Panel::Settings));
        book.spend(Duration::from_secs(5));
        book.show_panel(None);
        book.show_shelf();
        book.spend(Duration::from_secs(5));
        book.open_page(book.open_place());
        book.toggle_progress();
        book.toggle_turning();

        let text = book.save();
        let mut again = Book::ice_age_caves();
        assert!(again.load(&text).unwrap().is_empty());
        assert_eq!(again.save(), text);
        assert_eq!((again.time().as_secs(), again.board().moves()), (31, 1));
        assert_eq!(again.board().sign(0, 0), Some(2));
        assert!(!again.shows_progress() && !again.turns_pages());

        // Saves from before all this still open.
        let new = [
            "page-turning",
            "time-and-moves",
            "seconds",
            "moves",
            "signs",
        ];
        let old = text
            .lines()
            .filter(|line| !new.iter().any(|key| line.starts_with(key)));
        let old: String = old.map(|line| format!("{line}\n")).collect();
        let mut older = Book::ice_age_caves();
        assert!(older.load(&old).unwrap().is_empty());
        assert_eq!((older.time(), older.board().moves()), (Duration::ZERO, 0));
        assert!(older.shows_progress() && older.turns_pages());
        assert!(older.board().cell(1, 0) == Cell::Crossed);

        again.start_again();
        assert_eq!((again.time(), again.board().moves()), (Duration::ZERO, 0));
        assert!(!again.can_press(Button::Restart));

        // Nothing counts once the page is solved.
        solve(&mut again);
        again.spend(Duration::from_secs(5));
        assert_eq!(again.time(), Duration::ZERO);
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
        assert_eq!(book.board().moves(), 0, "the game did this");
    }
}
