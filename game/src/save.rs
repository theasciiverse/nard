//! The state folder: the start screen's choices, and a game left
//! unfinished, to go on with later. Plain text, a `key value` a line.

use std::fs;
use std::io;
use std::path::PathBuf;

/// `NARD_STATE` if set, else `XDG_STATE_HOME/nard`, on Windows
/// `LOCALAPPDATA\nard`, else `~/.local/state/nard`.
pub fn dir() -> Option<PathBuf> {
    // Tests never touch the player's own state folder.
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("nard-test-{}", std::process::id())));
    }
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = var("NARD_STATE") {
        return Some(dir);
    }
    let base = var("XDG_STATE_HOME")
        .or_else(|| if cfg!(windows) { var("LOCALAPPDATA") } else { None })
        .or_else(|| var("HOME").map(|home| home.join(".local").join("state")))?;
    Some(base.join("nard"))
}

fn path(name: &str) -> Option<PathBuf> {
    dir().map(|d| d.join(name))
}

pub fn read(name: &str) -> Option<String> {
    fs::read_to_string(path(name)?).ok()
}

/// Writes beside the file and renames, so a half-written file is never read.
pub fn write(name: &str, text: &str) -> io::Result<()> {
    let path = path(name).ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let part = path.with_extension(format!("part-{}", std::process::id()));
    fs::write(&part, text)?;
    fs::rename(&part, &path)
}

pub fn remove(name: &str) {
    if let Some(path) = path(name) {
        let _ = fs::remove_file(path);
    }
}

/// The value of `key` in a `key value` text.
pub fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once(' ').unwrap_or((l, ""));
        (k == key).then_some(v.trim())
    })
}

/// Every value of `key`, in order.
pub fn fields<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines().filter_map(move |l| {
        let (k, v) = l.split_once(' ')?;
        (k == key).then_some(v.trim())
    })
}
