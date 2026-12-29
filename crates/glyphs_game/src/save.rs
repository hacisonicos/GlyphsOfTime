//! Keeps the player's progress in a file, so the game opens where it was closed.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use bevy::prelude::*;

use crate::{
    Book,
    book::{SLOTS, Slot, Wish},
    input, page,
};

/// One file for each saved game. The first one has the name from before there were more.
const FILES: [&str; SLOTS] = ["progress.txt", "progress-2.txt", "progress-3.txt"];

/// The settings, which are the same for all games. Each game's file also has them, from when it was
/// last saved, but games can be erased and there may be none yet.
const SETTINGS: &str = "settings.txt";

/// Opens the main menu with the saved games, then saves after every move. The play-through example leaves this out,
/// so testing never touches a player's progress.
pub struct SavePlugin {
    pub folder: Option<PathBuf>,
}

impl SavePlugin {
    /// Makes sure that no other copy of the game uses the same progress, because the last one to
    /// save would erase what was done in the other. Returns nothing if there is one. The claim
    /// lasts until the file is closed, which the system also does if the game crashes.
    pub fn claim(&self) -> Option<Claim> {
        let lock = |folder: &PathBuf| -> Result<fs::File, fs::TryLockError> {
            fs::create_dir_all(folder).map_err(fs::TryLockError::Error)?;
            let file =
                fs::File::create(folder.join("progress.lock")).map_err(fs::TryLockError::Error)?;
            file.try_lock()?;
            Ok(file)
        };
        match self.folder.as_ref().map(lock) {
            Some(Err(fs::TryLockError::WouldBlock)) => None,
            Some(Ok(file)) => Some(Claim { _file: Some(file) }),
            // Nothing can be saved here, which the game shows on the page.
            Some(Err(_)) | None => Some(Claim { _file: None }),
        }
    }
}

/// Keeps other copies of the game away from the player's progress.
pub struct Claim {
    _file: Option<fs::File>,
}

impl Default for SavePlugin {
    fn default() -> Self {
        Self {
            folder: player_folder(),
        }
    }
}

#[derive(Resource)]
struct SaveFile {
    folder: PathBuf,
    /// The game that is open. Nothing is saved without one.
    slot: Option<usize>,
    /// What the file is known to contain, to avoid writing the same thing again.
    written: String,
    /// What it should contain if the game closes now. This is newer when only time has passed.
    latest: String,
    /// The time on the page in `latest`, in seconds.
    seconds: u64,
    /// The same as `written` and `latest`, for the file with the settings.
    settings_written: String,
    settings: String,
    /// Whether no saved game could be read, so that only the settings are saved.
    only_settings: bool,
}

impl SaveFile {
    fn is_behind(&self) -> bool {
        self.slot.is_some() && self.latest != self.written || self.settings != self.settings_written
    }

    fn write_latest(&mut self) -> io::Result<()> {
        if let Some(slot) = self.slot
            && self.latest != self.written
        {
            write(&self.folder, FILES[slot], &self.latest)?;
            self.written = self.latest.clone();
        }
        if self.settings != self.settings_written {
            write(&self.folder, SETTINGS, &self.settings)?;
            self.settings_written = self.settings.clone();
        }
        Ok(())
    }
}

/// Saves the last seconds of thinking when the game closes. Quitting from the menu on a Mac gives
/// no other sign than this.
impl Drop for SaveFile {
    fn drop(&mut self) {
        if let Err(error) = self.write_latest() {
            warn!("the game could not be saved: {error}");
        }
    }
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let Some(folder) = self.folder.clone() else {
            warn!("there is no folder to save the game in");
            play_without_saving(app, None);
            return;
        };
        let mut slots = [Slot::Empty; SLOTS];
        // A game that was played goes before one that was not, and then the newest one.
        let mut last: Option<((bool, Option<SystemTime>), usize, Book)> = None;
        for (slot, content) in slots.iter_mut().enumerate() {
            let time = modified(&folder.join(FILES[slot]));
            match read(&folder, slot) {
                Ok(Some(book)) => {
                    *content = book.summary();
                    let rank = (*content != Slot::Empty, time);
                    if last.as_ref().is_none_or(|(best, ..)| rank > *best) {
                        last = Some((rank, slot, book));
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    warn!("saved game {} cannot be opened: {error}", slot + 1);
                    *content = Slot::Blocked;
                }
            }
        }
        if slots == [Slot::Blocked; SLOTS] {
            // Playing is still possible, as long as nothing replaces these files.
            play_without_saving(app, Some(folder));
            return;
        }
        let mut book = Book::at_menu(slots, last.map(|(_, slot, book)| (slot, book)));
        let settings_written = read_settings(&folder, &mut book);
        let written = book.save();
        app.insert_resource(SaveFile {
            folder,
            slot: book.open_slot(),
            latest: written.clone(),
            written,
            seconds: book.time().as_secs(),
            settings_written,
            settings: book.save_settings(),
            only_settings: false,
        })
        .insert_resource(book)
        .add_systems(
            Update,
            (switch, save)
                .chain()
                .after(input::advance_lesson)
                .before(page::redraw),
        );
    }
}

/// Gives the player's settings to the book. Returns what the file is taken to contain, or nothing
/// if there is none.
fn read_settings(folder: &Path, book: &mut Book) -> String {
    let text = match fs::read_to_string(folder.join(SETTINGS)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return String::new(),
        Err(error) => {
            warn!("the settings cannot be read: {error}");
            // Nothing replaces the file until the player changes a setting.
            return book.save_settings();
        }
    };
    let mut settings = Book::history();
    match settings.load(&text) {
        Ok(_) => book.take_settings(&settings),
        Err(problem) => warn!("the settings cannot be read: {problem}"),
    }
    text
}

/// Offers one game, which is lost at the end. The settings are still kept if there is a folder.
fn play_without_saving(app: &mut App, folder: Option<PathBuf>) {
    let slots = std::array::from_fn(|slot| match slot {
        0 => Slot::Empty,
        _ => Slot::Blocked,
    });
    let mut book = Book::at_menu(slots, Some((0, Book::history())));
    book.save_failed = true;
    if let Some(folder) = folder {
        let settings_written = read_settings(&folder, &mut book);
        app.insert_resource(SaveFile {
            folder,
            slot: None,
            written: String::new(),
            latest: String::new(),
            seconds: 0,
            settings_written,
            settings: book.save_settings(),
            only_settings: true,
        });
    }
    app.insert_resource(book).add_systems(
        Update,
        (
            switch_without_saving,
            save.run_if(resource_exists::<SaveFile>),
        )
            .chain()
            .after(input::advance_lesson)
            .before(page::redraw),
    );
}

fn switch_without_saving(mut book: ResMut<Book>) {
    match book.wish() {
        Some(Wish::Open(slot)) => book.switch_to(slot, Book::history()),
        Some(Wish::Erase(slot)) => book.forget(slot),
        Some(Wish::Quit) | None => return,
    }
    book.forget_wish();
    book.save_failed = true;
}

fn modified(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|file| file.modified()).ok()
}

/// The usual place for a program's files on each system.
fn player_folder() -> Option<PathBuf> {
    let from = |name| {
        env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(target_os = "windows") {
        Some(from("APPDATA")?.join("Glyphs of Time"))
    } else if cfg!(target_os = "macos") {
        Some(from("HOME")?.join("Library/Application Support/Glyphs of Time"))
    } else {
        let data = from("XDG_DATA_HOME").or_else(|| Some(from("HOME")?.join(".local/share")))?;
        Some(data.join("glyphs-of-time"))
    }
}

/// Reads a saved game, if there is one. A damaged file is kept under another name, as if there was
/// none. If only some pages cannot be read, the game goes on with the others, and a copy keeps
/// what was skipped.
fn read(folder: &Path, slot: usize) -> io::Result<Option<Book>> {
    let file = folder.join(FILES[slot]);
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let spare = (1..)
        .map(|i| folder.join(format!("progress-unreadable-{i}.txt")))
        .find(|path| !path.exists())
        .expect("there is always another number");
    let mut book = Book::history();
    match book.load(&String::from_utf8_lossy(&bytes)) {
        Ok(skipped) if skipped.is_empty() => Ok(Some(book)),
        Ok(skipped) => {
            let pages = skipped.join(", ");
            warn!(
                "these saved pages were skipped, with a copy in {}: {pages}",
                spare.display()
            );
            fs::copy(&file, spare)?;
            // Save at once, or every start would make another copy. Keeping its time matters,
            // because the newest game is the one that was played last.
            let time = modified(&file);
            write(folder, FILES[slot], &book.save())?;
            if let Some(time) = time {
                let repaired = fs::File::options().write(true).open(&file);
                if let Err(error) = repaired.and_then(|file| file.set_modified(time)) {
                    warn!("the saved game now looks newer than it is: {error}");
                }
            }
            Ok(Some(book))
        }
        Err(problem) => {
            warn!("the saved game was moved to {}: {problem}", spare.display());
            fs::rename(&file, spare)?;
            Ok(None)
        }
    }
}

/// Opens or erases the saved game that the player picked on the main menu.
fn switch(mut book: ResMut<Book>, mut file: ResMut<SaveFile>) {
    let result = match book.wish() {
        Some(Wish::Open(slot)) => open(&mut book, &mut file, slot),
        Some(Wish::Erase(slot)) => erase(&mut book, &mut file, slot),
        Some(Wish::Quit) | None => return,
    };
    book.forget_wish();
    book.save_failed = result.is_err();
    if let Err(error) = result {
        warn!("this did not work with the saved game: {error}");
    }
}

fn open(book: &mut Book, file: &mut SaveFile, slot: usize) -> io::Result<()> {
    // The game that is open now must be safe first.
    file.write_latest()?;
    let saved = match read(&file.folder, slot) {
        Ok(saved) => saved,
        Err(error) => {
            // The menu shows this. The game that is open is safe.
            warn!("saved game {} cannot be opened: {error}", slot + 1);
            book.set_slot(slot, Slot::Blocked);
            return Ok(());
        }
    };
    let is_new = saved.is_none();
    book.switch_to(slot, saved.unwrap_or_else(Book::history));
    file.slot = Some(slot);
    file.latest = book.save();
    file.seconds = book.time().as_secs();
    // Writing a game when it is opened makes it the newest one, which the game starts with next
    // time. A new game has no file until something is played.
    file.written = if is_new {
        file.latest.clone()
    } else {
        String::new()
    };
    file.write_latest()
}

fn erase(book: &mut Book, file: &mut SaveFile, slot: usize) -> io::Result<()> {
    match fs::remove_file(file.folder.join(FILES[slot])) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if file.slot == Some(slot) {
        file.slot = None;
    }
    book.forget(slot);
    Ok(())
}

fn save(mut book: ResMut<Book>, mut file: ResMut<SaveFile>) {
    let seconds = book.time().as_secs();
    if !book.is_changed() && seconds == file.seconds || book.board().is_drawing() {
        return;
    }
    file.seconds = seconds;
    file.settings = book.save_settings();
    // A new game has no file until something is played.
    let has_file = |slot: usize| file.folder.join(FILES[slot]).exists();
    if file
        .slot
        .is_some_and(|slot| book.can_resume() || has_file(slot))
    {
        file.latest = book.save();
    }
    // Time alone is not worth writing every second.
    if !book.is_changed() || !file.is_behind() {
        return;
    }
    let result = file.write_latest();
    if let Err(error) = &result {
        warn!("the game could not be saved: {error}");
    }
    let failed = result.is_err() || file.only_settings;
    if book.save_failed != failed {
        book.save_failed = failed;
    }
}

/// Writes a new file first and then swaps it in, so a crash or a power cut cannot leave half
/// a save.
fn write(folder: &Path, name: &str, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let new = folder.join("progress.new");
    let mut file = fs::File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{book::Screen, layout::Button};
    use glyphs_core::{Cell, Mark};

    /// A folder of its own for each test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("glyphs-of-time-{name}-{}", std::process::id());
            let path = env::temp_dir().join(name);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        /// Starts the program, which opens at the main menu.
        fn start(&self) -> App {
            let mut app = App::new();
            app.add_plugins(SavePlugin {
                folder: Some(self.0.clone()),
            });
            app
        }

        /// Starts the program and goes on with the last game, or with a new one.
        fn game(&self) -> App {
            let mut app = self.start();
            if book(&app).can_resume() {
                change(&mut app, Book::resume);
            } else {
                change(&mut app, |book| book.pick_slot(0));
                change(&mut app, |book| book.enter_era(0));
            }
            app
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.0.join(name)).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn book(app: &App) -> &Book {
        app.world().resource::<Book>()
    }

    fn change(app: &mut App, change: impl FnOnce(&mut Book)) {
        change(&mut app.world_mut().resource_mut::<Book>());
        app.update();
    }

    fn fill(app: &mut App, x: usize) {
        let mut book = app.world_mut().resource_mut::<Book>();
        book.board_mut().begin_stroke(x, 2, Mark::Fill(0));
        book.board_mut().end_stroke();
        app.update();
    }

    fn cell(app: &App, x: usize) -> Cell {
        app.world().resource::<Book>().board().cell(x, 2)
    }

    #[test]
    fn progress_is_there_when_the_game_opens_again() {
        let folder = Folder::new("reopen");
        let mut app = folder.start();
        change(&mut app, |book| book.pick_slot(0));
        assert_eq!(book(&app).screen(), Screen::Shelf);
        assert!(!folder.0.join(FILES[0]).exists(), "nothing to save yet");
        change(&mut app, |book| book.enter_era(0));
        fill(&mut app, 0);
        fill(&mut app, 1);
        drop(app);

        let app = folder.game();
        assert_eq!(cell(&app, 0), Cell::Filled(0));
        assert_eq!(cell(&app, 1), Cell::Filled(0));
        assert_eq!(cell(&app, 2), Cell::Empty);
    }

    #[test]
    fn the_last_seconds_are_saved_when_the_game_closes() {
        let folder = Folder::new("closing");
        let mut app = folder.game();
        fill(&mut app, 0);
        let mut book = app.world_mut().resource_mut::<Book>();
        let spent = std::time::Duration::from_secs(12);
        assert!(!book.bypass_change_detection().spend(spent));
        app.update();
        assert!(
            folder.read(FILES[0]).contains("seconds 0"),
            "not every second"
        );
        // Bevy does this when the window closes or the player quits.
        app.world_mut().clear_all();
        assert!(folder.read(FILES[0]).contains("seconds 12"));
        assert_eq!(cell(&folder.game(), 0), Cell::Filled(0));
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_game_still_saves() {
        let folder = Folder::new("damaged");
        fs::write(folder.0.join(FILES[0]), "scribble").unwrap();
        let mut app = folder.game();
        fill(&mut app, 0);
        assert_eq!(folder.read("progress-unreadable-1.txt"), "scribble");
        assert_eq!(cell(&folder.game(), 0), Cell::Filled(0));
    }

    #[test]
    fn the_player_is_told_when_saving_fails() {
        let folder = Folder::new("blocked");
        let mut app = folder.game();
        // A folder in the way of the new file makes writing fail.
        let blocker = folder.0.join("progress.new");
        fs::create_dir(&blocker).unwrap();
        fill(&mut app, 0);
        assert!(app.world().resource::<Book>().save_failed);
        fs::remove_dir(&blocker).unwrap();
        fill(&mut app, 1);
        assert!(!app.world().resource::<Book>().save_failed);
    }

    #[test]
    fn a_copy_is_kept_when_only_one_page_cannot_be_read() {
        let folder = Folder::new("one-page");
        let mut app = folder.game();
        fill(&mut app, 0);
        app.world_mut().resource_mut::<Book>().next_page();
        fill(&mut app, 1);
        let damaged = folder.read(FILES[0]).replace("marks 1....", "marks 1...");
        assert_ne!(damaged, folder.read(FILES[0]));
        fs::write(folder.0.join(FILES[0]), &damaged).unwrap();

        let mut app = folder.game();
        assert_eq!(cell(&app, 1), Cell::Filled(0), "the other page is fine");
        fill(&mut app, 3);
        assert_eq!(folder.read("progress-unreadable-1.txt"), damaged);
        // The file is whole again, so there is nothing more to keep.
        drop(folder.game());
        assert!(!folder.0.join("progress-unreadable-2.txt").exists());
    }

    #[test]
    fn every_game_has_its_own_file() {
        let folder = Folder::new("three-games");
        let mut app = folder.game();
        fill(&mut app, 0);
        change(&mut app, Book::toggle_auto_cross);
        let first = folder.read(FILES[0]);
        // A second one, and back again.
        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.pick_slot(2));
        assert_eq!(book(&app).open_slot(), Some(2));
        assert_eq!(cell(&app, 0), Cell::Empty);
        change(&mut app, |book| book.open_page(1));
        fill(&mut app, 1);
        assert_eq!(folder.read(FILES[0]), first);
        assert!(!folder.0.join(FILES[1]).exists());
        assert!(!book(&app).auto_cross(), "settings are the same everywhere");

        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.pick_slot(0));
        assert_eq!(
            (book(&app).screen(), cell(&app, 0)),
            (Screen::Page, Cell::Filled(0))
        );
        drop(app);

        // The program goes on with the game that was opened last, even if nothing was done in it.
        let mut app = folder.start();
        assert_eq!(
            (book(&app).screen(), book(&app).open_slot()),
            (Screen::Menu, Some(0))
        );
        assert!(matches!(book(&app).slot(2), Slot::Game(_)));
        assert_eq!(book(&app).slot(1), Slot::Empty);

        // Erasing the open game leaves the other one alone.
        change(&mut app, |book| book.wish_for(Wish::Erase(0)));
        assert!(!folder.0.join(FILES[0]).exists() && folder.0.join(FILES[2]).exists());
        assert_eq!(
            (book(&app).open_slot(), book(&app).slot(0)),
            (None, Slot::Empty)
        );
        change(&mut app, Book::toggle_turning);
        drop(app);
        assert!(!folder.0.join(FILES[0]).exists(), "it does not come back");
        let app = folder.game();
        assert_eq!(book(&app).open_slot(), Some(2));
        assert_eq!(
            (book(&app).page_number(), cell(&app, 1)),
            (2, Cell::Filled(0))
        );
    }

    #[test]
    fn a_game_that_cannot_be_opened_is_never_replaced() {
        let folder = Folder::new("unreadable");
        // Reading a folder as a file fails, like a file without permission.
        fs::create_dir(folder.0.join(FILES[0])).unwrap();
        let mut app = folder.start();
        assert_eq!(
            (book(&app).slot(0), book(&app).open_slot()),
            (Slot::Blocked, None)
        );
        assert!(!book(&app).can_press(Button::Slot(0)));
        // The other places still work.
        change(&mut app, |book| book.pick_slot(1));
        change(&mut app, |book| book.enter_era(0));
        fill(&mut app, 0);
        assert!(folder.0.join(FILES[1]).is_file() && folder.0.join(FILES[0]).is_dir());
    }

    #[test]
    fn one_game_can_be_played_without_a_folder() {
        let mut app = App::new();
        app.add_plugins(SavePlugin { folder: None });
        assert!(book(&app).save_failed);
        assert_eq!(book(&app).slot(1), Slot::Blocked);
        change(&mut app, |book| book.pick_slot(0));
        assert_eq!(book(&app).screen(), Screen::Shelf);
    }

    #[test]
    fn only_one_copy_of_the_game_can_run() {
        let folder = Folder::new("two-copies");
        let plugin = SavePlugin {
            folder: Some(folder.0.clone()),
        };
        let first = plugin.claim();
        assert!(first.is_some());
        assert!(plugin.claim().is_none());
        drop(first);
        assert!(plugin.claim().is_some());
    }

    #[test]
    fn looking_around_in_a_new_game_does_not_replace_the_last_one() {
        let folder = Folder::new("unplayed");
        let mut app = folder.game();
        fill(&mut app, 0);
        change(&mut app, Book::show_menu);
        change(&mut app, Book::new_game);
        assert_eq!(book(&app).open_slot(), Some(1));
        change(&mut app, |book| book.open_volume(0));
        assert_eq!(book(&app).screen(), Screen::Chapters);
        drop(app);
        assert!(!folder.0.join(FILES[1]).exists(), "nothing was played");
        // Even a file without a played page does not take the place of a game.
        let empty = Book::history().save();
        fs::write(folder.0.join(FILES[1]), empty).unwrap();
        let app = folder.start();
        assert!(book(&app).can_resume());
        assert_eq!(book(&app).open_slot(), Some(0));
    }

    #[test]
    fn settings_are_kept_without_a_game() {
        let folder = Folder::new("settings");
        let mut app = folder.start();
        app.update();
        change(&mut app, Book::toggle_auto_cross);
        drop(app);
        let mut app = folder.start();
        assert!(!book(&app).auto_cross(), "changed before there was a game");

        // Two games, with a change that only the second one knows about.
        change(&mut app, |book| book.pick_slot(0));
        change(&mut app, |book| book.enter_era(0));
        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.pick_slot(1));
        change(&mut app, |book| book.enter_era(0));
        change(&mut app, Book::toggle_turning);
        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.wish_for(Wish::Erase(1)));
        change(&mut app, Book::toggle_progress);
        drop(app);
        let app = folder.start();
        let book = book(&app);
        assert_eq!(book.open_slot(), Some(0));
        assert!(!book.auto_cross() && !book.turns_pages() && !book.shows_progress());
    }

    #[test]
    fn the_doors_change_nothing_in_the_save() {
        let folder = Folder::new("doors");
        let mut app = folder.game();
        fill(&mut app, 0);
        change(&mut app, Book::go_back);
        drop(app);
        let files = || {
            let mut files: Vec<(String, String)> = fs::read_dir(&folder.0)
                .unwrap()
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .map(|name| (name.clone(), folder.read(&name)))
                .collect();
            files.sort();
            files
        };
        let before = files();
        let time = || modified(&folder.0.join(FILES[0]));
        let written = time();
        assert!(before[0].1.contains("show chapters\n"));

        // Closed while the doors are shut, and after they have opened.
        for opens in [false, true] {
            let mut app = folder.start();
            change(&mut app, Book::show_title);
            assert_eq!(book(&app).screen(), Screen::Title);
            if opens {
                change(&mut app, Book::leave_title);
                assert_eq!(book(&app).screen(), Screen::Menu);
            }
            app.world_mut().clear_all();
            assert_eq!((files(), time()), (before.clone(), written));
        }
        assert_eq!(book(&folder.game()).screen(), Screen::Chapters);
    }

    #[test]
    fn repairing_a_game_does_not_make_it_the_last_one() {
        let folder = Folder::new("repair");
        let mut app = folder.game();
        fill(&mut app, 0);
        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.pick_slot(1));
        change(&mut app, |book| book.enter_era(0));
        drop(app);
        let path = folder.0.join(FILES[0]);
        let time = fs::metadata(&path).unwrap().modified().unwrap();
        let damaged = folder.read(FILES[0]) + "\npage gone\nstep 0\n";
        fs::write(&path, damaged).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();

        assert_eq!(book(&folder.start()).open_slot(), Some(1));
        assert!(folder.0.join("progress-unreadable-1.txt").exists());
        assert_eq!(book(&folder.start()).open_slot(), Some(1));
    }

    #[test]
    fn a_game_can_be_erased_and_started_without_a_folder() {
        let mut app = App::new();
        app.add_plugins(SavePlugin { folder: None });
        change(&mut app, |book| book.pick_slot(0));
        change(&mut app, |book| book.enter_era(0));
        fill(&mut app, 0);
        change(&mut app, Book::show_menu);
        change(&mut app, |book| book.wish_for(Wish::Erase(0)));
        assert_eq!(book(&app).slot(0), Slot::Empty);
        change(&mut app, Book::new_game);
        assert_eq!(book(&app).screen(), Screen::Shelf);
        assert!(book(&app).save_failed);
    }

    #[test]
    fn one_game_can_be_played_when_no_file_can_be_read() {
        let folder = Folder::new("all-blocked");
        for file in FILES {
            fs::create_dir(folder.0.join(file)).unwrap();
        }
        let mut app = folder.start();
        change(&mut app, Book::new_game);
        assert_eq!(book(&app).screen(), Screen::Shelf);
        assert!(book(&app).save_failed);
        change(&mut app, |book| book.enter_era(0));
        fill(&mut app, 0);
        drop(app);
        assert!(FILES.iter().all(|file| folder.0.join(file).is_dir()));
    }

    #[test]
    fn settings_are_kept_even_when_no_game_can_be_read() {
        let folder = Folder::new("all-blocked-settings");
        let mut app = folder.start();
        change(&mut app, Book::toggle_turning);
        change(&mut app, Book::toggle_auto_cross);
        drop(app);
        for file in FILES {
            fs::create_dir(folder.0.join(file)).unwrap();
        }
        let mut app = folder.start();
        assert!(book(&app).save_failed);
        assert!(!book(&app).turns_pages() && !book(&app).auto_cross());
        // They stay the same in the game that is played, and changes are saved.
        change(&mut app, Book::new_game);
        assert!(!book(&app).turns_pages() && !book(&app).auto_cross());
        change(&mut app, Book::toggle_auto_cross);
        assert!(book(&app).save_failed, "the game itself is not saved");
        change(&mut app, |book| book.enter_era(0));
        fill(&mut app, 0);
        assert!(book(&app).save_failed);
        drop(app);
        assert!(FILES.iter().all(|file| folder.0.join(file).is_dir()));
        let app = folder.start();
        assert!(!book(&app).turns_pages() && book(&app).auto_cross());
    }

    #[cfg(unix)]
    #[test]
    fn settings_that_cannot_be_read_are_only_replaced_by_a_choice() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("locked-settings");
        let path = folder.0.join(SETTINGS);
        let allow = |mode| fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        fs::write(&path, "precious").unwrap();
        allow(0o000);
        if fs::read(&path).is_ok() {
            return; // An administrator can read everything.
        }
        let mut app = folder.start();
        app.update();
        drop(app);
        allow(0o600);
        assert_eq!(folder.read(SETTINGS), "precious");
        allow(0o000);
        let mut app = folder.start();
        change(&mut app, Book::toggle_turning);
        drop(app);
        assert!(!book(&folder.start()).turns_pages());
    }

    #[test]
    fn a_game_that_stops_being_readable_leaves_the_open_one_alone() {
        let folder = Folder::new("gone-bad");
        let mut app = folder.game();
        fill(&mut app, 0);
        change(&mut app, Book::show_menu);
        fs::create_dir(folder.0.join(FILES[1])).unwrap();
        change(&mut app, |book| book.pick_slot(1));
        assert_eq!(book(&app).slot(1), Slot::Blocked);
        assert_eq!(book(&app).open_slot(), Some(0));
        assert!(!book(&app).save_failed, "the open game is saved");
    }
}
