//! Draws the shelf and the open book.

use bevy::prelude::*;
use glyphs_core::Cell;

use super::{Artist, LINE, MARK, ON_PAPER, Part, TEXT, menu::NAME, wobble};
use crate::{
    eras::ERAS,
    layout::{Button, LIFT, WORDS, spread, volume_place},
    shelf::{Border, Look, VOLUMES},
};

/// Above everything on the shelf.
const GAP: f32 = 7.0;
pub(super) const WALL: Color = Color::srgb(0.22, 0.16, 0.125);

impl Artist<'_, '_, '_> {
    /// All the places of buttons, also when a panel lies over them.
    fn places(&self) -> Vec<(Button, Rect)> {
        let layout = &self.layout;
        layout
            .covered
            .iter()
            .chain(&layout.buttons)
            .copied()
            .collect()
    }

    pub(super) fn shelf(&mut self) {
        let (book, page) = (self.book, self.layout.page);
        let look = self.look;
        self.shape(WALL, Vec2::ZERO, page, 0.1, 0.0);
        let top = page.y / 2.0 - 42.0;
        let at = Vec2::new(0.0, top);
        self.title("Glyphs of Time", 30.0, look.trim, at, &NAME);
        let (line, ink) = if book.save_failed {
            ("Your progress is not saved!", Color::srgb(1.0, 0.5, 0.42))
        } else {
            ("Choose a book", look.trim.with_alpha(0.75))
        };
        self.text(line, 15.0, ink, Vec2::new(0.0, top - 32.0));
        for board in self.layout.library.planks.clone() {
            self.shape(look.cover, board.center(), board.size(), ON_PAPER, 0.0);
            let shadow = Rect::new(board.min.x, board.min.y - 5.0, board.max.x, board.min.y);
            self.shape(look.desk, shadow.center(), shadow.size(), ON_PAPER, 0.0);
        }
        for (button, place) in self.places() {
            if let Button::Volume(volume) = button {
                let chosen = book.chosen_volume() == volume;
                self.volume(volume, place, chosen);
            }
        }
        let about = self.layout.library.about;
        self.paragraph(&book.about_volume(book.chosen_volume()), look.trim, about);
    }

    /// The cover of a book that comes off the shelf, at its full size, and the place it leaves.
    pub(super) fn loose_cover(&mut self, volume: usize, sheet: Rect) {
        self.part = Part::Cover;
        self.volume(volume, sheet, false);
        self.part = Part::Gap;
        let mut place = volume_place(self.layout.page, volume);
        place.max.y += LIFT + 5.0;
        place.min.x -= 5.0;
        place.max.x += 5.0;
        self.shape(WALL, place.center(), place.size(), GAP, 0.0);
    }

    fn volume(&mut self, volume: usize, place: Rect, chosen: bool) {
        let (book, content) = (self.book, &VOLUMES[volume]);
        let look = &content.look;
        let open = book.is_volume_open(volume);
        let lift = if chosen { LIFT } else { 0.0 };
        let whole = Rect::from_center_size(place.center() + Vec2::new(0.0, lift), place.size());
        if chosen {
            // The shadow stays on the shelf.
            let shadow = Vec2::new(place.width() * 0.9, LIFT);
            let at = Vec2::new(place.center().x, place.min.y + LIFT / 2.0);
            self.shape(self.look.desk, at, shadow, MARK, 0.0);
            self.frame(self.look.trim, whole.inflate(3.0), 3.0, MARK);
        }
        // The edges of the pages show at the right.
        self.shape(look.paper, whole.center(), whole.size(), MARK + 0.1, 0.0);
        for i in 0..2 {
            let x = whole.max.x - 1.5 - 2.0 * i as f32;
            let at = Vec2::new(x, whole.center().y);
            let line = Vec2::new(0.7, whole.height());
            self.shape(look.faint, at, line, MARK + 0.2, 0.0);
        }
        let mut cover = whole;
        cover.max.x -= 5.0;
        self.shape(look.cover, cover.center(), cover.size(), MARK + 0.3, 0.0);
        let mut spine = cover;
        spine.max.x = spine.min.x + 9.0;
        let dark = Color::BLACK.with_alpha(0.25);
        self.shape(dark, spine.center(), spine.size(), MARK + 0.4, 0.0);
        let mut face = cover;
        face.min.x = spine.max.x;
        let inner = face.inflate(-4.0);
        self.frame(look.trim.with_alpha(0.6), inner, 1.0, MARK + 0.4);

        let middle = face.center().x;
        let size = ((face.width() - 14.0) / 6.1)
            .min((face.width() * 0.11).min(face.height() * 0.09).max(20.0));
        let name = content.name.replace(' ', "\n");
        let at = Vec2::new(middle, face.max.y - face.height() * 0.22);
        self.title(&name, size, look.trim, at, look);
        let emblem = Vec2::splat((face.width() * 0.48).min(face.height() * 0.36));
        let at = Vec2::new(middle, face.max.y - face.height() * 0.56);
        self.emblem(volume, Rect::from_center_size(at, emblem), look.trim);

        let (solved, all) = book.volume_progress(volume);
        let state = match (all, open) {
            (0, _) => "Later".into(),
            (_, false) => "Locked".into(),
            _ => format!("{solved} of {all}"),
        };
        let at = Vec2::new(middle, face.max.y - face.height() * 0.87);
        self.text(&state, (size * 0.78).max(11.0), look.trim, at);
        if !open {
            // Closed books stand in the shade.
            let shade = WALL.with_alpha(0.5);
            self.shape(shade, whole.center(), whole.size(), TEXT + 0.5, 0.0);
        }
    }

    pub(super) fn emblem(&mut self, volume: usize, area: Rect, ink: Color) {
        let rows = VOLUMES[volume].emblem;
        let dot = area.width() / rows.len() as f32;
        for (y, row) in rows.iter().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|(_, tile)| *tile == b'#') {
                let at = Vec2::new(
                    area.min.x + (x as f32 + 0.5) * dot,
                    area.max.y - (y as f32 + 0.5) * dot,
                );
                self.shape(ink, at, Vec2::splat(dot * 0.9), LINE, 0.0);
            }
        }
    }

    pub(super) fn chapters(&mut self) {
        let (book, look) = (self.book, self.look);
        let halves = spread(Rect::from_center_size(Vec2::ZERO, self.layout.page));
        for half in [halves.0, halves.1] {
            self.shape(look.cover, half.center(), half.size(), 0.1, 0.0);
        }
        let library = self.layout.library.clone();
        let (contents, chapter) = (library.sheets[0], library.sheets[1]);
        for sheet in [contents, chapter] {
            self.shape(look.paper, sheet.center(), sheet.size(), 0.2, 0.0);
            self.border(sheet);
        }
        // The pages curve into the fold between them.
        let side_by_side = contents.max.x <= chapter.min.x;
        for i in 0..5 {
            let width = 3.0 + 3.5 * i as f32;
            let (mut left, mut right) = (contents, chapter);
            if side_by_side {
                left.min.x = left.max.x - width;
                right.max.x = right.min.x + width;
            } else {
                left.max.y = left.min.y + width;
                right.min.y = right.max.y - width;
            }
            for strip in [left, right] {
                let shade = look.ink.with_alpha(0.05);
                self.shape(shade, strip.center(), strip.size(), 0.5, 0.0);
            }
        }

        let volume = book.chosen_volume();
        let title = |sheet: Rect| Vec2::new(sheet.center().x, sheet.max.y - 36.0);
        self.title(VOLUMES[volume].name, 20.0, look.ink, title(contents), look);
        if let Some(area) = library.emblem {
            self.emblem(volume, area, look.accent);
        }
        self.paragraph(VOLUMES[volume].about, look.ink, library.about);
        let era = book.chosen_era();
        self.title(ERAS[era].name, 20.0, look.ink, title(chapter), look);
        self.paragraph(&book.about_era(era), look.ink, library.chapter);

        for (button, place) in self.places() {
            match button {
                Button::Era(era) => self.chapter_line(era, place),
                Button::Page(page) => self.tile(page, place),
                _ => {}
            }
        }
        if let Some(page) = book.chosen_page() {
            self.story(page, library.story);
        }
    }

    /// A chapter in the contents.
    fn chapter_line(&mut self, era: usize, place: Rect) {
        let (book, look) = (self.book, self.look);
        let solved = book.solved_pages(era);
        let playable = book.is_unlocked(era) && !solved.is_empty();
        let ink = if playable { look.ink } else { look.faint };
        if era == book.chosen_era() {
            self.shape(look.highlight, place.center(), place.size(), ON_PAPER, 0.0);
            let mut mark = place;
            mark.max.x = mark.min.x + 4.0;
            self.shape(look.accent, mark.center(), mark.size(), LINE, 0.0);
        }
        let first = VOLUMES[book.chosen_volume()].chapters().next();
        let number = era - first.unwrap_or(era) + 1;
        let name = format!("{number}. {}", ERAS[era].name);
        let mut line = place.inflate(-7.0);
        line.min.x += 7.0;
        self.lines_of_text(&name, ink, line, TEXT);
        let count = solved.iter().filter(|done| **done).count();
        let state = match (solved.len(), playable) {
            (0, _) => "   Coming later".into(),
            (_, false) => "   Locked".into(),
            (all, true) => format!("   {count} of {all} solved"),
        };
        line.max.y -= WORDS * 1.35;
        self.lines_of_text(&state, look.faint, line, TEXT);
    }

    /// A page of the chapter: its picture once it is solved, and its number until then.
    fn tile(&mut self, page: usize, place: Rect) {
        let (book, look) = (self.book, self.look);
        let board = book.board_of(page);
        let playable = book.can_press(Button::Page(page));
        if book.chosen_page() == Some(page) {
            self.shape(look.highlight, place.center(), place.size(), ON_PAPER, 0.0);
            self.frame(look.accent, place, 3.0, LINE);
        } else {
            let ink = if playable {
                look.faint
            } else {
                look.faint.with_alpha(0.4)
            };
            self.frame(ink, place, 1.0, LINE);
        }
        if !board.is_complete() {
            let number = page - book.pages_of(book.chosen_era()).start + 1;
            let ink = if playable {
                look.ink
            } else {
                look.faint.with_alpha(0.5)
            };
            self.text(&number.to_string(), 20.0, ink, place.center());
            return;
        }
        self.picture(page, place.inflate(-5.0), MARK);
    }

    /// The picture of a solved page.
    pub(super) fn picture(&mut self, page: usize, place: Rect, height: f32) {
        let board = self.book.board_of(page);
        let puzzle = board.puzzle();
        let count = Vec2::new(puzzle.width() as f32, puzzle.height() as f32);
        let dot = (place.size() / count).min_element();
        let corner = place.center() + count * dot * Vec2::new(-0.5, 0.5);
        for y in 0..puzzle.height() {
            let mut x = 0;
            while x < puzzle.width() {
                let cell = board.cell(x, y);
                let more = (x..puzzle.width()).take_while(|&x| board.cell(x, y) == cell);
                let run = more.count();
                if let Cell::Filled(colour) = cell {
                    let [r, g, b] = puzzle.colours[usize::from(colour)].rgb;
                    let middle = Vec2::new(x as f32 + run as f32 / 2.0, -(y as f32 + 0.5));
                    // A little larger, so no lines show between the rows.
                    let size = Vec2::new(run as f32, 1.0) * dot + 0.2;
                    self.shape(
                        Color::srgb_u8(r, g, b),
                        corner + middle * dot,
                        size,
                        height,
                        0.0,
                    );
                }
                x += run;
            }
        }
    }

    /// What the chosen picture tells, or faded lines until it is solved.
    fn story(&mut self, page: usize, area: Rect) {
        let look = self.look;
        if self.book.is_page_solved(page) {
            let puzzle = self.book.board_of(page).puzzle();
            let name = Vec2::new(area.center().x, area.max.y - 9.0);
            self.title(&puzzle.name, 17.0, look.accent, name, look);
            let mut below = area;
            below.max.y -= WORDS * 1.7;
            self.paragraph(&puzzle.note, look.ink, below);
            return;
        }
        self.paragraph("Solve this page to reveal its story.", look.faint, area);
        let lines = crate::layout::text_lines("Solve this page to reveal its story.", area.width());
        let top = area.max.y - lines as f32 * WORDS * 1.2 - 14.0;
        let width = area.width().min(420.0);
        for (i, share) in [1.0, 0.9, 0.55].into_iter().enumerate() {
            let at = Vec2::new(area.center().x, top - i as f32 * 15.0);
            if at.y > area.min.y {
                let size = Vec2::new(width * share, 6.0);
                self.shape(look.faint.with_alpha(0.22), at, size, ON_PAPER, 0.0);
            }
        }
    }

    /// The ornament along the edge of a page.
    pub(super) fn border(&mut self, page: Rect) {
        let look: &Look = self.look;
        match look.border {
            Border::Plain => {}
            Border::Ruled => {
                self.frame(look.accent, page.inflate(-6.0), 1.5, 0.4);
                self.frame(look.accent, page.inflate(-10.0), 0.8, 0.4);
                let edge = page.inflate(-8.0);
                for x in [edge.min.x, edge.max.x] {
                    for y in [edge.min.y, edge.max.y] {
                        let at = Vec2::new(x, y);
                        self.shape(look.accent, at, Vec2::splat(9.0), 0.45, 0.0);
                    }
                }
            }
            Border::Dabs => {
                let edge = page.inflate(-8.0);
                let ink = look.accent.with_alpha(0.5);
                for (length, along) in [(edge.width(), Vec2::X), (edge.height(), Vec2::Y)] {
                    let count = (length / 17.0).round().max(1.0);
                    let across = along.perp() * (edge.size() / 2.0);
                    for i in 0..=count as usize {
                        let way = along * (i as f32 / count - 0.5) * length;
                        for (side, salt) in [(-1.0, 1), (1.0, 5)] {
                            let shift = along.perp() * wobble(i, salt, 3) * 1.2;
                            let at = edge.center() + across * side + way + shift;
                            let size = Vec2::new(9.0 + wobble(i, salt, 1) * 2.0, 4.0);
                            let turn = along.to_angle() + wobble(i, salt, 2) * 0.2;
                            self.shape(ink, at, size, 0.4, turn);
                        }
                    }
                }
            }
        }
    }
}
