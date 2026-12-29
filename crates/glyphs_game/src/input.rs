//! Turns mouse, trackpad and keyboard input into strokes, page turns and moves around the page.

use bevy::{
    input::{
        gestures::PinchGesture,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseScrollUnit, MouseWheel},
    },
    prelude::*,
    window::{CursorMoved, WindowFocused},
};
use glyphs_core::{Goal, Mark, Step};

use crate::{
    Area, Book, Hover, Pointer, Turn,
    book::{Panel, Screen, Slot, Wish},
    layout::{Button, Layout, chapter_beside, choice_towards, volume_towards, zoom_to},
};

/// By place, because some keyboards need Shift to type digits.
const PENCIL_KEYS: [KeyCode; glyphs_core::MAX_COLOURS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
];
/// The signs follow the colours, so that a number always means the same thing.
const SIGN_KEYS: [KeyCode; glyphs_core::SIGNS.len()] = [
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
];
const ZOOM_STEP: f32 = 1.25;

/// What is being held down, so the mouse and keyboard never end each other's strokes.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Hand {
    #[default]
    Free,
    Mouse,
    Minimap,
    Key(KeyCode),
}

fn press_button(book: &mut Book, area: Vec2, button: Button) {
    if !book.can_press(button) {
        return;
    }
    let (notes, tip) = (!book.notes_open(), book.open_tip().is_none());
    // Doing anything closes what lies over the page.
    book.close_popups();
    match button {
        Button::Notes => book.show_notes(notes),
        Button::Tip if book.is_solved() => book.show_panel(Some(Panel::Finished)),
        Button::Tip => book.show_tip(tip),
        Button::Restart => book.show_panel(Some(Panel::Restart)),
        Button::Settings => book.show_panel(Some(Panel::Settings)),
        Button::Help => book.show_panel(Some(Panel::Help)),
        Button::Details => book.show_panel(Some(Panel::Details)),
        Button::Close => book.show_panel(None),
        Button::ConfirmRestart => book.start_again(),
        Button::Undo => {
            book.board_mut().undo();
        }
        Button::Redo => {
            book.board_mut().redo();
        }
        Button::ClearSigns => book.board_mut().clear_signs(),
        Button::Progress => book.toggle_progress(),
        Button::Turning => book.toggle_turning(),
        Button::Sign(sign) => book.pick_sign(sign),
        Button::Pencil(colour) => book.pick_pencil(colour),
        Button::PreviousPage => book.previous_page(),
        Button::NextPage => book.next_page(),
        Button::ZoomIn | Button::ZoomOut => {
            let zoom = Layout::new(book, area).zoom;
            let step = if button == Button::ZoomIn {
                ZOOM_STEP
            } else {
                1.0 / ZOOM_STEP
            };
            zoom_to(book, area, zoom * step, None);
        }
        Button::FillObvious => book.board_mut().fill_obvious_lines(),
        Button::StartTracing => book.board_mut().start_tracing(),
        Button::KeepTracing => book.board_mut().keep_tracing(),
        Button::DiscardTracing => book.board_mut().discard_tracing(),
        Button::AutoCross => book.toggle_auto_cross(),
        Button::ObviousLines => book.change_obvious_lines(),
        Button::Eras => book.go_back(),
        Button::Volume(volume) => book.open_volume(volume),
        Button::Era(era) => book.choose_era(era),
        Button::Page(page) => book.open_page(page),
        Button::Play => {
            if let Some(page) = book.chosen_page() {
                book.open_page(page);
            }
        }
        Button::Continue => book.resume(),
        Button::NewGame => book.new_game(),
        Button::LoadGame => book.show_games(),
        Button::Credits => book.show_panel(Some(Panel::Credits)),
        Button::Slot(slot) => book.pick_slot(slot),
        Button::Erase(slot) => book.show_panel(Some(Panel::Erase(slot))),
        Button::ConfirmErase => {
            if let Some(Panel::Erase(slot)) = book.panel() {
                book.wish_for(Wish::Erase(slot));
            }
        }
        Button::Menu => book.show_menu(),
        Button::Quit => book.wish_for(Wish::Quit),
    }
}

/// Shows another part of the page, if that moves the view. When all of the page is in view there
/// is nowhere to go, so a lesson about looking around accepts the attempt.
fn look(book: &mut ResMut<Book>, layout: &Layout, first: (usize, usize)) {
    let asked = matches!(
        book.step(),
        Some(Step {
            goal: Goal::LookAround,
            ..
        })
    );
    if first != layout.first || asked && layout.shows_everything() {
        book.look_from(first);
    }
}

/// Where a position in the window lies on the page.
fn page_point((camera, transform): (&Camera, &GlobalTransform), position: Vec2) -> Option<Vec2> {
    camera.viewport_to_world_2d(transform, position).ok()
}

/// Lets go of the mouse buttons when the player switches to another program, because letting go
/// there may never be reported. Bevy does the same for keys.
pub fn release_mouse(
    mut focus: MessageReader<WindowFocused>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
) {
    if focus.read().any(|change| !change.focused) {
        buttons.release_all();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    mut moved: MessageReader<CursorMoved>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    area: Res<Area>,
    mut hand: ResMut<Hand>,
    mut book: ResMut<Book>,
    mut pointer: ResMut<Pointer>,
    mut hover: ResMut<Hover>,
    turn: Res<Turn>,
) {
    let last_move = moved.read().last().map(|event| event.position);
    if matches!(*hand, Hand::Key(_)) {
        return;
    }
    // A click on the moving doors only hurries them, in `turn::hurry`.
    let clicks = !turn.moves_doors();
    let left = clicks && buttons.just_pressed(MouseButton::Left);
    let right = clicks && buttons.just_pressed(MouseButton::Right);
    if last_move.is_none() && !left && !right && *hand == Hand::Free {
        return;
    }
    let layout = Layout::new(&book, area.0);
    // The window forgets the mouse once it is outside, but a drag still has to reach the edge.
    let position = last_move.or_else(|| window.cursor_position());
    let point = position.and_then(|position| page_point(*camera, position));

    let button = point.and_then(|point| layout.button_at(point));
    hover.set_if_neq(Hover(button.filter(|_| *hand == Hand::Free)));

    if left
        && *hand == Hand::Free
        && let Some(point) = point
    {
        if let Some(button) = button {
            press_button(&mut book, area.0, button);
            pointer.set_if_neq(Pointer(None));
            let now = Layout::new(&book, area.0).button_at(point);
            hover.set_if_neq(Hover(now.filter(|now| *now == button)));
            return;
        }
        // A click next to a panel or the menu only closes it.
        if layout.panel.is_some_and(|panel| !panel.contains(point)) {
            book.show_panel(None);
            return;
        }
        if book.notes_open() {
            book.close_popups();
            return;
        }
    }
    if book.panel().is_some() || book.notes_open() {
        return;
    }
    if (left || right)
        && *hand == Hand::Free
        && let Some(point) = point
    {
        // A tip is never in the way: the click also does its normal job, except on the tip.
        if book.has_passing_tip() {
            book.close_popups();
        }
        if layout
            .tip
            .as_ref()
            .is_some_and(|tip| tip.rect.contains(point))
        {
            return;
        }
        if left && !book.in_library() && layout.minimap_cell(point).is_some() {
            *hand = Hand::Minimap;
        }
    }
    if book.in_library() {
        // Pointing at a book or a page is enough to read about it, once it can be seen.
        match button.filter(|_| !turn.is_turning()) {
            Some(Button::Volume(volume)) if volume != book.chosen_volume() => {
                book.choose_volume(volume);
            }
            Some(Button::Page(page)) if book.chosen_page().is_some_and(|now| now != page) => {
                book.choose_page(page);
            }
            Some(button)
                if book.screen() == Screen::Menu
                    && !matches!(button, Button::Erase(_))
                    && book.menu_choice() != button
                    && book.can_press(button) =>
            {
                book.choose_on_menu(button);
            }
            _ => {}
        }
        return;
    }
    if *hand == Hand::Minimap {
        if let Some(cell) = point.and_then(|point| layout.minimap_cell(point)) {
            look(&mut book, &layout, layout.centred_on(cell));
        }
        if !buttons.pressed(MouseButton::Left) {
            *hand = Hand::Free;
        }
        return;
    }

    if *hand == Hand::Free {
        let cell = point.and_then(|point| layout.cell_at(point));
        pointer.set_if_neq(Pointer(cell));
        let mark = if left { book.mark() } else { Mark::Cross };
        if let (true, Some((x, y)), false) = (left || right, cell, book.is_solved()) {
            book.board_mut().begin_stroke(x, y, mark);
            *hand = Hand::Mouse;
        }
    }
    if *hand == Hand::Mouse {
        if let Some(point) = point {
            let (x, y) = layout.nearest_cell(point);
            // Only count as a change, and so redraw, when a new cell was marked.
            if book
                .bypass_change_detection()
                .board_mut()
                .extend_stroke(x, y)
            {
                book.set_changed();
            }
        }
        if !buttons.any_pressed([MouseButton::Left, MouseButton::Right]) {
            book.board_mut().end_stroke();
            *hand = Hand::Free;
        }
    }
}

/// A mouse wheel or a pinch zooms, and two fingers on a trackpad move around.
#[allow(clippy::too_many_arguments)]
pub fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    mut pinch: MessageReader<PinchGesture>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    area: Res<Area>,
    mut book: ResMut<Book>,
    mut pointer: ResMut<Pointer>,
    mut left_over: Local<Vec2>,
) {
    let with_control = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    let mut zoom: f32 = pinch.read().map(|pinch| 1.0 + pinch.0).product();
    let mut slide = Vec2::ZERO;
    for event in wheel.read() {
        match event.unit {
            MouseScrollUnit::Line => zoom *= ZOOM_STEP.powf(event.y.clamp(-1.0, 1.0)),
            MouseScrollUnit::Pixel if with_control => zoom *= 1.0 + event.y * 0.005,
            MouseScrollUnit::Pixel => slide += Vec2::new(event.x, event.y),
        }
    }
    let busy = book.panel().is_some() || book.in_library() || book.board().is_drawing();
    if (zoom == 1.0 && slide == Vec2::ZERO) || busy {
        return;
    }

    let layout = Layout::new(&book, area.0);
    let point = window
        .cursor_position()
        .and_then(|position| page_point(*camera, position));
    // The page moves under a mouse that stays where it is.
    let mut follow = |book: &Book| {
        let cell = point.and_then(|point| Layout::new(book, area.0).cell_at(point));
        if cell.is_some() {
            pointer.set_if_neq(Pointer(cell));
        }
    };
    if zoom != 1.0 {
        let zoom = (layout.zoom * zoom).clamp(1.0, layout.largest_zoom);
        if (zoom - layout.zoom).abs() > 0.001 {
            let focus = point.and_then(|point| layout.cell_at(point));
            zoom_to(&mut book, area.0, zoom, focus);
            follow(&book);
        }
        return;
    }
    // Move by whole cells, and keep what is left for the next event.
    *left_over -= slide * (area.0.x / window.width()) / layout.cell;
    let cells = left_over.trunc();
    *left_over -= cells;
    let step = |first: usize, by: f32, shown: usize, all: usize| {
        first.saturating_add_signed(by as isize).min(all - shown)
    };
    let first = (
        step(layout.first.0, cells.x, layout.shown.0, layout.width),
        step(layout.first.1, cells.y, layout.shown.1, layout.height),
    );
    if cells != Vec2::ZERO {
        look(&mut book, &layout, first);
        follow(&book);
    }
}

/// The letter or sign on a key, in lower case. Shortcuts use it so that they match what is
/// printed on the keyboard. Keyboards for other alphabets go by the place of the key instead.
fn printed(event: &KeyboardInput) -> Option<char> {
    let Key::Character(text) = &event.logical_key else {
        return None;
    };
    let typed = text.chars().next()?.to_lowercase().next()?;
    // The Latin letters, with their accented forms, end here.
    if typed <= '\u{24f}' || !typed.is_alphabetic() {
        return Some(typed);
    }
    Some(match event.key_code {
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyL => 'l',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        _ => return None,
    })
}

pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    area: Res<Area>,
    mut hand: ResMut<Hand>,
    mut book: ResMut<Book>,
    mut pointer: ResMut<Pointer>,
    turn: Res<Turn>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // Holding an arrow key down repeats it.
    let mut arrows = (0, 0);
    // The letters pressed just now, and which keys they are on.
    let mut letters: Vec<(char, KeyCode)> = Vec::new();
    for event in typed.read().filter(|event| event.state.is_pressed()) {
        match event.key_code {
            KeyCode::ArrowLeft => arrows.0 -= 1,
            KeyCode::ArrowRight => arrows.0 += 1,
            KeyCode::ArrowUp => arrows.1 -= 1,
            KeyCode::ArrowDown => arrows.1 += 1,
            // Some keyboards have + or - on a number key, which still picks a colour or a note.
            // With Shift it types a sign on other keyboards, and that zooms.
            key if !shift && (PENCIL_KEYS.contains(&key) || SIGN_KEYS.contains(&key)) => {}
            _ if !event.repeat => {
                letters.extend(printed(event).map(|letter| (letter, event.key_code)));
            }
            _ => {}
        }
    }
    let key_of = |wanted: char| letters.iter().find(|(l, _)| *l == wanted).map(|(_, k)| *k);
    let pressed = |wanted: char| key_of(wanted).is_some();
    if matches!(*hand, Hand::Mouse | Hand::Minimap) {
        return;
    }
    if let Some(panel) = book.panel() {
        let again = match panel {
            Panel::Settings => pressed('s'),
            Panel::Help => pressed('h'),
            Panel::Details => pressed('d'),
            Panel::Credits => pressed('c'),
            Panel::Restart | Panel::Erase(_) => false,
            Panel::Finished => pressed('g'),
        };
        let digit = |key| panel == Panel::Settings && keys.just_pressed(key);
        let button = if again || keys.just_pressed(KeyCode::Escape) {
            Button::Close
        } else if panel == Panel::Restart && pressed('r') {
            // Undo cannot bring the marks back, so one key is not enough.
            Button::ConfirmRestart
        } else if panel == Panel::Finished
            && (pressed('n') || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]))
        {
            book.way_on()
        } else if matches!(panel, Panel::Erase(_)) && pressed('r') {
            Button::ConfirmErase
        } else if panel == Panel::Finished && pressed('e') {
            Button::Eras
        } else if digit(KeyCode::Digit1) {
            Button::AutoCross
        } else if digit(KeyCode::Digit2) {
            Button::ObviousLines
        } else if digit(KeyCode::Digit3) {
            Button::Progress
        } else if digit(KeyCode::Digit4) {
            Button::Turning
        } else if digit(KeyCode::Digit5) && book.screen() != Screen::Menu {
            Button::Menu
        } else {
            return;
        };
        press_button(&mut book, area.0, button);
        return;
    }

    if book.screen() == Screen::Title || turn.moves_doors() {
        // Any key opens the doors, or hurries them, in `turn::open_doors` and `turn::hurry`.
        return;
    }

    if book.screen() == Screen::Menu {
        if arrows != (0, 0) {
            let direction = Vec2::new(arrows.0 as f32, -arrows.1 as f32);
            let page = Layout::new(&book, area.0).page;
            let choice = choice_towards(&book, page, direction);
            book.choose_on_menu(choice);
        }
        let numbers = (0..).zip([KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]);
        let number = numbers.filter(|(_, key)| keys.just_pressed(*key)).last();
        let on_games = book.shows_games();
        let button = if let (Some((slot, _)), true) = (number, on_games) {
            Button::Slot(slot)
        } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            book.menu_choice()
        } else if keys.any_just_pressed([KeyCode::Backspace, KeyCode::Delete])
            && let Button::Slot(slot) = book.menu_choice()
            && matches!(book.slot(slot), Slot::Game(_))
        {
            Button::Erase(slot)
        } else if on_games && (pressed('e') || keys.just_pressed(KeyCode::Escape)) {
            Button::Eras
        } else if on_games {
            return;
        } else if pressed('n') {
            Button::NewGame
        } else if pressed('l') {
            Button::LoadGame
        } else if pressed('s') {
            Button::Settings
        } else if pressed('c') {
            Button::Credits
        } else if pressed('q') {
            Button::Quit
        } else {
            return;
        };
        press_button(&mut book, area.0, button);
        return;
    }

    if book.in_library() {
        let on_shelf = book.screen() == Screen::Shelf;
        if arrows != (0, 0) && on_shelf {
            let direction = Vec2::new(arrows.0 as f32, -arrows.1 as f32);
            let page = Layout::new(&book, area.0).page;
            let volume = volume_towards(&book, page, direction);
            book.choose_volume(volume);
        } else if arrows.1 != 0 {
            let era = chapter_beside(&book, arrows.1);
            book.choose_era(era);
        } else if let (true, Some(page)) = (arrows.0 != 0, book.chosen_page()) {
            book.choose_page(page.saturating_add_signed(arrows.0));
        }
        let button = if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            if on_shelf {
                Button::Volume(book.chosen_volume())
            } else {
                Button::Play
            }
        } else if pressed('e') || keys.just_pressed(KeyCode::Escape) {
            Button::Eras
        } else if pressed('s') {
            Button::Settings
        } else {
            return;
        };
        press_button(&mut book, area.0, button);
        return;
    }

    if arrows != (0, 0) {
        let to = match pointer.0 {
            // The first arrow press only shows where the cursor is.
            None => Layout::new(&book, area.0).first,
            Some((x, y)) => (
                x.saturating_add_signed(arrows.0)
                    .min(book.puzzle().width() - 1),
                y.saturating_add_signed(arrows.1)
                    .min(book.puzzle().height() - 1),
            ),
        };
        if matches!(*hand, Hand::Key(_)) {
            book.board_mut().extend_stroke(to.0, to.1);
        }
        let to = book.board().along_stroke(to);
        pointer.0 = Some(to);
        let layout = Layout::new(&book, area.0);
        look(&mut book, &layout, layout.revealing(to));
    }

    if *hand == Hand::Free {
        let solved = book.is_solved();
        if keys.just_pressed(KeyCode::Escape) && (book.notes_open() || book.has_passing_tip()) {
            book.close_popups();
            return;
        }
        let button = if pressed('g') {
            Some(Button::Tip)
        } else if pressed('r') {
            Some(Button::Restart)
        } else if (pressed('y') || pressed('z') && shift) && !solved {
            Some(Button::Redo)
        } else if pressed('z') && !solved {
            Some(Button::Undo)
        } else if pressed('c') && !solved {
            Some(Button::ClearSigns)
        } else if pressed('n') {
            Some(Button::NextPage)
        } else if pressed('b') {
            Some(Button::PreviousPage)
        } else if pressed('e') {
            Some(Button::Eras)
        } else if pressed('s') {
            Some(Button::Settings)
        } else if pressed('h') {
            Some(Button::Help)
        } else if pressed('d') {
            Some(Button::Details)
        } else if pressed('+') || pressed('=') || keys.just_pressed(KeyCode::NumpadAdd) {
            Some(Button::ZoomIn)
        } else if pressed('-') || pressed('_') || keys.just_pressed(KeyCode::NumpadSubtract) {
            Some(Button::ZoomOut)
        } else if pressed('o') {
            Some(Button::FillObvious)
        } else if pressed('t') {
            Some(Button::StartTracing)
        } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
            && book.board().is_tracing()
        {
            Some(Button::KeepTracing)
        } else if keys.just_pressed(KeyCode::Escape) && book.board().is_tracing() {
            Some(Button::DiscardTracing)
        } else {
            None
        };
        if let Some(button) = button {
            press_button(&mut book, area.0, button);
            if matches!(
                button,
                Button::NextPage | Button::PreviousPage | Button::Eras
            ) {
                pointer.0 = None;
            }
            return;
        }
        if solved {
            return;
        }
        for (colour, key) in (0..).zip(PENCIL_KEYS) {
            if keys.just_pressed(key) {
                press_button(&mut book, area.0, Button::Pencil(colour));
            }
        }
        for (sign, key) in (0..).zip(SIGN_KEYS) {
            if keys.just_pressed(key) {
                press_button(&mut book, area.0, Button::Sign(sign));
            }
        }

        let marks = [('f', book.mark()), ('x', Mark::Cross)];
        if let Some((x, y)) = pointer.0
            && let Some((key, mark)) = marks
                .into_iter()
                .find_map(|(letter, mark)| Some((key_of(letter)?, mark)))
        {
            let layout = Layout::new(&book, area.0);
            if layout.shows((x, y)) {
                book.close_popups();
                book.board_mut().begin_stroke(x, y, mark);
                *hand = Hand::Key(key);
            } else {
                // Never mark a cell the player cannot see: show it first.
                book.look_from(layout.revealing((x, y)));
            }
        }
    }
    // Lift the pencil when the key is let go, even within the same frame.
    if let Hand::Key(key) = *hand
        && !keys.pressed(key)
    {
        book.board_mut().end_stroke();
        *hand = Hand::Free;
    }
}

/// Moves the lesson on once the player has done what it asks.
pub fn advance_lesson(mut book: ResMut<Book>) {
    if book.is_changed() {
        book.bypass_change_detection().advance_lesson();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        camera::{ComputedCameraValues, RenderTargetInfo},
        input::{ButtonState, keyboard::NativeKey, touch::TouchPhase},
    };
    use glyphs_core::{Cell, Puzzle};

    fn app(pages: &[&str]) -> App {
        let puzzles = (1..)
            .zip(pages)
            .map(|(i, text)| (format!("page-{i}"), Puzzle::parse(text).unwrap()))
            .collect();
        with_book(Book::new(puzzles))
    }

    const AREA: Vec2 = Vec2::new(1200.0, 800.0);

    fn with_book(book: Book) -> App {
        let mut app = App::new();
        app.insert_resource(book)
            .insert_resource(Area(AREA))
            .init_resource::<Pointer>()
            .init_resource::<Hover>()
            .init_resource::<Hand>()
            .init_resource::<Turn>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<KeyboardInput>()
            .add_message::<CursorMoved>()
            .add_message::<MouseWheel>()
            .add_message::<PinchGesture>()
            .add_message::<WindowFocused>()
            .add_systems(
                Update,
                (release_mouse, mouse, scroll, keyboard, advance_lesson).chain(),
            );
        // A window and a camera that agree, one pixel to one unit.
        app.world_mut().spawn(Window {
            resolution: (AREA.x as u32, AREA.y as u32).into(),
            ..default()
        });
        let mut projection = crate::projection(AREA);
        projection.update(AREA.x, AREA.y);
        app.world_mut().spawn((
            Camera {
                computed: ComputedCameraValues {
                    clip_from_view: projection.get_clip_from_view(),
                    target_info: Some(RenderTargetInfo {
                        physical_size: AREA.as_uvec2(),
                        scale_factor: 1.0,
                    }),
                    ..default()
                },
                ..default()
            },
            GlobalTransform::default(),
        ));
        app
    }

    fn layout(app: &App) -> Layout {
        Layout::new(book(app), AREA)
    }

    /// Moves the mouse to a point on the page, which may lie outside the window.
    fn move_mouse(app: &mut App, to: Vec2) {
        let position = Vec2::new(to.x, -to.y) + AREA / 2.0;
        let mut windows = app.world_mut().query::<(Entity, &mut Window)>();
        let (window, mut state) = windows.single_mut(app.world_mut()).unwrap();
        state.set_cursor_position(Some(position));
        app.world_mut().write_message(CursorMoved {
            window,
            position,
            delta: None,
        });
        app.update();
    }

    fn mouse_button(app: &mut App, change: fn(&mut ButtonInput<MouseButton>, MouseButton)) {
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        change(&mut buttons, MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
    }

    fn slide(app: &mut App, x: f32, y: f32) {
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Pixel,
            x,
            y,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
        app.update();
    }

    fn last_page() -> App {
        let mut pages = Book::ice_age_caves();
        (0..7).for_each(|_| pages.next_page());
        with_book(pages)
    }

    /// What a US keyboard types with this key.
    fn us_key(key_code: KeyCode) -> Key {
        let name = format!("{key_code:?}");
        match key_code {
            KeyCode::Equal => Key::Character("=".into()),
            KeyCode::Minus => Key::Character("-".into()),
            _ => match name.strip_prefix("Key").or(name.strip_prefix("Digit")) {
                Some(letter) => Key::Character(letter.to_lowercase().into()),
                None => Key::Unidentified(NativeKey::Unidentified),
            },
        }
    }

    fn down(app: &mut App, key_code: KeyCode) {
        down_as(app, key_code, us_key(key_code));
    }

    fn down_as(app: &mut App, key_code: KeyCode, logical_key: Key) {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key_code);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn up(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        for &key in keys {
            down(app, key);
            up(app, key);
        }
    }

    fn asks(app: &App) -> bool {
        book(app).panel() == Some(Panel::Restart)
    }

    fn click(app: &mut App, at: Vec2) {
        move_mouse(app, at);
        mouse_button(app, ButtonInput::press);
        mouse_button(app, ButtonInput::release);
    }

    fn click_button(app: &mut App, button: Button) {
        let at = layout(app).button(button).unwrap().center();
        click(app, at);
    }

    fn book(app: &App) -> &Book {
        app.world().resource::<Book>()
    }

    #[test]
    fn a_puzzle_can_be_solved_with_the_keyboard() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[ArrowDown, KeyF, ArrowRight, KeyF, KeyZ, KeyY]);
        assert_eq!(book(&app).board().cell(1, 0), Cell::Filled(0));
        press(&mut app, &[ArrowLeft, ArrowDown, KeyF]);
        assert!(book(&app).is_solved());

        // A finished page ignores marks and undo, and R starts it again after asking.
        press(&mut app, &[KeyF, KeyZ]);
        assert!(book(&app).is_solved());
        press(&mut app, &[KeyR, Escape, KeyR]);
        assert!(book(&app).is_solved() && asks(&app));
        press(&mut app, &[KeyR]);
        assert!(!asks(&app));
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
    }

    #[test]
    fn signs_are_drawn_like_marks_and_cleared_together() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n####\n#..#\n"]);
        press(&mut app, &[ArrowDown, Digit6]);
        down(&mut app, KeyF);
        press(&mut app, &[ArrowRight, ArrowRight]);
        up(&mut app, KeyF);
        let board = book(&app).board();
        assert!((0..3).all(|x| board.sign(x, 0) == Some(1)));
        assert_eq!((board.moves(), board.cell(0, 0)), (0, Cell::Empty));

        // The mouse draws with the same tool, and X still crosses out.
        let layout = layout(&app);
        click_button(&mut app, Button::Notes);
        assert!(book(&app).notes_open());
        // A click beside the menu closes it and marks nothing.
        click(&mut app, layout.centre(0, 1));
        assert!(!book(&app).notes_open() && book(&app).board().sign(0, 1).is_none());
        click_button(&mut app, Button::Notes);
        click_button(&mut app, Button::Sign(2));
        assert!(!book(&app).notes_open());
        assert_eq!(app.world().resource::<Hover>().0, None, "the menu is gone");
        click(&mut app, layout.centre(0, 1));
        assert_eq!(book(&app).board().sign(0, 1), Some(2));
        press(&mut app, &[KeyX]);
        assert_eq!(book(&app).board().cell(0, 1), Cell::Crossed);

        press(&mut app, &[KeyC]);
        assert!(!book(&app).board().has_signs());
        press(&mut app, &[KeyZ, Digit1, KeyX, KeyF]);
        assert!(book(&app).board().has_signs());
        assert_eq!(book(&app).board().cell(0, 1), Cell::Filled(0));
    }

    #[test]
    fn a_page_can_be_reset_at_any_time_but_only_on_purpose() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[KeyR]);
        assert!(!asks(&app), "there is nothing to reset");
        press(&mut app, &[ArrowDown, KeyF, KeyR]);
        assert!(asks(&app));
        // The page waits for an answer.
        press(&mut app, &[ArrowRight, KeyF, KeyN]);
        assert!(asks(&app));
        press(&mut app, &[Escape]);
        assert!(!asks(&app));
        press(&mut app, &[KeyR]);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Filled(0));
        click_button(&mut app, Button::Close);
        assert!(!asks(&app));
        click_button(&mut app, Button::Restart);
        // So does a click beside the question.
        let page = layout(&app).page;
        click(&mut app, page / 2.0 - 5.0);
        assert!(!asks(&app));
        click_button(&mut app, Button::Restart);
        click_button(&mut app, Button::ConfirmRestart);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
        assert_eq!(book(&app).board().moves(), 0);

        // On tracing paper, Escape first answers the question.
        press(&mut app, &[ArrowDown, KeyT, KeyF, KeyR, Escape]);
        assert!(book(&app).board().is_tracing());
        press(&mut app, &[Escape]);
        assert!(!book(&app).board().is_tracing());
    }

    #[test]
    fn a_tip_goes_away_when_the_player_goes_on() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[KeyG]);
        assert_eq!(book(&app).open_tip(), None, "there is nothing to say");
        // Escape first closes the tip, and only then takes the tracing paper away.
        press(&mut app, &[ArrowDown, KeyT, KeyG]);
        assert!(book(&app).open_tip().unwrap().contains("tracing paper"));
        press(&mut app, &[Escape]);
        assert!(book(&app).open_tip().is_none() && book(&app).board().is_tracing());

        // A click on the tip only closes it. Any other click also does its normal job.
        click_button(&mut app, Button::Tip);
        let tip = layout(&app).tip.unwrap().rect;
        click(&mut app, tip.center());
        assert_eq!(book(&app).open_tip(), None);
        assert_eq!(book(&app).board().moves(), 0);
        press(&mut app, &[KeyG]);
        let layout = layout(&app);
        let cell = layout.centre(0, 1);
        assert!(!layout.tip.unwrap().rect.contains(cell));
        click(&mut app, cell);
        assert_eq!(book(&app).open_tip(), None);
        assert_eq!(book(&app).board().cell(0, 1), Cell::Filled(0));
    }

    #[test]
    fn a_window_opens_when_the_page_is_solved() {
        use KeyCode::*;
        let text = "name: T\nnote: A story.\n\n##\n#.\n";
        let mut app = app(&[text, text]);
        let finished = |app: &App| book(app).panel() == Some(Panel::Finished);
        let page = layout(&app);
        // The last tile is filled while the mouse button is still down.
        press(&mut app, &[ArrowDown, KeyF]);
        click(&mut app, page.centre(0, 1));
        move_mouse(&mut app, page.centre(1, 0));
        mouse_button(&mut app, ButtonInput::press);
        assert!(!finished(&app), "the player can still drag on");
        mouse_button(&mut app, ButtonInput::release);
        assert!(finished(&app) && book(&app).story() == "A story.");

        // It stays closed until the player asks for it.
        press(&mut app, &[Escape]);
        app.update();
        assert!(!finished(&app));
        click_button(&mut app, Button::Tip);
        assert!(finished(&app));
        press(&mut app, &[KeyG]);
        assert!(!finished(&app));
        press(&mut app, &[KeyG, KeyN]);
        assert_eq!((book(&app).page_number(), book(&app).panel()), (2, None));
        // The last page leads back to the book.
        press(
            &mut app,
            &[
                ArrowDown, KeyF, ArrowRight, KeyF, ArrowLeft, ArrowDown, KeyF,
            ],
        );
        assert!(finished(&app));
        press(&mut app, &[Enter]);
        assert!(book(&app).in_library() && book(&app).panel().is_none());
    }

    #[test]
    fn a_lesson_stays_in_view_until_the_player_hides_it() {
        use KeyCode::*;
        let mut app = with_book(Book::ice_age_caves());
        let first = book(&app).open_tip().unwrap();
        press(&mut app, &[ArrowDown, KeyF, KeyZ, Escape]);
        assert_eq!(book(&app).open_tip().unwrap(), first);
        press(&mut app, &[KeyG]);
        assert_eq!(book(&app).open_tip(), None);
        // The next step shows itself.
        let layout = layout(&app);
        move_mouse(&mut app, layout.centre(0, 2));
        mouse_button(&mut app, ButtonInput::press);
        move_mouse(&mut app, layout.centre(4, 2));
        mouse_button(&mut app, ButtonInput::release);
        let second = book(&app).open_tip().unwrap();
        assert_ne!(second, first);
        // Hiding it does not move the puzzle.
        let before = self::layout(&app).puzzle_area;
        press(&mut app, &[KeyG]);
        assert_eq!(self::layout(&app).puzzle_area, before);
    }

    #[test]
    fn help_and_details_open_and_close() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        for (key, button, panel) in [
            (KeyH, Button::Help, Panel::Help),
            (KeyD, Button::Details, Panel::Details),
            (KeyS, Button::Settings, Panel::Settings),
        ] {
            for close in [key, Escape] {
                press(&mut app, &[key]);
                assert_eq!(book(&app).panel(), Some(panel));
                press(&mut app, &[close]);
                assert_eq!(book(&app).panel(), None);
            }
            click_button(&mut app, button);
            assert_eq!(book(&app).panel(), Some(panel));
            click_button(&mut app, Button::Close);
            assert_eq!(book(&app).panel(), None);
        }
        assert_eq!(book(&app).board().moves(), 0);
    }

    #[test]
    fn holding_fill_and_moving_draws_one_stroke() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n####\n#...\n"]);
        press(&mut app, &[ArrowDown]);
        down(&mut app, KeyF);
        // Moving down after setting off to the right stays in the row.
        press(&mut app, &[ArrowRight, ArrowRight, ArrowDown, ArrowRight]);
        assert!(book(&app).board().is_drawing());
        up(&mut app, KeyF);
        assert!(!book(&app).board().is_drawing());
        assert!((0..4).all(|x| book(&app).board().cell(x, 0) == Cell::Filled(0)));
        assert_eq!(app.world().resource::<Pointer>().0, Some((3, 0)));
        press(&mut app, &[KeyZ]);
        assert!((0..4).all(|x| book(&app).board().cell(x, 0) == Cell::Empty));
    }

    #[test]
    fn number_keys_pick_colours_and_pages_keep_their_marks() {
        use KeyCode::*;
        let colour = "name: T\ncolour: a one 000000\ncolour: b two ffffff\n\nab\n";
        let mut app = app(&[colour, "name: U\n\n#.\n"]);
        press(&mut app, &[ArrowDown, KeyF, ArrowRight, Digit2, KeyF]);
        assert!(book(&app).is_solved());
        press(&mut app, &[KeyN]);
        assert_eq!((book(&app).page_number(), book(&app).pencil()), (2, 0));
        press(&mut app, &[KeyB]);
        assert!(book(&app).is_solved());
    }

    #[test]
    fn the_view_follows_the_keyboard_and_the_lesson_follows_the_player() {
        use KeyCode::*;
        let mut pages = Book::ice_age_caves();
        (0..7).for_each(|_| pages.next_page());
        let mut app = with_book(pages);
        assert!(book(&app).step().unwrap().text.contains("Zoom"));
        press(&mut app, &[Equal, Equal, Equal]);
        assert!(book(&app).step().unwrap().text.contains("Move around"));
        press(&mut app, &[ArrowRight]);
        press(&mut app, &[ArrowRight; 40]);
        press(&mut app, &[ArrowDown; 40]);
        assert_eq!(app.world().resource::<Pointer>().0, Some((29, 19)));
        assert!(Layout::new(book(&app), Vec2::new(1200.0, 800.0)).shows((29, 19)));
        assert!(book(&app).step().unwrap().text.contains("Take your time"));
    }

    #[test]
    fn tracing_paper_can_be_kept_or_discarded() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[ArrowDown, KeyT, KeyF, Escape]);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
        press(&mut app, &[KeyT, KeyF, Enter]);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Filled(0));
        assert!(!book(&app).board().is_tracing());

        // It is not offered while a page teaches how to fill lines.
        let mut app = with_book(Book::ice_age_caves());
        press(&mut app, &[KeyT]);
        assert!(!book(&app).board().is_tracing());
    }

    #[test]
    fn the_shelf_works_with_the_keyboard() {
        use KeyCode::*;
        let mut app = with_book(Book::history());
        // Keys for the page do nothing here, and locked books do not open.
        press(&mut app, &[KeyF, KeyN, ArrowRight, Enter]);
        assert_eq!(book(&app).screen(), Screen::Shelf);
        assert_eq!(book(&app).chosen_volume(), 1);
        press(&mut app, &[ArrowLeft, Enter]);
        assert_eq!(book(&app).screen(), Screen::Chapters);
        // A locked chapter can be read about but not played.
        press(&mut app, &[ArrowDown, ArrowDown, Enter]);
        assert_eq!(book(&app).screen(), Screen::Chapters);
        assert_eq!(book(&app).chosen_era(), 1);
        press(&mut app, &[ArrowUp, ArrowRight, ArrowRight, Enter]);
        assert_eq!(
            (book(&app).screen(), book(&app).page_number()),
            (Screen::Page, 3)
        );
        press(&mut app, &[KeyE, KeyE]);
        assert_eq!(book(&app).screen(), Screen::Shelf);
        press(&mut app, &[KeyE, KeyE]);
        assert_eq!(book(&app).screen(), Screen::Menu);
        press(&mut app, &[Enter]);
        assert_eq!(
            (book(&app).screen(), book(&app).page_number()),
            (Screen::Page, 3)
        );
    }

    #[test]
    fn opening_the_doors_does_not_also_press_the_menu() {
        use crate::{page, turn};
        // Two quick clicks or keys, with the second one while the doors are still moving.
        let twice = |act: &dyn Fn(&mut App)| {
            let mut book = Book::ice_age_caves();
            book.show_menu();
            book.show_title();
            let mut app = with_book(book);
            app.insert_resource(ClearColor(Color::BLACK))
                .init_resource::<Assets<Font>>()
                .init_resource::<crate::shelf::Fonts>()
                .init_resource::<Time<bevy::time::Real>>()
                .add_message::<bevy::window::RequestRedraw>()
                .add_systems(
                    Update,
                    (
                        turn::hurry.before(release_mouse),
                        (
                            turn::open_doors,
                            page::redraw.run_if(resource_changed::<Book>),
                            turn::begin,
                            turn::animate,
                        )
                            .chain()
                            .after(advance_lesson),
                    ),
                );
            app.update();
            act(&mut app);
            assert_eq!(book_of(&app), (Screen::Menu, None, None));
            assert!(app.world().resource::<Turn>().is_turning());
            act(&mut app);
            assert_eq!(book_of(&app), (Screen::Menu, None, None));
            // It ends the movement, and then the menu works as always.
            assert!(!app.world().resource::<Turn>().is_turning());
            act(&mut app);
            app
        };
        fn book_of(app: &App) -> (Screen, Option<Panel>, Option<Wish>) {
            (book(app).screen(), book(app).panel(), book(app).wish())
        }
        let app = twice(&|app| press(app, &[KeyCode::Enter]));
        assert_eq!(book(&app).screen(), Screen::Page);
        let app = twice(&|app| press(app, &[KeyCode::KeyQ]));
        assert_eq!(book(&app).wish(), Some(Wish::Quit));
        let mut menu = Book::ice_age_caves();
        menu.show_menu();
        let at = Layout::new(&menu, AREA).button(Button::Settings).unwrap();
        let app = twice(&|app| click(app, at.center()));
        assert_eq!(book(&app).panel(), Some(Panel::Settings));
    }

    #[test]
    fn the_main_menu_works_with_the_keyboard_and_the_mouse() {
        use KeyCode::*;
        let mut app = with_book(Book::ice_age_caves());
        press(&mut app, &[KeyN, KeyS, Digit5]);
        assert_eq!(book(&app).screen(), Screen::Menu);
        assert_eq!(book(&app).panel(), None);
        // There is no way to the main menu from itself.
        press(&mut app, &[KeyS, Digit5, Escape]);
        assert_eq!(book(&app).panel(), None);
        press(&mut app, &[KeyC]);
        assert_eq!(book(&app).panel(), Some(Panel::Credits));
        press(&mut app, &[Escape, Digit1]);
        assert_eq!(book(&app).screen(), Screen::Menu, "no games are in sight");
        press(&mut app, &[ArrowDown, Enter]);
        assert_eq!(book(&app).wish(), Some(Wish::Open(1)), "a new game");

        // The saved games. There is nothing to erase in an empty place.
        press(&mut app, &[KeyL, ArrowDown, Backspace]);
        assert_eq!(book(&app).panel(), None);
        press(&mut app, &[ArrowUp, Backspace, Escape]);
        assert_eq!(book(&app).wish(), Some(Wish::Open(1)), "it was only asked");
        press(&mut app, &[Backspace, KeyR]);
        assert_eq!(book(&app).wish(), Some(Wish::Erase(0)));
        press(&mut app, &[Escape]);
        press(&mut app, &[KeyQ]);
        assert!(book(&app).shows_games() && book(&app).wish() != Some(Wish::Quit));
        press(&mut app, &[Escape, KeyQ]);
        assert_eq!(book(&app).wish(), Some(Wish::Quit));
        press(&mut app, &[KeyL, Digit1]);
        let page = |app: &App| (book(app).screen(), book(app).page_number());
        assert_eq!(page(&app), (Screen::Page, 2));

        press(&mut app, &[KeyS, Digit5]);
        click_button(&mut app, Button::LoadGame);
        let erase = layout(&app).button(Button::Erase(0)).unwrap().center();
        move_mouse(&mut app, erase);
        mouse_button(&mut app, ButtonInput::press);
        assert_eq!(book(&app).panel(), Some(Panel::Erase(0)));
        mouse_button(&mut app, ButtonInput::release);
        click_button(&mut app, Button::Close);
        click_button(&mut app, Button::Eras);
        click_button(&mut app, Button::Continue);
        assert_eq!(page(&app), (Screen::Page, 2));
    }

    #[test]
    fn settings_catch_the_keys_while_open() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n", "name: U\n\n#.\n"]);
        press(&mut app, &[KeyS, Digit1, KeyN]);
        assert_eq!(book(&app).page_number(), 1);
        assert!(!book(&app).auto_cross());
        press(&mut app, &[KeyS, KeyO]);
        assert!(book(&app).is_solved(), "every line of this page is obvious");
    }

    #[test]
    fn numbers_on_the_settings_pick_no_colours_or_notes() {
        use KeyCode::*;
        let mut app = app(&["name: T\ncolour: a one 000000\ncolour: b two ffffff\n\nab\n"]);
        let before = book(&app).mark();
        press(&mut app, &[KeyS, Digit1, Digit2, Digit3, Digit4]);
        assert_eq!(book(&app).mark(), before);
        press(&mut app, &[Digit5]);
        assert_eq!(book(&app).screen(), Screen::Menu);
        assert_eq!(book(&app).mark(), before);
    }

    #[test]
    fn a_fast_drag_out_of_the_window_reaches_the_edge() {
        let mut app = app(&["name: T\n\n#####\n#....\n"]);
        let start = layout(&app).centre(0, 0);
        move_mouse(&mut app, start);
        mouse_button(&mut app, ButtonInput::press);
        move_mouse(&mut app, start + Vec2::new(2000.0, 0.0));
        mouse_button(&mut app, ButtonInput::release);
        assert!((0..5).all(|x| book(&app).board().cell(x, 0) == Cell::Filled(0)));
    }

    #[test]
    fn a_stroke_ends_when_the_window_loses_focus() {
        let mut app = app(&["name: T\n\n#####\n#####\n"]);
        let layout = layout(&app);
        move_mouse(&mut app, layout.centre(0, 0));
        mouse_button(&mut app, ButtonInput::press);
        move_mouse(&mut app, layout.centre(1, 0));
        // The button is let go over another program, so this window never hears of it.
        app.world_mut().write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: false,
        });
        app.update();
        assert!(!book(&app).board().is_drawing());
        move_mouse(&mut app, layout.centre(4, 0));
        assert_eq!(book(&app).board().cell(4, 0), Cell::Empty);
        // The next click works at once.
        move_mouse(&mut app, layout.centre(3, 1));
        mouse_button(&mut app, ButtonInput::press);
        assert_eq!(book(&app).board().cell(3, 1), Cell::Filled(0));
    }

    #[test]
    fn the_cursor_stays_under_the_mouse_when_the_page_moves() {
        let mut app = last_page();
        press(&mut app, &[KeyCode::Equal; 4]);
        let point = layout(&app).centre(12, 8);
        move_mouse(&mut app, point);
        assert_eq!(app.world().resource::<Pointer>().0, Some((12, 8)));
        let step = layout(&app).cell;
        slide(&mut app, -2.1 * step, -1.1 * step);
        assert_eq!(app.world().resource::<Pointer>().0, Some((14, 9)));
    }

    #[test]
    fn keys_never_mark_a_cell_that_is_out_of_sight() {
        use KeyCode::*;
        let mut app = last_page();
        press(&mut app, &[Equal, Equal, Equal, Equal]);
        app.world_mut().resource_mut::<Book>().look_from((0, 0));
        press(&mut app, &[ArrowDown]);
        assert_eq!(app.world().resource::<Pointer>().0, Some((0, 0)));
        app.world_mut().resource_mut::<Book>().look_from((9, 9));
        press(&mut app, &[KeyF]);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
        assert!(
            layout(&app).shows((0, 0)),
            "the first press shows the cursor"
        );
        press(&mut app, &[KeyF]);
        assert_eq!(book(&app).board().cell(0, 0), Cell::Filled(0));
    }

    #[test]
    fn looking_around_counts_when_the_whole_page_is_in_view() {
        let ways: [fn(&mut App); 3] = [
            |app| press(app, &[KeyCode::ArrowRight]),
            |app| slide(app, 90.0, 0.0),
            |app| {
                let map = layout(app).minimap.unwrap();
                move_mouse(app, map.center());
                mouse_button(app, ButtonInput::press);
            },
        ];
        for look_around in ways {
            let mut app = last_page();
            press(&mut app, &[KeyCode::Minus; 6]);
            assert!(layout(&app).shows_everything());
            assert!(book(&app).step().unwrap().text.contains("Move around"));
            look_around(&mut app);
            assert!(book(&app).step().unwrap().text.contains("Take your time"));
        }
    }

    /// Presses a key at a US position that has something else printed on it.
    fn press_as(app: &mut App, key: KeyCode, printed: &str) {
        down_as(app, key, Key::Character(printed.into()));
        up(app, key);
    }

    #[test]
    fn shortcuts_follow_the_printed_letters() {
        use KeyCode::*;
        let filled = |app: &App| book(app).board().cell(0, 0) == Cell::Filled(0);
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[ArrowDown, KeyF]);
        // German keyboards swap Y and Z.
        press_as(&mut app, KeyY, "z");
        assert!(!filled(&app), "Z undoes");
        press_as(&mut app, KeyZ, "y");
        assert!(filled(&app), "Y redoes");
        press_as(&mut app, KeyY, "Z");
        assert!(!filled(&app), "Caps Lock makes no difference");

        // Turkish keyboards have - where US ones have =.
        let mut app = last_page();
        press(&mut app, &[NumpadAdd]);
        let before = layout(&app).zoom;
        press_as(&mut app, Equal, "-");
        assert!(layout(&app).zoom < before);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(ShiftLeft);
        press_as(&mut app, Digit4, "+");
        assert!((layout(&app).zoom - before).abs() < 0.01);
        assert_eq!(book(&app).pencil(), 0);
    }

    #[test]
    fn keyboards_without_these_letters_use_their_places() {
        use KeyCode::*;
        let mut app = app(&["name: T\n\n##\n#.\n"]);
        press(&mut app, &[ArrowDown]);
        // Russian, where the F key types another letter.
        down_as(&mut app, KeyF, Key::Character("\u{430}".into()));
        assert!(book(&app).board().is_drawing());
        up(&mut app, KeyF);
        assert!(!book(&app).board().is_drawing());
        press_as(&mut app, KeyZ, "\u{44f}");
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
        // On a Turkish F keyboard this place holds a Latin letter that is no shortcut.
        press_as(&mut app, KeyF, "\u{131}");
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
    }

    #[test]
    fn number_keys_work_where_digits_need_shift() {
        let mut app = last_page();
        // French keyboards type an accented letter here.
        press_as(&mut app, KeyCode::Digit2, "\u{e9}");
        assert_eq!(book(&app).pencil(), 1);
        // They have - on 6, and Czech ones have + on 1.
        let before = layout(&app).zoom;
        press_as(&mut app, KeyCode::Digit6, "-");
        assert_eq!(book(&app).picked_sign(), Some(1));
        press_as(&mut app, KeyCode::Digit1, "+");
        assert_eq!((book(&app).picked_sign(), book(&app).pencil()), (None, 0));
        assert_eq!(layout(&app).zoom, before);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn typing_a_plus_with_shift_zooms_without_cheating() {
        use KeyCode::*;
        let mut app = last_page();
        app.add_systems(
            Update,
            crate::book::cheats::cheat.after(scroll).before(keyboard),
        );
        let hold = |app: &mut App, key| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        };
        press(&mut app, &[ArrowDown, KeyF]);
        let before = layout(&app).zoom;
        // Turkish keyboards type + here.
        hold(&mut app, ShiftLeft);
        press_as(&mut app, Digit4, "+");
        assert_eq!(book(&app).board().cell(0, 0), Cell::Filled(0));
        assert!(layout(&app).zoom > before);

        // With Control it is only the cheat, which also resets the view.
        hold(&mut app, ControlLeft);
        press_as(&mut app, Digit4, "+");
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
        assert_eq!(layout(&app).zoom, before);
    }
}
