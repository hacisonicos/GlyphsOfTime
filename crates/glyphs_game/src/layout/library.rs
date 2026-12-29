//! Where things sit on the shelf and in an open book.

use bevy::prelude::*;

use super::{Button, ICON, PAD, WORDS, rect, text_lines};
use crate::{
    book::{Book, Screen},
    eras::ERAS,
    shelf::{VOLUMES, volume_of},
};

/// Height of a line of text that explains things.
const LINE: f32 = WORDS * 1.2;
/// How far a chosen book stands out from the shelf.
pub const LIFT: f32 = 10.0;
const PLANK: f32 = 12.0;

#[derive(Clone, Debug, Default)]
pub struct Library {
    /// The boards the books stand on.
    pub planks: Vec<Rect>,
    /// The two pages of the open book: the contents, and the chosen chapter. On the main menu:
    /// the whole room, and the niche with the menu.
    pub sheets: Vec<Rect>,
    /// The picture of the open book, or a row with all of them on the main menu.
    pub emblem: Option<Rect>,
    /// The name of the game on the main menu.
    pub heading: Rect,
    /// What the book is about.
    pub about: Rect,
    /// What the chosen chapter is about.
    pub chapter: Rect,
    /// What the chosen picture tells.
    pub story: Rect,
}

pub fn arrange(book: &Book, page: Vec2) -> (Vec<(Button, Rect)>, Library) {
    match book.screen() {
        Screen::Title => (Vec::new(), super::menu::room(page)),
        Screen::Menu => super::menu::arrange(book, page),
        Screen::Page => default(),
        Screen::Shelf => shelf(page),
        Screen::Chapters => chapters(book, page),
    }
}

fn shelf(page: Vec2) -> (Vec<(Button, Rect)>, Library) {
    let (left, right) = (-page.x / 2.0 + PAD, page.x / 2.0 - PAD);
    let (top, bottom) = (page.y / 2.0 - PAD, -page.y / 2.0 + PAD);
    let mut buttons = vec![
        (Button::Settings, rect(right - ICON, top, ICON, 36.0)),
        (Button::Eras, rect(left, top, ICON, 36.0)),
    ];
    let width = (right - left).min(760.0);
    let about = rect(-width / 2.0, bottom + 3.0 * LINE, width, 3.0 * LINE);
    let room = Rect::new(left, about.max.y + 14.0, right, top - 76.0);

    let count = VOLUMES.len();
    let gap = (page.x * 0.02).clamp(14.0, 24.0);
    // How wide a book can be when they stand in this many rows.
    let fits = |rows: usize| {
        let across = count.div_ceil(rows) as f32;
        let width = (room.width() - gap * (across - 1.0)) / across;
        let height = room.height() / rows as f32 - LIFT - PLANK - 8.0;
        width.min(height * 0.72).min(200.0)
    };
    // One row looks best, unless that makes the books much smaller.
    let rows = if fits(2) > fits(1) * 1.2 { 2 } else { 1 };
    let size = Vec2::new(fits(rows), fits(rows) / 0.72);
    let across = count.div_ceil(rows);
    let step = (size.y + LIFT + PLANK + 26.0).min(room.height() / rows as f32);
    let first = room.center().y + step * rows as f32 / 2.0;
    let mut library = Library { about, ..default() };
    for row in 0..rows {
        let here = row * across..((row + 1) * across).min(count);
        let length = here.len() as f32 * (size.x + gap) - gap;
        let top = first - row as f32 * step - LIFT;
        for (i, volume) in here.enumerate() {
            let x = -length / 2.0 + i as f32 * (size.x + gap);
            buttons.push((Button::Volume(volume), rect(x, top, size.x, size.y)));
        }
        let board = rect(left, top - size.y, right - left, PLANK);
        library.planks.push(board);
    }
    (buttons, library)
}

/// The two halves of an open book: the contents, and the chosen chapter. They are side by side, or
/// one above the other in a tall window.
pub fn spread(page: Rect) -> (Rect, Rect) {
    let mut halves = (page, page);
    if page.width() >= page.height() {
        halves.0.max.x = page.center().x;
        halves.1.min.x = page.center().x;
    } else {
        let fold = page.max.y - page.height() * 0.4;
        halves.0.min.y = fold;
        halves.1.max.y = fold;
    }
    halves
}

/// Where a book stands on the shelf, also while something else is shown.
pub fn volume_place(page: Vec2, volume: usize) -> Rect {
    let (buttons, _) = shelf(page);
    let place = buttons
        .iter()
        .find(|(button, _)| *button == Button::Volume(volume));
    place.expect("every book is on the shelf").1
}

fn chapters(book: &Book, page: Vec2) -> (Vec<(Button, Rect)>, Library) {
    let cover = Rect::from_center_size(Vec2::ZERO, page);
    let (contents, chapter) = spread(cover);
    let paper = cover.inflate(-9.0);
    let (contents, chapter) = (contents.intersect(paper), chapter.intersect(paper));
    let mut buttons = Vec::new();
    let mut library = Library {
        sheets: vec![contents, chapter],
        ..default()
    };

    // The contents.
    let inside = contents.inflate(-18.0);
    buttons.push((Button::Eras, rect(inside.min.x, inside.max.y, ICON, 36.0)));
    let volume = &VOLUMES[book.chosen_volume()];
    let lines = text_lines(volume.about, inside.width()) as f32;
    let eras: Vec<usize> = volume.chapters().collect();
    let list = eras.len() as f32 * 60.0;
    let mut y = inside.max.y - 48.0;
    let spare = inside.height() - 48.0 - lines * LINE - 18.0 - list;
    if spare >= 100.0 {
        let size = (spare - 30.0).min(180.0);
        library.emblem = Some(rect(inside.center().x - size / 2.0, y - 4.0, size, size));
        y -= size + 22.0;
    }
    library.about = rect(inside.min.x, y, inside.width(), lines * LINE);
    y -= lines * LINE + 18.0;
    for &era in &eras {
        buttons.push((
            Button::Era(era),
            rect(inside.min.x, y, inside.width(), 52.0),
        ));
        y -= 60.0;
    }

    // The chosen chapter. The space for each part depends on all chapters of this book, so
    // nothing moves when another one is chosen.
    let inside = chapter.inflate(-18.0);
    buttons.push((
        Button::Settings,
        rect(inside.max.x - ICON, inside.max.y, ICON, 36.0),
    ));
    let most = |lines: &dyn Fn(usize) -> usize| {
        eras.iter().map(|&era| lines(era)).max().unwrap_or(0) as f32
    };
    let about = most(&|era| text_lines(&book.about_era(era), inside.width())) * LINE;
    let story = most(&|era| {
        let notes = book.pages_of(era).map(|page| {
            let note = &book.board_of(page).puzzle().note;
            text_lines(note, inside.width())
        });
        // The name of the picture is above its story.
        notes.max().unwrap_or(0) + 2
    }) * LINE;
    let top = inside.max.y - 48.0;
    library.chapter = rect(inside.min.x, top, inside.width(), about);
    let play = rect(inside.center().x - 110.0, inside.min.y + 40.0, 220.0, 40.0);
    buttons.push((Button::Play, play));

    let pages = book.pages_of(book.chosen_era());
    let across = 4;
    let gap = 10.0;
    let rows = most(&|era| ERAS[era].pages.len().div_ceil(across));
    let room = top - about - 14.0 - (play.max.y + story + 28.0);
    let tile = ((inside.width() - gap * (across - 1) as f32) / across as f32)
        .min((room - gap * (rows - 1.0)) / rows)
        .min(132.0);
    let start = Vec2::new(
        inside.center().x - (tile * across as f32 + gap * (across - 1) as f32) / 2.0,
        top - about - 14.0,
    );
    for (i, page) in pages.enumerate() {
        let at = Vec2::new((i % across) as f32, -((i / across) as f32)) * (tile + gap);
        let corner = start + at;
        buttons.push((Button::Page(page), rect(corner.x, corner.y, tile, tile)));
    }
    let below = start.y - rows * (tile + gap) - 4.0;
    library.story = rect(inside.min.x, below, inside.width(), story);
    (buttons, library)
}

/// The book to choose when an arrow key is pressed: the nearest one in that direction.
pub fn volume_towards(book: &Book, page: Vec2, direction: Vec2) -> usize {
    let (buttons, _) = shelf(page);
    let places: Vec<(usize, Vec2)> = buttons
        .iter()
        .filter_map(|(button, rect)| match button {
            Button::Volume(volume) => Some((*volume, rect.center())),
            _ => None,
        })
        .collect();
    nearest(&places, book.chosen_volume(), direction)
}

/// The nearest of these places in a direction, or the same one if there is none.
pub(super) fn nearest<T: Copy + PartialEq>(places: &[(T, Vec2)], from: T, direction: Vec2) -> T {
    let Some((_, start)) = places.iter().find(|(place, _)| *place == from) else {
        return from;
    };
    places
        .iter()
        .map(|(place, at)| (*place, *at - *start))
        .filter(|(_, way)| way.dot(direction) > 1.0)
        // Straight ahead is better than off to the side.
        .min_by(|(_, a), (_, b)| {
            let cost = |way: &Vec2| way.dot(direction) + 2.0 * way.perp_dot(direction).abs();
            cost(a).total_cmp(&cost(b))
        })
        .map_or(from, |(place, _)| place)
}

/// The chapter before or after the chosen one in the same book.
pub fn chapter_beside(book: &Book, step: isize) -> usize {
    let era = book.chosen_era();
    let to = era.saturating_add_signed(step).min(ERAS.len() - 1);
    if volume_of(to) == volume_of(era) {
        to
    } else {
        era
    }
}
