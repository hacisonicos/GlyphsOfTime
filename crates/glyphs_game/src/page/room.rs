//! Draws the doors that the game starts with, and the library behind them.

use bevy::prelude::*;

use super::{Artist, LINE, MARK, ON_PAPER, menu::NAME};
use crate::shelf::VOLUMES;

const STONE: Color = Color::srgb(0.13, 0.095, 0.08);
const WOOD: Color = Color::srgb(0.33, 0.205, 0.125);
const DARK_WOOD: Color = Color::srgb(0.21, 0.13, 0.085);
const LIGHT_WOOD: Color = Color::srgb(0.46, 0.30, 0.18);
const BRASS: Color = Color::srgb(0.86, 0.66, 0.32);
const IRON: Color = Color::srgb(0.40, 0.29, 0.17);
const LAMPLIGHT: Color = Color::srgb(1.0, 0.76, 0.40);
/// Behind the menu, where nothing may distract from the words.
pub(super) const NICHE: Color = Color::srgb(0.155, 0.11, 0.09);
/// The backs of the books in the room.
const SPINES: [Color; 9] = [
    Color::srgb(0.47, 0.20, 0.14),
    Color::srgb(0.16, 0.27, 0.40),
    Color::srgb(0.24, 0.34, 0.24),
    Color::srgb(0.55, 0.40, 0.20),
    Color::srgb(0.36, 0.22, 0.32),
    Color::srgb(0.42, 0.31, 0.23),
    Color::srgb(0.60, 0.51, 0.38),
    Color::srgb(0.28, 0.17, 0.13),
    Color::srgb(0.20, 0.33, 0.35),
];

/// A steady "random" number from 0 to 1.
fn chance(x: usize, y: usize, salt: usize) -> f32 {
    let mut mixed = (x as u32) ^ (y as u32).rotate_left(11) ^ (salt as u32).rotate_left(22);
    // Mixing twice, so that neighbours have nothing in common.
    for _ in 0..2 {
        mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x045d_9f3b) ^ 0x9e37;
    }
    ((mixed >> 8) % 1000) as f32 / 999.0
}

impl Artist<'_, '_, '_> {
    /// Two closed doors. Each half lies on its own side of the middle, so that they can open.
    pub(super) fn doors(&mut self) {
        let room = self.layout.library.sheets[0];
        let words = ["Glyphs", "of Time"];
        for (side, words) in [-1.0, 1.0].into_iter().zip(words) {
            let mut door = room;
            if side < 0.0 {
                door.max.x = room.center().x;
            } else {
                door.min.x = room.center().x;
            }
            self.door(door, side, words);
        }
    }

    fn door(&mut self, door: Rect, side: f32, words: &str) {
        let (middle, size) = (door.center(), door.size());
        self.shape(DARK_WOOD, middle, size, 0.1, 0.0);
        let leaf = door.inflate(-3.0);
        self.shape(WOOD, leaf.center(), leaf.size(), 0.2, 0.0);
        // The grain of the wood.
        let lines = (size.x / 13.0) as usize;
        for i in 0..lines {
            let x = leaf.min.x + (i as f32 + chance(i, 1, 2)) * leaf.width() / lines as f32;
            let length = leaf.height() * (0.3 + 0.6 * chance(i, 2, 2));
            let y = leaf.min.y + length / 2.0 + (leaf.height() - length) * chance(i, 3, 2);
            let grain = DARK_WOOD.with_alpha(0.25);
            self.shape(grain, Vec2::new(x, y), Vec2::new(1.5, length), 0.3, 0.0);
        }

        let edge = (size.x * 0.11).clamp(26.0, 64.0);
        let inside = leaf.inflate(-edge);
        // From top to bottom: a panel with a picture, the name, and another picture.
        let gap = edge * 0.6;
        let band = (inside.height() * 0.2).min(130.0);
        let tall = (inside.height() - band - 2.0 * gap) / 2.0;
        let mut top = inside;
        top.min.y = top.max.y - tall;
        let mut bottom = inside;
        bottom.max.y = bottom.min.y + tall;
        let mut name = inside;
        name.max.y = top.min.y - gap;
        name.min.y = bottom.max.y + gap;
        let first = if side < 0.0 { 0 } else { 1 };
        for (panel, volume) in [(top, first), (bottom, first + 2)] {
            self.panelling(panel);
            let picture = panel.size().min_element() * 0.6;
            let place = Rect::from_center_size(panel.center(), Vec2::splat(picture));
            self.emblem(volume, place, LIGHT_WOOD.mix(&BRASS, 0.2));
        }
        self.plate(BRASS.mix(&Color::BLACK, 0.35), name, 8.0, ON_PAPER);
        self.plate(STONE, name.inflate(-3.0), 8.0, MARK);
        let letters = (name.width() / 5.4).min(name.height() * 0.5).min(56.0);
        self.title(words, letters, BRASS, name.center(), &NAME);

        // The handle, near the other door, and the hinges on the outside.
        let x = middle.x - side * (size.x / 2.0 - edge * 0.5);
        let at = Vec2::new(x, name.min.y - 30.0);
        self.plate(
            DARK_WOOD,
            Rect::from_center_size(at, Vec2::new(16.0, 74.0)),
            4.0,
            ON_PAPER,
        );
        self.plate(
            BRASS,
            Rect::from_center_size(at, Vec2::new(9.0, 62.0)),
            3.0,
            LINE,
        );
        for y in [0.36, -0.36] {
            let width = edge * 0.8;
            let x = middle.x + side * (size.x / 2.0 - width / 2.0);
            let at = Vec2::new(x, middle.y + y * size.y);
            self.shape(IRON, at, Vec2::new(width, 16.0), LINE, 0.0);
        }
        // Where the doors meet.
        let x = middle.x - side * (size.x / 2.0 - 1.5);
        let slit = Vec2::new(3.0, size.y);
        self.shape(STONE, Vec2::new(x, middle.y), slit, LINE, 0.0);
    }

    /// A sunken part of a door.
    fn panelling(&mut self, panel: Rect) {
        self.shape(DARK_WOOD, panel.center(), panel.size(), 0.4, 0.0);
        let mut light = panel;
        light.min.x += 5.0;
        light.max.y -= 5.0;
        self.shape(LIGHT_WOOD, light.center(), light.size(), 0.5, 0.0);
        let face = panel.inflate(-5.0);
        let colour = WOOD.mix(&DARK_WOOD, 0.25);
        self.shape(colour, face.center(), face.size(), 0.6, 0.0);
    }

    /// The room behind the doors: walls full of books, and a niche for the menu.
    pub(super) fn library_room(&mut self) {
        let sheets = &self.layout.library.sheets;
        let (room, niche) = (sheets[0], sheets[1]);
        self.shape(STONE, room.center(), room.size(), 0.1, 0.0);
        let floor = room.min.y + room.height() * 0.07;
        let ceiling = room.max.y - 26.0;

        // The floor, with a carpet that leads to the niche.
        let ground = Rect::new(room.min.x, room.min.y, room.max.x, floor);
        self.shape(DARK_WOOD, ground.center(), ground.size(), 0.55, 0.0);
        for i in 1..4 {
            let y = floor - ground.height() * (i as f32 / 4.0).powf(1.4);
            let at = Vec2::new(room.center().x, y);
            let line = Vec2::new(room.width(), 1.5);
            self.shape(STONE, at, line, 0.56, 0.0);
        }
        let carpet = Rect::from_center_size(
            Vec2::new(niche.center().x, ground.center().y),
            Vec2::new(niche.width() * 0.7, ground.height()),
        );
        let red = SPINES[0].mix(&Color::BLACK, 0.15);
        self.shape(red, carpet.center(), carpet.size(), 0.57, 0.0);
        for side in [-0.5, 0.5] {
            let x = carpet.center().x + side * (carpet.width() - 14.0);
            let at = Vec2::new(x, carpet.center().y);
            let line = Vec2::new(3.0, carpet.height());
            self.shape(BRASS.with_alpha(0.7), at, line, 0.58, 0.0);
        }

        let left = Rect::new(room.min.x, floor, niche.min.x - 14.0, ceiling);
        let right = Rect::new(niche.max.x + 14.0, floor, room.max.x, ceiling);
        // In a tall window there is room above and below the niche.
        let behind = Rect::new(left.max.x, floor, right.min.x, ceiling);
        if behind.height() > niche.height() + 60.0 {
            self.bookcase(behind, 2);
        }
        for (salt, wall) in [left, right].into_iter().enumerate() {
            self.bookcase(wall, salt);
        }
        if right.width() > 210.0 {
            self.ladder(right);
        }

        // A beam under the ceiling.
        let beam = Rect::new(room.min.x, ceiling, room.max.x, room.max.y);
        self.shape(WOOD, beam.center(), beam.size(), 0.6, 0.0);
        let edge = Vec2::new(beam.width(), 3.0);
        let at = Vec2::new(beam.center().x, beam.min.y);
        self.shape(LIGHT_WOOD, at, edge, 0.61, 0.0);

        // The books lie in the shade, so that the menu stands out.
        self.shape(
            Color::BLACK.with_alpha(0.28),
            room.center(),
            room.size(),
            0.65,
            0.0,
        );
        for wall in [left, right] {
            let near = if wall.min.x < niche.min.x {
                wall.max.x - 38.0
            } else {
                wall.min.x + 38.0
            };
            self.lamp(Vec2::new(near, ceiling - room.height() * 0.16), ceiling);
        }

        self.plate(LIGHT_WOOD, niche.inflate(14.0), 22.0, 0.8);
        self.plate(WOOD, niche.inflate(11.0), 22.0, 0.82);
        self.plate(STONE, niche.inflate(3.0), 22.0, 0.84);
        self.plate(NICHE, niche, 22.0, 0.86);
    }

    fn bookcase(&mut self, wall: Rect, salt: usize) {
        const BOARD: f32 = 8.0;
        let post = (wall.width() * 0.04).clamp(7.0, 14.0);
        // Wide walls have more than one case.
        let cases = (wall.width() / 260.0).round().max(1.0) as usize;
        let across = wall.width() / cases as f32;
        let rows = (wall.height() / 92.0).round().max(1.0) as usize;
        let up = wall.height() / rows as f32;
        self.shape(DARK_WOOD, wall.center(), wall.size(), 0.15, 0.0);
        for case in 0..=cases {
            let x = (wall.min.x + case as f32 * across)
                .clamp(wall.min.x + post / 2.0, wall.max.x - post / 2.0);
            let at = Vec2::new(x, wall.center().y);
            self.shape(WOOD, at, Vec2::new(post, wall.height()), 0.5, 0.0);
        }
        for row in 0..rows {
            let foot = wall.min.y + row as f32 * up;
            let board = Vec2::new(wall.width(), BOARD);
            let at = Vec2::new(wall.center().x, foot + BOARD / 2.0);
            self.shape(WOOD, at, board, 0.45, 0.0);
            let light = Vec2::new(wall.width(), 1.5);
            let at = Vec2::new(wall.center().x, foot + BOARD);
            self.shape(LIGHT_WOOD, at, light, 0.46, 0.0);
            let room = up - BOARD - 8.0;
            for case in 0..cases {
                let start = wall.min.x + case as f32 * across + post;
                let end = start + across - 2.0 * post;
                self.books(start, end, foot + BOARD, room, salt * 40 + case * 13 + row);
            }
        }
    }

    /// A row of books from one side to the other, with a gap here and there.
    fn books(&mut self, start: f32, end: f32, foot: f32, room: f32, salt: usize) {
        let mut x = start;
        for i in 0.. {
            let width = 9.0 + 12.0 * chance(i, salt, 1);
            if x + width > end {
                break;
            }
            if chance(i, salt, 2) > 0.94 {
                x += width * 1.6;
                continue;
            }
            let height = room * (0.62 + 0.36 * chance(i, salt, 3));
            let pick = (chance(i, salt, 4) * SPINES.len() as f32) as usize;
            let colour = SPINES[pick.min(SPINES.len() - 1)];
            let at = Vec2::new(x + width / 2.0, foot + height / 2.0);
            self.shape(colour, at, Vec2::new(width - 1.5, height), 0.3, 0.0);
            if chance(i, salt, 5) > 0.45 {
                let band = Vec2::new(width - 1.5, 3.0);
                let gold = BRASS.with_alpha(0.65);
                for share in [0.78, 0.18] {
                    let at = Vec2::new(at.x, foot + height * share);
                    self.shape(gold, at, band, 0.35, 0.0);
                }
            }
            x += width;
        }
    }

    fn ladder(&mut self, wall: Rect) {
        const LEAN: f32 = 0.13;
        let length = wall.height() * 0.8;
        let foot = Vec2::new(wall.center().x + wall.width() * 0.08, wall.min.y - 6.0);
        let way = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - LEAN);
        let side = way.perp() * 19.0;
        for shift in [-side, side] {
            let at = foot + way * length / 2.0 + shift;
            self.shape(LIGHT_WOOD, at, Vec2::new(6.0, length), 0.6, -LEAN);
        }
        let steps = (length / 34.0) as usize;
        for step in 1..steps {
            let at = foot + way * (step as f32 * length / steps as f32);
            self.shape(LIGHT_WOOD, at, Vec2::new(38.0, 5.0), 0.59, -LEAN);
        }
    }

    fn lamp(&mut self, at: Vec2, ceiling: f32) {
        // Turned squares on top of each other make a soft round light.
        for i in 0..12 {
            let size = Vec2::splat(230.0 - 17.0 * i as f32);
            for turn in 0..3 {
                let turn = turn as f32 * std::f32::consts::FRAC_PI_6;
                let light = LAMPLIGHT.with_alpha(0.011);
                self.shape(light, at, size, 0.7 + i as f32 * 0.003, turn);
            }
        }
        let chain = Vec2::new(2.0, ceiling - at.y);
        let middle = Vec2::new(at.x, (ceiling + at.y) / 2.0);
        self.shape(BRASS, middle, chain, 0.75, 0.0);
        let body = Rect::from_center_size(at, Vec2::new(26.0, 34.0));
        self.plate(BRASS, body, 6.0, 0.76);
        self.plate(LAMPLIGHT, body.inflate(-4.0), 4.0, 0.77);
        let bright = Color::srgb(1.0, 0.93, 0.74);
        self.plate(bright, body.inflate(-8.0), 2.0, 0.78);
    }

    /// The pictures of all books in a row. Those with a solved page are lit.
    pub(super) fn history_row(&mut self, row: Rect) {
        let step = (row.width() - row.height()) / (VOLUMES.len() - 1) as f32;
        for volume in 0..VOLUMES.len() {
            let x = row.min.x + row.height() / 2.0 + volume as f32 * step;
            let at = Vec2::new(x, row.center().y);
            let place = Rect::from_center_size(at, Vec2::splat(row.height()));
            let solved = self.book.volume_progress(volume).0 > 0;
            let ink = self.look.trim.with_alpha(if solved { 0.95 } else { 0.35 });
            self.emblem(volume, place, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances_are_shares() {
        let all: Vec<f32> = (0..500).map(|i| chance(i, i % 7, 3)).collect();
        assert!(all.iter().all(|share| (0.0..=1.0).contains(share)));
        let average = all.iter().sum::<f32>() / 500.0;
        assert!((average - 0.5).abs() < 0.06, "{average}");
        // No two shelves look the same.
        let shelf = |salt| [1, 2, 3, 4].map(|i| chance(i, salt, 1));
        assert!((1..80).all(|salt| shelf(salt) != shelf(0)));
    }
}
