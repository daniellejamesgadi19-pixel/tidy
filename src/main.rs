use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::{DateTime, Local};
use clap::{Parser, Subcommand};
use colored::Colorize;

#[derive(Parser)]
#[command(name = "tidy", version, about = "Organize files in a directory by category or date")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show what would move, without changing anything
    Preview {
        /// Directory to inspect (default: current directory)
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Organize into YYYY/MM folders by modification date instead of categories
        #[arg(long)]
        by_date: bool,
    },
    /// Move files into category (or date) subfolders
    Organize {
        /// Directory to organize (default: current directory)
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Show the plan without moving anything
        #[arg(long)]
        dry_run: bool,
        /// Organize into YYYY/MM folders by modification date instead of categories
        #[arg(long)]
        by_date: bool,
    },
}

/// A single planned move.
struct PlannedMove {
    src: PathBuf,
    /// Destination folder relative to the target dir (e.g. "Images" or "2024/06").
    dest_rel: PathBuf,
    dest: PathBuf,
}

fn category_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "ico" | "heic" | "avif"
        | "tif" | "tiff" => "Images",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "rtf"
        | "odt" | "csv" | "epub" => "Documents",
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "flv" | "wmv" | "m4v" => "Videos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => "Audio",
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" => "Archives",
        "rs" | "py" | "js" | "jsx" | "ts" | "tsx" | "java" | "c" | "cpp" | "h" | "hpp"
        | "go" | "rb" | "php" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "sh" => {
            "Code"
        }
        _ => "Other",
    }
}

fn date_folder(path: &Path) -> PathBuf {
    let modified = fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let dt: DateTime<Local> = modified.into();
    PathBuf::from(dt.format("%Y/%m").to_string())
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

/// Scan `dir` (top level only) and build a collision-free move plan.
fn plan(dir: &Path, by_date: bool) -> Result<(Vec<PlannedMove>, usize), String> {
    let read = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut entries: Vec<PathBuf> = Vec::new();
    let mut skipped = 0usize;
    for entry in read {
        let entry = entry.map_err(|e| format!("cannot read entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        if is_hidden(&path) {
            skipped += 1;
            continue;
        }
        match entry.file_type() {
            Ok(ft) if ft.is_file() => entries.push(path),
            _ => skipped += 1, // directories ( incl. our own dest folders) and non-files
        }
    }
    entries.sort();

    let mut reserved: HashSet<PathBuf> = HashSet::new();
    let mut moves = Vec::new();
    for src in entries {
        let dest_rel = if by_date {
            date_folder(&src)
        } else {
            PathBuf::from(category_for(&src))
        };
        let dest = unique_dest(dir, &dest_rel, &src, &mut reserved);
        moves.push(PlannedMove { src, dest_rel, dest });
    }
    Ok((moves, skipped))
}

/// Pick `dest_rel/<name>`, falling back to `<stem>-1.<ext>`, `-2`, ... so nothing is overwritten.
fn unique_dest(dir: &Path, dest_rel: &Path, src: &Path, reserved: &mut HashSet<PathBuf>) -> PathBuf {
    let dest_dir = dir.join(dest_rel);
    let file_name = src.file_name().expect("file has a name");
    let candidate = dest_dir.join(file_name);
    if candidate_available(&candidate, reserved) {
        reserved.insert(candidate.clone());
        return candidate;
    }
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = src.extension().and_then(|e| e.to_str());
    for n in 1.. {
        let name = match ext {
            Some(ext) => format!("{stem}-{n}.{ext}"),
            None => format!("{stem}-{n}"),
        };
        let candidate = dest_dir.join(name);
        if candidate_available(&candidate, reserved) {
            reserved.insert(candidate.clone());
            return candidate;
        }
    }
    unreachable!()
}

fn candidate_available(candidate: &Path, reserved: &HashSet<PathBuf>) -> bool {
    !candidate.exists() && !reserved.contains(candidate)
}

fn print_plan(moves: &[PlannedMove]) {
    if moves.is_empty() {
        println!("Nothing to organize.");
        return;
    }
    let width = moves
        .iter()
        .map(|m| m.src.file_name().unwrap_or_default().len())
        .max()
        .unwrap_or(0);
    for m in moves {
        let name = m.src.file_name().unwrap_or_default().to_string_lossy();
        let dest_name = m.dest.file_name().unwrap_or_default().to_string_lossy();
        let arrow_note = if dest_name != name {
            format!(" (as {dest_name})").dimmed().to_string()
        } else {
            String::new()
        };
        println!(
            "  {:width$} {} {}{}",
            name,
            "->".cyan(),
            m.dest_rel.display(),
            arrow_note,
            width = width
        );
    }
}

fn run_preview(dir: &Path, by_date: bool) -> Result<(), String> {
    check_dir(dir)?;
    let (moves, skipped) = plan(dir, by_date)?;
    println!("{}", format!("Preview for {}:", dir.display()).bold());
    print_plan(&moves);
    println!(
        "\n{} would move, {} skipped.",
        moves.len().to_string().green(),
        skipped.to_string().yellow()
    );
    Ok(())
}

fn run_organize(dir: &Path, by_date: bool, dry_run: bool) -> Result<(), String> {
    check_dir(dir)?;
    let (moves, skipped) = plan(dir, by_date)?;
    print_plan(&moves);

    if dry_run {
        println!(
            "\n{}Dry run: {} would move, {} skipped. Nothing was changed.",
            "".normal(),
            moves.len().to_string().green(),
            skipped.to_string().yellow()
        );
        return Ok(());
    }

    let mut moved = 0usize;
    let mut errors = 0usize;
    for m in &moves {
        if let Some(parent) = m.dest.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                eprintln!("{}: cannot create {}: {e}", "error".red(), parent.display());
                errors += 1;
                continue;
            }
        }
        match fs::rename(&m.src, &m.dest) {
            Ok(()) => moved += 1,
            Err(e) => {
                eprintln!("{}: {} -> {}: {e}", "error".red(), m.src.display(), m.dest.display());
                errors += 1;
            }
        }
    }
    println!(
        "\n{} moved, {} skipped, {} errors.",
        moved.to_string().green(),
        skipped.to_string().yellow(),
        errors.to_string().red()
    );
    Ok(())
}

fn check_dir(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        Err(format!("no such directory: {}", dir.display()))
    } else if !dir.is_dir() {
        Err(format!("not a directory: {}", dir.display()))
    } else {
        Ok(())
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        Command::Preview { dir, by_date } => run_preview(dir, *by_date),
        Command::Organize { dir, by_date, dry_run } => run_organize(dir, *by_date, *dry_run),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}: {e}", "error".red().bold());
            ExitCode::FAILURE
        }
    }
}
