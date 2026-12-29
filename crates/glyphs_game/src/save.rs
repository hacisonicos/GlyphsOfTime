//! Keeps the player's progress in a file, so the game opens where it was closed.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use bevy::prelude::*;

use crate::{Book, input, page};

const FILE: &str = "progress.txt";

/// Loads the saved game, then saves after every move. The play-through example leaves this out,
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
    /// What the file is known to contain, to avoid writing the same thing again.
    written: String,
    /// What it should contain if the game closes now. This is newer when only time has passed.
    latest: String,
    /// The time on the page in `latest`, in seconds.
    seconds: u64,
}

/// Saves the last seconds of thinking when the game closes. Quitting from the menu on a Mac gives
/// no other sign than this.
impl Drop for SaveFile {
    fn drop(&mut self) {
        if self.latest != self.written
            && let Err(error) = write(&self.folder, &self.latest)
        {
            warn!("the game could not be saved: {error}");
        }
    }
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let mut book = app.world_mut().resource_mut::<Book>();
        let Some(folder) = self.folder.clone() else {
            warn!("there is no folder to save the game in");
            book.save_failed = true;
            return;
        };
        if let Err(error) = open_saved(&mut book, &folder) {
            // Writing now could replace progress that is still there.
            warn!("the saved game cannot be opened, so saving is off: {error}");
            book.save_failed = true;
            return;
        }
        let written = book.save();
        let file = SaveFile {
            folder,
            latest: written.clone(),
            written,
            seconds: book.time().as_secs(),
        };
        app.insert_resource(file).add_systems(
            Update,
            save.after(input::advance_lesson).before(page::redraw),
        );
    }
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

/// A damaged file is kept under another name and the game starts fresh. If only some pages
/// cannot be read, the game goes on with the others, and a copy keeps what was skipped.
fn open_saved(book: &mut Book, folder: &Path) -> io::Result<()> {
    let file = folder.join(FILE);
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let spare = (1..)
        .map(|i| folder.join(format!("progress-unreadable-{i}.txt")))
        .find(|path| !path.exists())
        .expect("there is always another number");
    match book.load(&String::from_utf8_lossy(&bytes)) {
        Ok(skipped) if skipped.is_empty() => Ok(()),
        Ok(skipped) => {
            let pages = skipped.join(", ");
            warn!(
                "these saved pages were skipped, with a copy in {}: {pages}",
                spare.display()
            );
            fs::copy(&file, spare)?;
            // Save at once, or every start would make another copy.
            write(folder, &book.save())
        }
        Err(problem) => {
            warn!("the saved game was moved to {}: {problem}", spare.display());
            fs::rename(&file, spare)
        }
    }
}

fn save(mut book: ResMut<Book>, mut file: ResMut<SaveFile>) {
    let seconds = book.time().as_secs();
    if !book.is_changed() && seconds == file.seconds || book.board().is_drawing() {
        return;
    }
    file.seconds = seconds;
    file.latest = book.save();
    // Time alone is not worth writing every second.
    if !book.is_changed() || file.latest == file.written {
        return;
    }
    let result = write(&file.folder, &file.latest);
    if let Err(error) = &result {
        warn!("the game could not be saved: {error}");
    } else {
        file.written = file.latest.clone();
    }
    if book.save_failed != result.is_err() {
        book.save_failed = result.is_err();
    }
}

/// Writes a new file first and then swaps it in, so a crash or a power cut cannot leave half
/// a save.
fn write(folder: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let new = folder.join("progress.new");
    let mut file = fs::File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, folder.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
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

        fn game(&self) -> App {
            let mut app = App::new();
            app.insert_resource(Book::ice_age_caves())
                .add_plugins(SavePlugin {
                    folder: Some(self.0.clone()),
                });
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
        let mut app = folder.game();
        app.update();
        assert!(!folder.0.join(FILE).exists(), "nothing to save yet");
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
        assert!(folder.read(FILE).contains("seconds 0"), "not every second");
        // Bevy does this when the window closes or the player quits.
        app.world_mut().clear_all();
        assert!(folder.read(FILE).contains("seconds 12"));
        assert_eq!(cell(&folder.game(), 0), Cell::Filled(0));
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_game_still_saves() {
        let folder = Folder::new("damaged");
        fs::write(folder.0.join(FILE), "scribble").unwrap();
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
        let damaged = folder.read(FILE).replace("marks 1....", "marks 1...");
        assert_ne!(damaged, folder.read(FILE));
        fs::write(folder.0.join(FILE), &damaged).unwrap();

        let mut app = folder.game();
        assert_eq!(cell(&app, 1), Cell::Filled(0), "the other page is fine");
        fill(&mut app, 3);
        assert_eq!(folder.read("progress-unreadable-1.txt"), damaged);
        // The file is whole again, so there is nothing more to keep.
        drop(folder.game());
        assert!(!folder.0.join("progress-unreadable-2.txt").exists());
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
}
