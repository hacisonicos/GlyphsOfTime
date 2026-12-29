//! Where things sit on the page, for any window size. (0, 0) is the middle and y points up.

use bevy::prelude::*;
use glyphs_core::Colour;

use crate::{
    Book,
    eras::{ERAS, depths},
};

const DESK_MARGIN: f32 = 16.0;
const PAD: f32 = 20.0;
const LARGEST_CELL: f32 = 64.0;
/// Smaller cells are hard to read and hit, so big puzzles open zoomed in to this size.
const COMFORTABLE_CELL: f32 = 30.0;
const PANEL: f32 = 290.0;
/// Space for the title above the tree, and for the words and buttons below it.
const TREE_HEADER: f32 = 84.0;
pub const TREE_FOOTER: f32 = 124.0;
const MINIMAP: f32 = 110.0;
/// Width of the buttons that turn pages.
const TURN: f32 = 96.0;
pub const PENCIL_SIZE: f32 = 40.0;

/// Something on the page that can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Pencil(Colour),
    PreviousPage,
    NextPage,
    ZoomIn,
    ZoomOut,
    FillObvious,
    StartTracing,
    KeepTracing,
    DiscardTracing,
    Settings,
    AutoCross,
    ObviousLines,
    /// Goes to the history tree, or from the tree back to the page.
    Eras,
    /// An era on the tree.
    Era(usize),
}

/// The size of the drawing area. Text keeps a readable size in small windows and grows in
/// large ones, while the long side of the window is always used in full.
pub fn area_for_window(window: Vec2) -> Vec2 {
    let short = window.min_element().max(1.0);
    window * (short.clamp(640.0, 900.0) / short)
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub page: Vec2,
    pub width: usize,
    pub height: usize,
    pub cell: f32,
    /// Distance between the numbers of a clue.
    pub clue_step: f32,
    /// Top-left corner of the part of the grid that is shown.
    pub grid: Vec2,
    /// The first column and row shown, and how many.
    pub first: (usize, usize),
    pub shown: (usize, usize),
    pub zoom: f32,
    pub largest_zoom: f32,
    /// The grid with its clues.
    pub puzzle_area: Rect,
    pub minimap: Option<Rect>,
    pub title: Vec2,
    pub words: Rect,
    pub controls: Vec2,
    pub controls_stacked: bool,
    pub settings_panel: Rect,
    /// The cards of the tree, in the order of `ERAS`. Empty while a page is shown.
    pub era_cards: Vec<Rect>,
    pub buttons: Vec<(Button, Rect)>,
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect::new(left, top - height, left + width, top)
}

/// The space the clues and minimap need beside and above the grid.
struct Clues {
    slots: Vec2,
    minimap: bool,
}

impl Clues {
    fn step(cell: f32) -> f32 {
        cell.min(27.0)
    }

    fn space(&self, cell: f32) -> Vec2 {
        let space = self.slots * Self::step(cell) + 16.0;
        if self.minimap {
            space.max(Vec2::splat(MINIMAP))
        } else {
            space
        }
    }

    fn largest_cell(&self, room: Vec2, count: Vec2) -> f32 {
        let fits = |cell: f32| (self.space(cell) + count * cell).cmple(room).all();
        let (mut low, mut high) = (0.0, LARGEST_CELL);
        if fits(high) {
            return high;
        }
        for _ in 0..30 {
            let middle = (low + high) / 2.0;
            if fits(middle) {
                low = middle
            } else {
                high = middle
            }
        }
        low
    }
}

impl Layout {
    pub fn new(book: &Book, area: Vec2) -> Self {
        // Use whichever arrangement leaves more room for the puzzle.
        let beside = Self::arrange(book, area, true);
        let stacked = Self::arrange(book, area, false);
        match beside.0.total_cmp(&stacked.0) {
            std::cmp::Ordering::Less => stacked.1,
            std::cmp::Ordering::Equal if area.x < area.y => stacked.1,
            _ => beside.1,
        }
    }

    /// Returns the cell size that shows the whole puzzle, and the layout.
    fn arrange(book: &Book, area: Vec2, beside: bool) -> (f32, Self) {
        let puzzle = book.puzzle();
        let (width, height) = (puzzle.width(), puzzle.height());
        let page = area - 2.0 * DESK_MARGIN;
        let (left, right) = (-page.x / 2.0 + PAD, page.x / 2.0 - PAD);
        let (top, bottom) = (page.y / 2.0 - PAD, -page.y / 2.0 + PAD);

        let big = width.max(height) > 10;
        let pencils = if puzzle.colours.len() > 1 {
            puzzle.colours.len()
        } else {
            0
        };
        // Helpers share one row, placed from its right edge.
        let helpers: &[(Button, f32)] = if book.board().is_tracing() {
            &[
                (Button::DiscardTracing, 124.0),
                (Button::KeepTracing, 118.0),
            ]
        } else {
            match (book.offers_tracing(), book.offers_obvious_lines()) {
                (true, true) => &[(Button::StartTracing, 94.0), (Button::FillObvious, 148.0)],
                (true, false) => &[(Button::StartTracing, 94.0)],
                (false, true) => &[(Button::FillObvious, 148.0)],
                (false, false) => &[],
            }
        };
        let place_helpers = |add: &mut dyn FnMut(Button, Rect), mut right: f32, top: f32| {
            for &(button, width) in helpers {
                add(button, rect(right - width, top, width, 36.0));
                right -= width + 6.0;
            }
        };
        let mut buttons = Vec::new();
        let mut add = |button, rect| buttons.push((button, rect));
        let turn_pages = |add: &mut dyn FnMut(Button, Rect), left: f32, right: f32| {
            if book.page_number() > 1 {
                add(Button::PreviousPage, rect(left, bottom + 36.0, TURN, 36.0));
            }
            if book.page_number() < book.page_count() {
                add(
                    Button::NextPage,
                    rect(right - TURN, bottom + 36.0, TURN, 36.0),
                );
            }
        };

        let (room, title, words, controls);
        if beside {
            let panel = right - PANEL;
            room = Rect::new(left, bottom, panel - PAD, top);
            title = Vec2::new(panel + PANEL / 2.0, top - 18.0);
            words = rect(panel, top - 74.0, PANEL, 176.0);
            for colour in 0..pencils {
                let x = panel + colour as f32 * 66.0;
                add(
                    Button::Pencil(colour as Colour),
                    rect(x, top - 256.0, 52.0, 52.0),
                );
            }
            place_helpers(&mut add, right, top - 316.0);
            controls = Vec2::new(panel + PANEL / 2.0, bottom + 158.0);
            add(Button::Settings, rect(panel, bottom + 82.0, 130.0, 36.0));
            if big {
                add(
                    Button::ZoomOut,
                    rect(right - 86.0, bottom + 82.0, 38.0, 36.0),
                );
                add(
                    Button::ZoomIn,
                    rect(right - 38.0, bottom + 82.0, 38.0, 36.0),
                );
            }
            turn_pages(&mut add, panel, right);
            add(
                Button::Eras,
                rect(panel + PANEL / 2.0 - 43.0, bottom + 36.0, 86.0, 36.0),
            );
        } else {
            let tools = if pencils > 0 || !helpers.is_empty() || big {
                68.0
            } else {
                0.0
            };
            room = Rect::new(left, bottom + 150.0 + tools, right, top - 66.0);
            title = Vec2::new(0.0, top - 18.0);
            words = rect(left, bottom + 144.0, right - left, 84.0);
            let row = bottom + 150.0 + tools - 8.0;
            for colour in 0..pencils {
                let x = left + colour as f32 * 56.0;
                add(Button::Pencil(colour as Colour), rect(x, row, 52.0, 52.0));
            }
            place_helpers(&mut add, right - 100.0, row - 8.0);
            if big {
                add(Button::ZoomOut, rect(right - 86.0, row - 8.0, 38.0, 36.0));
                add(Button::ZoomIn, rect(right - 38.0, row - 8.0, 38.0, 36.0));
            }
            controls = Vec2::new(0.0, bottom + 48.0);
            add(Button::Settings, rect(-65.0, bottom + 36.0, 130.0, 36.0));
            turn_pages(&mut add, left, right);
            add(
                Button::Eras,
                rect(-65.0 - 8.0 - 86.0, bottom + 36.0, 86.0, 36.0),
            );
        }

        let slots = |clues: &[Vec<_>]| clues.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32;
        let clues = Clues {
            slots: Vec2::new(slots(&puzzle.row_clues), slots(&puzzle.column_clues)),
            minimap: big,
        };
        let count = Vec2::new(width as f32, height as f32);
        let whole = clues.largest_cell(room.size(), count);
        let largest_zoom = (LARGEST_CELL / whole).max(1.0);
        let comfortable = if big && whole < 24.0 {
            COMFORTABLE_CELL / whole
        } else {
            1.0
        };
        let view = book.view();
        let zoom = view.zoom.unwrap_or(comfortable).clamp(1.0, largest_zoom);
        let cell = whole * zoom;

        let space = clues.space(cell);
        // A little slack, so rounding never hides the last row at zoom 1.
        let fit = ((room.size() - space) / cell + 0.01).floor().max(Vec2::ONE);
        let shown = (width.min(fit.x as usize), height.min(fit.y as usize));
        // A symmetrical page opens with its fold in view.
        let start = if puzzle.mirrored {
            (width - shown.0) / 2
        } else {
            0
        };
        let first = view.first.unwrap_or((start, 0));
        let first = (first.0.min(width - shown.0), first.1.min(height - shown.1));

        let size = space + Vec2::new(shown.0 as f32, shown.1 as f32) * cell;
        let corner = Vec2::new(
            room.center().x - size.x / 2.0,
            room.center().y + size.y / 2.0,
        );
        let minimap = big.then(|| {
            let scale = ((space - 12.0) / count).min_element();
            rect(corner.x, corner.y, count.x * scale, count.y * scale)
        });

        let settings_panel = Rect::from_center_size(Vec2::ZERO, Vec2::new(540.0, 270.0));
        let mut era_cards = Vec::new();
        if book.tree_open() {
            buttons = tree(book, page);
            let cards = buttons.iter();
            era_cards = cards
                .filter(|(button, _)| matches!(button, Button::Era(_)))
                .map(|(_, card)| *card)
                .collect();
        }
        if book.settings_open {
            // Only the settings can be clicked while they are open.
            let row = |i: f32| rect(-240.0, 65.0 - i * 60.0, 480.0, 46.0);
            buttons = vec![
                (Button::AutoCross, row(0.0)),
                (Button::ObviousLines, row(1.0)),
                (Button::Settings, row(2.0)),
            ];
        }

        let layout = Self {
            page,
            width,
            height,
            cell,
            clue_step: Clues::step(cell),
            grid: corner + space * Vec2::new(1.0, -1.0),
            first,
            shown,
            zoom,
            largest_zoom,
            puzzle_area: rect(corner.x, corner.y, size.x, size.y),
            minimap,
            title,
            words,
            controls,
            controls_stacked: beside,
            settings_panel,
            era_cards,
            buttons,
        };
        (whole, layout)
    }

    /// Size of the part of the grid that is shown.
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.shown.0 as f32, self.shown.1 as f32) * self.cell
    }

    pub fn columns(&self) -> std::ops::Range<usize> {
        self.first.0..self.first.0 + self.shown.0
    }

    pub fn rows(&self) -> std::ops::Range<usize> {
        self.first.1..self.first.1 + self.shown.1
    }

    pub fn shows(&self, (x, y): (usize, usize)) -> bool {
        self.columns().contains(&x) && self.rows().contains(&y)
    }

    pub fn shows_everything(&self) -> bool {
        self.shown == (self.width, self.height)
    }

    pub fn centre(&self, x: usize, y: usize) -> Vec2 {
        let place = Vec2::new(
            x as f32 - self.first.0 as f32 + 0.5,
            y as f32 - self.first.1 as f32 + 0.5,
        );
        self.grid + place * Vec2::new(self.cell, -self.cell)
    }

    /// The dashes of the line down the middle of the puzzle, if that is in view. They lie between
    /// the rows, because the middle of a tile may have a cross or the symbol of its colour, and
    /// make way for the counting numbers.
    pub fn fold(&self) -> Vec<Rect> {
        let across = self.width as f32 / 2.0 - self.first.0 as f32;
        if across < 0.0 || across > self.shown.0 as f32 {
            return Vec::new();
        }
        let size = self.size();
        let half = Vec2::new(1.5, self.cell * 0.2);
        let view = rect(self.grid.x - half.x, self.grid.y, size.x + 3.0, size.y);
        let numbers = self.tile_number_boxes();
        (0..=self.shown.1)
            .map(|row| {
                let at = self.grid + Vec2::new(across, -(row as f32)) * self.cell;
                Rect::from_center_half_size(at, half).intersect(view)
            })
            .filter(|dash| numbers.iter().all(|n| dash.intersect(*n).is_empty()))
            .collect()
    }

    /// Counting numbers in steps of five, as in printed puzzle books: the number, its tile and
    /// where to write it. They sit on the outer tiles that are shown, so they stay in view when
    /// zoomed in. Columns use the top-right corner of a tile and rows the bottom-left one.
    pub fn tile_numbers(&self) -> Vec<(usize, (usize, usize), Vec2)> {
        let size = self.tile_number_size();
        let corner = |number: usize| {
            let digits = number.to_string().len() as f32;
            self.cell / 2.0 - Vec2::new(digits * size * 0.3 + 2.0, size * 0.42 + 1.5)
        };
        let fives = |range: std::ops::Range<usize>| range.filter(|i| (i + 1) % 5 == 0);
        let edges = |range: std::ops::Range<usize>| [range.start, range.end - 1];
        let mut numbers = Vec::new();
        for x in fives(self.columns()) {
            for y in edges(self.rows()) {
                numbers.push((x + 1, (x, y), self.centre(x, y) + corner(x + 1)));
            }
        }
        for y in fives(self.rows()) {
            for x in edges(self.columns()) {
                numbers.push((y + 1, (x, y), self.centre(x, y) - corner(y + 1)));
            }
        }
        numbers
    }

    /// The space each counting number takes up.
    fn tile_number_boxes(&self) -> Vec<Rect> {
        let size = self.tile_number_size();
        self.tile_numbers()
            .into_iter()
            .map(|(number, _, at)| {
                let digits = number.to_string().len() as f32;
                Rect::from_center_size(at, Vec2::new(digits * 0.6, 0.8) * size)
            })
            .collect()
    }

    pub fn tile_number_size(&self) -> f32 {
        (self.cell * 0.28).clamp(11.0, 14.0)
    }

    pub fn cell_at(&self, point: Vec2) -> Option<(usize, usize)> {
        let offset = (point - self.grid) * Vec2::new(1.0, -1.0);
        let inside = offset.cmpge(Vec2::ZERO).all() && offset.cmplt(self.size()).all();
        inside.then(|| self.nearest_cell(point))
    }

    /// Like `cell_at`, but a point outside the grid gives the closest cell that is shown.
    pub fn nearest_cell(&self, point: Vec2) -> (usize, usize) {
        let offset = (point - self.grid) * Vec2::new(1.0, -1.0) / self.cell;
        // Negative numbers become 0 when converted to usize.
        (
            self.first.0 + (offset.x as usize).min(self.shown.0 - 1),
            self.first.1 + (offset.y as usize).min(self.shown.1 - 1),
        )
    }

    pub fn button_at(&self, point: Vec2) -> Option<Button> {
        self.buttons
            .iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(button, _)| *button)
    }

    pub fn button(&self, button: Button) -> Option<Rect> {
        self.buttons
            .iter()
            .find(|(b, _)| *b == button)
            .map(|(_, rect)| *rect)
    }

    /// The first cell to show so that `cell` is as near the middle as possible.
    pub fn centred_on(&self, cell: (usize, usize)) -> (usize, usize) {
        let start =
            |at: usize, shown: usize, all: usize| at.saturating_sub(shown / 2).min(all - shown);
        (
            start(cell.0, self.shown.0, self.width),
            start(cell.1, self.shown.1, self.height),
        )
    }

    /// The first cell to show so that `cell` is visible, moving as little as possible.
    pub fn revealing(&self, cell: (usize, usize)) -> (usize, usize) {
        let start = |at: usize, first: usize, shown: usize| {
            if at < first {
                at
            } else {
                first.max((at + 1).saturating_sub(shown))
            }
        };
        (
            start(cell.0, self.first.0, self.shown.0),
            start(cell.1, self.first.1, self.shown.1),
        )
    }

    /// The puzzle cell under a point on the minimap.
    pub fn minimap_cell(&self, point: Vec2) -> Option<(usize, usize)> {
        let map = self.minimap.filter(|map| map.contains(point))?;
        let place = (point - Vec2::new(map.min.x, map.max.y)) * Vec2::new(1.0, -1.0) / map.size();
        Some((
            ((place.x * self.width as f32) as usize).min(self.width - 1),
            ((place.y * self.height as f32) as usize).min(self.height - 1),
        ))
    }
}

/// Lays out the history tree: time runs to the right, or down in a tall window.
fn tree(book: &Book, page: Vec2) -> Vec<(Button, Rect)> {
    let bottom = -page.y / 2.0 + PAD;
    let room = Rect::new(
        -page.x / 2.0 + PAD,
        bottom + TREE_FOOTER,
        page.x / 2.0 - PAD,
        page.y / 2.0 - PAD - TREE_HEADER,
    );
    let depths = depths();
    let columns = depths.iter().max().map_or(1, |depth| depth + 1);
    let wide = page.x >= page.y;
    // How large a card can be when this many share a length, with room for the lines between.
    let share =
        |length: f32, count: usize, gap: f32| (length - gap * (count - 1) as f32) / count as f32;
    let most = (0..columns)
        .map(|depth| depths.iter().filter(|d| **d == depth).count())
        .max()
        .unwrap_or(1);
    let (along, across) = if wide {
        (columns, most)
    } else {
        (most, columns)
    };
    let card = Vec2::new(
        share(room.width(), along, 36.0).min(230.0),
        share(room.height(), across, 34.0).min(116.0),
    );

    let mut buttons: Vec<(Button, Rect)> = (0..ERAS.len())
        .map(|era| {
            let siblings: Vec<usize> = (0..ERAS.len())
                .filter(|&other| depths[other] == depths[era])
                .collect();
            let place = siblings.iter().position(|&other| other == era).unwrap_or(0);
            let part = |i: usize, count: usize| (i as f32 + 0.5) / count as f32;
            let time = part(depths[era], columns);
            let branch = part(place, siblings.len());
            let at = if wide {
                Vec2::new(time, branch)
            } else {
                Vec2::new(branch, time)
            };
            let centre = Vec2::new(
                room.min.x + room.width() * at.x,
                room.max.y - room.height() * at.y,
            );
            (Button::Era(era), Rect::from_center_size(centre, card))
        })
        .collect();
    let settings = rect(page.x / 2.0 - PAD - 130.0, bottom + 36.0, 130.0, 36.0);
    buttons.push((Button::Settings, settings));
    if book.can_go_back() {
        let back = rect(-page.x / 2.0 + PAD, bottom + 36.0, 170.0, 36.0);
        buttons.push((Button::Eras, back));
    }
    buttons
}

/// The era to choose when an arrow key is pressed: the nearest one in that direction.
pub fn era_towards(layout: &Layout, from: usize, direction: Vec2) -> usize {
    let place = |era| layout.button(Button::Era(era)).map(|rect| rect.center());
    let Some(start) = place(from) else {
        return from;
    };
    (0..ERAS.len())
        .filter_map(|era| Some((era, place(era)? - start)))
        .filter(|(_, way)| way.dot(direction) > 1.0)
        // Straight ahead is better than off to the side.
        .min_by(|(_, a), (_, b)| {
            let cost = |way: &Vec2| way.dot(direction) + 2.0 * way.perp_dot(direction).abs();
            cost(a).total_cmp(&cost(b))
        })
        .map_or(from, |(era, _)| era)
}

/// Zooms while keeping `focus` in the same place on the page.
pub fn zoom_to(book: &mut Book, area: Vec2, zoom: f32, focus: Option<(usize, usize)>) {
    let before = Layout::new(book, area);
    let zoom = zoom.clamp(1.0, before.largest_zoom);
    let focus = focus.unwrap_or((
        before.first.0 + before.shown.0 / 2,
        before.first.1 + before.shown.1 / 2,
    ));
    book.set_zoom(zoom, before.first);
    let after = Layout::new(book, area);
    let start = |focus: usize, first: usize, shown: usize, now: usize| {
        let share = (focus - first.min(focus)) as f32 / shown as f32;
        let ahead = (share.min(1.0) * now as f32).round() as usize;
        focus.saturating_sub(ahead.min(now - 1))
    };
    let first = (
        start(focus.0, before.first.0, before.shown.0, after.shown.0),
        start(focus.1, before.first.1, before.shown.1, after.shown.1),
    );
    book.set_zoom(zoom, first);
    // Store a position that exists, so panning back starts moving at once.
    let first = Layout::new(book, area).first;
    book.set_zoom(zoom, first);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the smallest allowed window to 4K, ultrawide and portrait.
    const WINDOWS: [Vec2; 10] = [
        Vec2::new(640.0, 1000.0),
        Vec2::new(640.0, 560.0),
        Vec2::new(800.0, 600.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(1200.0, 800.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
        Vec2::new(3440.0, 1440.0),
        Vec2::new(1000.0, 1000.0),
        Vec2::new(1080.0, 1920.0),
    ];

    fn overlap(a: Rect, b: Rect) -> bool {
        let shared = a.intersect(b);
        shared.width() > 0.5 && shared.height() > 0.5
    }

    #[test]
    fn everything_fits_and_nothing_overlaps_at_any_size() {
        for window in WINDOWS {
            let all =
                (0..Book::history().total_pages()).flat_map(|page| [(page, false), (page, true)]);
            for (page, tracing) in all {
                let mut book = Book::history();
                book.open_page(page);
                let area = area_for_window(window);
                if tracing {
                    book.board_mut().start_tracing();
                }
                let layout = Layout::new(&book, area);
                let paper = Rect::from_center_size(Vec2::ZERO, layout.page);
                let mut parts: Vec<(String, Rect)> = layout
                    .buttons
                    .iter()
                    .map(|(b, r)| (format!("{b:?}"), *r))
                    .collect();
                parts.push(("puzzle".into(), layout.puzzle_area));
                parts.push(("words".into(), layout.words));
                let controls = if layout.controls_stacked {
                    Rect::from_center_size(layout.controls, Vec2::new(PANEL, 72.0))
                } else {
                    Rect::from_center_size(layout.controls, Vec2::new(560.0, 20.0))
                };
                parts.push(("controls".into(), controls));
                let title = Rect::from_center_size(layout.title, Vec2::new(PANEL, 36.0));
                parts.push(("title".into(), title));

                let context = format!("page {page}, tracing {tracing}, window {window}");
                for (i, (name, part)) in parts.iter().enumerate() {
                    assert!(
                        paper.contains(part.min) && paper.contains(part.max),
                        "{name}: {context}"
                    );
                    for (other, rect) in &parts[i + 1..] {
                        assert!(!overlap(*part, *rect), "{name} and {other}: {context}");
                    }
                }
                assert!(layout.cell >= 20.0, "cells of {}: {context}", layout.cell);
                if layout.width <= 10 {
                    assert!(layout.shows_everything(), "{context}");
                }
            }
        }
    }

    #[test]
    fn the_tree_fits_at_any_size() {
        for window in WINDOWS {
            for visited in [false, true] {
                let mut book = Book::history();
                if visited {
                    book.enter_era(0);
                    book.show_tree();
                }
                let layout = Layout::new(&book, area_for_window(window));
                let paper = Rect::from_center_size(Vec2::ZERO, layout.page);
                assert_eq!(layout.buttons.len(), ERAS.len() + 1 + usize::from(visited));
                for (i, (button, part)) in layout.buttons.iter().enumerate() {
                    let context = format!("{button:?}, window {window}");
                    assert!(
                        paper.contains(part.min) && paper.contains(part.max),
                        "{context}"
                    );
                    if matches!(button, Button::Era(_)) {
                        assert!(part.width() >= 160.0 && part.height() >= 96.0, "{context}");
                    }
                    for (other, rect) in &layout.buttons[i + 1..] {
                        assert!(!overlap(*part, *rect), "{context} and {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_tree_stays_in_view_behind_the_settings() {
        let mut book = Book::history();
        let page = Vec2::new(1280.0, 800.0);
        let cards = Layout::new(&book, page).era_cards;
        assert_eq!(cards.len(), ERAS.len());
        book.settings_open = true;
        let layout = Layout::new(&book, page);
        assert_eq!(layout.era_cards, cards);
        // They can be seen but not clicked.
        assert!(layout.button(Button::Era(0)).is_none());
    }

    #[test]
    fn arrows_walk_along_the_tree() {
        let layout = Layout::new(&Book::history(), Vec2::new(1200.0, 800.0));
        let go = |from, x, y| era_towards(&layout, from, Vec2::new(x, y));
        assert_eq!(go(0, 1.0, 0.0), 1);
        assert_eq!(go(0, -1.0, 0.0), 0);
        assert!([2, 3].contains(&go(1, 1.0, 0.0)));
        assert_eq!((go(2, 0.0, -1.0), go(3, 0.0, 1.0)), (3, 2));
        assert_eq!(go(3, -1.0, 0.0), 1);
    }

    #[test]
    fn every_cell_shown_maps_back_to_itself() {
        let mut book = Book::ice_age_caves();
        (0..7).for_each(|_| book.next_page());
        let area = area_for_window(Vec2::new(1000.0, 700.0));
        zoom_to(&mut book, area, 2.0, None);
        book.look_from((9, 4));
        let layout = Layout::new(&book, area);
        assert!(!layout.shows_everything());
        for (x, y) in layout
            .columns()
            .flat_map(|x| layout.rows().map(move |y| (x, y)))
        {
            assert_eq!(layout.cell_at(layout.centre(x, y)), Some((x, y)));
        }
        let outside = layout.grid + Vec2::new(-1.0, 1.0);
        assert_eq!(layout.cell_at(outside), None);
        assert_eq!(layout.nearest_cell(outside), layout.first);
    }

    #[test]
    fn tile_numbers_count_in_fives_and_stay_in_view() {
        let mut book = Book::ice_age_caves();
        (0..7).for_each(|_| book.next_page());
        let area = area_for_window(Vec2::new(1200.0, 800.0));
        for zoom in [1.0, 2.0] {
            zoom_to(&mut book, area, zoom, Some((17, 12)));
            let layout = Layout::new(&book, area);
            let numbers = layout.tile_numbers();
            let fives = |range: std::ops::Range<usize>| range.filter(|i| i % 5 == 4).count();
            assert_eq!(
                numbers.len(),
                2 * (fives(layout.columns()) + fives(layout.rows()))
            );
            for (number, tile, at) in numbers {
                assert!(number % 5 == 0 && (tile.0 + 1 == number || tile.1 + 1 == number));
                assert_eq!(layout.cell_at(at), Some(tile));
            }
        }
    }

    #[test]
    fn the_fold_leaves_the_middle_of_every_tile_free() {
        for window in WINDOWS {
            for page in 0..Book::history().total_pages() {
                let mut book = Book::history();
                book.open_page(page);
                let area = area_for_window(window);
                for zoom in [1.0, 2.0] {
                    zoom_to(&mut book, area, zoom, None);
                    let layout = Layout::new(&book, area);
                    let view = Rect::from_corners(
                        layout.grid,
                        layout.grid + layout.size() * Vec2::new(1.0, -1.0),
                    );
                    let dashes = layout.fold();
                    assert!(2 * dashes.len() > layout.shown.1, "too few dashes");
                    for number in layout.tile_number_boxes() {
                        assert!(dashes.iter().all(|dash| !overlap(*dash, number)));
                    }
                    for (x, y) in layout
                        .columns()
                        .flat_map(|x| layout.rows().map(move |y| (x, y)))
                    {
                        let middle = Vec2::splat(layout.cell * 0.5);
                        let mark = Rect::from_center_size(layout.centre(x, y), middle);
                        for dash in &dashes {
                            assert!(!overlap(*dash, mark), "page {page}, window {window}");
                            assert!(view.inflate(1.6).contains(dash.center()));
                        }
                    }
                }
            }
        }
        // Away from the middle there is nothing to draw.
        let mut book = Book::history();
        book.open_page(7);
        let area = area_for_window(Vec2::new(640.0, 560.0));
        zoom_to(&mut book, area, 99.0, Some((0, 0)));
        book.look_from((0, 0));
        assert!(Layout::new(&book, area).fold().is_empty());
    }

    #[test]
    fn symmetrical_pages_open_at_their_fold() {
        for window in WINDOWS {
            let area = area_for_window(window);
            for page in 0..Book::history().total_pages() {
                let mut book = Book::history();
                book.open_page(page);
                let layout = Layout::new(&book, area);
                if !book.puzzle().mirrored {
                    assert_eq!(layout.first, (0, 0));
                    continue;
                }
                assert!(!layout.fold().is_empty(), "page {page}, window {window}");
                let right = layout.width - layout.first.0 - layout.shown.0;
                assert!(right.abs_diff(layout.first.0) <= 1);
                // The view does not jump back when the player looks at the left edge.
                book.look_from((0, 0));
                assert_eq!(Layout::new(&book, area).first, (0, 0));
            }
        }
    }

    #[test]
    fn zooming_keeps_the_view_inside_the_puzzle() {
        let mut book = Book::ice_age_caves();
        (0..7).for_each(|_| book.next_page());
        let area = area_for_window(Vec2::new(1200.0, 800.0));
        for (zoom, focus) in [
            (3.0, (29, 19)),
            (1.0, (0, 0)),
            (99.0, (0, 0)),
            (0.1, (15, 10)),
        ] {
            zoom_to(&mut book, area, zoom, Some(focus));
            let layout = Layout::new(&book, area);
            assert!(layout.shows(focus), "zoom {zoom}");
            assert!(layout.cell <= LARGEST_CELL + 0.01);
            assert_eq!(layout.shows_everything(), zoom <= 1.0);
        }
        let layout = Layout::new(&book, area);
        let map = layout.minimap.unwrap();
        assert_eq!(
            layout.minimap_cell(map.center() + Vec2::new(0.5, -0.5)),
            Some((15, 10))
        );
    }

    #[test]
    fn revealing_moves_only_as_far_as_needed() {
        let mut book = Book::ice_age_caves();
        (0..7).for_each(|_| book.next_page());
        let area = area_for_window(Vec2::new(1200.0, 800.0));
        zoom_to(&mut book, area, 99.0, Some((0, 0)));
        let layout = Layout::new(&book, area);
        assert_eq!(layout.revealing((1, 1)), layout.first);
        assert_eq!(layout.revealing((layout.shown.0, 0)), (1, 0));
        assert_eq!(
            layout.centred_on((29, 19)),
            (30 - layout.shown.0, 20 - layout.shown.1)
        );
    }
}
