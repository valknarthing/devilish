//! Sounds and music. Everything is triggered by simulation events or by the frame of a move.
//!
//! Sounds are files in `assets/audio`, made by the scripts in `tools/audio`. Replace a file to
//! replace a sound.
//!
//! In the film mode ([`crate::film`]) nothing is played. Every sound becomes a line of the cues
//! instead, with the number of the picture, and the time of the film tells when a line has ended:
//!
//! ```text
//! FRAME sfx FILE DECIBELS PANNING RATE
//! FRAME music FILE DECIBELS loop|once FADE_IN_MS
//! FRAME music_stop FADE_OUT_MS
//! FRAME music_volume DECIBELS FADE_MS
//! FRAME voice FILE DECIBELS
//! FRAME voice_stop FADE_OUT_MS
//! ```

use std::collections::HashMap;
use std::time::Duration;

use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use devilish_sim::{Action, Event, Phase};

use crate::bridge::{FightEvent, Match, Pause};
use crate::cli::{Gore, Options};
use crate::film::Film;
use crate::flow::{Flow, Screen};
use crate::loading::Ready;
use crate::model::{Looks, Magic, current_scene, current_strike};
use crate::save::{LOUDEST, Save};
use crate::stage::Eye;

/// Channel of the music.
#[derive(Resource)]
struct Music;

/// Channel of the announcer.
#[derive(Resource)]
struct Voice;

/// The announcer: the lines `say_*.ogg`, made by `tools/audio/voice.py`.
#[derive(Resource, Default)]
struct Announcer {
    lines: HashMap<String, Handle<AudioSource>>,
    /// What the current moment calls for.
    moment: Vec<String>,
    /// Lines still to come, the next one last.
    queue: Vec<String>,
    speaking: Option<Sound>,
}

/// A sound that is playing, or in the film mode one that would be.
struct Sound {
    instance: Option<Handle<AudioInstance>>,
    /// Seconds since the program started, and length of the file.
    start: f32,
    length: f32,
    looped: bool,
}

impl Sound {
    fn new(instance: Option<Handle<AudioInstance>>, start: f32, length: f32, looped: bool) -> Self {
        Self {
            instance,
            start,
            length,
            looped,
        }
    }

    /// Whether it has ended, and where it is in seconds.
    fn state<T: Resource>(&self, channel: &AudioChannel<T>, now: f32) -> (bool, Option<f64>) {
        if let Some(instance) = &self.instance {
            let state = channel.state(instance);
            return (state == PlaybackState::Stopped, state.position());
        }
        let mut at = f64::from(now - self.start);
        if self.looped && self.length > 0.0 {
            at %= f64::from(self.length);
        }
        let ended = !self.looped && at >= f64::from(self.length);
        (ended, (!ended).then_some(at))
    }
}

/// Length of a sound file in seconds, 0 while it loads.
fn length(sources: &Assets<AudioSource>, file: &Handle<AudioSource>) -> f32 {
    sources
        .get(file)
        .map_or(0.0, |source| source.sound.duration().as_secs_f32())
}

/// Sounds of menus, waiting to be played.
#[derive(Resource, Default)]
pub struct Jingles(pub Vec<&'static str>);

/// How hard the drums of the title theme hit right now, from 0 to 1.
#[derive(Resource, Default)]
pub struct Beat {
    pub level: f32,
    /// Where the theme is, in seconds.
    position: Option<f64>,
    /// One value for each 1/30 s, made by `tools/audio/music.py`.
    track: Vec<u8>,
}

/// Loudness in decibels.
const EFFECTS: f32 = -7.0;
const VOICE: f32 = -3.0;
/// Music and stingers step back for the announcer.
const RESPECT: f32 = -4.0;
/// Seconds after which a second line follows the first, whose echo still rings.
const BREATH: f64 = 1.8;
/// A swing is heard this many frames before it can connect.
const LEAD: u16 = 6;

/// Corrections in decibels. Short, sharp sounds stay quieter in their files, because
/// `tools/audio/sfx.py` stops limiting them before the attack suffers; they get the rest here.
const TRIM: [(&str, f32); 14] = [
    ("round", 1.5),
    ("victory", 2.5),
    ("fight", 1.5),
    ("damnation", 2.5),
    ("soul", -0.5),
    ("sever", 4.0),
    ("hit_light", 4.5),
    ("hit_heavy", 4.0),
    ("drip", 5.0),
    ("grave", 4.0),
    ("crystal", 3.5),
    ("frost", 3.0),
    ("gale", 3.0),
    ("crash", 1.5),
];
/// The same sound does not start twice within this time: two at once are only louder.
const ECHO: f32 = 0.035;

/// Sounds that may have several versions (`name_0.ogg`, `name_1.ogg`, ...), so that repetition is
/// less obvious. As many are played as there are files.
const VARIANTS: [&str; 5] = ["hit_light", "hit_heavy", "swing", "blade", "block"];
const SINGLES: [&str; 22] = [
    "gale",
    "fire",
    "crystal",
    "frost",
    "grave",
    "bats",
    "parry",
    "crash",
    "step",
    "grab",
    "holy",
    "soul",
    "burst",
    "choke",
    "sever",
    "drip",
    "round",
    "fight",
    "victory",
    "damnation",
    "music_fight",
    "music_judgment",
];

/// Tracks that may be missing: then the general fight or judgment music plays.
const TRACKS: [&str; 11] = [
    "music_title",
    "music_firmament",
    "music_helheim",
    "music_cathedral",
    "music_throne",
    "music_masquerade",
    "music_aerie",
    "music_ossuary",
    "music_ninth",
    "music_victory",
    "music_ending",
];

#[derive(Resource)]
struct Sounds {
    /// Chosen volume of effects in decibels, on top of [`EFFECTS`].
    volume: f32,
    files: HashMap<&'static str, Vec<Handle<AudioSource>>>,
    next: usize,
    /// Seconds since the program started.
    now: f32,
    started: HashMap<String, f32>,
    /// The film mode: sounds are written down, not played.
    film: bool,
    /// Picture of the film.
    frame: u32,
    /// Written down in this update.
    cues: Vec<String>,
}

impl Sounds {
    /// A version of the sound and the name of its file.
    fn pick(&mut self, name: &str) -> Option<(Handle<AudioSource>, String)> {
        let before = self.started.insert(name.into(), self.now);
        if before.is_some_and(|before| self.now - before < ECHO) {
            return None;
        }
        self.next = self.next.wrapping_add(1);
        let versions = self.files.get(name)?;
        let index = self.next % versions.len();
        let file = if VARIANTS.contains(&name) {
            format!("{name}_{index}")
        } else {
            name.to_string()
        };
        Some((versions.get(index)?.clone(), file))
    }

    /// Writes down a line of the cues.
    fn cue(&mut self, line: std::fmt::Arguments) {
        self.cues.push(format!("{} {line}", self.frame));
    }
}

/// Plays sounds, unless the program only takes a picture. Films write them down.
pub fn plugin(app: &mut App) {
    app.add_plugins(AudioPlugin)
        .add_audio_channel::<Music>()
        .add_audio_channel::<Voice>()
        .init_resource::<Jingles>()
        .insert_resource(Beat {
            track: std::fs::read(crate::cli::asset_root().join("audio/music_title.beat"))
                .unwrap_or_default(),
            ..default()
        })
        .add_systems(Startup, load)
        .add_systems(Update, follow_beat.after(music))
        .add_systems(
            Update,
            (
                volume, jingles, effects, rites, movement, announcer, music, hand_over,
            )
                .chain()
                .run_if(|options: Res<Options>| {
                    options.film.is_some() || !options.mute && options.screenshot_at.is_none()
                }),
        );
}

fn load(mut commands: Commands, assets: Res<AssetServer>, options: Res<Options>) {
    let file = |name: String| assets.load(format!("audio/{name}.ogg"));
    let folder = crate::cli::asset_root().join("audio");
    let mut files: HashMap<_, Vec<_>> = VARIANTS
        .iter()
        .map(|&name| {
            let count = (0..)
                .take_while(|i| folder.join(format!("{name}_{i}.ogg")).exists())
                .count()
                .max(1);
            let versions = (0..count).map(|i| file(format!("{name}_{i}")));
            (name, versions.collect())
        })
        .collect();
    files.extend(SINGLES.map(|name| (name, vec![file(name.into())])));
    for name in TRACKS {
        if folder.join(format!("{name}.ogg")).exists() {
            files.insert(name, vec![file(name.into())]);
        }
    }
    let lines = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(".ogg")?;
            name.starts_with("say_")
                .then(|| (name.to_string(), file(name.into())))
        })
        .collect();
    commands.insert_resource(Announcer { lines, ..default() });
    commands.insert_resource(Sounds {
        files,
        next: 0,
        volume: 0.0,
        now: 0.0,
        started: HashMap::new(),
        film: options.film.is_some(),
        frame: 0,
        cues: Vec::new(),
    });
}

/// Plays a sound at a place between left (-1) and right (1).
fn play(audio: &Audio, sounds: &mut Sounds, name: &str, volume: f32, side: f32) {
    play_pitched(audio, sounds, name, volume, side, 1.0);
}

/// Like [`play`], faster (higher) or slower (lower) by `pitch`.
fn play_pitched(
    audio: &Audio,
    sounds: &mut Sounds,
    name: &str,
    volume: f32,
    side: f32,
    pitch: f64,
) {
    let Some((sound, file)) = sounds.pick(name) else {
        return;
    };
    // Small differences in pitch.
    let trim = TRIM.iter().find(|(loud, _)| *loud == name);
    let volume = volume + trim.map_or(0.0, |(_, trim)| *trim);
    let rate = pitch * (0.95 + 0.02 * (sounds.next * 7 % 6) as f64);
    // And in loudness, within a decibel and a half.
    let spread = 0.6 * (sounds.next * 5 % 6) as f32 - 1.5;
    let volume = EFFECTS + sounds.volume + volume + spread;
    if sounds.film {
        let side = side * 0.6;
        sounds.cue(format_args!("sfx {file} {volume:.2} {side:.3} {rate:.3}"));
        return;
    }
    audio
        .play(sound)
        .with_volume(volume)
        .with_panning(side * 0.6)
        .with_playback_rate(rate);
}

/// Decibels for a setting: each step is clearly audible, zero is silence.
fn decibels(setting: u32) -> f32 {
    match setting {
        0 => -100.0,
        _ => -2.6 * LOUDEST.saturating_sub(setting) as f32,
    }
}

fn volume(
    save: Res<Save>,
    time: Res<Time<Real>>,
    film: Option<Res<Film>>,
    mut sounds: ResMut<Sounds>,
) {
    sounds.now = time.elapsed_secs();
    sounds.volume = decibels(save.settings.effects);
    sounds.frame = film.map_or(0, |film| film.frame);
}

/// Gives the cues of this update to the film.
fn hand_over(mut sounds: ResMut<Sounds>, film: Option<ResMut<Film>>) {
    if let Some(mut film) = film {
        film.cues.append(&mut sounds.cues);
    }
}

fn jingles(audio: Res<Audio>, mut sounds: ResMut<Sounds>, mut jingles: ResMut<Jingles>) {
    for name in std::mem::take(&mut jingles.0) {
        play(&audio, &mut sounds, name, -6.0, 0.0);
    }
}

fn effects(
    mut events: MessageReader<FightEvent>,
    audio: Res<Audio>,
    mut sounds: ResMut<Sounds>,
    fight: Res<Match>,
    looks: Res<Looks>,
    camera: Single<&Transform, With<Eye>>,
) {
    let centre = camera.translation.x;
    let side = |x: i32| ((x as f32 / 1000.0 - centre) / 4.0).clamp(-1.0, 1.0);
    let of = |who: usize| side(fight.sim.state.fighters[who].x);
    let mut say = |name: &str, volume: f32, side: f32| {
        play(&audio, &mut sounds, name, volume, side);
    };
    for FightEvent(event) in events.read() {
        match *event {
            Event::RoundStart { .. } => say("round", -3.0 + RESPECT, 0.0),
            Event::Fight => say("fight", -5.0 + RESPECT, 0.0),
            Event::RoundEnd { .. } => say("burst", 2.0, 0.0),
            Event::Hit { at, heavy, .. } if heavy => say("hit_heavy", 3.0, side(at.0)),
            Event::Hit { at, .. } => say("hit_light", 0.0, side(at.0)),
            Event::Blocked { at, .. } | Event::Armored { at, .. } => {
                say("block", -3.0, side(at.0));
            }
            Event::Crash { who } => say("crash", 1.0, of(who)),
            Event::Jump { who } | Event::Land { who } => say("step", 0.0, of(who)),
            Event::ThrowStart { attacker } => say("grab", 0.0, of(attacker)),
            Event::ThrowTech => say("block", -4.0, of(0)),
            Event::Rise { .. } => {
                say("damnation", 0.0, 0.0);
                say("fire", 4.0, 0.0);
            }
            Event::Breaker { who } | Event::Enhanced { who, .. } => say("burst", -1.0, of(who)),
            Event::ProjectileSpawn {
                owner,
                move_index,
                at,
            } => {
                let mv = &fight.sim.defs[owner].moves[move_index];
                let name = match looks.0[owner].spell(mv) {
                    Magic::Star => "holy",
                    Magic::Soul => "soul",
                    Magic::Frost => "frost",
                    Magic::Grave => "grave",
                    Magic::Blood | Magic::Rose => "burst",
                    Magic::Ruby | Magic::Crystal => "crystal",
                    Magic::Gale => "gale",
                    Magic::Hellfire | Magic::Thrown => "fire",
                };
                say(name, -1.0, side(at.0));
            }
            Event::Countered { who, .. } => say("parry", 2.0, of(who)),
            Event::Warp { who, .. } => say("bats", 0.0, of(who)),
            Event::ProjectileClash { at } => say("burst", 0.0, side(at.0)),
            Event::MatchEnd { winner: Some(who) } => {
                let damned = matches!(fight.sim.state.fighters[1 - who].action, Action::Damned(_));
                say(if damned { "damnation" } else { "victory" }, -2.0, 0.0);
            }
            _ => {}
        }
    }
}

/// Sounds of a finisher.
fn rites(
    audio: Res<Audio>,
    mut sounds: ResMut<Sounds>,
    fight: Res<Match>,
    looks: Res<Looks>,
    options: Res<Options>,
    mut before: Local<u16>,
) {
    let Some((_, scene, frame)) = current_scene(&fight.sim, &looks) else {
        *before = 0;
        return;
    };
    let last = std::mem::replace(&mut *before, frame);
    for (at, name, volume) in &scene.sounds {
        if last < *at && frame >= *at {
            let name = match name.as_str() {
                "sever" if options.gore != Gore::Full => "burst",
                "drip" if options.gore != Gore::Full => continue,
                name => name,
            };
            play(&audio, &mut sounds, name, *volume, 0.0);
        }
    }
    // Every scene: wind rises into the slow motion, and the strike lands with a deep blow.
    let strike = scene.strike;
    let rise = strike.saturating_sub(RISE);
    if last < rise && frame >= rise {
        play_pitched(&audio, &mut sounds, "gale", -9.0, 0.0, 1.35);
    }
    if last < strike && frame >= strike {
        play_pitched(&audio, &mut sounds, "hit_heavy", 1.0, 0.0, 0.55);
        play_pitched(&audio, &mut sounds, "crash", -6.0, 0.0, 0.7);
    }
}

/// Frames that the riser starts before the strike; the music holds its breath for as long.
const RISE: u16 = 22;

/// Whether the music falls silent before the strike of a scene.
fn holds_breath(frame: u16, strike: u16) -> bool {
    frame + RISE >= strike && frame < strike + 4
}

/// Swings and steps follow the frames of the running action.
fn movement(
    audio: Res<Audio>,
    mut sounds: ResMut<Sounds>,
    fight: Res<Match>,
    looks: Res<Looks>,
    mut before: Local<[(u16, i32); 2]>,
) {
    for who in 0..2 {
        let fighter = &fight.sim.state.fighters[who];
        let (last_frame, last_step) = before[who];
        // Half a stride.
        let step = fighter.x.div_euclid(720);
        before[who] = (fighter.frame, step);
        let walking = matches!(fighter.action, Action::Walk(_) | Action::Dash(_));
        if walking && step != last_step {
            play(&audio, &mut sounds, "step", -9.0, 0.0);
        }
        let Action::Attack(index) = fighter.action else {
            continue;
        };
        for hit in &fight.sim.defs[who].moves[index].hits {
            let cue = hit.from.saturating_sub(LEAD).max(1);
            if fighter.frame >= cue && (last_frame < cue || last_frame > fighter.frame) {
                let look = &looks.0[who];
                let armed = current_strike(&fight.sim, who, look)
                    .is_some_and(|strike| strike.weapon || (!look.spectral && strike.swings()));
                let name = if armed { "blade" } else { "swing" };
                play(&audio, &mut sounds, name, -6.0, 0.0);
            }
        }
    }
}

/// What the announcer has to say about the current moment. Follows the announcements of the HUD.
fn lines(fight: &Match) -> Vec<String> {
    let state = &fight.sim.state;
    let wins = |who: usize| format!("say_wins_{}", fight.sim.defs[who].id);
    match state.phase {
        Phase::Intro if state.phase_frame < 4 => vec![],
        Phase::Intro => {
            let decisive = state.wins == [fight.sim.rules.rounds_to_win - 1; 2];
            vec![if decisive && state.round > 1 {
                "say_round_last".into()
            } else {
                format!("say_round_{}", state.round)
            }]
        }
        Phase::Fight if state.phase_frame < 42 => vec!["say_fight".into()],
        Phase::Fight if state.fighters[1].action == Action::Rise => vec!["say_rise".into()],
        Phase::Fight => vec![],
        Phase::RoundOver(None) | Phase::MatchOver(None) => vec!["say_draw".into()],
        Phase::RoundOver(Some(who)) => {
            let perfect = !state.fighters[who].hurt;
            let praise = perfect.then(|| "say_untouched".into());
            std::iter::once(wins(who)).chain(praise).collect()
        }
        Phase::Judgment(_) => vec!["say_judgment".into()],
        Phase::MatchOver(Some(who)) => match state.fighters[1 - who].action {
            Action::Damned(index) if index >= fight.sim.defs[who].damnations.len() => {
                vec!["say_stage".into()]
            }
            Action::Damned(_) => vec!["say_damnation".into()],
            _ => vec![wins(who)],
        },
    }
}

/// Speaks the lines of a moment one after the other. A new moment interrupts the old one.
fn announcer(
    channel: Res<AudioChannel<Voice>>,
    mut voice: ResMut<Announcer>,
    mut sounds: ResMut<Sounds>,
    sources: Res<Assets<AudioSource>>,
    fight: Res<Match>,
    flow: Res<Flow>,
    ready: Res<Ready>,
) {
    if !ready.0 || flow.paused() {
        return;
    }
    let moment = if flow.fighting() {
        lines(&fight)
    } else {
        vec![]
    };
    let fade = AudioTween::linear(Duration::from_millis(120));
    if moment != voice.moment {
        // The end of a line may ring on into the silence after it, but not into the menus.
        if !moment.is_empty() || !flow.fighting() {
            if !sounds.film {
                channel.stop().fade_out(fade);
            } else if voice.speaking.is_some() {
                sounds.cue(format_args!("voice_stop 120"));
            }
            voice.speaking = None;
            voice.queue = moment.iter().rev().cloned().collect();
        }
        voice.moment = moment;
    }
    if let Some(sound) = &voice.speaking {
        let (ended, position) = sound.state(&channel, sounds.now);
        let spoken = !voice.queue.is_empty() && position.is_some_and(|at| at >= BREATH);
        if !ended && !spoken {
            return;
        }
        voice.speaking = None;
    }
    while let Some(name) = voice.queue.pop() {
        if let Some(line) = voice.lines.get(&name).cloned() {
            debug!("announcer: {name}");
            let volume = VOICE + sounds.volume;
            let instance = if sounds.film {
                sounds.cue(format_args!("voice {name} {volume:.2}"));
                None
            } else {
                Some(channel.play(line.clone()).with_volume(volume).handle())
            };
            let length = length(&sources, &line);
            voice.speaking = Some(Sound::new(instance, sounds.now, length, false));
            return;
        }
    }
}

/// Without sound the beat goes on by itself.
fn follow_beat(mut beat: ResMut<Beat>, time: Res<Time<Real>>) {
    let position = beat.position.take().unwrap_or(time.elapsed_secs_f64()) * 30.0;
    let count = beat.track.len();
    if count == 0 {
        return;
    }
    let value = |index: usize| f32::from(beat.track[index % count]) / 255.0;
    let index = position as usize;
    let level = value(index).lerp(value(index + 1), position.fract() as f32);
    beat.level = level;
}

/// The theme of the arena during the fight, a procession once the match is decided, a fanfare for a
/// player who won, and a ballad for the endings.
fn music(
    channel: Res<AudioChannel<Music>>,
    mut sounds: ResMut<Sounds>,
    sources: Res<Assets<AudioSource>>,
    fight: Res<Match>,
    ready: Res<Ready>,
    pause: Res<Pause>,
    flow: Res<Flow>,
    save: Res<Save>,
    looks: Res<Looks>,
    mut playing: Local<Option<(String, Sound)>>,
    mut cheered: Local<bool>,
    mut beat: ResMut<Beat>,
    voice: Res<Announcer>,
    mut last: Local<Option<f32>>,
) {
    if !ready.0 {
        return;
    }
    let current = playing.as_ref().map(|(track, _)| track.as_str());
    // The fanfare plays once, then the procession goes on.
    *cheered = flow.triumph()
        && (*cheered
            || playing.as_ref().is_some_and(|(track, sound)| {
                track == "music_victory" && sound.state(&channel, sounds.now).0
            }));
    let own = format!("music_{}", fight.arena);
    let wanted = match fight.sim.state.phase {
        _ if flow.triumph() && !*cheered => "music_victory",
        _ if flow.in_ending() => "music_ending",
        _ if flow.in_menus() => "music_title",
        Phase::Judgment(_) | Phase::MatchOver(_) => "music_judgment",
        _ => own.as_str(),
    };
    let track = if sounds.files.contains_key(wanted) {
        wanted
    } else if wanted != own {
        "music_judgment"
    } else {
        "music_fight"
    };
    let hush = if pause.0 && flow.screen != Screen::Card {
        -12.0
    } else if let Some((_, scene, frame)) = current_scene(&fight.sim, &looks) {
        // Room for the sounds of a finisher, and a moment of silence before its strike.
        if holds_breath(frame, scene.strike) {
            -22.0
        } else {
            -5.0
        }
    } else if voice.speaking.is_some() {
        RESPECT
    } else {
        0.0
    };
    let volume = decibels(save.settings.music) + hush;
    let fade = |time| AudioTween::linear(Duration::from_millis(time));
    if current != Some(track) {
        debug!("music: {track}");
        let file = sounds.files[track][0].clone();
        let looped = track != "music_victory";
        let instance = if sounds.film {
            if current.is_some() {
                sounds.cue(format_args!("music_stop 800"));
            }
            let repeat = if looped { "loop" } else { "once" };
            sounds.cue(format_args!("music {track} {volume:.2} {repeat} 400"));
            *last = Some(volume);
            None
        } else {
            channel.stop().fade_out(fade(800));
            let mut start = channel.play(file.clone());
            // Set again below only when it changes, so it must be right from the start.
            start.with_volume(volume).fade_in(fade(400));
            if looped {
                start.looped();
            }
            Some(start.handle())
        };
        let sound = Sound::new(instance, sounds.now, length(&sources, &file), looped);
        *playing = Some((track.to_string(), sound));
    }
    if let Some((name, sound)) = playing.as_ref()
        && name == "music_title"
    {
        beat.position = sound.state(&channel, sounds.now).1;
    }
    if *last != Some(volume) {
        *last = Some(volume);
        if sounds.film {
            sounds.cue(format_args!("music_volume {volume:.2} 250"));
        } else {
            channel.set_volume(volume).fade_in(fade(250));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_music_holds_its_breath_only_before_the_strike() {
        assert!(!holds_breath(100, 200));
        assert!(holds_breath(200 - RISE, 200));
        assert!(holds_breath(201, 200));
        assert!(!holds_breath(204, 200));
        // A strike at the very start does not underflow.
        assert!(holds_breath(0, 5));
    }

    #[test]
    fn every_sound_exists() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio");
        let variants = VARIANTS.iter().map(|name| format!("{name}_0"));
        for name in variants.chain(SINGLES.map(String::from)) {
            assert!(folder.join(format!("{name}.ogg")).exists(), "{name}");
        }
    }

    #[test]
    fn the_announcer_knows_every_fighter_and_round() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let fighters = std::fs::read_dir(assets.join("fighters")).unwrap();
        let wins = fighters.map(|entry| {
            let path = entry.unwrap().path();
            format!("wins_{}", path.file_stem().unwrap().to_string_lossy())
        });
        let rounds = (1..=5).map(|round| format!("round_{round}"));
        let others = [
            "round_last",
            "fight",
            "draw",
            "untouched",
            "judgment",
            "damnation",
            "stage",
            "rise",
        ];
        for name in wins.chain(rounds).chain(others.map(String::from)) {
            let file = format!("audio/say_{name}.ogg");
            assert!(assets.join(&file).exists(), "{file}");
        }
    }
}
