//! `AURORA_DEMO_CONTROL=<file>`: a running demo viewer takes commands appended
//! to that file, so a test can change a setting and capture the result
//! without a launch per value. Demo mode only, no network port; the settings
//! file is never written while it is on.
//!
//! One command per line, answered in `<file>.out`:
//! `set <dotted.path> <json>`, `sky <field> <json>`, `capture <file.png>`,
//! `quit`. `sky` sets one control of the Personal Lighting window.

use std::io::Write;
use std::path::{Path, PathBuf};

use glam::Vec3;

use crate::settings::Settings;
use crate::ui::environment::{SLIDER_SCALE_GLOW_B, SLIDER_SCALE_GLOW_R, azimuth_elevation, rotation_from};
use crate::world::eep::SkyFrame;

/// Frames between two looks at the file.
pub const POLL_FRAMES: u64 = 10;

/// Frames drawn after a `capture` command before the picture is taken, for
/// temporal effects to settle.
pub const SETTLE_FRAMES: u64 = 30;

#[derive(Debug, PartialEq)]
pub enum Command {
    Set(String, serde_json::Value),
    Look(LookVerb),
    Sky(String, serde_json::Value),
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
        "sky" => {
            let (field, value) = rest.split_once(' ').ok_or("sky <field> <json>")?;
            let value = serde_json::from_str(value.trim()).map_err(|e| e.to_string())?;
            Ok(Command::Sky(field.to_owned(), value))
        }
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

fn number(value: &serde_json::Value) -> Result<f32, String> {
    value.as_f64().map(|n| n as f32).ok_or_else(|| "a number is expected".to_owned())
}

fn colour(value: &serde_json::Value) -> Result<Vec3, String> {
    let list = value.as_array().filter(|a| a.len() == 3).ok_or("[r, g, b] is expected")?;
    Ok(Vec3::new(number(&list[0])?, number(&list[1])?, number(&list[2])?))
}

/// One control of the Personal Lighting window set on `sky`, with the
/// window's own conversions (`ui/environment.rs::show_lighting`). Colours
/// are `[r, g, b]` as the sky holds them; the sun and moon take degrees.
/// A field the window has no control for is an error.
pub fn set_sky(sky: &mut SkyFrame, field: &str, value: &serde_json::Value) -> Result<(), String> {
    match field {
        "ambient" => sky.ambient = colour(value)?,
        "sunlight" => sky.sunlight = colour(value)?,
        "blue_horizon" => sky.blue_horizon = colour(value)?,
        "blue_density" => sky.blue_density = colour(value)?,
        "cloud_color" => sky.cloud_color = colour(value)?,
        "haze_horizon" => sky.haze_horizon = number(value)?,
        "haze_density" => sky.haze_density = number(value)?,
        "cloud_shadow" => sky.cloud_shadow = number(value)?,
        "cloud_scale" => sky.cloud_scale = number(value)?,
        "gamma" => sky.gamma = number(value)?,
        "sun_scale" => sky.sun_scale = number(value)?,
        "star_brightness" => sky.star_brightness = number(value)?,
        // setReflectionProbeAmbiance: the sky is no longer "classic"
        "probe_ambiance" => {
            sky.probe_ambiance = number(value)?;
            sky.can_auto_adjust = false;
        }
        "sun_azimuth" | "sun_elevation" => {
            let (mut az, mut el) = azimuth_elevation(sky.sun_rotation);
            *(if field == "sun_azimuth" { &mut az } else { &mut el }) = number(value)?;
            sky.sun_rotation = rotation_from(az, el);
        }
        "moon_azimuth" | "moon_elevation" => {
            let (mut az, mut el) = azimuth_elevation(sky.moon_rotation);
            *(if field == "moon_azimuth" { &mut az } else { &mut el }) = number(value)?;
            sky.moon_rotation = rotation_from(az, el);
        }
        // the sliders' glare sharpness (-2 to 2) and glow size (0 to 1.99)
        "glare_sharpness" | "glow_size" => {
            let mut focus = sky.glow.z / SLIDER_SCALE_GLOW_B;
            let mut size = 2.0 - sky.glow.x / SLIDER_SCALE_GLOW_R;
            *(if field == "glow_size" { &mut size } else { &mut focus }) = number(value)?;
            sky.glow = Vec3::new((2.0 - size) * SLIDER_SCALE_GLOW_R, 0.0, focus * SLIDER_SCALE_GLOW_B);
        }
        _ => return Err("no such sky control".to_owned()),
    }
    Ok(())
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

    #[test]
    fn a_sky_control_is_set_like_the_window_does() {
        let mut sky = SkyFrame::default();
        set_sky(&mut sky, "gamma", &2.5.into()).expect("number");
        assert_eq!(sky.gamma, 2.5);
        set_sky(&mut sky, "ambient", &serde_json::json!([0.1, 0.2, 0.3])).expect("colour");
        assert_eq!(sky.ambient, Vec3::new(0.1, 0.2, 0.3));
        sky.can_auto_adjust = true;
        set_sky(&mut sky, "probe_ambiance", &1.0.into()).expect("number");
        assert!(!sky.can_auto_adjust, "a probe ambiance ends a classic sky");
        set_sky(&mut sky, "sun_elevation", &40.0.into()).expect("degrees");
        set_sky(&mut sky, "sun_azimuth", &120.0.into()).expect("degrees");
        let (az, el) = azimuth_elevation(sky.sun_rotation);
        assert!((az - 120.0).abs() < 0.01 && (el - 40.0).abs() < 0.01, "{az} {el}");
        let glow = sky.glow;
        set_sky(&mut sky, "glow_size", &1.0.into()).expect("number");
        assert_eq!(sky.glow.x, SLIDER_SCALE_GLOW_R);
        assert_eq!(sky.glow.z, glow.z, "the focus stays");
    }

    #[test]
    fn a_wrong_sky_control_changes_nothing() {
        let mut sky = SkyFrame::default();
        let before = sky;
        assert!(set_sky(&mut sky, "no_such", &1.into()).is_err());
        assert!(set_sky(&mut sky, "gamma", &"high".into()).is_err());
        assert!(set_sky(&mut sky, "ambient", &serde_json::json!([1, 2])).is_err());
        assert_eq!(sky, before);
        assert_eq!(parse("sky gamma 2"), Ok(Command::Sky("gamma".into(), 2.into())));
        assert!(parse("sky gamma").is_err());
    }
}
