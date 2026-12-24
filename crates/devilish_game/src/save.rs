//! Progress, highscores and settings on disk.
//!
//! One JSON file. It is written to a temporary file first and the previous version is kept, so a
//! crash never costs more than the last change. A damaged file is put aside, not overwritten.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use devilish_sim::{Difficulty, Progress};
use serde::{Deserialize, Serialize};

use crate::cli::Gore;
use crate::controls::Controls;
use crate::words::Language;

/// Format of the file.
const VERSION: u32 = 1;
/// Loudest setting.
pub const LOUDEST: u32 = 10;

/// Amount of work for the graphics card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

/// How edges are smoothed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Smoothing {
    /// From the edges of one picture: sharp and steady.
    #[default]
    Smaa,
    /// From the last pictures too: calmer edges on hair and chains, particles a little softer.
    Taa,
    /// NVIDIA's DLSS, only on RTX cards: draws fewer pixels and fills in the rest.
    Dlss,
}

/// What the player chose on the options screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Music volume, 0 to [`LOUDEST`].
    pub music: u32,
    /// Volume of effects.
    pub effects: u32,
    /// How Damnations end.
    pub gore: Gore,
    /// Last difficulty.
    pub level: Difficulty,
    /// Length of a round in Versus matches, 0 for no limit.
    pub seconds: u32,
    /// Picture quality.
    pub quality: Quality,
    /// Lines of the scene, 0 for what suits the quality.
    pub lines: u32,
    /// Most pictures a second, 0 for as many as the screen shows.
    pub frames: u32,
    /// Fills the screen.
    pub fullscreen: bool,
    /// Language of all texts. Saves from before there was a choice stay English.
    #[serde(default)]
    pub language: Language,
    /// Larger small print.
    pub large: bool,
    /// Numbers above the fighters.
    pub markers: bool,
    /// No flashes and no shaking camera.
    pub calm: bool,
    /// How edges are smoothed.
    pub smoothing: Smoothing,
    /// Fast movements blur a little.
    pub motion_blur: bool,
    /// Gamepads shake on impacts.
    pub rumble: bool,
    /// Keys and buttons.
    #[serde(deserialize_with = "Controls::lenient")]
    pub controls: Controls,
    /// Last initials.
    pub initials: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music: 8,
            effects: 8,
            gore: Gore::Full,
            level: Difficulty::default(),
            seconds: 99,
            quality: Quality::High,
            lines: 0,
            frames: 0,
            fullscreen: false,
            language: Language::of_system(),
            large: false,
            markers: false,
            calm: false,
            smoothing: Smoothing::Smaa,
            motion_blur: true,
            rumble: true,
            controls: Controls::default(),
            initials: "AAA".into(),
        }
    }
}

/// What was learned in the lessons and combo trials.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Learned {
    /// Finished lessons in a row.
    pub lessons: usize,
    /// Mastered combos of each fighter.
    pub combos: BTreeMap<String, BTreeSet<usize>>,
}

impl Learned {
    /// True if this combo was done once.
    pub fn knows(&self, fighter: &str, combo: usize) -> bool {
        self.combos
            .get(fighter)
            .is_some_and(|all| all.contains(&combo))
    }
}

/// Everything that is stored.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Save {
    version: u32,
    /// Finished runs and highscores.
    #[serde(default)]
    pub progress: Progress,
    /// Lessons and combos.
    #[serde(default)]
    pub learned: Learned,
    /// Options.
    #[serde(default)]
    pub settings: Settings,
}

/// Where the save is kept.
#[derive(Resource, Clone, Debug)]
pub struct Place(PathBuf);

/// Folder for this user's data.
fn folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if let Some(path) = var("DEVILISH_DATA") {
        return Some(path.into());
    }
    if cfg!(windows) {
        return Some(PathBuf::from(var("APPDATA")?).join("Devilish"));
    }
    if cfg!(target_os = "macos") {
        return Some(PathBuf::from(var("HOME")?).join("Library/Application Support/Devilish"));
    }
    let base = var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(var("HOME")?).join(".local/share")))?;
    Some(base.join("devilish"))
}

impl Place {
    /// The usual place, or the current folder if the system does not name one.
    pub fn find() -> Self {
        Self(folder().unwrap_or_default().join("save.json"))
    }

    /// Writes the reason of a crash beside the save: players rarely see the console.
    pub fn report_crashes(&self) {
        let file = self.0.with_file_name("crash.txt");
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let trace = std::backtrace::Backtrace::force_capture();
            let version = env!("CARGO_PKG_VERSION");
            let system = std::env::consts::OS;
            let text = format!("Devilish {version} on {system}\n{info}\n\n{trace}\n");
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = std::fs::write(&file, text);
            usual(info);
        }));
    }

    fn with(&self, ending: &str) -> PathBuf {
        self.0.with_extension(ending)
    }
}

fn read(path: &Path) -> Result<Save, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let save: Save = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if save.version > VERSION {
        return Err("written by a newer version of the game".into());
    }
    Ok(save)
}

impl Save {
    /// Reads the save, or starts a new one. Unreadable files are kept under another name.
    pub fn load(place: &Place) -> Self {
        for path in [place.0.clone(), place.with("backup.json")] {
            if !path.exists() {
                continue;
            }
            match read(&path) {
                Ok(save) => return save,
                Err(problem) => {
                    let kept = (1..)
                        .map(|n| place.with(&format!("damaged-{n}.json")))
                        .find(|path| !path.exists())
                        .unwrap_or_else(|| place.with("damaged.json"));
                    eprintln!(
                        "devilish: cannot use {}: {problem}. It is kept as {}",
                        path.display(),
                        kept.display()
                    );
                    if let Err(error) = std::fs::rename(&path, &kept) {
                        eprintln!("devilish: {error}");
                    }
                }
            }
        }
        Self::default()
    }

    /// Writes the save.
    pub fn store(&self, place: &Place) -> std::io::Result<()> {
        if let Some(folder) = place.0.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let save = Self {
            version: VERSION,
            ..self.clone()
        };
        let new = place.with("new.json");
        std::fs::write(&new, serde_json::to_string_pretty(&save)?)?;
        if place.0.exists() {
            std::fs::copy(&place.0, place.with("backup.json"))?;
        }
        std::fs::rename(new, &place.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_from_before_the_new_options_still_load() {
        let old = r#"{"music":5,"effects":8,"quality":"Ultra","calm":false}"#;
        let settings: Settings = serde_json::from_str(old).expect("loads");
        assert_eq!(settings.music, 5);
        assert_eq!(settings.smoothing, Smoothing::Smaa);
        assert!(settings.motion_blur);
    }

    /// A folder of its own for each test, removed afterwards.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> (Self, Place) {
            let path = std::env::temp_dir().join(format!("devilish-{}-{name}", std::process::id()));
            let place = Place(path.join("inner/save.json"));
            (Self(path), place)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sample() -> Save {
        let mut save = Save::default();
        save.progress.clear("hel");
        save.settings.music = 3;
        save
    }

    #[test]
    fn keeps_progress_between_runs() {
        let (_folder, place) = Folder::new("keeps");
        assert_eq!(Save::load(&place), Save::default());
        sample().store(&place).unwrap();
        let loaded = Save::load(&place);
        assert_eq!(loaded.progress, sample().progress);
        assert_eq!(loaded.settings.music, 3);
    }

    #[test]
    fn damaged_files_are_put_aside_and_the_backup_is_used() {
        let (_folder, place) = Folder::new("damaged");
        sample().store(&place).unwrap();
        sample().store(&place).unwrap();
        std::fs::write(&place.0, "{ half a fi").unwrap();
        assert_eq!(Save::load(&place).progress, sample().progress);
        let kept = std::fs::read_to_string(place.with("damaged-1.json")).unwrap();
        assert_eq!(kept, "{ half a fi");
    }

    #[test]
    fn old_files_without_new_fields_still_load() {
        let (_folder, place) = Folder::new("old");
        sample().store(&place).unwrap();
        let text = r#"{"version":1,"progress":{"arcade_clears":["lord"]}}"#;
        std::fs::write(&place.0, text).unwrap();
        let loaded = Save::load(&place);
        assert!(loaded.progress.arcade_clears.contains("lord"));
        assert_eq!(loaded.settings, Settings::default());
    }

    #[test]
    fn unusable_controls_do_not_cost_the_save() {
        let (_folder, place) = Folder::new("controls");
        let mut save = sample();
        let controls = &mut save.settings.controls;
        controls.bind_key(0, 4, bevy::input::keyboard::KeyCode::KeyF);
        save.store(&place).unwrap();
        assert_eq!(Save::load(&place).settings.controls, save.settings.controls);
        let text = std::fs::read_to_string(&place.0).unwrap();
        // A key that does not exist, and one with two meanings.
        for wrong in ["KeyNever", "KeyW"] {
            std::fs::write(&place.0, text.replace("KeyF", wrong)).unwrap();
            let loaded = Save::load(&place);
            assert_eq!(loaded.progress, sample().progress);
            assert_eq!(loaded.settings.controls, Controls::default());
        }
    }

    #[test]
    fn files_of_newer_versions_are_not_overwritten() {
        let (_folder, place) = Folder::new("newer");
        sample().store(&place).unwrap();
        std::fs::write(&place.0, r#"{"version":99}"#).unwrap();
        Save::load(&place);
        assert!(place.with("damaged-1.json").exists());
    }
}
