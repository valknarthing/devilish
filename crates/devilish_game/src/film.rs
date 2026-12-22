//! Film mode (`--film DIR`): time advances by exactly 1/60 s per picture, however long a picture
//! takes, and every picture is saved as `DIR/00001.png`, `DIR/00002.png`, ... The game stays silent
//! and writes what it would play to `DIR/cues.txt`, see [`crate::audio`]; `tools/media/mix.py`
//! makes the sound track from it.
//!
//! The clock stands still until the match has loaded, so the same command gives the same film.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::tasks::IoTaskPool;
use bevy::time::TimeUpdateStrategy;

use crate::cli::Options;
use crate::loading::Ready;
use crate::quit::Leave;
use devilish_sim::FPS;

/// Pictures that may wait to be written. Meanwhile the clock waits.
const IN_FLIGHT: u32 = 6;

/// State of the film mode.
#[derive(Resource)]
pub struct Film {
    folder: PathBuf,
    first: u32,
    last: Option<u32>,
    /// Time per picture.
    step: Duration,
    /// Number of the current picture, counted from 1 once the clock runs.
    pub frame: u32,
    /// The clock runs in this update.
    advancing: bool,
    writing: Arc<AtomicU32>,
    /// Sounds the game would have played, one per line, see [`crate::audio`].
    pub cues: Vec<String>,
    finished: bool,
}

impl Film {
    fn new(options: &Options, folder: PathBuf) -> Self {
        let step = Time::<Fixed>::from_hz(f64::from(FPS)).timestep() / options.slow.max(1);
        Self {
            folder,
            first: options.film_range.0,
            last: options.film_range.1,
            step,
            frame: 0,
            advancing: false,
            writing: Arc::default(),
            cues: Vec::new(),
            finished: false,
        }
    }

    /// Whether the picture of this update is saved.
    fn keeps(&self) -> bool {
        self.advancing
            && self.frame >= self.first
            && self.last.is_none_or(|last| self.frame <= last)
    }

    /// The last picture is taken.
    fn over(&self) -> bool {
        self.last.is_some_and(|last| self.frame >= last)
    }

    /// Decides whether the clock runs in the next update, and returns its step.
    fn decide(&mut self, ready: bool) -> Duration {
        let room = self.writing.load(Ordering::SeqCst) < IN_FLIGHT;
        self.advancing = ready && room && !self.over();
        if self.advancing {
            self.step
        } else {
            Duration::ZERO
        }
    }

    fn write_cues(&self) {
        let mut text = format!(
            "# devilish film cues: first picture {}, {} pictures per second\n",
            self.first, FPS
        );
        for line in &self.cues {
            text.push_str(line);
            text.push('\n');
        }
        if let Err(error) = std::fs::write(self.folder.join("cues.txt"), text) {
            error!("cannot write the cues: {error}");
        }
    }
}

/// Active only with `--film`.
pub fn plugin(app: &mut App) {
    let Some(options) = app.world().get_resource::<Options>() else {
        return;
    };
    let Some(folder) = options.film.clone() else {
        return;
    };
    if let Err(error) = std::fs::create_dir_all(&folder) {
        error!("cannot create {}: {error}", folder.display());
    }
    let film = Film::new(options, folder);
    app.insert_resource(film)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(First, count.after(bevy::time::TimeSystems))
        .add_systems(Update, report_size)
        .add_systems(Last, (capture, finish).chain());
}

fn count(mut film: ResMut<Film>) {
    if film.advancing {
        film.frame += 1;
    }
}

/// Reports the size of the pictures once. Screens that scale windows enlarge them: then the size
/// has to be given smaller, as `tools/media/shoot.py` does.
fn report_size(film: Res<Film>, window: Single<&Window>, mut told: Local<bool>) {
    if film.frame == film.first && !*told {
        *told = true;
        let (width, height) = (window.physical_width(), window.physical_height());
        info!("film: pictures of {width}x{height} pixels");
    }
}

/// Saves the picture of this update and decides whether the clock runs in the next one.
fn capture(
    mut commands: Commands,
    mut film: ResMut<Film>,
    ready: Res<Ready>,
    mut strategy: ResMut<TimeUpdateStrategy>,
) {
    if film.keeps() {
        let path = film
            .folder
            .join(format!("{:05}.png", film.frame - film.first + 1));
        let writing = film.writing.clone();
        writing.fetch_add(1, Ordering::SeqCst);
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let image = captured.image.clone();
                let (path, writing) = (path.clone(), writing.clone());
                IoTaskPool::get()
                    .spawn(async move {
                        if let Err(error) = save(&image, &path) {
                            error!("cannot save {}: {error}", path.display());
                        }
                        writing.fetch_sub(1, Ordering::SeqCst);
                    })
                    .detach();
            },
        );
    }
    *strategy = TimeUpdateStrategy::ManualDuration(film.decide(ready.0));
}

/// Quits after the last picture is written, and writes the cues whenever the program ends.
fn finish(
    mut film: ResMut<Film>,
    mut leave: MessageWriter<Leave>,
    mut exits: MessageReader<AppExit>,
) {
    if film.over() && !film.finished && film.writing.load(Ordering::SeqCst) == 0 {
        film.finished = true;
        film.write_cues();
        info!(
            "film: {} pictures in {}",
            film.frame + 1 - film.first,
            film.folder.display()
        );
        leave.write(Leave);
    }
    if exits.read().next().is_some() && !film.finished {
        film.write_cues();
    }
}

/// Writes a picture as PNG, quickly rather than small: the pictures are encoded again afterwards.
fn save(image: &Image, path: &Path) -> Result<(), String> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};

    let picture = image
        .clone()
        .try_into_dynamic()
        .map_err(|error| error.to_string())?
        .to_rgb8();
    let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
    PngEncoder::new_with_quality(
        std::io::BufWriter::new(file),
        CompressionType::Fast,
        FilterType::Sub,
    )
    .write_image(
        &picture,
        picture.width(),
        picture.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `capture` without a window to take pictures of.
    fn decide(mut film: ResMut<Film>, mut strategy: ResMut<TimeUpdateStrategy>) {
        *strategy = TimeUpdateStrategy::ManualDuration(film.decide(true));
    }

    #[test]
    fn the_clock_advances_one_step_per_picture() {
        let options = Options::parse(
            ["--film", "x", "--film-to", "3"]
                .map(String::from)
                .into_iter(),
        )
        .unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Film::new(&options, std::env::temp_dir()))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .add_message::<Leave>()
            .add_systems(First, count.after(bevy::time::TimeSystems))
            .add_systems(Last, decide);
        let mut seen = vec![];
        for _ in 0..8 {
            app.update();
            let film = app.world().resource::<Film>();
            let time = app.world().resource::<Time>();
            seen.push((film.frame, time.elapsed()));
        }
        let step = Time::<Fixed>::from_hz(60.0).timestep();
        // The first update only starts the clock; it stops after the last picture.
        let expected: Vec<_> = [0, 1, 2, 3, 3, 3, 3, 3]
            .into_iter()
            .map(|frame| (frame, step * frame))
            .collect();
        assert_eq!(seen, expected);
    }
}
