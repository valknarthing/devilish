//! Camera work.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::DirectionalLightShadowMap;
use bevy::post_process::bloom::Bloom;
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use devilish_sim::{Event, Phase};
use std::time::{Duration, Instant};

use crate::arena::Flare;
use crate::bridge::{FightEvent, Match};
use crate::cli::Options;
use crate::flow::Flow;
use crate::model::{Body, Looks, Shot, current_scene, shown_scene};
use crate::save::{Quality, Save, Settings};

/// Colours of the visual identity.
pub mod palette {
    use bevy::prelude::Color;

    /// Black iron.
    pub const IRON: Color = Color::srgb(0.043, 0.039, 0.047);
    /// Ember.
    pub const EMBER: Color = Color::srgb(1.0, 0.29, 0.11);
    /// Tarnished gold.
    pub const GOLD: Color = Color::srgb(0.69, 0.541, 0.243);
    /// Bone.
    pub const BONE: Color = Color::srgb(0.851, 0.804, 0.706);
}

/// Space kept free between a fighter and the edge of the screen, in metres.
const MARGIN: f32 = 1.6;

/// Camera shake, in metres.
#[derive(Resource, Default)]
pub struct Shake(f32);

/// The camera of the player; the mirror has one of its own.
#[derive(Component)]
pub struct Eye;

/// Moves the camera.
pub fn plugin(app: &mut App) {
    app.add_plugins(UiMaterialPlugin::<Enlarged>::default())
        .init_resource::<Shake>()
        .insert_resource(ClearColor(palette::IRON))
        .add_systems(PreStartup, spawn_camera)
        .init_resource::<Aim>()
        .add_systems(PreUpdate, limit_resolution)
        .add_systems(Last, limit_frames)
        .add_systems(Update, (apply_quality, react, slow_down, follow).chain());
}

/// Shows the scene if it is drawn smaller than the window.
#[derive(Component)]
struct Screen;

/// The scene, enlarged along its edges instead of in steps, see `enlarge.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Enlarged {
    #[texture(0)]
    scene: Handle<Image>,
}

impl UiMaterial for Enlarged {
    fn fragment_shader() -> ShaderRef {
        "shaders/enlarge.wesl".into()
    }
}

/// Largest height of the scene in pixels. Text and displays always use every pixel.
fn lines(settings: &Settings) -> u32 {
    match (settings.lines, settings.quality) {
        (0, Quality::Low) => 900,
        (0, Quality::Medium) => 1080,
        (0, Quality::High) => 1160,
        (0, Quality::Ultra) => u32::MAX,
        (lines, _) => lines.max(360),
    }
}

/// Waits before the next picture if there would be too many a second. The rules are not affected:
/// they have a clock of their own.
fn limit_frames(save: Res<Save>, options: Res<Options>, mut due: Local<Option<Instant>>) {
    let most = save.settings.frames;
    if most == 0 || options.fps || options.film.is_some() {
        *due = None;
        return;
    }
    let now = Instant::now();
    let next = due.map_or(now, |due| {
        due + Duration::from_secs_f64(1.0 / f64::from(most))
    });
    if next > now {
        std::thread::sleep(next - now);
        *due = Some(next);
    } else {
        // Too late already. Hurrying afterwards would only stutter.
        *due = Some(now);
    }
}

/// Size of the scene for a window, or `None` if it fits as it is.
fn reduced(window: UVec2, height: u32) -> Option<UVec2> {
    (window.y > height).then(|| {
        let width = u64::from(window.x) * u64::from(height) / u64::from(window.y);
        UVec2::new((width as u32).max(1), height)
    })
}

/// On large screens the scene is drawn with fewer pixels and enlarged.
fn limit_resolution(
    mut commands: Commands,
    save: Res<Save>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut RenderTarget, &mut Projection), With<Eye>>,
    mut images: ResMut<Assets<Image>>,
    mut enlarged: ResMut<Assets<Enlarged>>,
    old: Query<Entity, With<Screen>>,
    mut last: Local<Option<UVec2>>,
) {
    let size = window.physical_size();
    if size.min_element() == 0 {
        return;
    }
    let size = reduced(size, lines(&save.settings));
    if *last == size {
        return;
    }
    *last = size;
    let (mut target, mut lens) = camera.into_inner();
    // The engine measures the new target only if something else has changed too.
    lens.set_changed();
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(size) = size else {
        *target = RenderTarget::default();
        return;
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    let image = images.add(Image::new_target_texture(size.x, size.y, format, None));
    *target = RenderTarget::Image(image.clone().into());
    commands.spawn((
        Screen,
        Camera2d,
        Msaa::Off,
        // Outlines of hit boxes belong into the scene only.
        RenderLayers::layer(1),
    ));
    commands.spawn((
        Screen,
        MaterialNode(enlarged.add(Enlarged { scene: image })),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(-1000),
    ));
}

/// Finer shadows cost time. Edges are smoothed in [`crate::optics`].
pub fn apply_quality(
    mut commands: Commands,
    save: Res<Save>,
    mut last: Local<Option<Quality>>,
    mut lights: Query<(&Flare, &mut DirectionalLight)>,
) {
    let quality = save.settings.quality;
    if last.replace(quality) == Some(quality) {
        return;
    }
    let shadows = match quality {
        Quality::Low => 1024,
        Quality::Medium | Quality::High => 2048,
        Quality::Ultra => 4096,
    };
    commands.insert_resource(DirectionalLightShadowMap { size: shadows });
    for (flare, mut light) in &mut lights {
        light.shadow_maps_enabled = flare.main && quality != Quality::Low;
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Eye,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 34f32.to_radians(),
            ..default()
        }),
        Transform::from_xyz(0.0, 1.4, 8.0),
        // Ambient occlusion does not work with multisampling.
        Msaa::Off,
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        Vignette {
            intensity: 0.55,
            ..default()
        },
    ));
}

/// The decisive blow is shown in slow motion.
fn slow_down(
    fight: Res<Match>,
    looks: Res<Looks>,
    options: Res<Options>,
    mut time: ResMut<Time<Virtual>>,
) {
    let state = &fight.sim.state;
    let severed = current_scene(&fight.sim, &looks)
        .is_some_and(|(_, scene, frame)| (scene.strike..scene.strike + 26).contains(&frame));
    let decided = matches!(state.phase, Phase::RoundOver(_) | Phase::Judgment(_))
        && state.phase_frame < 30
        && !options.judgment;
    let speed = if severed {
        0.35
    } else if decided {
        0.5
    } else {
        1.0
    };
    if time.relative_speed() != speed {
        time.set_relative_speed(speed);
    }
}

/// Impacts shake the camera and make the victim flash.
fn react(
    mut events: MessageReader<FightEvent>,
    mut bodies: Query<&mut Body>,
    mut shake: ResMut<Shake>,
    save: Res<Save>,
) {
    if save.settings.calm {
        events.clear();
        return;
    }
    for FightEvent(event) in events.read() {
        match *event {
            Event::Hit {
                attacker, heavy, ..
            } => {
                shake.0 = shake.0.max(if heavy { 0.09 } else { 0.03 });
                for mut body in &mut bodies {
                    if body.who != attacker {
                        body.flash = 1.0;
                    }
                }
            }
            Event::DamnationBeat { .. } => shake.0 = shake.0.max(0.07),
            Event::Crash { .. } => shake.0 = shake.0.max(0.05),
            Event::Rise { .. } => shake.0 = shake.0.max(0.22),
            _ => {}
        }
    }
}

/// Distance to what the camera of a film scene looks at.
#[derive(Resource, Default)]
pub struct Aim(pub Option<f32>);

/// Keeps both fighters in view.
pub fn follow(
    mut aim: ResMut<Aim>,
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    looks: Res<Looks>,
    flow: Res<Flow>,
    options: Res<Options>,
    mut shake: ResMut<Shake>,
    camera: Single<(&mut Transform, &Projection), With<Eye>>,
    mut smooth: Local<Option<Vec3>>,
) {
    let (mut transform, projection) = camera.into_inner();
    aim.0 = None;
    let Projection::Perspective(lens) = projection else {
        return;
    };
    let t = time.elapsed_secs() * 60.0;
    let wobble = Vec3::new((t * 1.3).sin(), (t * 1.7).cos(), 0.0) * shake.0;
    shake.0 = (shake.0 - time.delta_secs() * 0.4).max(0.0);
    let blend = fixed.overstep_fraction();
    if let Some((winner, scene, frame)) = shown_scene(&fight, &looks, blend) {
        let facing = fight.sim.state.fighters[winner].facing as f32;
        let origin = fight.position(winner, blend);
        let (eye, focus) = shot_at(&scene.shots, frame);
        let fixed = frame >= f32::from(scene.grounds);
        let place = |(x, y, z): (f32, f32, f32)| {
            if fixed {
                Vec3::new(x, y, z)
            } else {
                origin + Vec3::new(x * facing, y, z)
            }
        };
        // Narrow windows need more distance.
        let back = (1.5 / lens.aspect_ratio).max(1.0);
        let (eye, focus) = (place(eye), place(focus));
        *transform = Transform::from_translation(focus + (eye - focus) * back + wobble)
            .looking_at(focus, Vec3::Y);
        aim.0 = Some(transform.translation.distance(focus));
        *smooth = None;
        return;
    }
    if let Some(seconds) = options.orbit.filter(|_| options.empty) {
        *transform = orbit(time.elapsed_secs() / seconds);
        *smooth = None;
        return;
    }
    if flow.in_menus() {
        // A slow walk around both fighters.
        let t = time.elapsed_secs() * 0.12;
        let eye = Vec3::new(t.sin() * 2.6, 1.15 + 0.35 * (t * 0.7).sin(), 6.4);
        *transform = Transform::from_translation(eye).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y);
        *smooth = None;
        return;
    }
    let (a, b) = (fight.position(0, blend), fight.position(1, blend));
    let centre = (a + b) / 2.0;
    let distance = (a.x - b.x).abs();
    // Far enough that both fighters fit, whatever the shape of the window.
    let half_width = (distance / 2.0 + MARGIN).max(2.8);
    let z = (half_width / ((lens.fov / 2.0).tan() * lens.aspect_ratio)).max(5.6);
    let target = Vec3::new(centre.x, 1.25 + centre.y * 0.45, z);
    let position = smooth.get_or_insert(target);
    position.smooth_nudge(&target, 9.0, time.delta_secs());
    *transform = Transform::from_translation(*position + wobble);
}

type Point = (f32, f32, f32);

/// The camera of `--orbit`: from the left to the right through the arena, rising a little, in one
/// smooth swing from 0 to 1 and back again.
fn orbit(part: f32) -> Transform {
    let swing = 0.5 - 0.5 * (part * std::f32::consts::PI).cos();
    let angle = (swing - 0.5) * 1.1;
    let radius = 7.5 - 1.2 * (swing * std::f32::consts::PI).sin();
    let eye = Vec3::new(
        angle.sin() * radius,
        1.3 + 0.9 * swing,
        angle.cos() * radius,
    );
    Transform::from_translation(eye).looking_at(Vec3::new(0.0, 1.6, 0.0), Vec3::Y)
}

/// Eye and focus at `frame` of a scene.
fn shot_at(shots: &[Shot], frame: f32) -> (Point, Point) {
    let next = shots.partition_point(|shot| f32::from(shot.0) <= frame);
    let Some(Shot(start, from, to, focus)) = shots.get(next.saturating_sub(1)) else {
        return ((0.0, 1.4, 6.0), (0.0, 1.2, 0.0));
    };
    let start = f32::from(*start);
    let end = shots.get(next).map_or(start + 90.0, |shot| shot.0.into());
    let part = ((frame - start) / (end - start)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * part;
    let eye = (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2));
    (eye, *focus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_windows_are_drawn_smaller() {
        let mut settings = Settings::default();
        let mut size = |x, y, quality| {
            settings.quality = quality;
            reduced(UVec2::new(x, y), lines(&settings))
        };
        assert_eq!(
            size(3840, 2160, Quality::High),
            Some(UVec2::new(2062, 1160))
        );
        assert_eq!(size(2560, 1080, Quality::High), None);
        assert_eq!(size(1920, 1080, Quality::Low), Some(UVec2::new(1600, 900)));
        assert_eq!(size(7680, 4320, Quality::Ultra), None);
        // The player's own choice counts more than the quality.
        settings.lines = 1440;
        assert_eq!(lines(&settings), 1440);
        settings.quality = Quality::Low;
        assert_eq!(lines(&settings), 1440);
    }

    #[test]
    fn pictures_are_limited() {
        let mut save = Save::default();
        save.settings.frames = 120;
        let mut app = App::new();
        app.insert_resource(save)
            .insert_resource(Options::parse(std::iter::empty()).unwrap())
            .add_systems(Last, limit_frames);
        app.update();
        let start = Instant::now();
        for _ in 0..12 {
            app.update();
        }
        // Never faster. How much slower depends on what else the computer does.
        assert!(start.elapsed() >= Duration::from_millis(99));
        app.world_mut().resource_mut::<Save>().settings.frames = 0;
        app.update();
        let start = Instant::now();
        app.update();
        assert!(start.elapsed() < Duration::from_millis(99));
    }
}
