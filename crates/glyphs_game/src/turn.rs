//! Turns pages and opens books. This only changes what is seen: the book itself is already at the
//! new page when a turn starts, so the player never has to wait for it. Only the doors at the start
//! of the game keep the menu behind them from being used until they are open.

use bevy::{prelude::*, time::Real, window::RequestRedraw};

use crate::{
    Area, Book,
    book::Screen,
    layout::{LIFT, Layout, spread, volume_place},
    page::{Drawing, Part},
};

const PAGE_SECONDS: f32 = 0.35;
const BOOK_SECONDS: f32 = 0.7;
const DOOR_SECONDS: f32 = 1.3;
/// How long the doors stay closed when the game starts.
const TITLE_SECONDS: f32 = 1.4;
/// Everything that moves lies above the page underneath, and the cover above that.
const LEAF: f32 = 40.0;
const COVER: f32 = 80.0;

/// Drawn before the turn started, and no longer needed after it.
#[derive(Component)]
pub struct Leaving;

/// What a page looks like: the screen, and the page in the whole game.
type Place = (Screen, usize);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// One page folds over to the left.
    Page,
    /// A book comes off the shelf and opens, at its chapters or at one page.
    Cover { volume: usize, at_chapters: bool },
    /// Two doors swing open, with the new screen behind them.
    Doors,
}

/// The turn that is being shown, if any.
#[derive(Resource, Default)]
pub struct Turn {
    last: Option<Place>,
    now: Option<Turning>,
}

struct Turning {
    kind: Kind,
    /// Turning back shows the same movement in reverse.
    back: bool,
    /// Whether the drawings are on their sheets.
    ready: bool,
    /// From 0 to 1.
    progress: f32,
    desk: (Color, Color),
}

impl Turn {
    /// How far the turn is, from 0 to 1, or nothing when everything lies still.
    pub fn progress(&self) -> Option<f32> {
        self.now.as_ref().map(|turning| turning.progress)
    }

    pub fn is_turning(&self) -> bool {
        self.now.is_some()
    }

    /// Whether the doors are opening. The menu behind them cannot be used yet, because a second
    /// click or key would then choose something that the player has not seen.
    pub(crate) fn moves_doors(&self) -> bool {
        self.now
            .as_ref()
            .is_some_and(|turning| turning.kind == Kind::Doors)
    }

    /// Whether the new page is on a sheet that still moves, with something else in its place.
    pub(crate) fn brings_page(&self) -> bool {
        self.now
            .as_ref()
            .is_some_and(|turning| turning.back == (turning.kind == Kind::Page))
    }

    /// Notes where the book is now. If that is somewhere else than before, a turn begins.
    /// Returns whether it did.
    pub(crate) fn go_to(&mut self, book: &Book, desk: (Color, Color)) -> bool {
        let place = (book.screen(), book.open_place());
        let last = self.last.replace(place);
        let way = last.and_then(|last| between(last, place, book.chosen_volume()));
        self.now = way
            .filter(|_| book.turns_pages())
            .map(|(kind, back)| Turning {
                kind,
                back,
                ready: false,
                progress: 0.0,
                desk,
            });
        self.now.is_some()
    }

    /// The book whose cover has to be drawn for this turn, and how large.
    pub(crate) fn cover(&self, page: Rect) -> Option<(usize, Rect)> {
        match self.now.as_ref()?.kind {
            Kind::Page | Kind::Doors => None,
            Kind::Cover {
                volume,
                at_chapters,
            } => Some((volume, if at_chapters { spread(page).1 } else { page })),
        }
    }
}

/// How to get from one place to another, and whether that is backwards.
fn between(from: Place, to: Place, volume: usize) -> Option<(Kind, bool)> {
    use Screen::*;
    match (from.0, to.0) {
        (Title, Menu) => Some((Kind::Doors, false)),
        (Title, _) | (_, Title) => None,
        // Another game may have been opened there.
        (Menu, _) | (_, Menu) => None,
        (Page, Page) if from.1 == to.1 => None,
        (Page, Page) => Some((Kind::Page, to.1 < from.1)),
        (Chapters, Page) => Some((Kind::Page, false)),
        (Page, Chapters) => Some((Kind::Page, true)),
        (Shelf, other) | (other, Shelf) if other != Shelf => {
            let at_chapters = other == Chapters;
            let kind = Kind::Cover {
                volume,
                at_chapters,
            };
            Some((kind, to.0 == Shelf))
        }
        _ => None,
    }
}

/// The edge that stays in place while a sheet folds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hinge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A group of drawings that moves as one sheet.
#[derive(Component, Clone, Debug)]
pub struct Leaf {
    sheet: Rect,
    hinge: Hinge,
    height: f32,
    /// Lies flat until this moment, and has folded away at the next one. The other way around, it
    /// unfolds.
    flat: f32,
    gone: f32,
    /// Not shown before this moment.
    hidden_until: f32,
    /// Where it starts, and when it has grown to its full size.
    grows: Option<(Rect, f32)>,
    /// Lies in the dark at first.
    lights_up: bool,
}

fn ease(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

impl Leaf {
    /// How far it has turned: from 0, when it lies flat, to 1, when it stands upright.
    fn angle(&self, progress: f32) -> f32 {
        if self.flat == self.gone {
            return 0.0;
        }
        ease((progress - self.flat) / (self.gone - self.flat))
    }

    fn is_shown(&self, progress: f32) -> bool {
        progress >= self.hidden_until && self.angle(progress) < 1.0
    }

    fn transform(&self, progress: f32) -> Transform {
        let mut place = self.sheet;
        if let Some((from, until)) = self.grows {
            let share = ease(progress / until);
            place.min = from.min.lerp(self.sheet.min, share);
            place.max = from.max.lerp(self.sheet.max, share);
        }
        // Seen from above, a sheet that stands up looks narrower.
        let left = (self.angle(progress) * std::f32::consts::FRAC_PI_2)
            .cos()
            .max(0.001);
        match self.hinge {
            Hinge::Left => place.max.x = place.min.x + place.width() * left,
            Hinge::Right => place.min.x = place.max.x - place.width() * left,
            Hinge::Bottom => place.max.y = place.min.y + place.height() * left,
            Hinge::Top => place.min.y = place.max.y - place.height() * left,
        }
        let scale = place.size() / self.sheet.size();
        let at = place.min - self.sheet.min * scale;
        Transform::from_translation(at.extend(self.height)).with_scale(scale.extend(1.0))
    }

    /// How dark it gets while it stands away from the light.
    fn shade(&self, progress: f32) -> f32 {
        if self.lights_up {
            return 0.85 * (1.0 - ease(progress));
        }
        0.35 * (self.angle(progress) * std::f32::consts::FRAC_PI_2).sin()
    }
}

/// Darkens a leaf while it turns.
#[derive(Component)]
pub struct Shade;

/// The sheets of a turn, in the order in which they take the drawings.
fn leaves(kind: Kind, page: Rect, place: Rect) -> Vec<Leaf> {
    let leaf = |sheet, hinge, height, flat, gone| Leaf {
        sheet,
        hinge,
        height,
        flat,
        gone,
        hidden_until: 0.0,
        grows: None,
        lights_up: false,
    };
    if kind == Kind::Doors {
        let mut halves = (page, page);
        halves.0.max.x = page.center().x;
        halves.1.min.x = page.center().x;
        // The room does not turn. It waits behind the doors.
        let mut room = leaf(page, Hinge::Left, LEAF, 0.0, 0.0);
        room.lights_up = true;
        return vec![
            leaf(halves.0, Hinge::Left, COVER, 0.0, 1.0),
            leaf(halves.1, Hinge::Right, COVER, 0.0, 1.0),
            room,
        ];
    }
    let Kind::Cover { at_chapters, .. } = kind else {
        return vec![leaf(page, Hinge::Left, LEAF, 0.0, 1.0)];
    };
    let (sheet, hinge, grown, open) = if at_chapters {
        let hinge = if page.width() >= page.height() {
            Hinge::Left
        } else {
            Hinge::Top
        };
        (spread(page).1, hinge, 0.45, 0.75)
    } else {
        (page, Hinge::Left, 0.5, 1.0)
    };
    let mut cover = leaf(sheet, hinge, COVER, grown, open);
    cover.grows = Some((place, grown));
    // This one does not turn. It waits under the cover.
    let mut inside = leaf(sheet, hinge, LEAF, 0.0, 0.0);
    inside.hidden_until = grown;
    let mut leaves = vec![cover, inside];
    if at_chapters {
        let hinge = match hinge {
            Hinge::Top => Hinge::Bottom,
            _ => Hinge::Right,
        };
        leaves.push(leaf(spread(page).0, hinge, LEAF, 1.0, open));
    }
    leaves
}

/// Starts the game with closed doors.
pub fn show_doors(mut book: ResMut<Book>) {
    book.show_title();
}

/// Opens the doors to the main menu after a moment, or as soon as the player does something.
pub fn open_doors(
    mut book: ResMut<Book>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut shown: Local<f32>,
    mut again: MessageWriter<RequestRedraw>,
) {
    if book.screen() != Screen::Title {
        return;
    }
    // The first updates can take long, while nothing is on the screen yet.
    *shown += time.delta_secs().min(0.04);
    let acts = keys.get_just_pressed().len() > 0 || buttons.get_just_pressed().len() > 0;
    if acts || *shown >= TITLE_SECONDS {
        book.leave_title();
    } else {
        again.write(RequestRedraw);
    }
}

/// Ends the turn at once when the player does something else.
pub fn hurry(
    mut turn: ResMut<Turn>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
) {
    let acts = keys.get_just_pressed().len() > 0 || buttons.get_just_pressed().len() > 0;
    if acts && let Some(now) = &mut turn.now {
        now.progress = 1.0;
    }
}

/// Puts the drawings of a new turn on the sheets that move.
pub fn begin(
    mut commands: Commands,
    mut turn: ResMut<Turn>,
    book: Res<Book>,
    area: Res<Area>,
    drawings: Query<(Entity, &Drawing, &Transform, Has<Leaving>)>,
) {
    let Some(turning) = turn.now.as_mut().filter(|turning| !turning.ready) else {
        return;
    };
    turning.ready = true;
    let page = Rect::from_center_size(Vec2::ZERO, Layout::new(&book, area.0).page);
    // The doors and the room behind them reach the edges of the window.
    let page = match turning.kind {
        Kind::Doors => Rect::from_center_size(Vec2::ZERO, area.0),
        _ => page,
    };
    let place = match turning.kind {
        Kind::Page | Kind::Doors => page,
        Kind::Cover { volume, .. } => volume_place(page.size(), volume),
    };
    let lifted = Rect::from_center_size(place.center() + Vec2::new(0.0, LIFT), place.size());
    let leaves = leaves(turning.kind, page, lifted);
    let sheets: Vec<Entity> = leaves
        .iter()
        .map(|leaf| {
            let shade = Sprite::from_color(Color::NONE, leaf.sheet.size());
            let above = leaf.sheet.center().extend(LEAF - 1.0);
            commands
                .spawn((leaf.clone(), Transform::default(), Visibility::Hidden))
                .with_child((Shade, shade, Transform::from_translation(above)))
                .id()
        })
        .collect();
    for (entity, drawing, transform, leaving) in &drawings {
        let sheet = match (turning.kind, drawing.0) {
            (_, Part::Gap | Part::Panel) => None,
            (_, Part::Cover) => Some(0),
            // Turning on, the old page moves away. Turning back, the new one returns.
            (Kind::Page, Part::Page) => (leaving != turning.back).then_some(0),
            (Kind::Doors, Part::Page) if leaving => {
                Some(usize::from(transform.translation.x > 0.0))
            }
            (Kind::Doors, Part::Page) => Some(2),
            // The shelf stays where it is.
            (Kind::Cover { .. }, Part::Page) if leaving != turning.back => None,
            (Kind::Cover { .. }, Part::Page) => {
                let inside = leaves[1].sheet.contains(transform.translation.truncate());
                Some(if inside || leaves.len() < 3 { 1 } else { 2 })
            }
        };
        if let Some(sheet) = sheet {
            commands.entity(entity).insert(ChildOf(sheets[sheet]));
        }
    }
}

/// Moves the sheets, and clears up when they have arrived.
#[allow(clippy::too_many_arguments)]
pub fn animate(
    mut commands: Commands,
    mut turn: ResMut<Turn>,
    time: Res<Time<Real>>,
    mut desk: ResMut<ClearColor>,
    mut sheets: Query<(&Leaf, &Children, &mut Transform, &mut Visibility)>,
    mut shades: Query<&mut Sprite, With<Shade>>,
    drawings: Query<(Entity, &Drawing, Has<Leaving>)>,
    leaves: Query<Entity, With<Leaf>>,
    mut again: MessageWriter<RequestRedraw>,
) {
    let Some(turning) = &mut turn.now else {
        return;
    };
    if turning.progress >= 1.0 {
        desk.0 = turning.desk.1;
        turn.now = None;
        settle(&mut commands, &drawings, &leaves);
        return;
    }
    let way = turning.progress;
    desk.0 = turning.desk.0.mix(&turning.desk.1, ease(way));
    let way = if turning.back { 1.0 - way } else { way };
    for (leaf, children, mut transform, mut visibility) in &mut sheets {
        *transform = leaf.transform(way);
        *visibility = if leaf.is_shown(way) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for &child in children {
            if let Ok(mut shade) = shades.get_mut(child) {
                shade.color = Color::BLACK.with_alpha(leaf.shade(way));
            }
        }
    }
    let seconds = match turning.kind {
        Kind::Page => PAGE_SECONDS,
        Kind::Cover { .. } => BOOK_SECONDS,
        Kind::Doors => DOOR_SECONDS,
    };
    // The game sleeps between updates, so the first one can come after a long pause.
    turning.progress += time.delta_secs().min(0.04) / seconds;
    again.write(RequestRedraw);
}

/// Bevy only looks at the height of a sprite again when the sprite itself changes. Without this,
/// drawings that move onto a sheet, or off it, would keep their old place in the drawing order.
pub fn reorder(
    mut sprites: Query<&mut Sprite>,
    moved: Query<Entity, (With<Drawing>, Changed<ChildOf>)>,
    mut freed: RemovedComponents<ChildOf>,
) {
    for entity in moved.iter().chain(freed.read()) {
        if let Ok(mut sprite) = sprites.get_mut(entity) {
            sprite.set_changed();
        }
    }
}

/// Leaves only the drawings of the new page, each where it belongs.
pub fn settle(
    commands: &mut Commands,
    drawings: &Query<(Entity, &Drawing, Has<Leaving>)>,
    leaves: &Query<Entity, With<Leaf>>,
) {
    for (entity, drawing, leaving) in drawings {
        if leaving || drawing.0 != Part::Page {
            commands.entity(entity).despawn();
        } else {
            commands.entity(entity).remove::<ChildOf>();
        }
    }
    for leaf in leaves {
        commands.entity(leaf).despawn();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Hover, Pointer, layout::Button, page, shelf::Fonts};

    const AREA: Vec2 = Vec2::new(1200.0, 800.0);

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(Book::history())
            .insert_resource(Area(AREA))
            .insert_resource(ClearColor(Color::BLACK))
            .init_resource::<Assets<Font>>()
            .init_resource::<Fonts>()
            .init_resource::<Turn>()
            .init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<RequestRedraw>()
            .add_systems(
                Update,
                (
                    hurry,
                    page::redraw
                        .run_if(resource_changed::<Book>.or_eager(resource_changed::<Area>)),
                    begin,
                    animate,
                    reorder,
                    moved_sprites_are_reordered,
                )
                    .chain(),
            );
        app.update();
        app
    }

    fn moved_sprites_are_reordered(
        moved: Query<Ref<Sprite>, (With<Drawing>, Changed<ChildOf>)>,
        sprites: Query<Ref<Sprite>, With<Drawing>>,
        mut freed: RemovedComponents<ChildOf>,
    ) {
        assert!(moved.iter().all(|sprite| sprite.is_changed()));
        let mut freed = freed.read().filter_map(|entity| sprites.get(entity).ok());
        assert!(freed.all(|sprite| sprite.is_changed()));
    }

    fn go(app: &mut App, action: Action) {
        action(&mut app.world_mut().resource_mut::<Book>());
        step(app);
    }

    fn step(app: &mut App) {
        let mut time = app.world_mut().resource_mut::<Time<Real>>();
        time.advance_by(Duration::from_millis(16));
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn turning(app: &App) -> bool {
        app.world().resource::<Turn>().is_turning()
    }

    /// Everything that is drawn, and where.
    fn seen(app: &mut App) -> Vec<String> {
        let mut query = app
            .world_mut()
            .query::<(&Drawing, &Transform, Has<Leaving>, Has<ChildOf>)>();
        let mut all: Vec<String> = query
            .iter(app.world())
            .map(|(drawing, at, leaving, child)| {
                format!("{:?} {at:?} {leaving} {child}", drawing.0)
            })
            .collect();
        all.sort();
        all
    }

    /// The same screen, drawn without a turn.
    fn still(app: &App) -> Vec<String> {
        let mut still = self::app();
        let saved = app.world().resource::<Book>().save();
        let mut book = still.world_mut().resource_mut::<Book>();
        book.load(&saved).unwrap();
        if book.turns_pages() {
            book.toggle_turning();
        }
        still.update();
        assert!(!turning(&still));
        seen(&mut still)
    }

    type Action = fn(&mut Book);

    const TRIP: [Action; 7] = [
        |book| book.open_volume(0),
        |book| book.open_page(1),
        |book| book.next_page(),
        |book| book.previous_page(),
        |book| book.go_back(),
        |book| book.go_back(),
        |book| book.open_page(1),
    ];

    #[test]
    fn every_turn_ends_with_only_the_new_page() {
        let mut app = app();
        assert!(!turning(&app), "the game does not start with a turn");
        for action in TRIP {
            go(&mut app, action);
            assert!(turning(&app));
            let mut frames = 0;
            while turning(&app) {
                step(&mut app);
                frames += 1;
                assert!(frames < 60, "it takes less than a second");
            }
            assert!(frames > 15);
            assert_eq!(seen(&mut app), still(&app));
            let mut leaves = app.world_mut().query::<&Leaf>();
            assert_eq!(leaves.iter(app.world()).count(), 0);
        }
    }

    #[test]
    fn the_game_starts_with_doors_that_open() {
        let start = |turns: bool| {
            let mut app = app();
            let mut book = app.world_mut().resource_mut::<Book>();
            if !turns {
                book.toggle_turning();
            }
            book.show_menu();
            book.show_title();
            // As if nothing had been drawn before.
            app.insert_resource(Turn::default());
            app.add_systems(Update, open_doors.after(hurry).before(page::redraw));
            step(&mut app);
            app
        };
        let screen = |app: &App| app.world().resource::<Book>().screen();
        let mut app = start(true);
        assert!(screen(&app) == Screen::Title && !turning(&app));
        let mut frames = 0;
        while screen(&app) == Screen::Title {
            step(&mut app);
            frames += 1;
            assert!(frames < 120, "it takes less than two seconds");
        }
        assert!(frames > 60 && turning(&app));
        // The room is behind the doors from the start, and each door has its own half.
        step(&mut app);
        let mut parts = app
            .world_mut()
            .query::<(&Drawing, Has<Leaving>, &ChildOf, &Transform)>();
        let mut leaves = app.world_mut().query::<&Leaf>();
        let mut doors = [0, 0];
        for (_, leaving, sheet, at) in parts.iter(app.world()) {
            let leaf = leaves.get(app.world(), sheet.parent()).unwrap();
            assert_eq!(leaving, !leaf.lights_up);
            if leaving {
                assert!(leaf.sheet.contains(at.translation.truncate()));
                doors[usize::from(leaf.hinge == Hinge::Right)] += 1;
            }
        }
        assert!(doors.iter().all(|parts| *parts > 20));
        while turning(&app) {
            step(&mut app);
        }
        let menu = seen(&mut app);
        assert!(!menu.is_empty() && menu.iter().all(|it| it.ends_with("false false")));

        let mut app = start(true);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::Enter);
        step(&mut app);
        assert_eq!(screen(&app), Screen::Menu, "a key opens them");
        (0..5).for_each(|_| step(&mut app));
        assert!(turning(&app));
        app.insert_resource(Area(Vec2::new(700.0, 1000.0)));
        step(&mut app);
        assert!(!turning(&app), "a new size shows the menu at once");
        assert!(seen(&mut app).iter().all(|it| it.ends_with("false false")));
        let app = start(false);
        assert!(
            screen(&app) == Screen::Menu && !turning(&app),
            "nothing moves"
        );
    }

    #[test]
    fn a_turn_can_be_interrupted_at_any_moment() {
        for frames in [0, 1, 9, 20] {
            let mut app = app();
            for action in TRIP {
                go(&mut app, action);
                (0..frames).for_each(|_| step(&mut app));
            }
            // A key ends the last turn at once.
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::KeyF);
            step(&mut app);
            assert!(!turning(&app));
            assert_eq!(seen(&mut app), still(&app));
        }
    }

    /// Whether the cell under the mouse is highlighted, and the button under it named.
    fn pointed_out(app: &mut App) -> (bool, bool) {
        let mut highlights = app
            .world_mut()
            .query_filtered::<&Visibility, With<page::Highlight>>();
        let lit = highlights
            .iter(app.world())
            .any(|visibility| *visibility != Visibility::Hidden);
        let mut names = app.world_mut().query::<&page::NameTag>();
        (lit, names.iter(app.world()).count() > 0)
    }

    #[test]
    fn the_mouse_points_at_nothing_on_a_page_that_is_still_arriving() {
        let mut app = app();
        app.insert_resource(Pointer(Some((0, 0))))
            .insert_resource(Hover(Some(Button::Settings)))
            .add_systems(
                Update,
                (page::move_highlight, page::show_name).after(reorder),
            );
        page::spawn_highlights(&mut app.world_mut().commands());
        // From the shelf to a page, on to the next one, and back.
        let ways: [(Action, bool); 3] = [
            (|book| book.open_page(1), false),
            (|book| book.next_page(), true),
            (|book| book.previous_page(), false),
        ];
        for (action, already_there) in ways {
            go(&mut app, action);
            step(&mut app);
            assert!(turning(&app));
            assert_eq!(pointed_out(&mut app), (already_there, already_there));
            while turning(&app) {
                step(&mut app);
            }
            assert_eq!(pointed_out(&mut app), (true, true));
        }
    }

    #[test]
    fn nothing_stays_lit_when_a_key_opens_or_closes_a_panel() {
        use crate::book::Panel;
        let mut app = app();
        app.init_resource::<Pointer>()
            .init_resource::<Hover>()
            .add_systems(Update, page::show_name.after(reorder));
        go(&mut app, |book| {
            book.toggle_turning();
            book.open_page(1);
        });
        let mut lit = |panel: Option<Panel>, hover: Option<Button>| {
            app.world_mut().resource_mut::<Book>().show_panel(panel);
            if let Some(hover) = hover {
                app.insert_resource(Hover(Some(hover)));
            }
            app.update();
            pointed_out(&mut app).1
        };
        // The next page has a button on the page, and another one on the panel of a solved page.
        assert!(lit(None, Some(Button::NextPage)));
        assert!(!lit(Some(Panel::Finished), None), "the mouse is not there");
        assert!(lit(Some(Panel::Finished), Some(Button::NextPage)));
        assert!(lit(Some(Panel::Finished), None), "it is still there");
        assert!(!lit(None, None), "the mouse is not there");
    }

    #[test]
    fn shapes_that_overlap_have_an_order() {
        use crate::{
            book::{Panel, Slot},
            layout::area_for_window,
        };
        // Bevy may draw two shapes at the same height in either order.
        let screens: [Action; 8] = [
            |book| book.show_title(),
            |_| {},
            |book| book.show_games(),
            |book| book.show_panel(Some(Panel::Settings)),
            |book| book.show_panel(Some(Panel::Credits)),
            |book| {
                book.show_games();
                book.show_panel(Some(Panel::Erase(0)));
            },
            |book| {
                book.resume();
                book.show_panel(Some(Panel::Settings));
            },
            |book| {
                book.resume();
                book.show_panel(Some(Panel::Restart));
            },
        ];
        for window in [
            Vec2::new(1200.0, 800.0),
            Vec2::new(640.0, 560.0),
            Vec2::new(640.0, 1400.0),
            Vec2::new(3440.0, 1440.0),
        ] {
            for (i, screen) in screens.iter().enumerate() {
                let mut app = app();
                app.insert_resource(Area(area_for_window(window)));
                let mut book = app.world_mut().resource_mut::<Book>();
                book.enter_era(0);
                book.set_slot(1, Slot::Blocked);
                book.show_menu();
                screen(&mut book);
                app.insert_resource(Turn::default());
                app.update();
                let on_page = !app.world().resource::<Book>().in_library();
                let mut query = app.world_mut().query::<(&Drawing, &Sprite, &Transform)>();
                let mut shapes: Vec<(f32, Color, Rect)> = query
                    .iter(app.world())
                    // Only upright ones, whose edges are easy to compare.
                    .filter(|(.., at)| at.rotation == Quat::IDENTITY)
                    // Of a puzzle page, only the panel over it.
                    .filter(|(drawing, ..)| !on_page || drawing.0 == Part::Panel)
                    .map(|(_, sprite, at)| {
                        let size = sprite.custom_size.unwrap();
                        let place = Rect::from_center_size(at.translation.truncate(), size);
                        (at.translation.z, sprite.color, place)
                    })
                    .collect();
                shapes.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (n, (height, colour, place)) in shapes.iter().enumerate() {
                    let same = shapes[n + 1..].iter().take_while(|it| it.0 == *height);
                    for (.., rect) in same.filter(|it| it.1 != *colour) {
                        let shared = place.intersect(*rect);
                        let clear = shared.width() < 0.1 || shared.height() < 0.1;
                        assert!(clear, "screen {i}, {window}, {height}: {place:?}, {rect:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_resized_window_ends_the_turn() {
        for action in TRIP {
            let mut app = app();
            go(&mut app, |book| book.open_page(1));
            go(&mut app, action);
            (0..5).for_each(|_| step(&mut app));
            app.insert_resource(Area(Vec2::new(700.0, 1000.0)));
            step(&mut app);
            assert!(!turning(&app));
            let resized = seen(&mut app);
            // Drawing everything once more makes no difference.
            app.world_mut().resource_mut::<Book>().set_changed();
            step(&mut app);
            assert_eq!(seen(&mut app), resized);
            assert!(resized.iter().all(|it| it.ends_with("false false")));
            let mut leaves = app.world_mut().query::<&Leaf>();
            assert_eq!(leaves.iter(app.world()).count(), 0);
        }
    }

    #[test]
    fn nothing_turns_when_it_is_off_or_the_page_stays() {
        let mut app = app();
        go(&mut app, |book| book.choose_volume(1));
        assert!(!turning(&app));
        for action in [Book::go_back as Action, Book::resume] {
            go(&mut app, action);
            assert!(!turning(&app), "the main menu is no part of a book");
        }
        go(&mut app, |book| book.toggle_turning());
        for action in TRIP {
            go(&mut app, action);
            assert!(!turning(&app));
            assert_eq!(seen(&mut app), still(&app));
        }
    }

    #[test]
    fn leaves_start_and_end_in_the_right_place() {
        for size in [Vec2::new(1168.0, 768.0), Vec2::new(668.0, 968.0)] {
            let page = Rect::from_center_size(Vec2::ZERO, size);
            let place = Rect::new(-300.0, -50.0, -200.0, 90.0);
            let corners = |leaf: &Leaf, progress| {
                let moved = leaf.transform(progress);
                let at = |corner: Vec2| moved.transform_point(corner.extend(0.0)).truncate();
                (at(leaf.sheet.min), at(leaf.sheet.max))
            };
            let near = |a: Vec2, b: Vec2| a.distance(b) < 2.0;
            for at_chapters in [true, false] {
                let kind = Kind::Cover {
                    volume: 0,
                    at_chapters,
                };
                let leaves = leaves(kind, page, place);
                let (min, max) = corners(&leaves[0], 0.0);
                assert!(near(min, place.min) && near(max, place.max));
                assert!(!leaves[0].is_shown(1.0));
                for leaf in &leaves[1..] {
                    assert!(!leaf.is_shown(0.0) && leaf.is_shown(1.0));
                    let (min, max) = corners(leaf, 1.0);
                    assert!(near(min, leaf.sheet.min) && near(max, leaf.sheet.max));
                }
            }
            let leaf = &leaves(Kind::Page, page, page)[0];
            assert!(near(corners(leaf, 0.0).1, page.max));
            let (min, max) = corners(leaf, 0.99);
            assert!(near(min, page.min) && max.x - min.x < 60.0);
        }
    }
}
