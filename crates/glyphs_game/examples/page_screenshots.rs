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
    Area, Book,
    layout::{Button, Layout},
};

enum Step {
    Move(usize, usize),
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
    Picture(&'static str),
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
}

fn main() {
    let folder = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("pass a folder for the pictures"),
    );
    std::fs::create_dir_all(&folder).expect("the folder can be created");

    let mut app = glyphs_game::app();
    let steps = script();
    let pictures_left = steps
        .iter()
        .filter(|s| matches!(s, Step::Picture(_)))
        .count();
    app.insert_resource(WinitSettings::continuous())
        .insert_resource(Script {
            steps: steps.into_iter(),
            folder,
            wait: 30,
            pictures_left,
            release_next: false,
            next: Vec::new(),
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
        Picture("00-tree"),
        Click(Button::Era(1)),
        Check("a locked era stays closed", Book::tree_open),
        Click(Button::Era(0)),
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
            steps.push(Picture("18-tree-unlocked"));
            steps.push(Click(Button::Settings));
            steps.push(Picture("19-tree-settings"));
            steps.push(Click(Button::Settings));
            for (name, width, height) in [
                ("20-tree-smallest", 640.0, 560.0),
                ("21-tree-portrait", 700.0, 1000.0),
            ] {
                steps.push(Resize(width, height));
                steps.push(Picture(name));
            }
            steps.push(Resize(1200.0, 800.0));
            steps.push(Click(Button::Era(1)));
            book.show_tree();
            book.enter_era(1);
            steps.push(Check("the new era opens", |book| {
                !book.tree_open() && book.era().name == "First farmers"
            }));
            steps.push(Picture("22-finds"));
        }
        if special == 201 {
            steps.push(Click(Button::Eras));
            steps.push(Picture("26-tree-egypt"));
            steps.push(Click(Button::Era(2)));
            book.show_tree();
            book.enter_era(2);
            steps.push(Check("Ancient Egypt opens", |book| {
                !book.tree_open() && book.era().name == "Ancient Egypt"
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
                steps.push(Click(Button::Settings));
            }
            5 => {
                steps.extend(drag(left, (0, 4), (4, 4)));
                steps.push(Picture("06-pencil-lesson"));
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
                (6, 1) => steps.push(Picture("08-three-colours")),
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
            208 => steps.push(Picture("37-headcloth")),
            7 => {
                steps.push(Picture("13-hand"));
                steps.push(Key(KeyCode::KeyR, "r"));
                steps.push(Check("starting again asks first", |book| {
                    book.is_solved() && book.asks_to_restart()
                }));
                steps.push(Picture("17-start-again"));
            }
            8 => {
                steps.extend((0..12).map(|_| Click(Button::ZoomOut)));
                steps.push(Picture("14-bison"));
            }
            _ => {}
        }
        if page < book.page_count() {
            steps.push(Click(Button::NextPage));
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
    mut moved: MessageWriter<CursorMoved>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut typed: MessageWriter<KeyboardInput>,
    book: Res<Book>,
    area: Res<Area>,
) {
    keys.release_all();
    if script.wait > 0 {
        script.wait -= 1;
        return;
    }
    if std::mem::take(&mut script.release_next) {
        buttons.release(MouseButton::Left);
        return;
    }
    let layout = Layout::new(&book, area.0);
    let mut move_mouse = |to: Vec2| {
        let position = camera
            .0
            .world_to_viewport(camera.1, to.extend(0.0))
            .expect("the point is on screen");
        // This sets the recorded position only; the real mouse does not move.
        let scale = window.1.scale_factor();
        window
            .1
            .set_physical_cursor_position(Some((position * scale).as_dvec2()));
        moved.write(CursorMoved {
            window: window.0,
            position,
            delta: None,
        });
    };
    let step = script.next.pop().or_else(|| script.steps.next());
    match step {
        Some(Step::Move(x, y)) => move_mouse(layout.centre(x, y)),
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
            assert!(passes(&book), "failed: {what}");
            println!("ok: {what}");
        }
        Some(Step::Picture(name)) => {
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
            script.wait = 6;
        }
        None => {}
    }
}
