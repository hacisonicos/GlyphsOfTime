//! Checks that every puzzle has exactly one solution and needs no guessing.
//!
//! cargo run -p glyphs_check -- content

use std::{fs, path::Path, process::ExitCode};

use glyphs_core::{Puzzle, solve_by_lines};

fn main() -> ExitCode {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "content".into());
    let mut files = Vec::new();
    if let Err(error) = find_puzzles(Path::new(&folder), &mut files) {
        eprintln!("cannot read {folder}: {error}");
        return ExitCode::FAILURE;
    }
    files.sort();

    let mut problems = 0;
    for file in &files {
        let result = fs::read_to_string(file)
            .map_err(|error| error.to_string())
            .and_then(|text| Puzzle::parse(&text).map_err(|error| error.to_string()));
        let report = match result {
            Ok(puzzle) if solve_by_lines(&puzzle).is_some() => {
                format!(
                    "ok   {}x{} {}",
                    puzzle.width(),
                    puzzle.height(),
                    puzzle.name
                )
            }
            Ok(puzzle) => {
                problems += 1;
                format!(
                    "BAD  {} needs guessing or has several solutions",
                    puzzle.name
                )
            }
            Err(error) => {
                problems += 1;
                format!("BAD  {error}")
            }
        };
        println!("{report}  ({})", file.display());
    }
    println!("{} puzzles, {problems} problems", files.len());
    if problems == 0 && !files.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn find_puzzles(folder: &Path, files: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            find_puzzles(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "txt") {
            files.push(path);
        }
    }
    Ok(())
}
