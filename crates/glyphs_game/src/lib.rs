//! Glyphs of Time, the game.

use std::time::Duration;

use bevy::{
    camera::ScalingMode,
    prelude::*,
    time::Real,
    window::WindowResizeConstraints,
    winit::{UpdateMode, WinitSettings},
};

pub mod book;
pub mod eras;
mod icons;
mod input;
pub mod layout;
mod page;
mod save;
pub mod shelf;
mod turn;

pub use book::Book;
pub use save::SavePlugin;
pub use turn::Turn;

/// The cell under the mouse or the keyboard cursor.
#[derive(Resource, Default, PartialEq)]
pub struct Pointer(pub Option<(usize, usize)>);

/// The button under the mouse.
#[derive(Resource, Default, PartialEq)]
pub struct Hover(pub Option<layout::Button>);

/// The size of the drawing area, which follows the window.
#[derive(Resource, PartialEq)]
pub struct Area(pub Vec2);

pub fn app() -> App {
    let size = Vec2::new(1200.0, 800.0);
    #[cfg(debug_assertions)]
    let title = format!("Glyphs of Time (dev: {})", book::cheats::HELP);
    #[cfg(not(debug_assertions))]
    let title = "Glyphs of Time".to_string();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title,
            resolution: (size.x as u32, size.y as u32).into(),
            resize_constraints: WindowResizeConstraints {
                min_width: 640.0,
                min_height: 560.0,
                ..default()
            },
            ..default()
        }),
        ..default()
    }))
    // Only the clock moves on its own, so wake up for that and when the player does something.
    .insert_resource(WinitSettings {
        focused_mode: UpdateMode::reactive(Duration::from_secs(1)),
        ..WinitSettings::desktop_app()
    })
    .insert_resource(ClearColor(shelf::SHELF.desk))
    .insert_resource(Book::history())
    .insert_resource(Area(layout::area_for_window(size)))
    .init_resource::<shelf::Fonts>()
    .init_resource::<Pointer>()
    .init_resource::<Hover>()
    .init_resource::<Turn>()
    .init_resource::<input::Hand>()
    .add_systems(Startup, (spawn_camera, turn::show_doors))
    .add_systems(
        Update,
        (
            fit_window,
            turn::hurry,
            input::release_mouse,
            input::mouse,
            input::scroll,
            input::keyboard,
            input::advance_lesson,
            turn::open_doors,
            keep_time,
            quit,
            // Not `or_else`, which would notice a new size too late if the book changed as well.
            page::redraw.run_if(resource_changed::<Book>.or_eager(resource_changed::<Area>)),
            turn::begin,
            turn::animate,
            turn::reorder,
            page::move_highlight,
            page::update_clock,
            page::show_name,
        )
            .chain(),
    );
    #[cfg(debug_assertions)]
    app.add_systems(
        Update,
        book::cheats::cheat
            .after(input::scroll)
            .before(input::keyboard),
    );
    app
}

fn spawn_camera(mut commands: Commands, area: Res<Area>) {
    commands.spawn((Camera2d, projection(area.0)));
    page::spawn_highlights(&mut commands);
}

fn quit(book: Res<Book>, mut exit: MessageWriter<AppExit>) {
    if book.wish() == Some(book::Wish::Quit) {
        exit.write(AppExit::Success);
    }
}

/// Counts time while the player is looking at the page.
fn keep_time(time: Res<Time<Real>>, window: Single<&Window>, mut book: ResMut<Book>) {
    if !window.focused {
        return;
    }
    // After a break, such as a sleeping computer, the time since the last update is not play.
    let time = time.delta().min(Duration::from_secs(2));
    // Marking the book as changed also saves it, which is not needed every second.
    if book.bypass_change_detection().spend(time) {
        book.set_changed();
    }
}

fn projection(area: Vec2) -> Projection {
    Projection::from(OrthographicProjection {
        scaling_mode: ScalingMode::Fixed {
            width: area.x,
            height: area.y,
        },
        ..OrthographicProjection::default_2d()
    })
}

fn fit_window(
    window: Single<&Window, Changed<Window>>,
    mut area: ResMut<Area>,
    mut camera: Single<&mut Projection, With<Camera2d>>,
) {
    let size = window.size();
    // A minimised window can report no size at all.
    if size.min_element() > 0.0 && area.set_if_neq(Area(layout::area_for_window(size))) {
        **camera = projection(area.0);
    }
}
