//! Where things sit on the main menu, and on its page with the saved games. Both are in a niche in
//! the middle of a library.

use bevy::prelude::*;

use super::{Button, DESK_MARGIN, Library, library::nearest, rect};
use crate::book::{Book, SLOTS, Slot};

const TITLE: f32 = 52.0;
const CARD: f32 = 92.0;
const ITEM: Vec2 = Vec2::new(280.0, 44.0);

/// The room fills the window up to its edges.
pub(super) fn room(page: Vec2) -> Library {
    let room = Rect::from_center_size(Vec2::ZERO, page + 2.0 * DESK_MARGIN);
    let width = (page.x * 0.44).clamp(350.0, 500.0);
    let height = (page.y - 24.0).min(700.0);
    let niche = Rect::from_center_size(Vec2::ZERO, Vec2::new(width, height));
    Library {
        sheets: vec![room, niche],
        ..default()
    }
}

pub(super) fn arrange(book: &Book, page: Vec2) -> (Vec<(Button, Rect)>, Library) {
    let mut library = room(page);
    let niche = library.sheets[1];
    let inside = Rect::from_center_size(niche.center(), niche.size() - Vec2::new(32.0, 20.0));
    let buttons = if book.shows_games() {
        games(inside, book, &mut library)
    } else {
        main(inside, book, &mut library)
    };
    (buttons, library)
}

fn main(inside: Rect, book: &Book, library: &mut Library) -> Vec<(Button, Rect)> {
    let mut items = vec![
        Button::NewGame,
        Button::LoadGame,
        Button::Settings,
        Button::Credits,
        Button::Quit,
    ];
    if book.can_resume() {
        items.insert(0, Button::Continue);
    }
    let emblems = (inside.width() / 7.4).min(inside.height() * 0.1);
    let between = (inside.height() * 0.016).clamp(4.0, 12.0);
    let list = items.len() as f32 * (ITEM.y + between) - between;
    let gap = (inside.height() * 0.05).min(34.0);
    let mut y = (TITLE + gap * 0.5 + emblems + gap + list) / 2.0;
    library.heading = rect(inside.min.x, y, inside.width(), TITLE);
    y -= TITLE + gap * 0.5;
    let row = emblems * 7.4;
    library.emblem = Some(rect(-row / 2.0, y, row, emblems));
    y -= emblems + gap;
    let place = |(i, button)| {
        let top = y - i as f32 * (ITEM.y + between);
        (button, rect(-ITEM.x / 2.0, top, ITEM.x, ITEM.y))
    };
    items.into_iter().enumerate().map(place).collect()
}

fn games(inside: Rect, book: &Book, library: &mut Library) -> Vec<(Button, Rect)> {
    let mut buttons = Vec::new();
    let step = CARD + (inside.height() * 0.022).clamp(9.0, 16.0);
    let words = 44.0;
    let mut y = (TITLE + words + SLOTS as f32 * step + ITEM.y) / 2.0;
    library.heading = rect(inside.min.x, y, inside.width(), TITLE);
    y -= TITLE;
    library.about = rect(inside.min.x, y, inside.width(), words - 4.0);
    y -= words;
    let width = inside.width().min(380.0);
    for slot in 0..SLOTS {
        let place = rect(-width / 2.0, y, width, CARD);
        if matches!(book.slot(slot), Slot::Game(_)) {
            // First, because it lies on the card.
            let corner = rect(place.max.x - 38.0, place.max.y - 4.0, 34.0, 34.0);
            buttons.push((Button::Erase(slot), corner));
        }
        buttons.push((Button::Slot(slot), place));
        y -= step;
    }
    buttons.push((Button::Eras, rect(-ITEM.x / 2.0, y, ITEM.x, ITEM.y)));
    buttons
}

/// What to choose when an arrow key is pressed.
pub fn choice_towards(book: &Book, page: Vec2, direction: Vec2) -> Button {
    let (buttons, _) = arrange(book, page);
    let from = book.menu_choice();
    // The choice can be a game that cannot be opened, and there must be a way on from there.
    let is_choice = |button| button == from || book.can_press(button);
    let places: Vec<(Button, Vec2)> = buttons
        .iter()
        .filter(|(button, _)| !matches!(button, Button::Erase(_)) && is_choice(*button))
        .map(|(button, rect)| (*button, rect.center()))
        .collect();
    nearest(&places, from, direction)
}
