//! Draws the main menu.

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;

use super::{Artist, LINE, MARK, ON_PAPER, TEXT, name, room::NICHE};
use crate::{
    book::{Slot, Summary},
    layout::Button,
    shelf::{Lettering, Look, SHELF},
};

/// The name of the game always has the same lettering.
pub(super) const NAME: Look = Look {
    lettering: Lettering::Stone,
    ..SHELF
};

pub(super) const CREDITS: &str = "\
Glyphs of Time
Made by hacisonicos

Made with
Bevy, a free game engine, and Rust

Lettering, under the SIL Open Font License 1.1
Caveat Brush by Pablo Impallari
Cinzel by The Cinzel Project Authors
Fira Mono by The Mozilla Foundation and Telefonica S.A.";

impl Artist<'_, '_, '_> {
    pub(super) fn main_menu(&mut self) {
        let (book, look) = (self.book, self.look);
        self.library_room();
        let heading = self.layout.library.heading;
        let (title, size) = if book.shows_games() {
            ("Load game", 34.0)
        } else {
            ("Glyphs of Time", (heading.width() / 8.2).min(46.0))
        };
        self.title(title, size, look.trim, heading.center(), &NAME);
        if book.shows_games() {
            let words = if book.is_full() {
                "No free place. Erase a game first."
            } else {
                "Choose a game, or an empty place for a new one."
            };
            let about = self.layout.library.about;
            self.paragraph(words, look.trim.with_alpha(0.75), about);
        }
        // History from left to right, as on the covers of the books.
        if let Some(row) = self.layout.library.emblem {
            self.history_row(row);
        }
        // Under an open panel, `buttons` has the ones on the panel.
        let items = if self.layout.panel.is_some() {
            self.layout.covered.clone()
        } else {
            self.layout.buttons.clone()
        };
        for (button, place) in items {
            let chosen = book.menu_choice() == button;
            match button {
                Button::Slot(slot) => self.card(slot, place, chosen),
                Button::Erase(_) => {}
                _ if self
                    .layout
                    .panel
                    .is_some_and(|_| self.layout.buttons.contains(&(button, place))) => {}
                _ => self.menu_item(button, place, chosen),
            }
        }
        if book.save_failed {
            let at = Vec2::new(0.0, self.layout.library.sheets[1].min.y + 16.0);
            let ink = Color::srgb(1.0, 0.5, 0.42);
            self.text("Your progress is not saved!", 15.0, ink, at);
        }
    }

    /// A line of the menu. The chosen one lies between two ornaments.
    fn menu_item(&mut self, button: Button, place: Rect, chosen: bool) {
        let trim = self.look.trim;
        let strength = match (chosen, self.book.can_press(button)) {
            (true, _) => 1.0,
            (false, true) => 0.68,
            (false, false) => 0.25,
        };
        let middle = place.center();
        if chosen {
            self.plate(trim.with_alpha(0.1), place, 5.0, ON_PAPER);
            for side in [-1.0, 1.0] {
                let at = middle + Vec2::new(side * (place.width() / 2.0 - 18.0), 0.0);
                self.shape(trim, at, Vec2::splat(8.0), LINE, FRAC_PI_4);
            }
        }
        let words = name(self.book, button);
        self.title(&words, 19.0, trim.with_alpha(strength), middle, &NAME);
    }

    /// A saved game, or a place for a new one.
    fn card(&mut self, slot: usize, place: Rect, chosen: bool) {
        let look = self.look;
        let content = self.book.slot(slot);
        let middle = place.center();
        if chosen {
            self.plate(look.trim, place.inflate(5.0), 8.0, 0.9);
            self.plate(NICHE, place.inflate(2.5), 8.0, 0.95);
        }
        let words = |top: f32| {
            let mut line = place.inflate(-14.0);
            line.max.y = place.max.y - top;
            line
        };
        let number = format!("Game {}", slot + 1);
        let Slot::Game(Summary {
            chapter,
            solved,
            pages,
            time,
        }) = content
        else {
            self.plate(look.trim.mix(&NICHE, 0.55), place, 8.0, ON_PAPER);
            self.plate(NICHE, place.inflate(-1.5), 8.0, MARK);
            let faint = look.trim.with_alpha(0.6);
            self.lines_of_text(&number, faint, words(10.0), TEXT);
            let words = if content == Slot::Empty {
                "New game"
            } else {
                "Cannot be opened"
            };
            self.title(words, 15.0, look.trim, middle, &NAME);
            return;
        };
        self.plate(look.paper, place, 8.0, ON_PAPER);
        let minutes = time.as_secs() / 60;
        let played = match (minutes / 60, minutes % 60) {
            (0, minutes) => format!("{number}, {minutes} min"),
            (hours, minutes) => format!("{number}, {hours} h {minutes} min"),
        };
        self.lines_of_text(&played, look.faint, words(10.0), TEXT);
        self.lines_of_text(chapter, look.ink, words(31.0), TEXT);
        let progress = format!("{solved} of {pages} solved");
        self.lines_of_text(&progress, look.ink, words(50.0), TEXT);
        let mut bar = words(74.0);
        bar.min.y = bar.max.y - 7.0;
        let empty = look.faint.with_alpha(0.25);
        self.shape(empty, bar.center(), bar.size(), MARK, 0.0);
        bar.max.x = bar.min.x + bar.width() * solved as f32 / pages.max(1) as f32;
        self.shape(look.cover, bar.center(), bar.size(), LINE, 0.0);
    }
}
