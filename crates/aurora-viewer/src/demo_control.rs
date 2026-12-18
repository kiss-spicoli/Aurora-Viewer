//! `AURORA_DEMO_CONTROL=<file>`: a running demo viewer takes commands appended
//! to that file, so a test can change a setting and capture the result
//! without a launch per value. Demo mode only, no network port; the settings
//! file is never written while it is on.
//!
//! One command per line, answered in `<file>.out`:
//! `set <dotted.path> <json>`, `capture <file.png>`, `quit`.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::settings::Settings;

/// Frames between two looks at the file.
pub const POLL_FRAMES: u64 = 10;

/// Frames drawn after a `capture` command before the picture is taken, for
/// temporal effects to settle.
pub const SETTLE_FRAMES: u64 = 30;

#[derive(Debug, PartialEq)]
pub enum Command {
    Set(String, serde_json::Value),
    Look(LookVerb),
    Capture(PathBuf),
    Quit,
}

/// What a `look` line asks of the looks (`looks/mod.rs`).
#[derive(Debug, PartialEq)]
pub enum LookVerb {
    /// The Reference look on or off (`set_reference`).
    Reference(bool),
    /// A saved look, by name (`apply`).
    Apply(String),
    /// The shared environment over the Reference (`load_shared`).
    Shared,
    /// What the last load replaced, or the load again (`undo_load`).
    Undo,
}

pub struct Control {
    file: PathBuf,
    /// Bytes of the file already taken: whole lines only.
    taken: usize,
}

impl Control {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("AURORA_DEMO_CONTROL").map(|f| Self { file: f.into(), taken: 0 })
    }

    /// The commands of the lines completed since the last call; a line that
    /// is none is answered with its error.
    pub fn poll(&mut self) -> Vec<Command> {
        let Ok(bytes) = std::fs::read(&self.file) else {
            return Vec::new();
        };
        let new = bytes.get(self.taken..).unwrap_or_default();
        let Some(end) = new.iter().rposition(|b| *b == b'\n') else {
            return Vec::new();
        };
        let lines = String::from_utf8_lossy(&new[..end]).into_owned();
        self.taken += end + 1;
        let mut commands = Vec::new();
        for line in lines.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match parse(line) {
                Ok(c) => commands.push(c),
                Err(e) => self.answer(&format!("error {line}: {e}")),
            }
        }
        commands
    }

    pub fn answer(&self, line: &str) {
        let mut name = self.file.clone().into_os_string();
        name.push(".out");
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(Path::new(&name))
            .and_then(|mut f| writeln!(f, "{line}"));
        if let Err(e) = written {
            log::warn!("demo control: no answer written: {e}");
        }
    }
}

fn parse(line: &str) -> Result<Command, String> {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    match verb {
        "set" => {
            let (path, value) = rest.split_once(' ').ok_or("set <path> <json>")?;
            let value = serde_json::from_str(value.trim()).map_err(|e| e.to_string())?;
            Ok(Command::Set(path.to_owned(), value))
        }
        "look" => match rest.split_once(' ').map_or((rest, ""), |(v, n)| (v, n.trim())) {
            ("reference", "on") => Ok(Command::Look(LookVerb::Reference(true))),
            ("reference", "off") => Ok(Command::Look(LookVerb::Reference(false))),
            ("shared", "") => Ok(Command::Look(LookVerb::Shared)),
            ("undo", "") => Ok(Command::Look(LookVerb::Undo)),
            ("apply", name) if !name.is_empty() => Ok(Command::Look(LookVerb::Apply(name.to_owned()))),
            _ => Err("look reference on|off, look apply <name>, look shared, look undo".to_owned()),
        },
        "capture" if !rest.is_empty() => Ok(Command::Capture(rest.into())),
        "quit" => Ok(Command::Quit),
        _ => Err("unknown command".to_owned()),
    }
}

/// `settings` with the value at `path` replaced, then cleaned as a loaded
/// file is. An unknown path or a value of another type changes nothing.
/// Fields that are never saved are carried over at the top level; one nested
/// inside a group comes back as its default.
pub fn set(settings: &Settings, path: &str, value: serde_json::Value) -> Result<Settings, String> {
    let mut document = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    let pointer = format!("/{}", path.replace('.', "/"));
    *document.pointer_mut(&pointer).ok_or("no such setting")? = value;
    let mut new: Settings = serde_json::from_value(document).map_err(|e| e.to_string())?;
    new.keep_unsaved(settings);
    Ok(new.sanitized())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_from_lines() {
        assert_eq!(parse("set camera.fov 1.2"), Ok(Command::Set("camera.fov".into(), 1.2.into())));
        assert_eq!(parse("capture c:/a b.png"), Ok(Command::Capture("c:/a b.png".into())));
        assert_eq!(parse("quit"), Ok(Command::Quit));
        assert_eq!(parse("look reference on"), Ok(Command::Look(LookVerb::Reference(true))));
        assert_eq!(parse("look reference off"), Ok(Command::Look(LookVerb::Reference(false))));
        assert_eq!(
            parse("look apply Harder sun"),
            Ok(Command::Look(LookVerb::Apply("Harder sun".into())))
        );
        assert_eq!(parse("look shared"), Ok(Command::Look(LookVerb::Shared)));
        assert_eq!(parse("look undo"), Ok(Command::Look(LookVerb::Undo)));
        assert!(parse("look apply").is_err());
        assert!(parse("look reference").is_err());
        assert!(parse("look bogus").is_err());
        assert!(parse("set camera.fov").is_err());
        assert!(parse("capture").is_err());
        assert!(parse("jump").is_err());
    }

    #[test]
    fn a_setting_is_changed_by_its_path() {
        let old = Settings {
            save_blocked: true,
            ..Settings::default()
        };
        let new = set(&old, "draw_distance", 96.0.into()).expect("known path");
        assert_eq!(new.draw_distance, 96.0);
        assert!(new.save_blocked, "still never written");
        assert!(set(&old, "no_such_setting", 1.into()).is_err());
        assert!(set(&old, "draw_distance", "far".into()).is_err());
    }
}
