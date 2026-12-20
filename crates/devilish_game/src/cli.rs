//! Command line options, mostly for development and automated checks.

use std::path::{Path, PathBuf};

use bevy::prelude::Resource;

/// Shown by `--help`.
pub const HELP: &str = "\
Devilish

Usage: devilish [options]

  --p1 ID, --p2 ID        fighters (default: lucifer, reaper)
  --mash SEED             both fighters press random buttons
  --record FILE           save the match as a replay
  --replay FILE           play a replay
  --judgment              start with the final judgment and perform player one's Damnation
  --show MOVE             player one performs a move once, for example morningstar
  --gore full|reduced|off how Damnations end (default: full)
  --fps                   run as fast as possible and report the frame rate
  --mute                  no sound
  --boxes                 show hit boxes from the start
  --screenshot-at TICK    save a picture this many steps after the start, then quit
  --screenshot FILE       where to save it (default: screenshot.png)
  --help                  show this text";

/// How much of a Damnation is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gore {
    /// Blood and severed heads.
    #[default]
    Full,
    /// Embers instead of blood, bodies stay whole.
    Reduced,
    /// The loser burns to ashes.
    Off,
}

/// Parsed command line.
#[derive(Resource, Clone, Debug)]
pub struct Options {
    /// Fighter IDs.
    pub fighters: [String; 2],
    /// Seed for random inputs.
    pub mash: Option<u64>,
    /// Replay to write.
    pub record: Option<PathBuf>,
    /// Replay to play.
    pub replay: Option<PathBuf>,
    /// Start with the final judgment.
    pub judgment: bool,
    /// Move to perform once.
    pub show: Option<String>,
    /// How Damnations end.
    pub gore: Gore,
    /// Run without a frame limit and report the frame rate.
    pub fps: bool,
    /// No sound.
    pub mute: bool,
    /// Show boxes.
    pub boxes: bool,
    /// Step at which to take a screenshot and quit.
    pub screenshot_at: Option<u32>,
    /// Screenshot target.
    pub screenshot: PathBuf,
}

impl Options {
    /// Parses arguments without the program name. The error is ready to print.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            fighters: ["lucifer".into(), "reaper".into()],
            mash: None,
            record: None,
            replay: None,
            judgment: false,
            show: None,
            gore: Gore::default(),
            fps: false,
            mute: false,
            boxes: false,
            screenshot_at: None,
            screenshot: "screenshot.png".into(),
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            let number = |text: String| {
                text.parse::<u32>()
                    .map_err(|_| format!("{text} is not a valid number"))
            };
            match arg.as_str() {
                "--p1" => options.fighters[0] = value()?,
                "--p2" => options.fighters[1] = value()?,
                "--mash" => options.mash = Some(number(value()?)?.into()),
                "--record" => options.record = Some(value()?.into()),
                "--replay" => options.replay = Some(value()?.into()),
                "--judgment" => options.judgment = true,
                "--show" => options.show = Some(value()?),
                "--gore" => {
                    options.gore = match value()?.as_str() {
                        "full" => Gore::Full,
                        "reduced" => Gore::Reduced,
                        "off" => Gore::Off,
                        other => return Err(format!("unknown gore setting {other}")),
                    }
                }
                "--fps" => options.fps = true,
                "--mute" => options.mute = true,
                "--boxes" => options.boxes = true,
                "--screenshot-at" => options.screenshot_at = Some(number(value()?)?),
                "--screenshot" => options.screenshot = value()?.into(),
                "--help" | "-h" => return Err(HELP.into()),
                _ => return Err(format!("unknown option {arg}\n\n{HELP}")),
            }
        }
        Ok(options)
    }
}

/// Finds the assets: an override, next to the program, or in the source tree.
pub fn asset_root() -> PathBuf {
    if let Some(path) = std::env::var_os("DEVILISH_ASSETS") {
        return path.into();
    }
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("assets")))
        .filter(|path| path.is_dir());
    packaged.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Options, String> {
        Options::parse(text.split_whitespace().map(String::from))
    }

    #[test]
    fn parses_options() {
        let options = parse("--p1 reaper --mash 5 --screenshot-at 300").unwrap();
        assert_eq!(options.fighters, ["reaper", "reaper"]);
        assert_eq!((options.mash, options.screenshot_at), (Some(5), Some(300)));
    }

    #[test]
    fn rejects_nonsense() {
        assert!(parse("--p1").is_err());
        assert!(parse("--mash many").is_err());
        assert!(parse("--fly").is_err());
    }
}
