//! Where things sit on the page, for any window size. (0, 0) is the middle and y points up.

use bevy::prelude::*;
use glyphs_core::{Colour, SIGNS, Sign};

use crate::{
    Book,
    book::{ObviousLines, Panel, Screen},
};

mod library;
mod menu;

pub use library::{LIFT, Library, chapter_beside, spread, volume_place, volume_towards};
pub use menu::choice_towards;

const DESK_MARGIN: f32 = 16.0;
const PAD: f32 = 20.0;
const LARGEST_CELL: f32 = 64.0;
/// Smaller cells are hard to read and hit, so big puzzles open zoomed in to this size.
const COMFORTABLE_CELL: f32 = 30.0;
/// The bar with the title, and the bar with the tools under the puzzle.
const TOP_BAR: f32 = 62.0;
const BOTTOM_BAR: f32 = 42.0;
/// The widest a tip gets, over the page and in its own place.
const TIP: f32 = 340.0;
const LESSON: f32 = 660.0;
/// The space around the words of a tip, and around the tip itself.
pub const TIP_PAD: f32 = 16.0;
const TIP_GAP: f32 = 13.0;
/// The window for a finished page, without its story.
const FINISHED: Vec2 = Vec2::new(520.0, 350.0);
/// How far the story starts from the top of that window and from its sides.
pub const STORY: Vec2 = Vec2::new(40.0, 272.0);
/// Size of the text that explains things.
pub const WORDS: f32 = 15.0;
const MINIMAP: f32 = 110.0;
/// Buttons with a picture, and the space between them.
const ICON: f32 = 38.0;
const GAP: f32 = 4.0;
/// A pencil to choose.
const CHIP: f32 = 42.0;

/// Something on the page that can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Pencil(Colour),
    Sign(Sign),
    ClearSigns,
    Undo,
    Redo,
    /// Asks whether to start this page again.
    Restart,
    ConfirmRestart,
    /// Opens the menu with the signs.
    Notes,
    Help,
    Details,
    /// Shows or hides the tip, or the story of a finished page.
    Tip,
    /// Closes the open panel.
    Close,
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
    /// Shows or hides the time and the number of moves.
    Progress,
    /// Whether pages turn, or change at once.
    Turning,
    /// Goes from the page to its book, from there to the shelf, and then to the main menu.
    Eras,
    /// A book on the shelf.
    Volume(usize),
    /// A chapter of the open book.
    Era(usize),
    /// A page of the chosen chapter.
    Page(usize),
    /// Opens the chosen page.
    Play,
    /// Goes on with the game that was played last.
    Continue,
    NewGame,
    /// Shows the saved games.
    LoadGame,
    Credits,
    /// A saved game, or a place for a new one.
    Slot(usize),
    /// Asks whether to erase a saved game.
    Erase(usize),
    ConfirmErase,
    /// Goes to the main menu.
    Menu,
    Quit,
}

/// The size of the drawing area. Text keeps a readable size in small windows and grows in
/// large ones, while the long side of the window is always used in full.
pub fn area_for_window(window: Vec2) -> Vec2 {
    let short = window.min_element().max(1.0);
    window * (short.clamp(640.0, 900.0) / short)
}

/// A slip with something that can help.
#[derive(Clone, Debug)]
pub struct Tip {
    pub text: String,
    pub rect: Rect,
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
    pub tip: Option<Tip>,
    /// Thin lines between the groups of tools.
    pub rules: Vec<Rect>,
    pub panel: Option<Rect>,
    /// The menu with the signs, when it is open.
    pub menu: Option<Rect>,
    /// Buttons that can be seen under an open panel, but not clicked.
    pub covered: Vec<(Button, Rect)>,
    pub library: Library,
    pub buttons: Vec<(Button, Rect)>,
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect::new(left, top - height, left + width, top)
}

/// How many lines a text takes when it is wrapped at this width. Letters are 0.6 as wide as they
/// are high.
pub fn text_lines(text: &str, width: f32) -> usize {
    let letters = (width / (WORDS * 0.6)) as usize;
    let paragraph = |text: &str| {
        let (mut lines, mut used) = (1, 0);
        for word in text.split_whitespace().map(|word| word.chars().count()) {
            if used > 0 && used + 1 + word > letters {
                (lines, used) = (lines + 1, 0);
            }
            used += word + usize::from(used > 0);
        }
        lines
    };
    text.lines().map(paragraph).sum()
}

fn width_of(row: &[(Button, f32)]) -> f32 {
    let widths: f32 = row.iter().map(|(_, width)| width + GAP).sum();
    (widths - GAP).max(0.0)
}

/// Places a row of buttons to the right of `corner`, its top-left corner.
fn place(buttons: &mut Vec<(Button, Rect)>, row: &[(Button, f32)], corner: Vec2, height: f32) {
    let mut left = corner.x;
    for &(button, width) in row {
        buttons.push((button, rect(left, corner.y, width, height)));
        left += width + GAP;
    }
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
        let puzzle = book.puzzle();
        let (width, height) = (puzzle.width(), puzzle.height());
        let page = area - 2.0 * DESK_MARGIN;
        let (left, right) = (-page.x / 2.0 + PAD, page.x / 2.0 - PAD);
        let (top, bottom) = (page.y / 2.0 - PAD, -page.y / 2.0 + PAD);

        let big = width.max(height) > 10;
        // Every tool has its own place, so nothing moves while the player is solving.
        let icon = |button| (button, ICON);
        let pencils = (0..puzzle.colours.len()).map(|c| (Button::Pencil(c as Colour), CHIP));
        let mut groups = vec![pencils.collect::<Vec<_>>()];
        if !book.is_guided() {
            groups.push(vec![(Button::Notes, 56.0)]);
        }
        groups.push(vec![icon(Button::Undo), icon(Button::Redo)]);
        if book.board().is_tracing() {
            groups.push(vec![
                icon(Button::KeepTracing),
                icon(Button::DiscardTracing),
            ]);
        } else if !book.is_guided() {
            let mut help = vec![icon(Button::StartTracing)];
            if book.obvious_lines() != ObviousLines::Leave {
                help.push(icon(Button::FillObvious));
            }
            groups.push(help);
        }
        groups.push(vec![icon(Button::Restart)]);
        if big {
            groups.push(vec![icon(Button::ZoomOut), icon(Button::ZoomIn)]);
        }

        let mut buttons = Vec::new();
        let mut rules = Vec::new();
        let tools: f32 = groups.iter().map(|group| width_of(group)).sum();
        let between = (groups.len() - 1) as f32;
        let gap = ((right - left - tools) / between).min(26.0);
        let bar = bottom + BOTTOM_BAR;

        place(
            &mut buttons,
            &[icon(Button::Eras), icon(Button::Tip)],
            Vec2::new(left, top),
            36.0,
        );
        let corner = [Button::Details, Button::Help, Button::Settings].map(icon);
        let start = Vec2::new(right - width_of(&corner), top);
        place(&mut buttons, &corner, start, 36.0);
        if book.page_number() > 1 {
            buttons.push((Button::PreviousPage, rect(-150.0, top, 34.0, 36.0)));
        }
        if book.page_number() < book.page_count() {
            buttons.push((Button::NextPage, rect(116.0, top, 34.0, 36.0)));
        }
        let title = Vec2::new(0.0, top - 18.0);

        // A lesson has a place under the puzzle. Its size depends on all steps, so the puzzle stays
        // where it is when the words change or go away.
        let mut room = Rect::new(left, bar + TIP_GAP, right, top - TOP_BAR);
        let widest = (right - left).min(if book.has_lesson() { LESSON } else { TIP });
        let tall = |text: &str| {
            let lines = text_lines(text, widest - 2.0 * TIP_PAD) as f32;
            lines * WORDS * 1.2 + 2.0 * TIP_PAD
        };
        if book.has_lesson() {
            let steps = puzzle.steps.iter().map(|step| tall(&step.text));
            room.min.y += steps.fold(0.0, f32::max) + TIP_GAP;
        }

        let slots = |clues: &[Vec<_>]| clues.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32;
        let clues = Clues {
            slots: Vec2::new(slots(&puzzle.row_clues), slots(&puzzle.column_clues)),
            minimap: big,
        };
        let count = Vec2::new(width as f32, height as f32);
        let whole = clues.largest_cell(room.size(), count);
        let largest_zoom = (LARGEST_CELL / whole).max(1.0);
        let comfortable = if big && whole < 21.0 {
            COMFORTABLE_CELL / whole
        } else {
            1.0
        };
        let view = book.view();
        let zoom = view.zoom.unwrap_or(comfortable).clamp(1.0, largest_zoom);
        // The size of the tiles, the space for the clues, and how many tiles are shown.
        let view_at = |zoom: f32| {
            let cell = whole * zoom;
            let space = clues.space(cell);
            // A little slack, so rounding never hides the last row at zoom 1.
            let fit = ((room.size() - space) / cell + 0.01).floor().max(Vec2::ONE);
            let shown = (width.min(fit.x as usize), height.min(fit.y as usize));
            (cell, space, shown)
        };
        // The grid is in the middle of the page, unless its clues need that room.
        let middle_of = |(cell, space, shown): (f32, Vec2, (usize, usize)), wanted: f32| {
            let half = shown.0 as f32 * cell / 2.0;
            wanted.min(right - half).max(left + space.x + half)
        };
        let middle = middle_of(view_at(comfortable.clamp(1.0, largest_zoom)), 0.0);
        let now = view_at(zoom);
        let (cell, space, shown) = now;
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
            middle_of(now, middle) + (space.x - size.x) / 2.0 - space.x,
            room.center().y + size.y / 2.0,
        );
        let minimap = big.then(|| {
            let scale = ((space - 12.0) / count).min_element();
            rect(corner.x, corner.y, count.x * scale, count.y * scale)
        });

        // The tools stay under the middle of the puzzle as it was when the page opened, so that
        // they do not move away from the mouse while zooming.
        let bar_width = tools + gap * between;
        let mut x = middle.clamp(left + bar_width / 2.0 - 0.1, right - bar_width / 2.0 + 0.1)
            - bar_width / 2.0;
        for (i, group) in groups.iter().enumerate() {
            if i > 0 {
                let at = Vec2::new(x - gap / 2.0, bar - BOTTOM_BAR / 2.0);
                rules.push(Rect::from_center_size(at, Vec2::new(1.0, 26.0)));
            }
            place(&mut buttons, group, Vec2::new(x, bar), BOTTOM_BAR);
            x += width_of(group) + gap;
        }

        let tip = book.open_tip().map(|text| {
            let letters = text.lines().map(|line| line.chars().count()).max();
            // A little slack, so rounding never wraps a line that just fits.
            let wide = letters.unwrap_or(0) as f32 * WORDS * 0.6 + 2.0 * TIP_PAD + 1.0;
            let sheet = Vec2::new(wide.min(widest), tall(&text));
            // Right under the puzzle, or else under its button and the line with the page number.
            let place = if book.has_lesson() {
                let edge = (right - left - sheet.x) / 2.0;
                let x = middle.clamp(-edge, edge) - sheet.x / 2.0;
                rect(x, corner.y - size.y - TIP_GAP, sheet.x, sheet.y)
            } else {
                rect(left, top - 62.0, sheet.x, sheet.y)
            };
            Tip { text, rect: place }
        });

        let mut menu = None;
        if book.notes_open()
            && let Some(notes) = buttons
                .iter()
                .find(|(button, _)| *button == Button::Notes)
                .map(|(_, rect)| *rect)
        {
            let signs = (0..SIGNS.len()).map(|sign| Button::Sign(sign as Sign));
            let choices: Vec<Button> = signs.chain([Button::ClearSigns]).collect();
            let sheet = rect(
                notes.min.x - 5.0,
                notes.max.y + 8.0 + choices.len() as f32 * 44.0 + 6.0,
                notes.width() + 10.0,
                choices.len() as f32 * 44.0 + 6.0,
            );
            let items = choices.into_iter().enumerate().map(|(i, button)| {
                let top = sheet.max.y - 4.0 - i as f32 * 44.0;
                (button, rect(notes.min.x, top, notes.width(), 42.0))
            });
            // First, because they lie over everything else.
            buttons = items.chain(buttons).collect();
            menu = Some(sheet);
        }
        let (places, library) = library::arrange(book, page);
        if book.in_library() {
            buttons = places;
        }
        let mut covered = Vec::new();
        let panel = book.panel().map(|panel| {
            let size = match panel {
                Panel::Settings => Vec2::new(540.0, 356.0),
                Panel::Help => Vec2::new(560.0, 440.0),
                Panel::Details => Vec2::new(540.0, 340.0),
                Panel::Credits => Vec2::new(540.0, 400.0),
                Panel::Restart | Panel::Erase(_) => Vec2::new(440.0, 180.0),
                Panel::Finished => {
                    let lines = text_lines(&book.story(), FINISHED.x - 2.0 * STORY.x);
                    FINISHED + Vec2::new(0.0, lines as f32 * WORDS * 1.2)
                }
            };
            let sheet = Rect::from_center_size(Vec2::ZERO, size);
            // Only the panel can be clicked while it is open.
            covered = std::mem::take(&mut buttons);
            let row = |i: f32| rect(-240.0, sheet.max.y - 66.0 - i * 52.0, 480.0, 46.0);
            let last = sheet.min.y + 58.0;
            buttons = match panel {
                Panel::Settings => {
                    let rows = [
                        Button::AutoCross,
                        Button::ObviousLines,
                        Button::Progress,
                        Button::Turning,
                    ];
                    let rows = rows.into_iter().enumerate();
                    let mut places: Vec<_> =
                        rows.map(|(i, button)| (button, row(i as f32))).collect();
                    // On the main menu there is no button that leads there.
                    if book.screen() == Screen::Menu {
                        places.push((Button::Close, rect(-85.0, last, 170.0, 40.0)));
                    } else {
                        places.push((Button::Menu, rect(-180.0, last, 170.0, 40.0)));
                        places.push((Button::Close, rect(10.0, last, 170.0, 40.0)));
                    }
                    places
                }
                Panel::Help | Panel::Details | Panel::Credits => {
                    vec![(Button::Close, rect(-75.0, last, 150.0, 40.0))]
                }
                Panel::Restart => vec![
                    (Button::ConfirmRestart, rect(-180.0, last, 175.0, 40.0)),
                    (Button::Close, rect(5.0, last, 175.0, 40.0)),
                ],
                Panel::Erase(_) => vec![
                    (Button::ConfirmErase, rect(-180.0, last, 175.0, 40.0)),
                    (Button::Close, rect(5.0, last, 175.0, 40.0)),
                ],
                Panel::Finished => vec![
                    (Button::Close, rect(-200.0, last + 4.0, 190.0, 40.0)),
                    (book.way_on(), rect(10.0, last + 4.0, 190.0, 40.0)),
                ],
            };
            sheet
        });

        Self {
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
            tip,
            rules,
            panel,
            menu,
            covered,
            library,
            buttons,
        }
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
    use crate::book::{SLOTS, Slot};
    use crate::eras::ERAS;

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
                assert_eq!(layout.tip.is_some(), book.has_lesson());
                if let Some(tip) = &layout.tip {
                    parts.push(("tip".into(), tip.rect));
                }
                for (i, rule) in layout.rules.iter().enumerate() {
                    parts.push((format!("rule {i}"), *rule));
                }
                let title = Rect::from_center_size(layout.title, Vec2::new(228.0, 36.0));
                parts.push(("title".into(), title));
                let below = rect(-160.0, title.min.y - 2.0, 320.0, 22.0);
                parts.push(("page, time and moves".into(), below));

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
    fn panels_and_the_menu_fit_at_any_size() {
        let panels = [
            Panel::Settings,
            Panel::Help,
            Panel::Details,
            Panel::Credits,
            Panel::Restart,
            Panel::Erase(0),
        ];
        for window in WINDOWS {
            let area = area_for_window(window);
            // The page with the longest bar, and so the menu furthest to the left.
            let mut book = Book::history();
            book.open_page(Book::history().total_pages() - 1);
            let paper = Rect::from_center_size(Vec2::ZERO, Layout::new(&book, area).page);
            for panel in panels {
                book.show_panel(Some(panel));
                let layout = Layout::new(&book, area);
                let sheet = layout.panel.unwrap();
                assert!(paper.contains(sheet.min) && paper.contains(sheet.max));
                for (i, (_, part)) in layout.buttons.iter().enumerate() {
                    assert!(sheet.contains(part.min) && sheet.contains(part.max));
                    let others = &layout.buttons[i + 1..];
                    assert!(others.iter().all(|(_, other)| !overlap(*part, *other)));
                }
                assert!(layout.button(Button::Undo).is_none());
            }
            book.show_panel(None);
            book.show_tip(true);
            let tip = Layout::new(&book, area).tip.unwrap();
            assert!(paper.contains(tip.rect.min) && paper.contains(tip.rect.max));
            book.close_popups();
            book.show_notes(true);
            let layout = Layout::new(&book, area);
            let menu = layout.menu.unwrap();
            assert!(paper.contains(menu.min) && paper.contains(menu.max));
            for button in [Button::Sign(0), Button::Sign(3), Button::ClearSigns] {
                let rect = layout.button(button).unwrap();
                assert!(menu.contains(rect.min) && menu.contains(rect.max));
                assert_eq!(layout.button_at(rect.center()), Some(button));
            }
            let notes = layout.button(Button::Notes).unwrap();
            assert!(!overlap(menu, notes));
        }
    }

    #[test]
    fn the_end_of_every_page_fits_at_any_size() {
        for window in WINDOWS {
            let area = area_for_window(window);
            for page in 0..Book::history().total_pages() {
                let mut book = Book::history();
                book.open_page(page);
                book.show_panel(Some(Panel::Finished));
                let layout = Layout::new(&book, area);
                let sheet = layout.panel.unwrap();
                // Solving the page can add up to two lines about new chapters.
                let taller = sheet.size() + Vec2::new(0.0, 2.0 * WORDS * 1.2);
                assert!(taller.cmple(layout.page).all(), "page {page}, {window}");
                let lines = text_lines(&book.story(), sheet.width() - 2.0 * STORY.x);
                let end = sheet.max.y - STORY.y - lines as f32 * WORDS * 1.2;
                assert_eq!(layout.buttons.len(), 2);
                for (_, button) in &layout.buttons {
                    assert!(sheet.contains(button.min) && sheet.contains(button.max));
                    assert!(button.max.y < end, "page {page}, {window}");
                }
            }
        }
    }

    #[test]
    fn the_tools_are_centred_under_the_puzzle_and_stay_there() {
        let area = area_for_window(Vec2::new(1200.0, 800.0));
        for page in 0..Book::history().total_pages() {
            let mut book = Book::history();
            book.open_page(page);
            let before = Layout::new(&book, area);
            let first = before.button(Button::Pencil(0)).unwrap().min.x;
            let on_bar = |button| before.button(button).map(|rect| rect.max.x);
            let last = on_bar(Button::ZoomIn).or(on_bar(Button::Restart)).unwrap();
            let grid = before.grid.x + before.size().x / 2.0;
            let away = (first + last) / 2.0 - grid;
            assert!(away.abs() < 1.0, "page {page} is {away} away");
            zoom_to(&mut book, area, before.largest_zoom, None);
            assert_eq!(Layout::new(&book, area).buttons, before.buttons);
        }
    }

    #[test]
    fn controls_keep_their_place_while_solving() {
        let mut book = Book::history();
        book.open_page(5);
        for window in WINDOWS {
            let area = area_for_window(window);
            let before = Layout::new(&book, area);
            book.board_mut()
                .begin_stroke(0, 0, glyphs_core::Mark::Sign(0));
            book.board_mut().fill_obvious_lines();
            assert!(!book.offers_obvious_lines());
            let after = Layout::new(&book, area);
            assert_eq!(before.buttons, after.buttons);
            assert_eq!(before.puzzle_area, after.puzzle_area);
            book.start_again();
        }
    }

    #[test]
    fn the_shelf_and_the_books_fit_at_any_size() {
        for window in WINDOWS {
            // The shelf before and after visiting a page, then every chapter, locked and open.
            for state in 0..2 + 2 * ERAS.len() {
                let mut book = Book::history();
                if state > 0 {
                    book.enter_era(0);
                    book.go_back();
                }
                if state == 1 {
                    book.go_back();
                }
                if state >= 2 + ERAS.len() {
                    (0..book.total_pages()).for_each(|page| book.open_page(page));
                    book.go_back();
                }
                if state >= 2 {
                    book.choose_era((state - 2) % ERAS.len());
                }
                let layout = Layout::new(&book, area_for_window(window));
                let paper = Rect::from_center_size(Vec2::ZERO, layout.page);
                let library = &layout.library;
                let mut parts: Vec<(String, Rect)> = layout
                    .buttons
                    .iter()
                    .map(|(button, rect)| (format!("{button:?}"), *rect))
                    .collect();
                parts.push(("about".into(), library.about));
                if state < 2 {
                    parts.extend(library.planks.iter().map(|b| ("plank".into(), *b)));
                    let title = rect(-150.0, layout.page.y / 2.0 - 24.0, 300.0, 60.0);
                    parts.push(("title".into(), title));
                } else {
                    parts.push(("chapter".into(), library.chapter));
                    parts.push(("story".into(), library.story));
                    parts.extend(library.emblem.map(|e| ("emblem".into(), e)));
                    for sheet in &library.sheets {
                        let at = Vec2::new(sheet.center().x, sheet.max.y - 36.0);
                        let title = Rect::from_center_size(at, Vec2::new(160.0, 24.0));
                        parts.push(("title".into(), title));
                    }
                }
                let context = format!("state {state}, window {window}");
                for (i, (name, part)) in parts.iter().enumerate() {
                    assert!(
                        paper.contains(part.min) && paper.contains(part.max),
                        "{name}: {context}"
                    );
                    for (other, rect) in &parts[i + 1..] {
                        assert!(!overlap(*part, *rect), "{name} and {other}: {context}");
                    }
                }
                for (button, part) in &layout.buttons {
                    let least = match button {
                        Button::Volume(_) => 95.0,
                        Button::Page(_) => 44.0,
                        _ => 36.0,
                    };
                    assert!(part.width() >= least, "{button:?} {part:?}: {context}");
                }
            }
        }
    }

    #[test]
    fn the_shelf_stays_in_view_behind_the_settings() {
        let mut book = Book::history();
        let page = Vec2::new(1280.0, 800.0);
        let before = Layout::new(&book, page).buttons;
        book.show_panel(Some(Panel::Settings));
        let layout = Layout::new(&book, page);
        // Books can be seen but not clicked.
        assert_eq!(layout.covered, before);
        assert!(layout.button(Button::Volume(0)).is_none());
    }

    #[test]
    fn the_main_menu_fits_at_any_size() {
        for window in WINDOWS {
            for (games, shows_games) in (0..=SLOTS).flat_map(|n| [(n, false), (n, true)]) {
                let mut book = Book::history();
                for slot in 0..games {
                    book.switch_to(slot, Book::ice_age_caves());
                }
                book.show_menu();
                if shows_games {
                    book.show_games();
                }
                let layout = Layout::new(&book, area_for_window(window));
                let paper = Rect::from_center_size(Vec2::ZERO, layout.page).inflate(-PAD + 1.0);
                let erase = |button: &Button| matches!(button, Button::Erase(_));
                let on_cards = layout.buttons.iter().filter(|(button, _)| erase(button));
                assert_eq!(on_cards.count(), if shows_games { games } else { 0 });
                let mut parts: Vec<Rect> = layout
                    .buttons
                    .iter()
                    .filter(|(button, _)| !erase(button))
                    .map(|(_, rect)| *rect)
                    .collect();
                let expected = if shows_games {
                    SLOTS + 1
                } else {
                    5 + usize::from(games > 0)
                };
                assert_eq!(parts.len(), expected);
                parts.push(layout.library.heading);
                let niche = layout.library.sheets[1];
                assert!(
                    parts
                        .iter()
                        .all(|it| niche.contains(it.min) && niche.contains(it.max))
                );
                parts.push(layout.library.emblem.unwrap_or(layout.library.about));
                for (i, part) in parts.iter().enumerate() {
                    assert!(paper.contains(part.min) && paper.contains(part.max));
                    assert!(parts[i + 1..].iter().all(|other| !overlap(*part, *other)));
                }
                for (button, rect) in &layout.buttons {
                    assert_eq!(layout.button_at(rect.center()), Some(*button));
                }
            }
        }
    }

    #[test]
    fn arrows_reach_everything_on_the_main_menu() {
        let page = Vec2::new(1168.0, 768.0);
        let walk = |book: &mut Book, ways: &[(Vec2, Button)]| {
            for &(way, to) in ways {
                let choice = choice_towards(book, page, way);
                assert_eq!(choice, to);
                book.choose_on_menu(choice);
            }
        };
        let mut book = Book::ice_age_caves();
        book.show_menu();
        let (up, down) = (Vec2::Y, Vec2::NEG_Y);
        walk(
            &mut book,
            &[
                (up, Button::Continue),
                (down, Button::NewGame),
                (down, Button::LoadGame),
                (down, Button::Settings),
                (down, Button::Credits),
                (down, Button::Quit),
                (down, Button::Quit),
                (up, Button::Credits),
            ],
        );
        book.show_games();
        walk(
            &mut book,
            &[
                (down, Button::Slot(1)),
                (down, Button::Slot(2)),
                (down, Button::Eras),
                (up, Button::Slot(2)),
                (up, Button::Slot(1)),
                (up, Button::Slot(0)),
            ],
        );
        // Without a game there is nothing to load.
        let mut book = Book::history();
        book.show_menu();
        walk(
            &mut book,
            &[(down, Button::Settings), (up, Button::NewGame)],
        );
        // The first place may hold a file that cannot be opened.
        book.forget(0);
        book.set_slot(0, Slot::Blocked);
        book.show_games();
        walk(&mut book, &[(down, Button::Slot(1))]);
    }

    #[test]
    fn arrows_walk_along_the_shelf() {
        let mut book = Book::history();
        let wide = Vec2::new(1168.0, 768.0);
        assert_eq!(volume_towards(&book, wide, Vec2::X), 1);
        assert_eq!(volume_towards(&book, wide, Vec2::NEG_X), 0);
        book.choose_volume(4);
        assert_eq!(volume_towards(&book, wide, Vec2::X), 4);
        // In a tall window there are two rows.
        let tall = Vec2::new(608.0, 968.0);
        assert!(volume_towards(&book, tall, Vec2::Y) < 3);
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
