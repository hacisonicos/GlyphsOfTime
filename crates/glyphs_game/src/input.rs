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
    Area, Book, Pointer,
    layout::{Button, Layout, era_towards, zoom_to},
};

/// By place, because some keyboards need Shift to type digits.
const PENCIL_KEYS: [KeyCode; glyphs_core::MAX_COLOURS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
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
    match button {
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
        Button::Settings => book.settings_open = !book.settings_open,
        Button::AutoCross => book.toggle_auto_cross(),
        Button::ObviousLines => book.change_obvious_lines(),
        Button::Eras if book.tree_open() => book.leave_tree(),
        Button::Eras => book.show_tree(),
        Button::Era(era) => {
            book.choose_era(era);
            book.enter_era(era);
        }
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
) {
    let last_move = moved.read().last().map(|event| event.position);
    if matches!(*hand, Hand::Key(_)) {
        return;
    }
    let left = buttons.just_pressed(MouseButton::Left);
    let right = buttons.just_pressed(MouseButton::Right);
    if last_move.is_none() && !left && !right && *hand == Hand::Free {
        return;
    }
    let layout = Layout::new(&book, area.0);
    // The window forgets the mouse once it is outside, but a drag still has to reach the edge.
    let position = last_move.or_else(|| window.cursor_position());
    let point = position.and_then(|position| page_point(*camera, position));

    if left
        && *hand == Hand::Free
        && let Some(point) = point
    {
        if let Some(button) = layout.button_at(point) {
            press_button(&mut book, area.0, button);
            pointer.set_if_neq(Pointer(None));
            return;
        }
        let on_page = !book.settings_open && !book.tree_open();
        if on_page && layout.minimap_cell(point).is_some() {
            *hand = Hand::Minimap;
        }
    }
    if book.settings_open {
        return;
    }
    if book.tree_open() {
        // Pointing at an era is enough to read about it.
        if let Some(Button::Era(era)) = point.and_then(|point| layout.button_at(point))
            && era != book.chosen_era()
        {
            book.choose_era(era);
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
        let mark = if left {
            Mark::Fill(book.pencil())
        } else {
            Mark::Cross
        };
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
    let busy = book.settings_open || book.tree_open() || book.board().is_drawing();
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
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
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
) {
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
    if book.settings_open {
        if pressed('s') || keys.just_pressed(KeyCode::Escape) {
            book.settings_open = false;
        } else if keys.just_pressed(KeyCode::Digit1) {
            book.toggle_auto_cross();
        } else if keys.just_pressed(KeyCode::Digit2) {
            book.change_obvious_lines();
        }
        return;
    }

    if book.tree_open() {
        if arrows != (0, 0) {
            let layout = Layout::new(&book, area.0);
            let direction = Vec2::new(arrows.0 as f32, -arrows.1 as f32);
            let era = era_towards(&layout, book.chosen_era(), direction);
            book.choose_era(era);
        }
        let button = if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            Button::Era(book.chosen_era())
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
        let button = if pressed('n') {
            Some(Button::NextPage)
        } else if pressed('b') {
            Some(Button::PreviousPage)
        } else if pressed('e') {
            Some(Button::Eras)
        } else if pressed('s') {
            Some(Button::Settings)
        } else if pressed('+') || pressed('=') || keys.just_pressed(KeyCode::NumpadAdd) {
            Some(Button::ZoomIn)
        } else if pressed('-') || pressed('_') || keys.just_pressed(KeyCode::NumpadSubtract) {
            Some(Button::ZoomOut)
        } else if pressed('o') && book.offers_obvious_lines() {
            Some(Button::FillObvious)
        } else if pressed('t') && book.offers_tracing() {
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
        if book.is_solved() {
            if pressed('r') && book.asks_to_restart() {
                book.start_again();
            } else if pressed('r') {
                // Undo cannot bring the picture back, so one key is not enough.
                book.ask_to_restart(true);
            } else if keys.just_pressed(KeyCode::Escape) && book.asks_to_restart() {
                book.ask_to_restart(false);
            }
            return;
        }
        for (colour, key) in (0..).zip(PENCIL_KEYS) {
            if keys.just_pressed(key) {
                book.pick_pencil(colour);
            }
        }
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if pressed('y') || pressed('z') && shift {
            book.board_mut().redo();
        } else if pressed('z') {
            book.board_mut().undo();
        }

        let marks = [('f', Mark::Fill(book.pencil())), ('x', Mark::Cross)];
        if let Some((x, y)) = pointer.0
            && let Some((key, mark)) = marks
                .into_iter()
                .find_map(|(letter, mark)| Some((key_of(letter)?, mark)))
        {
            let layout = Layout::new(&book, area.0);
            if layout.shows((x, y)) {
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
            .init_resource::<Hand>()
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
        assert!(book(&app).is_solved() && book(&app).asks_to_restart());
        press(&mut app, &[KeyR]);
        assert!(!book(&app).asks_to_restart());
        assert_eq!(book(&app).board().cell(0, 0), Cell::Empty);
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
    fn the_tree_works_with_the_keyboard() {
        use KeyCode::*;
        let mut app = with_book(Book::history());
        // Keys for the page do nothing here, and locked eras do not open.
        press(&mut app, &[KeyF, KeyN, KeyE, ArrowRight, Enter]);
        assert!(book(&app).tree_open());
        assert_eq!(book(&app).chosen_era(), 1);
        press(&mut app, &[ArrowLeft, Enter]);
        assert!(!book(&app).tree_open());
        press(&mut app, &[KeyN, KeyE]);
        assert!(book(&app).tree_open());
        press(&mut app, &[KeyE]);
        assert_eq!(
            (book(&app).tree_open(), book(&app).page_number()),
            (false, 2)
        );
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
        let before = layout(&app).zoom;
        press_as(&mut app, Equal, "-");
        assert!(layout(&app).zoom < before);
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
