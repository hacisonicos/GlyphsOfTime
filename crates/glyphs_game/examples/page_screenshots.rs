//! Plays every page with simulated mouse input and saves pictures of the page.
//!
//! cargo run -p glyphs_game --example page_screenshots -- <folder>

use std::path::PathBuf;

use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    window::{CursorMoved, CursorOptions},
    winit::WinitSettings,
};
use glyphs_core::{Cell, Mark, solve_by_lines};
use glyphs_game::{
    Area, Book, Turn,
    book::{Panel, Screen},
    layout::{Button, Layout},
};

enum Step {
    Move(usize, usize),
    /// Only moves to a button.
    Point(Button),
    /// Moves to a button and clicks it.
    Click(Button),
    /// Clicks a cell of the minimap.
    Map(usize, usize),
    /// Fills the cells of a row that are not filled yet, moving the view when needed.
    Fill {
        y: usize,
        from: usize,
        to: usize,
        colour: u8,
    },
    Resize(f32, f32),
    Press(MouseButton),
    Release(MouseButton),
    /// Presses the key with this letter.
    Key(KeyCode, &'static str),
    Check(&'static str, fn(&Book) -> bool),
    /// Waits until everything lies still.
    Picture(&'static str),
    /// Takes a picture when a page has turned this far.
    Midway(&'static str, f32),
}

#[derive(Resource)]
struct Script {
    steps: std::vec::IntoIter<Step>,
    folder: PathBuf,
    wait: u32,
    pictures_left: usize,
    release_next: bool,
    /// Steps to play before the rest of the script.
    next: Vec<Step>,
    /// Where the script has put the mouse.
    mouse: Option<Vec2>,
}

fn main() {
    let folder = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("pass a folder for the pictures"),
    );
    std::fs::create_dir_all(&folder).expect("the folder can be created");

    let mut app = glyphs_game::app();
    let mut book = Book::history();
    book.show_menu();
    app.insert_resource(book);
    let steps = script();
    let pictures_left = steps
        .iter()
        .filter(|s| matches!(s, Step::Picture(_) | Step::Midway(..)))
        .count();
    app.insert_resource(WinitSettings::continuous())
        .insert_resource(Script {
            steps: steps.into_iter(),
            folder,
            wait: 30,
            pictures_left,
            release_next: false,
            next: Vec::new(),
            mouse: None,
        })
        .add_systems(Startup, ignore_real_mouse)
        .add_systems(PreUpdate, play.after(InputSystems));
    app.run();
}

/// Lets the real mouse pass through the window, so using the computer cannot disturb the script.
fn ignore_real_mouse(mut cursor: Single<&mut CursorOptions>) {
    cursor.hit_test = false;
}

fn script() -> Vec<Step> {
    use Step::*;
    let (left, right) = (MouseButton::Left, MouseButton::Right);
    let drag = |button, from: (usize, usize), to: (usize, usize)| {
        [
            Move(from.0, from.1),
            Press(button),
            Move(to.0, to.1),
            Release(button),
        ]
    };
    let click = |x, y| drag(left, (x, y), (x, y));
    let mut steps = vec![
        Check("the game starts with closed doors", |book| {
            book.screen() == Screen::Title
        }),
        Picture("82-doors"),
        Key(KeyCode::Space, " "),
        Midway("83-doors-open", 0.45),
        Midway("84-doors-open-wide", 0.75),
        Check("the doors open to the main menu", |book| {
            book.screen() == Screen::Menu && !book.can_resume()
        }),
        Picture("70-menu-new"),
        Click(Button::Credits),
        Picture("76-credits"),
        Click(Button::Close),
        Click(Button::NewGame),
        Check("a new game starts at the shelf", |book| {
            book.screen() == Screen::Shelf
        }),
        Picture("00-shelf"),
        Click(Button::Volume(1)),
        Check("a locked book stays closed", |book| {
            book.screen() == Screen::Shelf
        }),
        Picture("00-shelf-locked"),
        Click(Button::Volume(0)),
        Midway("50-cover-lifts", 0.25),
        Midway("51-cover-opens", 0.6),
        Midway("52-contents-unfold", 0.85),
        Picture("00-chapters"),
        Point(Button::Play),
        Picture("81-pointing-at-play"),
        Click(Button::Era(1)),
        Picture("00-chapter-locked"),
        Click(Button::Play),
        Check("a locked chapter stays closed", Book::in_library),
        Click(Button::Era(0)),
        Click(Button::Play),
    ];

    // Turn through a book of our own to know every answer in advance.
    let mut book = Book::ice_age_caves();
    let caves = (1..=book.page_count()).map(|page| (0, page));
    for (era, page) in caves
        .chain((1..=4).map(|page| (1, page)))
        .chain((1..=8).map(|page| (2, page)))
    {
        // The caves have pages with their own checks.
        let special = 100 * era + page;
        if special == 101 {
            steps.push(Click(Button::Eras));
            steps.push(Picture("18-chapters-solved"));
            steps.push(Click(Button::Settings));
            steps.push(Picture("19-chapters-settings"));
            steps.push(Click(Button::Close));
            for (name, width, height) in [
                ("20-chapters-smallest", 640.0, 560.0),
                ("21-chapters-portrait", 700.0, 1000.0),
            ] {
                steps.push(Resize(width, height));
                steps.push(Picture(name));
            }
            steps.push(Click(Button::Eras));
            steps.push(Midway("54-book-closes", 0.4));
            for (name, width, height) in [
                ("20-shelf-smallest", 640.0, 560.0),
                ("21-shelf-portrait", 700.0, 1000.0),
            ] {
                steps.push(Resize(width, height));
                steps.push(Picture(name));
            }
            steps.push(Resize(1200.0, 800.0));
            steps.push(Click(Button::Volume(0)));
            steps.push(Click(Button::Era(1)));
            steps.push(Click(Button::Play));
            book.enter_era(1);
            steps.push(Check("the new era opens", |book| {
                !book.in_library() && book.era().name == "First farmers"
            }));
            steps.push(Picture("22-finds"));
        }
        if special == 201 {
            steps.push(Click(Button::Eras));
            steps.push(Click(Button::Eras));
            steps.push(Picture("26-shelf-second-book"));
            steps.push(Click(Button::Volume(1)));
            steps.push(Picture("26-second-book"));
            // Clicking a page opens it.
            steps.push(Click(Button::Page(12)));
            book.enter_era(2);
            steps.push(Check("Ancient Egypt opens", |book| {
                !book.in_library() && book.era().name == "Ancient Egypt"
            }));
            steps.push(Picture("27-fold-lesson"));
            steps.extend(drag(left, (0, 0), (2, 0)));
            steps.push(Check("a block beside the fold is marked", |book| {
                !book.board().row_possible(0)
            }));
            steps.push(Key(KeyCode::KeyZ, "z"));
        }
        if special == 208 {
            steps.push(Resize(640.0, 560.0));
            steps.push(Picture("29-fold-smallest"));
            steps.push(Resize(1200.0, 800.0));
            // The first row starts with a gap, and column 1 is empty at the top.
            steps.extend(drag(left, (0, 0), (0, 0)));
            steps.extend(drag(left, (3, 1), (3, 1)));
            steps.push(Picture("29-red-marks"));
            steps.push(Key(KeyCode::KeyZ, "z"));
            steps.push(Key(KeyCode::KeyZ, "z"));
        }
        if special == 203 {
            steps.push(Picture("28-fold"));
            steps.push(Click(Button::Tip));
            steps.push(Picture("55-tip"));
            steps.push(Resize(640.0, 560.0));
            steps.push(Picture("62-tip-smallest"));
            steps.push(Resize(1200.0, 800.0));
            steps.push(Click(Button::Tip));
        }
        match special {
            1 => {
                steps.push(Picture("01-first-lesson"));
                steps.extend(drag(left, (0, 2), (4, 2)));
                steps.push(Check("the lesson moves on", |book| {
                    book.step()
                        .is_some_and(|step| step.text.starts_with("Columns"))
                }));
                steps.push(Picture("02-second-step"));
            }
            2 => {
                steps.extend(drag(right, (2, 0), (2, 0)));
                steps.push(Check("crossing out moves the lesson on", |book| {
                    book.step()
                        .is_some_and(|step| step.text.starts_with("Now fill"))
                }));
            }
            3 => {
                steps.extend(drag(left, (1, 2), (6, 2)));
                steps.extend(click(7, 0));
                steps.push(Check("only the mistake is marked", |book| {
                    let board = book.board();
                    !board.row_possible(0)
                        && (1..7).all(|y| board.row_possible(y))
                        && (0..8).all(|x| board.column_possible(x))
                }));
                steps.push(Picture("03-mistake-lesson"));
                steps.push(Key(KeyCode::KeyZ, "z"));
                steps.push(Check("undo ends the mistake", |book| {
                    book.step()
                        .is_some_and(|step| step.text.starts_with("Solve"))
                }));
            }
            4 => {
                // A fast drag that drifts out of its row.
                steps.extend(drag(left, (0, 3), (9, 4)));
                steps.push(Check("a drag fills its row", |book| {
                    (0..10).all(|x| book.board().cell(x, 3) == Cell::Filled(0))
                }));
                steps.push(Key(KeyCode::KeyZ, "z"));
                steps.push(Click(Button::FillObvious));
                steps.push(Check("obvious lines are filled", |book| {
                    !book.board().has_obvious_lines()
                }));
                steps.push(Picture("04-obvious-lines"));
                steps.push(Key(KeyCode::KeyZ, "z"));
                steps.push(Click(Button::Settings));
                steps.push(Picture("05-settings"));
                // A switch that is off, with the mouse still on it.
                steps.push(Click(Button::Progress));
                steps.push(Picture("79-switch-off"));
                steps.push(Click(Button::Progress));
                steps.push(Click(Button::Close));
            }
            5 => {
                steps.extend(drag(left, (0, 4), (4, 4)));
                steps.push(Picture("06-pencil-lesson"));
            }
            6 => {
                steps.push(Picture("38-sign-lesson"));
                for (sign, y) in [(0, 0), (1, 1), (2, 2), (3, 3)] {
                    steps.push(Click(Button::Notes));
                    if sign == 0 {
                        steps.push(Picture("43-notes-menu"));
                    }
                    steps.push(Click(Button::Sign(sign)));
                    steps.extend(drag(left, (0, y), (3, y)));
                }
                steps.push(Check("signs are not marks", |book| {
                    let board = book.board();
                    board.sign(0, 0) == Some(0)
                        && board.moves() == 0
                        && (0..10).all(|x| board.cell(x, 0) == Cell::Empty)
                        && (0..10).all(|x| board.column_possible(x))
                }));
                steps.push(Picture("39-signs"));
                steps.push(Click(Button::Pencil(0)));
                steps.extend(drag(left, (5, 0), (6, 0)));
                steps.push(Check("a drag is one move", |book| {
                    book.board().moves() == 1
                }));
                for (button, name) in [(Button::Help, "44-help"), (Button::Details, "45-details")] {
                    steps.push(Click(button));
                    steps.push(Picture(name));
                    steps.push(Click(Button::Close));
                }
                steps.push(Click(Button::Restart));
                steps.push(Picture("40-reset"));
                steps.push(Click(Button::ConfirmRestart));
                steps.push(Check("the page is reset", |book| {
                    !book.board().is_started()
                }));
                // Signs left on the page must not get in the way of solving it.
                steps.push(Click(Button::Notes));
                steps.push(Click(Button::Sign(1)));
                steps.extend(drag(left, (0, 4), (9, 4)));
            }
            7 => {
                steps.push(Click(Button::StartTracing));
                // A wrong idea: this row has room for only two cells.
                steps.extend([Move(3, 0), Press(left), Move(7, 0)]);
                steps.push(Check("the drag is counted", |book| {
                    book.board().drag_count() == Some(((7, 0), 5))
                }));
                steps.push(Picture("15-drag-counter"));
                steps.push(Release(left));
                steps.extend(drag(left, (3, 7), (13, 7)));
                steps.push(Picture("16-tracing-paper"));
                steps.push(Click(Button::DiscardTracing));
                steps.push(Check("discarding clears the idea", |book| {
                    !book.board().is_tracing()
                        && (0..15).all(|x| book.board().cell(x, 0) == Cell::Empty)
                }));
                steps.push(Click(Button::StartTracing));
                steps.extend(drag(left, (3, 7), (13, 7)));
                steps.push(Click(Button::KeepTracing));
                steps.push(Check("keeping saves the idea", |book| {
                    !book.board().is_tracing() && book.board().cell(3, 7) == Cell::Filled(0)
                }));
            }
            8 => {
                steps.push(Picture("07-large-page"));
                steps.extend((0..3).map(|_| Click(Button::ZoomIn)));
                steps.push(Map(25, 5));
                steps.push(Check("the map moves the view", |book| {
                    book.view().first.is_some_and(|first| first.0 > 5)
                }));
            }
            _ => {}
        }

        let answer = solve_by_lines(book.puzzle()).expect("the puzzle is fair");
        for colour in 0..book.puzzle().colours.len() as u8 {
            if colour > 0 || special == 5 || book.puzzle().colours.len() > 1 {
                steps.push(Click(Button::Pencil(colour)));
            }
            for (y, row) in answer.iter().enumerate() {
                let mut x = 0;
                while x < row.len() {
                    let length = row[x..]
                        .iter()
                        .take_while(|c| **c == Cell::Filled(colour))
                        .count();
                    if length > 0 {
                        steps.push(Fill {
                            y,
                            from: x,
                            to: x + length - 1,
                            colour,
                        });
                    }
                    x += length.max(1);
                }
            }
            match (special, colour) {
                (6, 1) => {
                    steps.push(Picture("08-three-colours"));
                    for (name, width, height) in [
                        ("41-signs-smallest", 640.0, 560.0),
                        ("42-signs-portrait", 700.0, 1000.0),
                    ] {
                        steps.push(Resize(width, height));
                        steps.push(Picture(name));
                    }
                    steps.push(Resize(1200.0, 800.0));
                }
                (8, 1) => {
                    steps.push(Picture("09-zoomed-in"));
                    for (name, width, height) in [
                        ("10-smallest", 640.0, 560.0),
                        ("11-portrait", 700.0, 1000.0),
                        ("12-wide", 1400.0, 620.0),
                    ] {
                        steps.push(Resize(width, height));
                        steps.push(Picture(name));
                    }
                    steps.push(Resize(1200.0, 800.0));
                }
                _ => {}
            }
        }
        steps.push(Check("the page is solved", Book::is_solved));
        // Solve it in our own book too, so that the same eras open.
        for (y, row) in answer.iter().enumerate() {
            for (x, &cell) in row.iter().enumerate() {
                if let Cell::Filled(colour) = cell {
                    book.board_mut().begin_stroke(x, y, Mark::Fill(colour));
                }
            }
        }
        book.board_mut().end_stroke();
        steps.push(Check("the end of the page is shown", |book| {
            book.panel() == Some(Panel::Finished)
        }));
        match special {
            1 => steps.push(Picture("56-finished")),
            7 => steps.push(Picture("57-finished-hand")),
            8 => steps.push(Picture("58-finished-era")),
            104 => steps.push(Picture("59-finished-book")),
            207 => {
                steps.push(Picture("60-finished-scroll"));
                steps.push(Resize(640.0, 560.0));
                steps.push(Picture("61-finished-smallest"));
                steps.push(Resize(1200.0, 800.0));
            }
            _ => {}
        }
        // Some pages go on from the window, and others from the page.
        if special != 2 {
            steps.push(Click(Button::Close));
        }
        match special {
            102 => steps.push(Picture("23-pot")),
            103 => steps.push(Picture("24-house")),
            104 => steps.push(Picture("25-stones")),
            201 => steps.push(Picture("30-ankh")),
            202 => steps.push(Picture("31-viper")),
            203 => steps.push(Picture("32-djed")),
            204 => steps.push(Picture("33-lotus")),
            205 => steps.push(Picture("34-eye")),
            206 => steps.push(Picture("35-scarab")),
            207 => steps.push(Picture("36-ibis")),
            208 => {
                steps.push(Picture("37-headcloth"));
                steps.push(Click(Button::Eras));
                steps.push(Picture("47-second-book-solved"));
                steps.push(Click(Button::Era(3)));
                steps.push(Picture("48-coming-later"));
                steps.push(Click(Button::Settings));
                steps.push(Picture("71-settings-menu-row"));
                steps.push(Click(Button::Menu));
                steps.push(Picture("72-menu"));
                steps.push(Click(Button::LoadGame));
                steps.push(Picture("77-load"));
                steps.push(Click(Button::Erase(0)));
                steps.push(Picture("73-erase"));
                steps.push(Point(Button::Close));
                steps.push(Picture("80-pointing"));
                steps.push(Click(Button::Close));
                for (name, width, height) in [
                    ("74-menu-smallest", 640.0, 560.0),
                    ("75-menu-portrait", 700.0, 1000.0),
                ] {
                    steps.push(Resize(width, height));
                    steps.push(Picture(name));
                    if width == 640.0 {
                        steps.push(Click(Button::Eras));
                        steps.push(Picture("78-list-smallest"));
                    }
                }
                steps.push(Resize(1200.0, 800.0));
                steps.push(Click(Button::Continue));
                steps.push(Check("the game goes on at the same page", |book| {
                    book.screen() == Screen::Page && book.puzzle().name == "Royal headcloth"
                }));
            }
            7 => {
                steps.push(Picture("13-hand"));
                steps.push(Click(Button::Details));
                steps.push(Picture("46-details-solved"));
                steps.push(Click(Button::Close));
                steps.push(Key(KeyCode::KeyR, "r"));
                steps.push(Check("starting again asks first", |book| {
                    book.is_solved() && book.panel() == Some(Panel::Restart)
                }));
                steps.push(Picture("17-start-again"));
                steps.push(Click(Button::Close));
            }
            8 => {
                steps.extend((0..12).map(|_| Click(Button::ZoomOut)));
                steps.push(Picture("14-bison"));
            }
            _ => {}
        }
        if page < book.page_count() {
            steps.push(Click(Button::NextPage));
            if special == 7 {
                steps.push(Midway("53-page-turns", 0.5));
            }
        }
        book.next_page();
    }
    steps
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    mut script: ResMut<Script>,
    mut window: Single<(Entity, &mut Window)>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut moved: ResMut<Messages<CursorMoved>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
    book: Res<Book>,
    area: Res<Area>,
    turn: Res<Turn>,
) {
    // Real input can still reach the window, so throw it away before the game sees it.
    keys.reset_all();
    typed.clear();
    moved.clear();
    if let Some(position) = script.mouse {
        window.1.set_cursor_position(Some(position));
    }
    if script.wait > 0 {
        script.wait -= 1;
        return;
    }
    if std::mem::take(&mut script.release_next) {
        buttons.release(MouseButton::Left);
        return;
    }
    let layout = Layout::new(&book, area.0);
    let mut mouse = script.mouse;
    let mut move_mouse = |to: Vec2| {
        let position = camera
            .0
            .world_to_viewport(camera.1, to.extend(0.0))
            .expect("the point is on screen");
        // This sets the recorded position only; the real mouse does not move.
        window.1.set_cursor_position(Some(position));
        mouse = Some(position);
        moved.write(CursorMoved {
            window: window.0,
            position,
            delta: None,
        });
    };
    let turned = turn.progress().unwrap_or(1.0);
    let waits = match script.steps.as_slice().first() {
        Some(Step::Picture(_)) => turn.is_turning(),
        Some(Step::Midway(_, moment)) => turned < *moment,
        _ => false,
    };
    if script.next.is_empty() && waits {
        return;
    }
    let step = script.next.pop().or_else(|| script.steps.next());
    match step {
        Some(Step::Move(x, y)) => move_mouse(layout.centre(x, y)),
        Some(Step::Point(button)) => {
            let rect = layout.button(button).expect("the button is on the page");
            move_mouse(rect.center());
        }
        Some(Step::Click(button)) => {
            let rect = layout.button(button).expect("the button is on the page");
            move_mouse(rect.center());
            buttons.press(MouseButton::Left);
            script.release_next = true;
        }
        Some(Step::Map(x, y)) => {
            let map = layout.minimap.expect("the page has a map");
            let scale = map.width() / layout.width as f32;
            let offset = Vec2::new(x as f32 + 0.5, -(y as f32 + 0.5)) * scale;
            move_mouse(Vec2::new(map.min.x, map.max.y) + offset);
            buttons.press(MouseButton::Left);
            script.release_next = true;
        }
        Some(Step::Fill {
            y,
            from,
            to,
            colour,
        }) => {
            let empty = (from..=to).find(|&x| book.board().cell(x, y) != Cell::Filled(colour));
            let Some(start) = empty else {
                return;
            };
            script.next.push(Step::Fill {
                y,
                from: start,
                to,
                colour,
            });
            if !layout.shows((start, y)) {
                // One click shows the cell on any page that is zoomed in.
                script.next.push(Step::Map(start, y));
                return;
            }
            let seen = to.min(layout.columns().end - 1);
            let end = (start..=seen)
                .take_while(|&x| book.board().cell(x, y) == book.board().cell(start, y))
                .last()
                .unwrap_or(start);
            script.next.extend([
                Step::Release(MouseButton::Left),
                Step::Move(end, y),
                Step::Press(MouseButton::Left),
                Step::Move(start, y),
            ]);
        }
        Some(Step::Resize(width, height)) => {
            window.1.resolution.set(width, height);
            script.wait = 20;
        }
        Some(Step::Press(button)) => buttons.press(button),
        Some(Step::Release(button)) => buttons.release(button),
        Some(Step::Key(key_code, letter)) => {
            keys.press(key_code);
            typed.write(KeyboardInput {
                key_code,
                logical_key: Key::Character(letter.into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: window.0,
            });
        }
        Some(Step::Check(what, passes)) => {
            assert!(
                passes(&book),
                "failed: {what} on page {} of {}, {:?}: {:#?}",
                book.page_number(),
                book.era().name,
                book.mark(),
                book.board().save()
            );
            println!("ok: {what}");
        }
        Some(Step::Picture(name) | Step::Midway(name, _)) => {
            let path = script.folder.join(name).with_extension("png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path))
                .observe(
                    |_: On<ScreenshotCaptured>,
                     mut script: ResMut<Script>,
                     mut exit: MessageWriter<AppExit>| {
                        script.pictures_left -= 1;
                        if script.pictures_left == 0 {
                            exit.write(AppExit::Success);
                        }
                    },
                );
            script.wait = if turn.is_turning() { 0 } else { 6 };
        }
        None => {}
    }
    script.mouse = mouse;
}
