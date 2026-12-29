//! What a book tells its stories and tips on: a slab of stone, or a scroll.

use bevy::prelude::*;

use super::{Artist, MARK, PANEL, TEXT, time_and_moves, wobble};
use crate::{layout::STORY, shelf::Tablet};

const STONE_EDGE: Color = Color::srgb(0.36, 0.33, 0.30);
const STONE_LIGHT: Color = Color::srgb(0.94, 0.93, 0.90);
const ROD: Color = Color::srgb(0.45, 0.29, 0.14);
const ROD_LIGHT: Color = Color::srgb(0.66, 0.46, 0.24);
const FIBRE: Color = Color::srgba(0.50, 0.36, 0.12, 0.10);

impl Artist<'_, '_, '_> {
    /// The slab or scroll itself, a little larger than `sheet`. Uses less than 1 in height.
    pub(super) fn tablet(&mut self, sheet: Rect, height: f32) {
        match self.look.tablet {
            Tablet::Stone => self.stone(sheet, height),
            Tablet::Scroll => self.scroll(sheet, height),
        }
    }

    fn stone(&mut self, sheet: Rect, height: f32) {
        let face = Tablet::Stone.face();
        for (colour, shift, lift) in [
            (STONE_EDGE, Vec2::new(1.0, -5.0), 0.0),
            (STONE_LIGHT, Vec2::new(-1.0, 1.5), 0.1),
            (face, Vec2::ZERO, 0.2),
        ] {
            self.rough(colour, sheet, shift, height + lift);
        }
        // Grains and small holes, more of them on a larger stone.
        let size = sheet.size();
        for i in 0..(size.x * size.y / 5000.0) as usize {
            // Steps of the golden ratio and of its cousin spread them without a pattern.
            let spread = |step: f32| (i as f32 * step).fract() * 2.0 - 1.0;
            let at = Vec2::new(spread(0.754_878), spread(0.569_840)) * (size / 2.0 - 12.0);
            let grain = Vec2::splat(2.5 + wobble(i, 1, 2));
            let shade = STONE_EDGE.with_alpha(0.28);
            self.shape(shade, sheet.center() + at, grain, height + 0.3, 0.5);
        }
    }

    /// A sheet with chipped corners and uneven sides.
    fn rough(&mut self, colour: Color, sheet: Rect, shift: Vec2, height: f32) {
        const STRIP: f32 = 4.0;
        const CORNER: [f32; 4] = [13.0, 7.0, 4.0, 2.0];
        let strips = (sheet.height() / STRIP).ceil() as usize;
        let strip = sheet.height() / strips as f32;
        for i in 0..strips {
            let near = i.min(strips - 1 - i);
            let corner = CORNER.get(near).copied().unwrap_or(0.0);
            // The sides change every few strips, so they look broken and not frayed.
            let chip =
                |side| corner * (1.0 + 0.3 * wobble(i, side, 5)) + 1.5 * wobble(i / 4, side, 6);
            let (left, right) = (sheet.min.x + chip(1), sheet.max.x - chip(2));
            let y = sheet.max.y - (i as f32 + 0.5) * strip;
            // They overlap a little, so no lines show between them.
            let size = Vec2::new(right - left, strip + 0.6);
            let at = Vec2::new((left + right) / 2.0, y) + shift;
            self.shape(colour, at, size, height, 0.0);
        }
    }

    fn scroll(&mut self, sheet: Rect, height: f32) {
        let (middle, size) = (sheet.center(), sheet.size());
        let shadow = Color::BLACK.with_alpha(0.22);
        self.shape(shadow, middle + Vec2::new(3.0, -4.0), size, height, 0.0);
        self.shape(Tablet::Scroll.face(), middle, size, height + 0.1, 0.0);
        for i in 0..(size.y / 9.0) as usize {
            let at = Vec2::new(
                middle.x,
                sheet.min.y + (i as f32 + 0.5) * 9.0 + wobble(i, 2, 3),
            );
            self.shape(FIBRE, at, Vec2::new(size.x, 1.5), height + 0.2, 0.0);
        }
        for i in 0..(size.x / 13.0) as usize {
            let at = Vec2::new(
                sheet.min.x + (i as f32 + 0.5) * 13.0 + wobble(i, 5, 1),
                middle.y,
            );
            self.shape(FIBRE, at, Vec2::new(1.5, size.y), height + 0.2, 0.0);
        }
        // The rods are at the ends: left and right of a few words, above and below a story.
        let is_flat = size.x > 2.0 * size.y;
        let (out, along, length) = if is_flat {
            (Vec2::X, Vec2::Y, size.y)
        } else {
            (Vec2::Y, Vec2::X, size.x)
        };
        let thick = if is_flat { 7.0 } else { 13.0 };
        for side in [-0.5, 0.5] {
            let at = middle + out * size * side;
            let rod = |length: f32, thick: f32| along * length + out * thick;
            self.shape(
                ROD,
                at,
                rod(length + thick * 1.6, thick * 0.55),
                height + 0.3,
                0.0,
            );
            self.shape(ROD, at, rod(length + 4.0, thick), height + 0.4, 0.0);
            self.shape(
                ROD_LIGHT,
                at + thick * 0.15,
                rod(length + 2.0, thick * 0.35),
                height + 0.5,
                0.0,
            );
        }
    }

    /// Tells the player that the page is done, and the story of its picture.
    pub(super) fn finished(&mut self, sheet: Rect) {
        let (book, look) = (self.book, self.look);
        self.tablet(sheet, PANEL);
        let height = PANEL + TEXT;
        let from_top = |y: f32| Vec2::new(sheet.center().x, sheet.max.y - y);
        let era = book.era();
        let line = if book
            .solved_pages(book.chosen_era())
            .iter()
            .all(|solved| *solved)
        {
            format!("You finished every page of {}", era.name)
        } else {
            "You finished this page".into()
        };
        self.text_at(&line, 14.0, look.ink, from_top(34.0), height);
        let name = &book.puzzle().name;
        self.title_at(name, 26.0, look.ink, from_top(62.0).extend(height), look);
        let picture = Rect::from_center_size(from_top(160.0), Vec2::new(300.0, 144.0));
        self.picture(book.open_place(), picture, PANEL + MARK);
        if book.shows_progress() {
            self.text_at(
                &time_and_moves(book),
                14.0,
                look.ink,
                from_top(251.0),
                height,
            );
        }
        let mut story = sheet;
        story.min.x += STORY.x;
        story.max.x -= STORY.x;
        story.max.y -= STORY.y;
        self.paragraph_at(&book.story(), look.ink, story, height);
    }
}
