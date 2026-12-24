//! Command line options, mostly for development and automated checks.

use std::path::{Path, PathBuf};

use crate::arena::ARENAS;
use crate::flow::Mode;

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

/// Shown by `--help`.
pub const HELP: &str = "\
Devilish

Usage: devilish [options]

  --p1 ID, --p2 ID        fighters (default: lucifer, reaper)
  --mode MODE             start with arcade, computer, survival, training or demo
  --arena ID              firmament, helheim, cathedral, throne, masquerade, aerie, ossuary
                          or ninth, for matches without menus
  --swap                  with --finisher: the winner stands on the right
  --size WxH              size of the window, for example 1920x1080
  --empty                 show the arena alone, for pictures of it
  --autoplay              the computer plays for player one
  --watch                 the computer plays for both, in a match without menus
  --script STEPS          press menu buttons, for example \"ok,down,ok,wait:2,shot:a.png\"
  --mash SEED             both fighters press random buttons
  --record FILE           save the match as a replay
  --replay FILE           play a replay
  --judgment              start with the final judgment and perform player one's Damnation
  --show MOVE             player one performs a move once, for example morningstar
  --face MOOD             both fighters keep a mood, the camera before player one's face:
                          anger, pain, fear, glee, slack, calm, or for example anger=0.5,fear=1
  --combo N               player one performs combo trial N (1 is the easiest)
  --finisher ID           the same with a certain Damnation or the `stage` kill
  --gore full|reduced|off how Damnations end (default: full)
  --fps                   run as fast as possible and report the frame rate
  --mute                  no sound
  --boxes                 show hit boxes from the start
  --probe FILE            with --arena: save the surroundings for reflections, then quit
  --screenshot-at TICK    save a picture this many steps after the start, then quit
  --screenshot FILE       where to save it (default: screenshot.png)
  --film DIR              advance time by 1/60 s per picture and save every picture in DIR,
                          with the sounds in DIR/cues.txt; the game stays silent
  --film-from N           with --film: the first picture to save (default: 1)
  --film-to N             with --film: the last picture to save, then quit
  --slow K                with --film: K pictures per step, for slow motion
  --clean                 no displays during the fight
  --orbit SECONDS         with --empty: the camera swings through the arena in this time
  --version               show the version
  --help                  show this text";

/// Shown by `--version`.
pub const VERSION: &str = concat!("Devilish ", env!("CARGO_PKG_VERSION"));

/// How much of a Damnation is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Mode to start with.
    pub mode: Option<Mode>,
    /// Arena of a match without menus.
    pub arena: Option<String>,
    /// Size of the window.
    pub size: (u32, u32),
    /// The finisher is shown from the other side.
    pub swap: bool,
    /// Shows the arena without fighters and displays, for pictures of it.
    pub empty: bool,
    /// The computer plays for player one.
    pub autoplay: bool,
    /// The computer plays for both.
    pub watch: bool,
    /// Steps of an automated check.
    pub script: Option<String>,
    /// The options describe a match, so there are no menus.
    pub direct: bool,
    /// Seed for random inputs.
    pub mash: Option<u64>,
    /// Replay to write.
    pub record: Option<PathBuf>,
    /// Replay to play.
    pub replay: Option<PathBuf>,
    /// Start with the final judgment.
    pub judgment: bool,
    /// ID of the Damnation to perform, or `stage`. Empty: the first one.
    pub finisher: String,
    /// Move to perform once.
    pub show: Option<String>,
    /// A mood both fighters keep, with the camera before player one's face, see `face.rs`.
    pub face: Option<String>,
    /// Combo trial to perform, counted from 1.
    pub combo: Option<u32>,
    /// How Damnations end. The saved setting counts unless `gore_given`.
    pub gore: Gore,
    /// The command line decides about gore.
    pub gore_given: bool,
    /// Run without a frame limit and report the frame rate.
    pub fps: bool,
    /// No sound.
    pub mute: bool,
    /// Show boxes.
    pub boxes: bool,
    /// Picture of the arena in all directions to write.
    pub probe: Option<PathBuf>,
    /// Step at which to take a screenshot and quit.
    pub screenshot_at: Option<u32>,
    /// Screenshot target.
    pub screenshot: PathBuf,
    /// Folder for the pictures of the film mode.
    pub film: Option<PathBuf>,
    /// First and last picture of the film to save.
    pub film_range: (u32, Option<u32>),
    /// Pictures per step of the simulation, at least 1.
    pub slow: u32,
    /// No displays during the fight.
    pub clean: bool,
    /// Seconds for one swing of the camera through the empty arena.
    pub orbit: Option<f32>,
}

impl Options {
    /// Parses arguments without the program name. The error is ready to print.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            fighters: ["lucifer".into(), "reaper".into()],
            mode: None,
            arena: None,
            size: (1600, 900),
            swap: false,
            empty: false,
            autoplay: false,
            watch: false,
            script: None,
            face: None,
            direct: false,
            mash: None,
            record: None,
            replay: None,
            judgment: false,
            finisher: String::new(),
            show: None,
            combo: None,
            gore: Gore::default(),
            gore_given: false,
            fps: false,
            mute: false,
            boxes: false,
            probe: None,
            screenshot_at: None,
            screenshot: "screenshot.png".into(),
            film: None,
            film_range: (1, None),
            slow: 1,
            clean: false,
            orbit: None,
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            let number = |text: String| {
                text.parse::<u32>()
                    .map_err(|_| format!("{text} is not a valid number"))
            };
            options.direct |= matches!(
                arg.as_str(),
                "--p1"
                    | "--p2"
                    | "--mash"
                    | "--replay"
                    | "--judgment"
                    | "--finisher"
                    | "--combo"
                    | "--watch"
                    | "--arena"
                    | "--empty"
                    | "--probe"
                    | "--show"
                    | "--face"
                    | "--fps"
            );
            match arg.as_str() {
                "--mode" => {
                    options.mode = Some(match value()?.as_str() {
                        "arcade" => Mode::Arcade,
                        "computer" => Mode::Computer,
                        "survival" => Mode::Survival,
                        "training" => Mode::Training,
                        "demo" => Mode::Demo,
                        other => return Err(format!("unknown mode {other}")),
                    });
                }
                "--arena" => {
                    let id = value()?;
                    if !ARENAS.iter().any(|(known, ..)| *known == id) {
                        return Err(format!("unknown arena {id}"));
                    }
                    options.arena = Some(id);
                }
                "--swap" => options.swap = true,
                "--size" => {
                    let text = value()?;
                    let sides = text.split_once('x');
                    let sides = sides.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
                    options.size = sides.ok_or("--size needs a size such as 1920x1080")?;
                }
                "--empty" => options.empty = true,
                "--autoplay" => options.autoplay = true,
                "--watch" => options.watch = true,
                "--script" => options.script = Some(value()?),
                "--p1" => options.fighters[0] = value()?,
                "--p2" => options.fighters[1] = value()?,
                "--mash" => options.mash = Some(number(value()?)?.into()),
                "--record" => options.record = Some(value()?.into()),
                "--replay" => options.replay = Some(value()?.into()),
                "--judgment" => options.judgment = true,
                "--finisher" => {
                    options.judgment = true;
                    options.finisher = value()?;
                }
                "--show" => options.show = Some(value()?),
                "--face" => {
                    let mood = value()?;
                    if crate::face::parse_mood(&mood).is_none() {
                        return Err(format!("unknown mood {mood}"));
                    }
                    options.face = Some(mood);
                }
                "--combo" => options.combo = Some(number(value()?)?.max(1)),
                "--gore" => {
                    options.gore_given = true;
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
                "--probe" => {
                    options.empty = true;
                    options.probe = Some(value()?.into());
                }
                "--screenshot-at" => options.screenshot_at = Some(number(value()?)?),
                "--screenshot" => options.screenshot = value()?.into(),
                "--film" => options.film = Some(value()?.into()),
                "--film-from" => options.film_range.0 = number(value()?)?.max(1),
                "--film-to" => options.film_range.1 = Some(number(value()?)?),
                "--slow" => options.slow = number(value()?)?.max(1),
                "--clean" => options.clean = true,
                "--orbit" => {
                    let text = value()?;
                    let seconds = text.parse::<f32>().ok().filter(|s| *s > 0.0);
                    options.orbit = Some(seconds.ok_or(format!("{text} is not a valid time"))?);
                }
                "--help" | "-h" => return Err(HELP.into()),
                "--version" | "-V" => return Err(VERSION.into()),
                _ => return Err(format!("unknown option {arg}\n\n{HELP}")),
            }
        }
        options.direct &= options.mode.is_none();
        Ok(options)
    }
}

/// Finds the assets: an override, next to the program, in the `Resources` of a macOS app
/// (`Devilish.app/Contents/MacOS/devilish` beside `Contents/Resources/assets`), or in the
/// source tree.
pub fn asset_root() -> PathBuf {
    if let Some(path) = std::env::var_os("DEVILISH_ASSETS") {
        return path.into();
    }
    let packaged = std::env::current_exe().ok().and_then(|exe| {
        let folder = exe.parent()?;
        [folder.join("assets"), folder.join("../Resources/assets")]
            .into_iter()
            .find(|path| path.is_dir())
    });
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
        assert!(parse("--orbit -2").is_err());
    }

    #[test]
    fn parses_the_film_mode() {
        let options =
            parse("--film out --film-from 0 --film-to 90 --slow 4 --clean --orbit 12").unwrap();
        assert_eq!(options.film.as_deref(), Some(Path::new("out")));
        assert_eq!((options.film_range, options.slow), ((1, Some(90)), 4));
        assert!(options.clean && options.orbit == Some(12.0));
        assert!(!options.direct, "a film alone needs no match");
    }
}
