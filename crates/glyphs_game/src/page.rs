//! Draws the open page of the puzzle book.

use bevy::{prelude::*, sprite::Anchor, text::TextBounds};
use glyphs_core::{Block, Cell, Colour, Goal, Line, Want};

use crate::{
    Area, Book, Pointer,
    book::ObviousLines,
    eras::ERAS,
    layout::{Button, Layout, PENCIL_SIZE, TREE_FOOTER},
};

pub const DESK: Color = Color::srgb(0.23, 0.18, 0.15);
const PAPER: Color = Color::srgb(0.95, 0.91, 0.82);
const INK: Color = Color::srgb(0.20, 0.17, 0.15);
const FAINT_INK: Color = Color::srgb(0.42, 0.36, 0.30);
const RED_PENCIL: Color = Color::srgb(0.78, 0.10, 0.10);
const HIGHLIGHT: Color = Color::srgba(0.75, 0.55, 0.25, 0.16);
/// Lies over the grid while the player tests an idea.
const TRACING_PAPER: Color = Color::srgba(0.80, 0.90, 0.95, 0.75);
/// Marks what a lesson is talking about.
const GUIDE: Color = Color::srgb(0.10, 0.42, 0.55);

// What lies above what.
const ON_PAPER: f32 = 1.0;
const MARK: f32 = 2.0;
const LINE: f32 = 3.0;
const TEXT: f32 = 4.0;
const STRIKE: f32 = 4.5;
const BADGE: f32 = 6.0;
/// Added to everything on the settings panel, which covers the page.
const PANEL: f32 = 10.0;

/// Everything that is drawn again when the book or the window changes.
#[derive(Component)]
pub struct Drawing;

#[derive(Component)]
pub enum Highlight {
    Row,
    Column,
}

pub fn spawn_highlights(commands: &mut Commands) {
    for highlight in [Highlight::Row, Highlight::Column] {
        commands.spawn((
            highlight,
            Sprite::from_color(HIGHLIGHT, Vec2::ONE),
            Visibility::Hidden,
        ));
    }
}

pub fn redraw(
    mut commands: Commands,
    book: Res<Book>,
    area: Res<Area>,
    old: Query<Entity, With<Drawing>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let layout = Layout::new(&book, area.0);
    let mut artist = Artist {
        commands,
        book: &book,
        layout,
    };
    artist.shape(PAPER, Vec2::ZERO, artist.layout.page, 0.0, 0.0);
    if book.tree_open() {
        artist.tree();
    } else {
        artist.tracing_paper();
        artist.grid();
        artist.fold();
        artist.marks();
        artist.tile_numbers();
        artist.clues();
        artist.minimap();
        artist.guide();
        artist.words();
        artist.drag_count();
    }
    if book.settings_open {
        artist.settings_panel();
    }
    artist.buttons();
}

struct Artist<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    book: &'a Book,
    layout: Layout,
}

impl Artist<'_, '_, '_> {
    fn grid(&mut self) {
        let Layout {
            width,
            height,
            cell,
            grid,
            first,
            shown,
            ..
        } = self.layout;
        let size = self.layout.size();
        // Every fifth line, and the last one, is thicker to make counting easier.
        let thickness = |i, last| if i % 5 == 0 || i == last { 2.5 } else { 1.0 };
        for i in 0..=shown.0 {
            let at = grid + Vec2::new(i as f32 * cell, -size.y / 2.0);
            self.shape(
                INK,
                at,
                Vec2::new(thickness(first.0 + i, width), size.y),
                LINE,
                0.0,
            );
        }
        for i in 0..=shown.1 {
            let at = grid + Vec2::new(size.x / 2.0, -(i as f32) * cell);
            self.shape(
                INK,
                at,
                Vec2::new(size.x, thickness(first.1 + i, height)),
                LINE,
                0.0,
            );
        }
    }

    /// The line that splits a symmetrical glyph into two matching halves.
    fn fold(&mut self) {
        if !self.book.puzzle().mirrored || self.book.is_solved() {
            return;
        }
        for dash in self.layout.fold() {
            self.shape(GUIDE, dash.center(), dash.size(), LINE + 0.2, 0.0);
        }
    }

    fn tracing_paper(&mut self) {
        if self.book.board().is_tracing() {
            let middle = self.layout.grid + self.layout.size() * Vec2::new(0.5, -0.5);
            let sheet = Rect::from_center_size(middle, self.layout.size() + 12.0);
            self.shape(TRACING_PAPER, middle, sheet.size(), 0.5, 0.0);
            self.frame(GUIDE, sheet, 2.0, 0.6);
        }
    }

    /// Shows the length of the block being drawn, so the player does not have to count it.
    fn drag_count(&mut self) {
        let Some(((x, y), count)) = self.book.board().drag_count() else {
            return;
        };
        if !self.layout.shows((x, y)) {
            return;
        }
        // Up and to the left, clear of the mouse arrow, except where that would cover a clue.
        let side = Vec2::new(
            if x == self.layout.first.0 { 1.0 } else { -1.0 },
            if y == self.layout.first.1 { -1.0 } else { 1.0 },
        );
        let at = self.layout.centre(x, y) + side * (self.layout.cell / 2.0 + 10.0);
        let size = Vec2::new(34.0, 26.0);
        self.shape(PAPER, at, size + 4.0, BADGE, 0.0);
        self.shape(GUIDE, at, size, BADGE + 0.1, 0.0);
        self.text_at(&count.to_string(), 17.0, PAPER, at, BADGE + 0.2);
    }

    fn marks(&mut self) {
        // Crosses are notes, so the finished picture is shown without them.
        let solved = self.book.is_solved();
        let numbers = self.layout.tile_numbers();
        for y in self.layout.rows() {
            for x in self.layout.columns() {
                match self.book.board().cell(x, y) {
                    Cell::Filled(colour) => self.fill(x, y, colour),
                    Cell::Crossed if !solved => self.cross(x, y, &numbers),
                    _ => {}
                }
            }
        }
    }

    /// Small numbers every five tiles, so players do not have to keep counting.
    fn tile_numbers(&mut self) {
        // Like the crosses, they are left out of the finished picture.
        if self.book.is_solved() {
            return;
        }
        let size = self.layout.tile_number_size();
        for (number, (x, y), at) in self.layout.tile_numbers() {
            let board = self.book.board();
            let filled = matches!(board.cell(x, y), Cell::Filled(_)) && !board.is_traced(x, y);
            let ink = if filled { PAPER } else { INK.with_alpha(0.8) };
            self.text(&number.to_string(), size, ink, at);
        }
    }

    fn fill(&mut self, x: usize, y: usize, colour: Colour) {
        let (centre, cell) = (self.layout.centre(x, y), self.layout.cell);
        // Traced marks are smaller and paler until they are kept.
        let traced = self.book.board().is_traced(x, y);
        let (strength, share) = if traced { (0.45, 0.66) } else { (0.8, 0.92) };
        let shade = self.shade(colour).with_alpha(strength);
        for layer in 0..2 {
            let shift = Vec2::new(wobble(x, y, layer + 2), wobble(x, y, layer + 4)) * cell / 48.0;
            let turn = wobble(x, y, layer) * 0.035;
            self.shape(shade, centre + shift, Vec2::splat(cell * share), MARK, turn);
        }
        if self.book.board().is_find(x, y) && !self.book.is_solved() {
            // Finds are solid and framed, so they do not look like the player's own marks.
            self.shape(
                self.shade(colour),
                centre,
                Vec2::splat(cell * 0.92),
                MARK + 0.3,
                0.0,
            );
            let inside = Rect::from_center_size(centre, Vec2::splat(cell * 0.72));
            self.frame(PAPER, inside, (cell * 0.05).max(1.5), MARK + 0.4);
        }
        self.symbol(colour, centre, cell * 0.14, MARK + 0.5);
    }

    fn cross(&mut self, x: usize, y: usize, numbers: &[(usize, (usize, usize), Vec2)]) {
        let (mut centre, mut length) = (self.layout.centre(x, y), self.layout.cell * 0.5);
        if self.layout.cell < 40.0 {
            // Small tiles need room for their counting number: shrink, and move away from it.
            for (_, _, at) in numbers.iter().filter(|(_, tile, _)| *tile == (x, y)) {
                length = self.layout.cell * 0.32;
                centre -= (*at - self.layout.centre(x, y)).signum() * self.layout.cell * 0.16;
            }
        }
        let ink = if self.book.board().is_traced(x, y) {
            GUIDE
        } else {
            FAINT_INK
        };
        for (salt, angle) in [(6, 45.0_f32), (7, -45.0)] {
            let turn = angle.to_radians() + wobble(x, y, salt) * 0.12;
            let size = Vec2::new(length, 2.0);
            self.shape(ink, centre, size, MARK, turn);
        }
    }

    fn clues(&mut self) {
        let (puzzle, board) = (self.book.puzzle(), self.book.board());
        let beside = self.layout.clue_step / 2.0 + 8.0;
        for y in self.layout.rows() {
            let last = Vec2::new(self.layout.grid.x - beside, self.layout.centre(0, y).y);
            let clue = &puzzle.row_clues[y];
            self.clue(
                clue,
                board.row_possible(y),
                &board.row_finished(y),
                last,
                Vec2::NEG_X,
            );
        }
        for x in self.layout.columns() {
            let last = Vec2::new(self.layout.centre(x, 0).x, self.layout.grid.y + beside);
            let clue = &puzzle.column_clues[x];
            self.clue(
                clue,
                board.column_possible(x),
                &board.column_finished(x),
                last,
                Vec2::Y,
            );
        }
    }

    /// Writes a clue so that its last number is at `last` and earlier ones lead away from the grid.
    fn clue(&mut self, clue: &[Block], possible: bool, finished: &[bool], last: Vec2, away: Vec2) {
        let step = self.layout.clue_step;
        let in_colour = self.book.puzzle().colours.len() > 1;
        let font = step * 0.78;
        if clue.is_empty() {
            self.text("0", font, if possible { INK } else { RED_PENCIL }, last);
        }
        for (place, (block, &finished)) in clue.iter().zip(finished).rev().enumerate() {
            let at = last + away * step * place as f32;
            let fade = if finished { 0.6 } else { 1.0 };
            let (ink, size, lift) = if in_colour {
                // The number sits on a chip of its colour, above that colour's symbol.
                let chip = self
                    .shade(block.colour)
                    .with_alpha(if finished { 0.3 } else { 1.0 });
                let number = if finished { INK } else { PAPER };
                self.shape(chip, at, Vec2::splat(step * 0.9), MARK, 0.0);
                self.symbol(
                    block.colour,
                    at - Vec2::new(0.0, step * 0.3),
                    step * 0.11,
                    LINE,
                );
                if block.colour > 0 {
                    (number, step * 0.63, step * 0.11)
                } else {
                    (number, font, 0.0)
                }
            } else {
                (
                    if possible { INK } else { RED_PENCIL }.with_alpha(fade),
                    font,
                    0.0,
                )
            };
            self.text(
                &block.length.to_string(),
                size,
                ink,
                at + Vec2::new(0.0, lift),
            );
            if finished {
                self.shape(INK, at, Vec2::new(step * 0.85, 1.5), STRIKE, 0.6);
            }
        }
        if !possible {
            // A quiet pencil line along the whole clue. Colour alone would not be enough.
            let length = step * clue.len().max(1) as f32;
            let middle = last + away * (length - step) / 2.0;
            let (offset, size) = if away.x == 0.0 {
                (Vec2::new(step * 0.58, 0.0), Vec2::new(3.0, length))
            } else {
                (Vec2::new(0.0, -step * 0.58), Vec2::new(length, 3.0))
            };
            self.shape(RED_PENCIL, middle + offset, size, STRIKE, lean(clue.len()));
        }
    }

    /// Each colour is also marked by a number of dots: none for the first, then one, two, three.
    fn symbol(&mut self, colour: Colour, at: Vec2, dot: f32, height: f32) {
        for i in 0..colour {
            let offset = (f32::from(i) - f32::from(colour - 1) / 2.0) * dot * 1.9;
            let at = at + Vec2::new(offset, 0.0);
            self.shape(
                PAPER,
                at,
                Vec2::splat(dot),
                height,
                std::f32::consts::FRAC_PI_4,
            );
        }
    }

    /// The whole picture so far, with a frame around the part that is shown.
    fn minimap(&mut self) {
        let Some(map) = self.layout.minimap else {
            return;
        };
        let scale = map.width() / self.layout.width as f32;
        let place = |x: f32, y: f32| Vec2::new(map.min.x + x * scale, map.max.y - y * scale);
        self.frame(FAINT_INK, map, 1.0, ON_PAPER);
        for y in 0..self.layout.height {
            for x in 0..self.layout.width {
                if let Cell::Filled(colour) = self.book.board().cell(x, y) {
                    let at = place(x as f32 + 0.5, y as f32 + 0.5);
                    self.shape(self.shade(colour), at, Vec2::splat(scale + 0.1), MARK, 0.0);
                }
            }
        }
        if !self.layout.shows_everything() {
            let (first, shown) = (self.layout.first, self.layout.shown);
            let a = place(first.0 as f32, first.1 as f32);
            let b = place((first.0 + shown.0) as f32, (first.1 + shown.1) as f32);
            self.frame(RED_PENCIL, Rect::from_corners(a, b), 2.0, LINE);
        }
    }

    /// Points at the cells or buttons that the lesson is asking about.
    fn guide(&mut self) {
        let Some(step) = self.book.step() else {
            return;
        };
        match &step.goal {
            Goal::Mark { line, cells, want } => {
                for (i, &(x, y)) in cells.iter().enumerate() {
                    if !self.layout.shows((x, y)) {
                        continue;
                    }
                    let cell = self.book.board().cell(x, y);
                    let done = match want {
                        Want::Filled(colours) => cell == Cell::Filled(colours[i]),
                        Want::Crossed => cell == Cell::Crossed,
                        Want::NotFilled => !matches!(cell, Cell::Filled(_)),
                    };
                    let size = Vec2::splat(self.layout.cell);
                    let rect = Rect::from_center_size(self.layout.centre(x, y), size - 5.0);
                    self.frame(GUIDE, rect, 3.0, LINE);
                    if !done {
                        self.shape(
                            GUIDE.with_alpha(0.18),
                            rect.center(),
                            rect.size(),
                            ON_PAPER,
                            0.0,
                        );
                    }
                }
                // Also frame the clue of the line.
                let (grid, cell, area) =
                    (self.layout.grid, self.layout.cell, self.layout.puzzle_area);
                let clue = match *line {
                    Line::Row(y) if self.layout.rows().contains(&y) => {
                        let middle = self.layout.centre(0, y).y;
                        Rect::new(
                            area.min.x,
                            middle - cell / 2.0,
                            grid.x - 4.0,
                            middle + cell / 2.0,
                        )
                    }
                    Line::Column(x) if self.layout.columns().contains(&x) => {
                        let middle = self.layout.centre(x, 0).x;
                        Rect::new(
                            middle - cell / 2.0,
                            grid.y + 4.0,
                            middle + cell / 2.0,
                            area.max.y,
                        )
                    }
                    _ => return,
                };
                self.shape(
                    GUIDE.with_alpha(0.18),
                    clue.center(),
                    clue.size(),
                    ON_PAPER,
                    0.0,
                );
            }
            Goal::Pencil(colour) => self.point_at(Button::Pencil(*colour)),
            Goal::Zoom => {
                self.point_at(Button::ZoomIn);
                self.point_at(Button::ZoomOut);
            }
            Goal::LookAround => {
                if let Some(map) = self.layout.minimap {
                    self.frame(GUIDE, map.inflate(3.0), 3.0, LINE);
                }
            }
            Goal::Trace => self.point_at(Button::StartTracing),
            Goal::Finish => {}
        }
    }

    fn point_at(&mut self, button: Button) {
        if let Some(rect) = self.layout.button(button) {
            self.frame(GUIDE, rect.inflate(4.0), 3.0, LINE);
        }
    }

    fn words(&mut self) {
        let (book, puzzle, solved) = (self.book, self.book.puzzle(), self.book.is_solved());
        // The name would give the picture away, so it only appears at the end.
        let title = if solved {
            &puzzle.name
        } else {
            book.era().name
        };
        let at = self.layout.title;
        self.text(title, 30.0, INK, at);
        let count = format!("Page {} of {}", book.page_number(), book.page_count());
        let (count, ink) = if book.save_failed {
            (format!("{count} - not saved!"), RED_PENCIL)
        } else {
            (count, FAINT_INK)
        };
        self.text(&count, 15.0, ink, at - Vec2::new(0.0, 32.0));

        let mut note = puzzle.note.clone();
        let new_eras = book.new_eras();
        if !new_eras.is_empty() {
            note += &format!(
                "\nNew on the tree: {}. Press E to see it.",
                new_eras.join(", ")
            );
        }
        let words = match book.step() {
            _ if solved => note.as_str(),
            Some(step) => step.text.as_str(),
            None if book.board().is_tracing() => {
                "You are drawing on tracing paper. Keep your idea, or discard it to go back."
            }
            None if puzzle.mirrored => {
                "This glyph is symmetrical. The two sides of the dashed fold match."
            }
            None => "",
        };
        let ink = if book.step().is_some() { GUIDE } else { INK };
        self.paragraph(words, ink, self.layout.words);

        let asking = book.asks_to_restart();
        let ink = if asking { RED_PENCIL } else { FAINT_INK };
        let controls = match (solved, self.layout.controls_stacked) {
            (true, true) if asking => "Erase this picture?\nR: yes, start again   Esc: no",
            (true, false) if asking => "Erase this picture?  R yes, start again  Esc no",
            (true, _) => "R  start again",
            (false, true) => {
                "Left-click or F: fill\nRight-click or X: cross\n\
                 Hold and move to drag\nZ: undo   Y: redo"
            }
            (false, false) => "Left/F fill  Right/X cross  hold to drag  Z undo  Y redo",
        };
        self.text(controls, 14.0, ink, self.layout.controls);
    }

    fn paragraph(&mut self, words: &str, ink: Color, area: Rect) {
        self.commands.spawn((
            Drawing,
            Text2d::new(words),
            TextFont::from_font_size(16.0),
            TextColor(ink),
            TextLayout::justify(Justify::Center),
            TextBounds::new_horizontal(area.width()),
            Anchor::TOP_CENTER,
            Transform::from_xyz(area.center().x, area.max.y, TEXT),
        ));
    }

    /// The history tree, where the player chooses an era.
    fn tree(&mut self) {
        let (book, page) = (self.book, self.layout.page);
        let top = page.y / 2.0 - 38.0;
        self.text("Glyphs of Time", 32.0, INK, Vec2::new(0.0, top));
        let (line, ink) = if book.save_failed {
            ("Your progress is not saved!", RED_PENCIL)
        } else {
            ("Choose an era", FAINT_INK)
        };
        self.text(line, 15.0, ink, Vec2::new(0.0, top - 32.0));

        for (era, content) in ERAS.iter().enumerate() {
            let card = self.layout.era_cards[era];
            for parent in content.parents() {
                let from = self.layout.era_cards[parent];
                self.link(from, card, book.is_unlocked(era));
            }
            self.era_card(era, card);
        }
        let words = Rect::new(
            -page.x / 2.0 + 30.0,
            -page.y / 2.0 + 60.0,
            page.x / 2.0 - 30.0,
            -page.y / 2.0 + TREE_FOOTER + 4.0,
        );
        self.paragraph(&book.about_era(book.chosen_era()), INK, words);
    }

    /// A line between two eras, dashed until the later one is open.
    fn link(&mut self, from: Rect, to: Rect, open: bool) {
        let wide = to.center().x - from.center().x > from.width();
        let (start, end) = if wide {
            (
                Vec2::new(from.max.x, from.center().y),
                Vec2::new(to.min.x, to.center().y),
            )
        } else {
            (
                Vec2::new(from.center().x, from.min.y),
                Vec2::new(to.center().x, to.max.y),
            )
        };
        let way = end - start;
        let turn = way.to_angle();
        if open {
            let size = Vec2::new(way.length(), 3.0);
            self.shape(INK, (start + end) / 2.0, size, ON_PAPER, turn);
            return;
        }
        let dashes = (way.length() / 12.0).round().max(1.0);
        for i in 0..dashes as usize {
            let at = start + way * ((i as f32 + 0.5) / dashes);
            self.shape(FAINT_INK, at, Vec2::new(6.0, 2.0), ON_PAPER, turn);
        }
    }

    fn era_card(&mut self, era: usize, card: Rect) {
        let (content, open) = (&ERAS[era], self.book.is_unlocked(era));
        let playable = open && !content.pages.is_empty();
        let ink = if playable { INK } else { FAINT_INK };
        self.shape(PAPER, card.center(), card.size(), MARK, 0.0);
        if playable {
            self.shape(HIGHLIGHT, card.center(), card.size(), MARK + 0.1, 0.0);
        }
        if era == self.book.chosen_era() {
            self.frame(GUIDE, card, 4.0, LINE);
        } else {
            self.frame(ink, card, if playable { 2.0 } else { 1.0 }, LINE);
        }
        let (middle, top) = (card.center().x, card.max.y);
        self.text(content.age, 12.0, FAINT_INK, Vec2::new(middle, top - 16.0));
        self.text(content.name, 18.0, ink, Vec2::new(middle, top - 37.0));

        // One tile for each page, filled when it is solved.
        let solved = self.book.solved_pages(era);
        let step = ((card.width() - 20.0) / solved.len().max(1) as f32).min(18.0);
        for (i, &done) in solved.iter().enumerate() {
            let offset = (i as f32 - (solved.len() - 1) as f32 / 2.0) * step;
            let tile = Rect::from_center_size(
                Vec2::new(middle + offset, top - 61.0),
                Vec2::splat(step * 0.72),
            );
            self.frame(ink, tile, 1.0, LINE);
            if done {
                self.shape(ink, tile.center(), tile.size(), LINE, 0.0);
            }
        }
        let count = solved.iter().filter(|done| **done).count();
        let state = match (content.pages.is_empty(), open) {
            (true, _) => "Coming later".into(),
            (false, false) => "Locked".into(),
            (false, true) => format!("{count} of {} solved", solved.len()),
        };
        self.text(&state, 13.0, ink, Vec2::new(middle, top - 84.0));
    }

    fn settings_panel(&mut self) {
        let panel = self.layout.settings_panel;
        self.shape(
            DESK.with_alpha(0.6),
            Vec2::ZERO,
            self.layout.page,
            PANEL - 1.0,
            0.0,
        );
        self.shape(PAPER, panel.center(), panel.size(), PANEL, 0.0);
        self.frame(INK, panel, 2.0, PANEL + 0.5);
        let at = Vec2::new(panel.center().x, panel.max.y - 36.0);
        self.text_at("Settings", 26.0, INK, at, PANEL + TEXT);
    }

    fn buttons(&mut self) {
        let base = if self.book.settings_open { PANEL } else { 0.0 };
        for (button, rect) in self.layout.buttons.clone() {
            let label = match button {
                Button::Pencil(colour) => {
                    self.pencil(colour, rect);
                    continue;
                }
                Button::PreviousPage => "Back (B)".into(),
                Button::NextPage => "Next (N)".into(),
                Button::ZoomIn => "+".into(),
                Button::ZoomOut => "-".into(),
                Button::FillObvious => "Fill obvious (O)".into(),
                Button::StartTracing => "Trace (T)".into(),
                Button::KeepTracing => "Keep (Enter)".into(),
                Button::DiscardTracing => "Discard (Esc)".into(),
                Button::Era(_) => continue,
                Button::Eras if self.book.tree_open() => "Back to page (E)".into(),
                Button::Eras => "Eras (E)".into(),
                Button::Settings if self.book.settings_open => "Done (S)".into(),
                Button::Settings => "Settings (S)".into(),
                Button::AutoCross => {
                    let state = if self.book.auto_cross() { "on" } else { "off" };
                    format!("1  Cross out finished lines: {state}")
                }
                Button::ObviousLines => {
                    let state = match self.book.obvious_lines() {
                        ObviousLines::Leave => "leave to me",
                        ObviousLines::Offer => "offer to fill",
                        ObviousLines::Fill => "fill on new pages",
                    };
                    format!("2  Obvious lines: {state}")
                }
            };
            self.frame(FAINT_INK, rect, 1.5, base + ON_PAPER);
            self.text_at(&label, 15.0, INK, rect.center(), base + TEXT);
        }
    }

    fn pencil(&mut self, colour: Colour, rect: Rect) {
        let at = rect.center();
        if colour == self.book.pencil() {
            self.frame(INK, rect, 3.0, ON_PAPER);
        }
        self.shape(self.shade(colour), at, Vec2::splat(PENCIL_SIZE), MARK, 0.0);
        self.symbol(colour, at + Vec2::new(0.0, 9.0), 6.0, LINE);
        self.text(
            &(colour + 1).to_string(),
            15.0,
            PAPER,
            at - Vec2::new(0.0, 6.0),
        );
    }

    fn shade(&self, colour: Colour) -> Color {
        let [r, g, b] = self.book.puzzle().colours[usize::from(colour)].rgb;
        Color::srgb_u8(r, g, b)
    }

    fn frame(&mut self, colour: Color, rect: Rect, thickness: f32, height: f32) {
        let (middle, size) = (rect.center(), rect.size());
        for side in [-0.5, 0.5] {
            let across = Vec2::new(size.x + thickness, thickness);
            self.shape(
                colour,
                middle + Vec2::new(0.0, size.y * side),
                across,
                height,
                0.0,
            );
            let along = Vec2::new(thickness, size.y + thickness);
            self.shape(
                colour,
                middle + Vec2::new(size.x * side, 0.0),
                along,
                height,
                0.0,
            );
        }
    }

    fn shape(&mut self, colour: Color, at: Vec2, size: Vec2, height: f32, turn: f32) {
        self.commands.spawn((
            Drawing,
            Sprite::from_color(colour, size),
            Transform::from_translation(at.extend(height))
                .with_rotation(Quat::from_rotation_z(turn)),
        ));
    }

    fn text(&mut self, text: &str, size: f32, colour: Color, at: Vec2) {
        self.text_at(text, size, colour, at, TEXT);
    }

    fn text_at(&mut self, text: &str, size: f32, colour: Color, at: Vec2, height: f32) {
        self.commands.spawn((
            Drawing,
            Text2d::new(text),
            TextFont::from_font_size(size),
            TextColor(colour),
            TextLayout::justify(Justify::Center),
            Transform::from_translation(at.extend(height)),
        ));
    }
}

/// How far the pencil line along a clue is turned. Long lines are straighter, so that they do not
/// reach the clue next to them.
fn lean(numbers: usize) -> f32 {
    (0.1 / numbers.max(1) as f32).min(0.03)
}

/// A steady "random" number from -1 to 1, so each mark looks hand-drawn but never flickers.
fn wobble(x: usize, y: usize, salt: usize) -> f32 {
    let mixed = (x * 73 + y * 151 + salt * 283 + 17).wrapping_mul(2_654_435_761) >> 8;
    (mixed % 1000) as f32 / 500.0 - 1.0
}

pub fn move_highlight(
    book: Res<Book>,
    area: Res<Area>,
    pointer: Res<Pointer>,
    mut highlights: Query<(&Highlight, &mut Transform, &mut Visibility)>,
) {
    if !book.is_changed() && !area.is_changed() && !pointer.is_changed() {
        return;
    }
    let layout = Layout::new(&book, area.0);
    let middle = layout.grid + layout.size() * Vec2::new(0.5, -0.5);
    let cell = pointer
        .0
        .filter(|&cell| layout.shows(cell) && !book.is_solved() && !book.tree_open());
    for (highlight, mut transform, mut visibility) in &mut highlights {
        let Some((x, y)) = cell else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        let cell = layout.centre(x, y);
        let (at, size) = match highlight {
            Highlight::Row => (
                Vec2::new(middle.x, cell.y),
                Vec2::new(layout.size().x, layout.cell),
            ),
            Highlight::Column => (
                Vec2::new(cell.x, middle.y),
                Vec2::new(layout.cell, layout.size().y),
            ),
        };
        *transform = Transform::from_translation(at.extend(ON_PAPER)).with_scale(size.extend(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pencil_lines_stay_beside_their_own_clue() {
        for numbers in 0..=30 {
            let sideways = lean(numbers).sin() * numbers as f32;
            assert!(lean(numbers) > 0.0 && sideways <= 0.101, "{numbers}");
        }
    }
}
