//! Glyphs of Time, the game.

use bevy::{
    camera::ScalingMode, prelude::*, window::WindowResizeConstraints, winit::WinitSettings,
};

pub mod book;
pub mod eras;
mod input;
pub mod layout;
mod page;
mod save;

pub use book::Book;
pub use save::SavePlugin;

/// The cell under the mouse or the keyboard cursor.
#[derive(Resource, Default, PartialEq)]
pub struct Pointer(pub Option<(usize, usize)>);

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
    // Nothing moves on its own, so only redraw when the player does something.
    .insert_resource(WinitSettings::desktop_app())
    .insert_resource(ClearColor(page::DESK))
    .insert_resource(Book::history())
    .insert_resource(Area(layout::area_for_window(size)))
    .init_resource::<Pointer>()
    .init_resource::<input::Hand>()
    .add_systems(Startup, spawn_camera)
    .add_systems(
        Update,
        (
            fit_window,
            input::release_mouse,
            input::mouse,
            input::scroll,
            input::keyboard,
            input::advance_lesson,
            page::redraw.run_if(resource_changed::<Book>.or_else(resource_changed::<Area>)),
            page::move_highlight,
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
