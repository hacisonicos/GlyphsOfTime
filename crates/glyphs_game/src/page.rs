//! Draws the open page of the puzzle book.

use bevy::{prelude::*, sprite::Anchor, text::TextBounds};
use glyphs_core::{Block, Cell, Colour, Goal, Line, SIGNS, Sign, Want};

use crate::{
    Area, Book, Hover, Pointer,
    book::{Panel, Screen, Slot},
    icons::icon,
    layout::{Button, Layout, TIP_PAD, WORDS},
    shelf::{Fonts, Look},
    turn::{self, Leaf, Leaving, Turn},
};

mod library;
mod menu;
mod plates;
mod room;
mod tablet;

const RED_PENCIL: Color = Color::srgb(0.78, 0.10, 0.10);
/// Lies over the grid while the player tests an idea.
const TRACING_PAPER: Color = Color::srgba(0.80, 0.90, 0.95, 0.75);
/// For the signs of the player, which must not look like marks.
const THOUGHT: Color = Color::srgb(0.45, 0.24, 0.58);
/// Marks what a lesson is talking about.
const GUIDE: Color = Color::srgb(0.10, 0.42, 0.55);

// What lies above what.
const ON_PAPER: f32 = 1.0;
const MARK: f32 = 2.0;
const LINE: f32 = 3.0;
const TEXT: f32 = 4.0;
const STRIKE: f32 = 4.5;
const BADGE: f32 = 6.0;
/// Added to everything on a panel or menu, which covers the page.
const PANEL: f32 = 10.0;

/// Everything that is drawn again when the book or the window changes.
#[derive(Component)]
pub struct Drawing(pub Part);

/// What a drawing belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Page,
    /// The cover of a book while it opens.
    Cover,
    /// The empty place on the shelf that this book leaves.
    Gap,
    /// A panel or menu over the page, which is put away before the page turns.
    Panel,
}

/// The line with the time and the number of moves.
#[derive(Component)]
pub struct Clock;

#[derive(Component)]
pub enum Highlight {
    Row,
    Column,
}

pub fn spawn_highlights(commands: &mut Commands) {
    for highlight in [Highlight::Row, Highlight::Column] {
        commands.spawn((
            highlight,
            Sprite::from_color(Color::NONE, Vec2::ONE),
            Visibility::Hidden,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn redraw(
    mut commands: Commands,
    book: Res<Book>,
    area: Res<Area>,
    mut desk: ResMut<ClearColor>,
    fonts: Res<Fonts>,
    mut turn: ResMut<Turn>,
    old: Query<(Entity, &Drawing, Has<Leaving>)>,
    leaves: Query<Entity, With<Leaf>>,
) {
    turn::settle(&mut commands, &old, &leaves);
    let turns = turn.go_to(&book, (desk.0, book.look().desk));
    for (entity, drawing, leaving) in &old {
        if leaving || drawing.0 != Part::Page {
            continue;
        }
        if turns {
            // The old page is still needed until the turn is over.
            commands.entity(entity).insert(Leaving).remove::<Clock>();
        } else {
            commands.entity(entity).despawn();
        }
    }
    let layout = Layout::new(&book, area.0);
    let mut artist = Artist {
        commands,
        book: &book,
        look: book.look(),
        part: Part::Page,
        fonts: &fonts,
        layout,
    };
    desk.0 = artist.look.desk;
    match book.screen() {
        Screen::Title => artist.doors(),
        Screen::Menu => artist.main_menu(),
        Screen::Shelf => artist.shelf(),
        Screen::Chapters => artist.chapters(),
        Screen::Page => artist.puzzle_page(),
    }
    artist.panel();
    artist.buttons();
    let page = Rect::from_center_size(Vec2::ZERO, artist.layout.page);
    if let Some((volume, sheet)) = turn.cover(page) {
        artist.loose_cover(volume, sheet);
    }
}

struct Artist<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    book: &'a Book,
    look: &'static Look,
    fonts: &'a Fonts,
    part: Part,
    layout: Layout,
}

impl Artist<'_, '_, '_> {
    fn puzzle_page(&mut self) {
        let page = Rect::from_center_size(Vec2::ZERO, self.layout.page);
        self.shape(self.look.paper, Vec2::ZERO, page.size(), 0.0, 0.0);
        self.border(page);
        self.tracing_paper();
        self.grid();
        self.fold();
        self.marks();
        self.tile_numbers();
        self.clues();
        self.minimap();
        self.guide();
        self.words();
        self.tip();
        self.drag_count();
    }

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
                self.look.ink,
                at,
                Vec2::new(thickness(first.0 + i, width), size.y),
                LINE,
                0.0,
            );
        }
        for i in 0..=shown.1 {
            let at = grid + Vec2::new(size.x / 2.0, -(i as f32) * cell);
            self.shape(
                self.look.ink,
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
        self.shape(self.look.paper, at, size + 4.0, BADGE, 0.0);
        self.shape(GUIDE, at, size, BADGE + 0.1, 0.0);
        self.text_at(&count.to_string(), 17.0, self.look.paper, at, BADGE + 0.2);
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
                    Cell::Empty if !solved => self.sign(x, y, &numbers),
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
            let ink = if filled {
                self.look.paper
            } else {
                self.look.ink.with_alpha(0.8)
            };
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
            self.frame(self.look.paper, inside, (cell * 0.05).max(1.5), MARK + 0.4);
        }
        // The finished picture is shown without them.
        if self.book.puzzle().colours.len() > 1 && !self.book.is_solved() {
            // Four dots only fit in a row if they are smaller.
            let dot = if colour == 3 { 0.11 } else { 0.14 };
            self.symbol(colour, centre, cell * dot, MARK + 0.5);
        }
    }

    /// Where to draw in a tile and how much smaller, to leave room for its counting number.
    fn beside_number(
        &self,
        x: usize,
        y: usize,
        numbers: &[(usize, (usize, usize), Vec2)],
    ) -> (Vec2, f32) {
        let (mut centre, mut share) = (self.layout.centre(x, y), 1.0);
        if self.layout.cell < 40.0 {
            for (_, _, at) in numbers.iter().filter(|(_, tile, _)| *tile == (x, y)) {
                share = 0.64;
                centre -= (*at - self.layout.centre(x, y)).signum() * self.layout.cell * 0.16;
            }
        }
        (centre, share)
    }

    /// A note of the player to themself.
    fn sign(&mut self, x: usize, y: usize, numbers: &[(usize, (usize, usize), Vec2)]) {
        let Some(sign) = self.book.board().sign(x, y) else {
            return;
        };
        let (centre, share) = self.beside_number(x, y, numbers);
        let traced = self.book.board().is_traced(x, y);
        let ink = THOUGHT.with_alpha(if traced { 0.65 } else { 1.0 });
        let size = self.layout.cell * 0.56 * share.max(0.8);
        self.text(SIGNS[usize::from(sign)], size, ink, centre);
    }

    fn cross(&mut self, x: usize, y: usize, numbers: &[(usize, (usize, usize), Vec2)]) {
        let (centre, share) = self.beside_number(x, y, numbers);
        let length = self.layout.cell * 0.5 * share;
        let ink = if self.book.board().is_traced(x, y) {
            GUIDE
        } else {
            self.look.faint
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
            self.text(
                "0",
                font,
                if possible { self.look.ink } else { RED_PENCIL },
                last,
            );
        }
        for (place, (block, &finished)) in clue.iter().zip(finished).rev().enumerate() {
            let at = last + away * step * place as f32;
            let fade = if finished { 0.6 } else { 1.0 };
            let (ink, size, lift) = if in_colour {
                // The number sits on a chip of its colour, above that colour's symbol.
                let chip = self
                    .shade(block.colour)
                    .with_alpha(if finished { 0.3 } else { 1.0 });
                let number = if finished {
                    self.look.ink
                } else {
                    self.look.paper
                };
                self.shape(chip, at, Vec2::splat(step * 0.9), MARK, 0.0);
                self.symbol(
                    block.colour,
                    at - Vec2::new(0.0, step * 0.3),
                    step * 0.11,
                    LINE,
                );
                (number, step * 0.63, step * 0.11)
            } else {
                (
                    if possible { self.look.ink } else { RED_PENCIL }.with_alpha(fade),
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
                self.shape(self.look.ink, at, Vec2::new(step * 0.85, 1.5), STRIKE, 0.6);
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

    /// Each colour is also marked by dots: as many as the number of its key.
    fn symbol(&mut self, colour: Colour, at: Vec2, dot: f32, height: f32) {
        for i in 0..=colour {
            let offset = (f32::from(i) - f32::from(colour) / 2.0) * dot * 1.9;
            let at = at + Vec2::new(offset, 0.0);
            self.shape(
                self.look.paper,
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
        self.frame(self.look.faint, map, 1.0, ON_PAPER);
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
            Goal::Sign => self.point_at(Button::Notes),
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
        self.title(title, 24.0, self.look.ink, at, self.look);
        let ink = if book.save_failed {
            RED_PENCIL
        } else {
            self.look.faint
        };
        self.commands.spawn((
            Drawing(self.part),
            Clock,
            Text2d::new(progress(book)),
            TextFont::from_font_size(14.0),
            TextColor(ink),
            Transform::from_translation((at - Vec2::new(0.0, 31.0)).extend(TEXT)),
        ));
        for rule in self.layout.rules.clone() {
            self.shape(
                self.look.faint.with_alpha(0.4),
                rule.center(),
                rule.size(),
                ON_PAPER,
                0.0,
            );
        }
    }

    fn tip(&mut self) {
        let Some(tip) = self.layout.tip.clone() else {
            return;
        };
        let inside = tip.rect.inflate(-TIP_PAD);
        if self.book.has_lesson() {
            // Only words, to leave all attention to the puzzle.
            self.paragraph(&tip.text, self.look.ink, inside);
        } else {
            self.tablet(tip.rect, PANEL + ON_PAPER);
            self.lines_of_text(&tip.text, self.look.ink, inside, PANEL + TEXT);
        }
    }

    /// Text that starts at the left, for tips and panels.
    fn lines_of_text(&mut self, words: &str, ink: Color, area: Rect, height: f32) {
        self.commands.spawn((
            Drawing(self.part),
            Text2d::new(words),
            TextFont::from_font_size(WORDS),
            TextColor(ink),
            TextBounds::new_horizontal(area.width()),
            Anchor::TOP_LEFT,
            Transform::from_xyz(area.min.x, area.max.y, height),
        ));
    }

    fn paragraph(&mut self, words: &str, ink: Color, area: Rect) {
        self.paragraph_at(words, ink, area, TEXT);
    }

    fn paragraph_at(&mut self, words: &str, ink: Color, area: Rect, height: f32) {
        self.commands.spawn((
            Drawing(self.part),
            Text2d::new(words),
            TextFont::from_font_size(WORDS),
            TextColor(ink),
            TextLayout::justify(Justify::Center),
            TextBounds::new_horizontal(area.width()),
            Anchor::TOP_CENTER,
            Transform::from_xyz(area.center().x, area.max.y, height),
        ));
    }

    fn panel(&mut self) {
        self.part = Part::Panel;
        self.panel_or_menu();
        self.part = Part::Page;
    }

    fn panel_or_menu(&mut self) {
        let (Some(kind), Some(sheet)) = (self.book.panel(), self.layout.panel) else {
            if let Some(menu) = self.layout.menu {
                self.shape(self.look.paper, menu.center(), menu.size(), PANEL, 0.0);
                self.frame(self.look.faint, menu, 1.5, PANEL + 0.5);
            }
            return;
        };
        let shadow = self.look.desk.with_alpha(0.6);
        // The room around the main menu is larger than a page.
        let shaded = match self.book.screen() {
            Screen::Menu => self.layout.library.sheets[0].size(),
            _ => self.layout.page,
        };
        self.shape(shadow, Vec2::ZERO, shaded, PANEL - 1.0, 0.0);
        if kind == Panel::Finished {
            return self.finished(sheet);
        }
        self.sheet(sheet);
        let era = self.book.era();
        let title = match kind {
            Panel::Settings => "Settings",
            Panel::Help => "How to play",
            Panel::Details => era.name,
            Panel::Credits => "Credits",
            Panel::Restart => "Start again?",
            Panel::Erase(_) => "Erase this game?",
            Panel::Finished => return,
        };
        let at = Vec2::new(sheet.center().x, sheet.max.y - 32.0);
        self.title_at(
            title,
            24.0,
            self.look.ink,
            at.extend(PANEL + TEXT),
            self.lettering(),
        );
        let mut inside = sheet.inflate(-28.0);
        inside.max.y = sheet.max.y - 62.0;
        match kind {
            Panel::Settings | Panel::Finished => {}
            Panel::Help => {
                let rows = HELP.map(|(keys, what)| format!("{keys:<19}{what}"));
                let text = rows.join("\n");
                self.lines_of_text(&text, self.look.ink, inside, PANEL + TEXT);
            }
            Panel::Restart => {
                let text = "This erases everything on the page. It cannot be undone.";
                self.lines_of_text(text, RED_PENCIL, inside, PANEL + TEXT);
            }
            Panel::Credits => {
                self.lines_of_text(menu::CREDITS, self.look.ink, inside, PANEL + TEXT);
            }
            Panel::Erase(slot) => {
                let solved = match self.book.slot(slot) {
                    Slot::Game(game) => game.solved,
                    _ => 0,
                };
                let pages = if solved == 1 { "page" } else { "pages" };
                let game = slot + 1;
                let text = format!(
                    "Game {game} has {solved} solved {pages}. Erasing it cannot be undone."
                );
                self.lines_of_text(&text, RED_PENCIL, inside, PANEL + TEXT);
            }
            Panel::Details => {
                let puzzle = self.book.puzzle();
                // Before the page is solved once, the name and the story would give it away.
                let picture = if self.book.is_page_solved(self.book.open_place()) {
                    format!("{}\n{}", puzzle.name, puzzle.note)
                } else {
                    "Solve this page to read the story of its picture.".into()
                };
                let text = format!("{}\n\n{}\n\n{picture}", self.book.volume().name, era.about);
                self.lines_of_text(&text, self.look.ink, inside, PANEL + TEXT);
            }
        }
    }

    fn buttons(&mut self) {
        let on_panel = self.book.panel().is_some();
        for (button, rect) in self.layout.covered.clone() {
            self.button(button, rect, 0.0);
        }
        for (button, rect) in self.layout.buttons.clone() {
            let in_menu = matches!(button, Button::Sign(_) | Button::ClearSigns);
            let base = if on_panel || in_menu { PANEL } else { 0.0 };
            self.part = if base > 0.0 { Part::Panel } else { Part::Page };
            self.button(button, rect, base);
        }
        self.part = Part::Page;
    }

    fn button(&mut self, button: Button, rect: Rect, base: f32) {
        // A button that has nothing to do now stays in its place, but fades.
        let ready = self.book.can_press(button);
        let strength = if ready { 1.0 } else { 0.3 };
        // The shelf is dark, except for the sheets that lie over it.
        let on_wall = self.book.screen() == Screen::Shelf && base == 0.0;
        let ink = if on_wall {
            self.look.trim
        } else {
            self.look.ink
        }
        .with_alpha(strength);
        match button {
            Button::Volume(_) | Button::Era(_) | Button::Page(_) => return,
            Button::Erase(_) => return self.icon(button, rect.center(), self.look.faint, base),
            // The main menu draws its own buttons.
            _ if self.book.screen() == Screen::Menu && base == 0.0 => return,
            Button::Pencil(colour) => return self.pencil(colour, rect, strength),
            Button::Sign(sign) => return self.sign_choice(sign, rect, base),
            Button::Notes => {
                // Shows the sign that is in use, or the first one as an example.
                let picked = self.book.picked_sign();
                if picked.is_some() {
                    self.frame(self.look.ink, rect, 3.0, ON_PAPER);
                }
                let name = SIGNS[usize::from(picked.unwrap_or(0))];
                let violet = THOUGHT.with_alpha(strength);
                let at = rect.center();
                self.text(name, 24.0, violet, at - Vec2::new(9.0, 0.0));
                self.icon(button, at + Vec2::new(14.0, 0.0), ink, base);
                return;
            }
            // There is room for words on a panel.
            _ if !has_words(button) && base == 0.0 => {
                self.icon(button, rect.center(), ink, base);
                return;
            }
            _ => {}
        }
        match button {
            Button::ClearSigns => self.text_at("Clear", 14.0, ink, rect.center(), base + TEXT),
            Button::AutoCross | Button::ObviousLines | Button::Progress | Button::Turning => {
                self.setting(button, rect);
            }
            _ => self.word_button(button, rect, base),
        }
    }

    fn icon(&mut self, button: Button, at: Vec2, ink: Color, base: f32) {
        const HALF: f32 = 11.0;
        const THICK: f32 = 2.2;
        let Some(icon) = icon(button) else {
            return;
        };
        for line in icon.lines {
            for ends in line.windows(2) {
                let (from, to) = (at + ends[0] * HALF, at + ends[1] * HALF);
                let way = to - from;
                let size = Vec2::new(way.length() + THICK * 0.7, THICK);
                self.shape(ink, (from + to) / 2.0, size, base + LINE, way.to_angle());
            }
        }
        for block in icon.blocks {
            let middle = at + block.center() * HALF;
            self.shape(ink, middle, block.size() * HALF, base + LINE, 0.0);
        }
    }

    fn pencil(&mut self, colour: Colour, rect: Rect, strength: f32) {
        let at = rect.center();
        if colour == self.book.pencil() && self.book.picked_sign().is_none() && strength == 1.0 {
            self.frame(self.look.ink, rect.inflate(-1.0), 3.0, ON_PAPER);
        }
        let shade = self.shade(colour).with_alpha(strength);
        self.shape(shade, at, rect.size() - 9.0, MARK, 0.0);
        // Four dots only fit in a row if they are smaller.
        let dot = if colour == 3 { 4.0 } else { 5.0 };
        self.symbol(colour, at + Vec2::new(0.0, 8.0), dot, LINE);
        let number = (colour + 1).to_string();
        self.text(&number, 15.0, self.look.paper, at - Vec2::new(0.0, 6.0));
    }

    fn sign_choice(&mut self, sign: Sign, rect: Rect, base: f32) {
        let at = rect.center();
        if self.book.picked_sign() == Some(sign) {
            self.frame(self.look.ink, rect.inflate(-1.0), 2.0, base + LINE);
        }
        let name = SIGNS[usize::from(sign)];
        let left = at - Vec2::new(8.0, 0.0);
        self.text_at(name, 22.0, THOUGHT, left, base + TEXT);
        let key = sign_key(sign).to_string();
        let right = at + Vec2::new(16.0, 0.0);
        self.text_at(&key, 12.0, self.look.faint, right, base + TEXT);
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
            Drawing(self.part),
            Sprite::from_color(colour, size),
            Transform::from_translation(at.extend(height))
                .with_rotation(Quat::from_rotation_z(turn)),
        ));
    }

    /// Text in the lettering of a book.
    fn title(&mut self, text: &str, size: f32, colour: Color, at: Vec2, look: &Look) {
        self.title_at(text, size, colour, at.extend(TEXT), look);
    }

    fn title_at(&mut self, text: &str, size: f32, colour: Color, at: Vec3, look: &Look) {
        self.commands.spawn((
            Drawing(self.part),
            Text2d::new(text),
            self.fonts.title(look.lettering, size),
            TextColor(colour),
            TextLayout::justify(Justify::Center),
            Transform::from_translation(at),
        ));
    }

    fn text(&mut self, text: &str, size: f32, colour: Color, at: Vec2) {
        self.text_at(text, size, colour, at, TEXT);
    }

    fn text_at(&mut self, text: &str, size: f32, colour: Color, at: Vec2, height: f32) {
        self.commands.spawn((
            Drawing(self.part),
            Text2d::new(text),
            TextFont::from_font_size(size),
            TextColor(colour),
            TextLayout::justify(Justify::Center),
            Transform::from_translation(at.extend(height)),
        ));
    }
}

/// The keys and what they do.
const HELP: [(&str, &str); 16] = [
    ("Left-click, F", "Draw"),
    ("Right-click, X", "Cross out"),
    ("Hold and move", "Draw a line"),
    ("Arrow keys", "Move the cursor"),
    ("1 to 4", "Pick a colour"),
    ("5 to 8", "Pick a note. Notes are only for you"),
    ("C", "Clear all notes"),
    ("Z, Y", "Undo, redo"),
    ("T", "Test an idea on tracing paper"),
    ("Enter, Esc", "Keep the idea, or discard it"),
    ("O", "Fill the obvious lines"),
    ("R", "Start the page again"),
    ("G", "Show or hide a tip or the story"),
    ("+, -, mouse wheel", "Zoom"),
    ("B, N", "Previous page, next page"),
    ("E, D, H, S", "Back, details, help, settings"),
];

/// The number key of a sign. They follow the colours.
fn sign_key(sign: Sign) -> usize {
    usize::from(sign) + glyphs_core::MAX_COLOURS + 1
}

/// Buttons with their name on them. The others have a picture.
fn has_words(button: Button) -> bool {
    matches!(
        button,
        Button::Play
            | Button::Close
            | Button::ConfirmRestart
            | Button::AutoCross
            | Button::ObviousLines
            | Button::Progress
            | Button::Turning
            | Button::Menu
            | Button::ConfirmErase
            | Button::ClearSigns
    )
}

/// What a button does, with its key.
fn name(book: &Book, button: Button) -> String {
    let fixed = match button {
        Button::Pencil(colour) => {
            let name = book.puzzle().colours[usize::from(colour)]
                .name
                .replace('-', " ");
            return format!("{name} ({})", colour + 1);
        }
        Button::Sign(sign) => {
            return format!("{} ({})", SIGNS[usize::from(sign)], sign_key(sign));
        }
        Button::Turning => "Page turning",
        Button::Progress => "Time and moves",
        Button::AutoCross => "Cross out finished lines",
        Button::ObviousLines => "Obvious lines",
        Button::Play => {
            let Some(page) = book.chosen_page() else {
                return "Nothing to play yet".into();
            };
            let number = page - book.pages_of(book.chosen_era()).start + 1;
            return format!("Open page {number} (Enter)");
        }
        // These are drawn in their own way.
        Button::Volume(_) | Button::Era(_) | Button::Page(_) | Button::Slot(_) => "",
        Button::Continue => {
            let game = book.open_slot().map_or(1, |slot| slot + 1);
            return format!("Continue game {game}");
        }
        Button::Erase(_) => "Erase this game (Delete)",
        Button::ConfirmErase => "Yes, erase (R)",
        Button::Menu => "Main menu",
        Button::Quit => "Quit",
        Button::NewGame => "New game",
        Button::LoadGame => "Load game",
        Button::Credits => "Credits",
        Button::Settings if book.screen() == Screen::Menu => "Settings",
        Button::Notes => "Notes (5 to 8)",
        Button::ClearSigns => "Clear all notes (C)",
        Button::Undo => "Undo (Z)",
        Button::Redo => "Redo (Y)",
        Button::Restart => "Start again (R)",
        Button::ConfirmRestart => "Yes, erase (R)",
        Button::Close if matches!(book.panel(), Some(Panel::Restart | Panel::Erase(_))) => {
            "No, keep it (Esc)"
        }
        Button::Close if book.panel() == Some(Panel::Finished) => "See the page (Esc)",
        Button::Close => "Close (Esc)",
        Button::PreviousPage => "Previous page (B)",
        Button::NextPage => "Next page (N)",
        Button::ZoomIn => "Zoom in (+)",
        Button::ZoomOut => "Zoom out (-)",
        Button::FillObvious => "Fill obvious lines (O)",
        Button::StartTracing => "Tracing paper (T)",
        Button::KeepTracing => "Keep the idea (Enter)",
        Button::DiscardTracing => "Discard the idea (Esc)",
        Button::Eras => match book.screen() {
            Screen::Title | Screen::Menu => "Back",
            Screen::Shelf => "Main menu (E)",
            Screen::Chapters => "Back to the shelf (E)",
            Screen::Page => "Back to the book (E)",
        },
        Button::Settings => "Settings (S)",
        Button::Help => "How to play (H)",
        Button::Details => "Details (D)",
        Button::Tip if book.is_solved() => "Story (G)",
        Button::Tip => "Tip (G)",
    };
    fixed.into()
}

/// The name of the button under the mouse.
#[derive(Component)]
pub struct NameTag;

/// Buttons only show a picture, so pointing at one shows its name and key. Buttons with words
/// light up instead.
#[allow(clippy::too_many_arguments)]
pub fn show_name(
    mut commands: Commands,
    book: Res<Book>,
    area: Res<Area>,
    mut hover: ResMut<Hover>,
    turn: Res<Turn>,
    mut was_away: Local<bool>,
    mut last_panel: Local<Option<Panel>>,
    old: Query<Entity, With<NameTag>>,
) {
    let panel = book.panel();
    if std::mem::replace(&mut *last_panel, panel) != panel && !hover.is_changed() {
        // A panel can have the same button as the page, but in another place than the mouse.
        hover.0 = None;
    }
    let away = turn.brings_page();
    let same = std::mem::replace(&mut *was_away, away) == away;
    if same && !book.is_changed() && !area.is_changed() && !hover.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(button) = hover.0.filter(|_| !away) else {
        return;
    };
    if let Some((colour, base)) = plates::glow(&book, button)
        && let Some(rect) = Layout::new(&book, area.0).button(button)
    {
        commands.spawn((
            NameTag,
            Sprite::from_color(colour, rect.size() - 3.0),
            Transform::from_translation(rect.center().extend(base + LINE + 0.5)),
        ));
    }
    // The name of a button would only be in the way of the menu or tip that lies next to it.
    let on_menu = match button {
        Button::Notes => book.notes_open(),
        Button::Tip => book.has_passing_tip() && !book.has_lesson(),
        _ => false,
    };
    let has_no_tag = matches!(
        button,
        Button::Volume(_) | Button::Era(_) | Button::Page(_) | Button::Play
    );
    let has_words = book.screen() == Screen::Menu && !matches!(button, Button::Erase(_));
    if has_no_tag || has_words || book.panel().is_some() || on_menu {
        return;
    }
    let layout = Layout::new(&book, area.0);
    let Some(rect) = layout.button(button) else {
        return;
    };
    let name = name(&book, button);
    let size = Vec2::new(name.chars().count() as f32 * 8.4 + 16.0, 24.0);
    let away = if matches!(button, Button::Sign(_) | Button::ClearSigns) {
        // The menu has other choices above and below.
        Vec2::new(rect.width() / 2.0 + size.x / 2.0 + 12.0, 0.0)
    } else {
        let side = if rect.center().y > 0.0 { -1.0 } else { 1.0 };
        Vec2::new(0.0, side * (rect.height() / 2.0 + size.y / 2.0 + 5.0))
    };
    let mut at = rect.center() + away;
    let edge = (layout.page.x - size.x) / 2.0 - 4.0;
    at.x = at.x.clamp(-edge, edge);
    commands.spawn((
        NameTag,
        Sprite::from_color(book.look().ink, size),
        Transform::from_translation(at.extend(2.0 * PANEL)),
    ));
    commands.spawn((
        NameTag,
        Text2d::new(name),
        TextFont::from_font_size(14.0),
        TextColor(book.look().paper),
        Transform::from_translation(at.extend(2.0 * PANEL + 1.0)),
    ));
}

/// The page number, the time and the number of moves.
fn progress(book: &Book) -> String {
    let page = format!("Page {} of {}", book.page_number(), book.page_count());
    if book.save_failed {
        return format!("{page} - not saved!");
    }
    if !book.shows_progress() {
        return page;
    }
    format!("{page}   {}", time_and_moves(book))
}

fn time_and_moves(book: &Book) -> String {
    let seconds = book.time().as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let time = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    };
    let moves = book.board().moves();
    let unit = if moves == 1 { "move" } else { "moves" };
    format!("{time}   {moves} {unit}")
}

/// Moves the clock on without drawing the whole page again.
pub fn update_clock(book: Res<Book>, mut clock: Query<&mut Text2d, With<Clock>>) {
    for mut text in &mut clock {
        let now = progress(&book);
        if text.0 != now {
            text.0 = now;
        }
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
    turn: Res<Turn>,
    mut was_away: Local<bool>,
    mut highlights: Query<(&Highlight, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    // Until the new page is there, its cells are somewhere else than they seem to be.
    let away = turn.brings_page();
    let same = std::mem::replace(&mut *was_away, away) == away;
    if same && !book.is_changed() && !area.is_changed() && !pointer.is_changed() {
        return;
    }
    let layout = Layout::new(&book, area.0);
    let middle = layout.grid + layout.size() * Vec2::new(0.5, -0.5);
    let cell = pointer
        .0
        .filter(|&cell| layout.shows(cell) && !book.is_solved() && !book.in_library() && !away);
    for (highlight, mut sprite, mut transform, mut visibility) in &mut highlights {
        let Some((x, y)) = cell else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        sprite.color = book.look().highlight;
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
    fn every_lesson_and_note_fits_its_place() {
        for window in [
            Vec2::new(1200.0, 800.0),
            Vec2::new(640.0, 560.0),
            Vec2::new(640.0, 1000.0),
        ] {
            let area = crate::layout::area_for_window(window);
            for page in 0..Book::history().total_pages() {
                let mut book = Book::history();
                book.open_page(page);
                let start = book.save();
                for step in 0..book.puzzle().steps.len() {
                    // As if the player had come this far and then opened the game again.
                    let saved = start.replace("step 0", &format!("step {step}"));
                    book.load(&saved).unwrap();
                    let layout = Layout::new(&book, area);
                    let tip = layout.tip.as_ref().unwrap();
                    assert_eq!(tip.text, book.puzzle().steps[step].text);
                    let around = layout.buttons.iter().map(|(_, rect)| *rect);
                    let paper = Rect::from_center_size(Vec2::ZERO, layout.page);
                    assert!(paper.contains(tip.rect.min) && paper.contains(tip.rect.max));
                    for other in around.chain([layout.puzzle_area]) {
                        let shared = tip.rect.intersect(other);
                        assert!(shared.is_empty(), "page {page}, step {step}, {window}");
                    }
                }
            }
        }
    }

    #[test]
    fn help_fits_its_panel() {
        let mut book = Book::ice_age_caves();
        book.show_panel(Some(Panel::Help));
        let layout = Layout::new(&book, Vec2::new(1200.0, 800.0));
        let sheet = layout.panel.unwrap();
        let close = layout.button(Button::Close).unwrap();
        let bottom = sheet.max.y - 62.0 - HELP.len() as f32 * WORDS * 1.2;
        assert!(bottom >= close.max.y);
        for (keys, what) in HELP {
            assert!(keys.len() < 19);
            assert!((19 + what.len()) as f32 * WORDS * 0.6 <= sheet.width() - 56.0);
        }
    }

    #[test]
    fn every_button_on_the_page_has_a_picture() {
        let mut book = Book::history();
        for page in 0..book.total_pages() {
            book.open_page(page);
            for tracing in [false, true] {
                if tracing {
                    book.board_mut().start_tracing();
                }
                for (button, _) in Layout::new(&book, Vec2::new(1200.0, 800.0)).buttons {
                    let drawn = matches!(button, Button::Pencil(_)) || icon(button).is_some();
                    assert!(drawn, "{button:?}");
                }
            }
        }
    }

    #[test]
    fn pencil_lines_stay_beside_their_own_clue() {
        for numbers in 0..=30 {
            let sideways = lean(numbers).sin() * numbers as f32;
            assert!(lean(numbers) > 0.0 && sideways <= 0.101, "{numbers}");
        }
    }
}
