//! Arenas: scenery, sky, light and weather, described by `assets/arenas/<id>.ron`.

use std::path::Path;

use bevy::light::{CascadeShadowConfigBuilder, EnvironmentMapLight, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use crate::bridge::{AssetFolder, Match};
use crate::fx::{self, Layer, Particle, Particles};
use crate::model::{Looks, Scene, prop_at, shown_scene};
use crate::optics::Optics;
use crate::save::{Quality, Save};
use crate::stage::Eye;

type Rgb = (f32, f32, f32);

/// All arenas: ID, name and the fighter who lives there.
pub const ARENAS: [(&str, &str, &str); 8] = [
    ("firmament", "Shattered Firmament", "lucifer"),
    ("helheim", "Gates of Helheim", "hel"),
    ("cathedral", "Blood Cathedral", "lord"),
    ("throne", "Crimson Throne", "queen"),
    ("masquerade", "Rotting Masquerade", "marquis"),
    ("aerie", "Storm Aerie", "harpy"),
    ("ossuary", "Ossuary of Hours", "reaper"),
    ("ninth", "Ninth Circle", "devil"),
];

/// The arena of a fighter.
pub fn home(fighter: &str) -> &'static str {
    let found = ARENAS.iter().find(|(.., owner)| *owner == fighter);
    found.unwrap_or(&ARENAS[0]).0
}

/// What shines in the sky.
#[derive(Clone, Copy, Debug, Deserialize)]
enum Shine {
    /// A ragged vertical tear.
    Tear,
    /// Moon or sun.
    Disc,
    /// Curtains of light.
    Aurora,
}

/// Colours are linear.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkyDef {
    night: Rgb,
    cloud: Rgb,
    /// Share of stars.
    stars: f32,
    /// Density at which clouds close: small numbers mean a covered sky.
    cover: f32,
    /// Colour and height.
    horizon: (Rgb, f32),
    shine: Shine,
    /// Place of the light: right and up.
    at: (f32, f32),
    size: f32,
    /// Colour and strength.
    glow: (Rgb, f32),
    speed: f32,
}

/// A light without a place: colour, illuminance and where it comes from.
#[derive(Clone, Debug, Deserialize)]
struct Beam(Rgb, f32, Rgb);

/// Something in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Weather {
    Ember,
    Ash,
    Snow,
    Rain,
    Dust,
    Wisp,
    Petal,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaDef {
    /// Colour and density.
    fog: (Rgb, f32),
    /// Brightness of the surroundings and their colour above, around and below.
    ambient: (f32, Rgb, Rgb, Rgb),
    sky: SkyDef,
    /// The first one casts shadows.
    beams: Vec<Beam>,
    /// Fire in the bowls: flames, light and its strength.
    fire: ([f32; 4], Rgb, f32),
    /// What is in the air, and how many per second.
    pub air: Vec<(Weather, f32)>,
    /// Lightning.
    #[serde(default)]
    storm: bool,
    /// Reflections, shafts of light and lens.
    #[serde(default)]
    pub optics: Option<Optics>,
    /// Choreography of the stage kill.
    kill: Scene,
}

/// The stage kill of an arena.
pub fn stage_kill(assets: &Path, id: &str) -> Result<Scene, String> {
    ArenaDef::load(assets, id).map(|def| def.kill)
}

impl ArenaDef {
    fn load(assets: &Path, id: &str) -> Result<Self, String> {
        let path = assets.join(format!("arenas/{id}.ron"));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(&text)
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

#[derive(ShaderType, Clone, Default, Debug)]
struct SkyUniform {
    night: Vec4,
    cloud: Vec4,
    horizon: Vec4,
    glow: Vec4,
    shape: Vec4,
    motion: Vec4,
}

/// Draws the sky.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
struct Sky {
    #[uniform(0)]
    look: SkyUniform,
}

impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// The arena on display.
#[derive(Resource)]
pub struct Venue {
    pub id: String,
    pub def: ArenaDef,
}

/// Something that floats on the spot.
#[derive(Component)]
struct Drift {
    home: Transform,
    phase: f32,
    size: f32,
}

/// Turns around the axis that points at the camera.
#[derive(Component)]
struct Spin {
    home: Quat,
    speed: f32,
    /// Moves in steps, once per second.
    ticks: bool,
}

/// Circles around its place in the background.
#[derive(Component)]
struct Flight {
    home: Vec3,
    phase: f32,
    radius: f32,
}

/// Beats while its owner flies: 1 for the right wing, -1 for the left one.
#[derive(Component)]
struct Wing {
    side: f32,
    phase: f32,
    /// Small animals beat faster.
    pace: f32,
}

/// Dances past behind the windows.
#[derive(Component)]
struct Waltz {
    home: Vec3,
    phase: f32,
}

/// Hangs and swings.
#[derive(Component)]
pub struct Swing {
    home: Transform,
    phase: f32,
    angle: f32,
    pace: f32,
}

/// A fire bowl or a group of candles.
#[derive(Component)]
pub struct Fire {
    phase: f32,
    due: f32,
    /// Only a small flame.
    pub candle: bool,
}

/// Everything that belongs to the arena.
#[derive(Component)]
pub struct Scenery;

/// Present as soon as the scenery can be seen.
#[derive(Component)]
pub struct Landmark;

/// A light that flares up with lightning.
#[derive(Component)]
pub struct Flare {
    /// Illuminance without lightning.
    normal: f32,
    /// The light that always casts shadows.
    pub main: bool,
    /// Place in the list of the arena.
    pub number: usize,
}

/// Builds arenas.
pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Sky>::default())
        .init_resource::<Lightning>()
        .add_systems(
            PreUpdate,
            build
                .after(crate::bridge::begin)
                .run_if(resource_exists_and_changed::<Looks>),
        )
        .add_systems(
            Update,
            (
                (discover, spare_shadows),
                (
                    drift,
                    fly,
                    waltz,
                    turn,
                    swing,
                    burn,
                    weather,
                    (storm, shine).chain(),
                )
                    .before(crate::fx::fade)
                    .run_if(resource_exists::<Venue>),
            ),
        );
}

const fn srgb((r, g, b): Rgb) -> Color {
    Color::srgb(r, g, b)
}

fn vec4((r, g, b): Rgb, w: f32) -> Vec4 {
    Vec4::new(r, g, b, w)
}

impl ArenaDef {
    /// Plain light from all sides. Gives metal something to reflect.
    pub fn surroundings(&self, images: &mut Assets<Image>) -> EnvironmentMapLight {
        let (intensity, above, around, below) = self.ambient;
        EnvironmentMapLight {
            intensity,
            ..EnvironmentMapLight::hemispherical_gradient(
                images,
                srgb(above),
                srgb(around),
                srgb(below),
            )
        }
    }
}

fn build(
    mut commands: Commands,
    fight: Res<Match>,
    folder: Res<AssetFolder>,
    save: Res<Save>,
    venue: Option<Res<Venue>>,
    old: Query<Entity, With<Scenery>>,
    camera: Single<Entity, With<Eye>>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: ResMut<Assets<Sky>>,
    mut exit: MessageWriter<AppExit>,
) {
    if venue.is_some_and(|venue| venue.id == fight.arena) {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let id = fight.arena.clone();
    let def = match ArenaDef::load(&folder.0, &id) {
        Ok(def) => def,
        Err(message) => {
            error!("{message}");
            exit.write(AppExit::error());
            return;
        }
    };
    let (color, density) = def.fog;
    commands.entity(*camera).insert((
        DistanceFog {
            color: srgb(color),
            falloff: FogFalloff::ExponentialSquared { density },
            ..default()
        },
        def.surroundings(&mut images),
    ));
    let file = format!("arenas/{id}.glb");
    commands.spawn((
        Scenery,
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(file))),
    ));
    let sky = &def.sky;
    let look = SkyUniform {
        night: vec4(sky.night, sky.stars),
        cloud: vec4(sky.cloud, sky.cover),
        horizon: vec4(sky.horizon.0, sky.horizon.1),
        glow: vec4(sky.glow.0, sky.glow.1),
        shape: Vec4::new(
            sky.at.0,
            sky.at.1,
            sky.size,
            match sky.shine {
                Shine::Tear => 1.0,
                Shine::Disc => 2.0,
                Shine::Aurora => 3.0,
            },
        ),
        motion: Vec4::new(sky.speed, 0.0, 0.0, 0.0),
    };
    commands.spawn((
        Scenery,
        Mesh3d(meshes.add(Sphere::new(400.0).mesh().uv(48, 24))),
        MeshMaterial3d(skies.add(Sky { look })),
        Transform::from_scale(Vec3::splat(-1.0)),
        NotShadowCaster,
    ));
    for (index, Beam(color, illuminance, from)) in def.beams.iter().enumerate() {
        let mut beam = commands.spawn((
            Scenery,
            Flare {
                normal: *illuminance,
                main: index == 0,
                number: index,
            },
            DirectionalLight {
                color: srgb(*color),
                illuminance: *illuminance,
                shadow_maps_enabled: index == 0 && save.settings.quality != Quality::Low,
                ..default()
            },
            Transform::from_translation(Vec3::from(*from)).looking_at(Vec3::Y, Vec3::Y),
        ));
        if index == 0 {
            beam.insert(
                CascadeShadowConfigBuilder {
                    num_cascades: 3,
                    maximum_distance: 34.0,
                    first_cascade_far_bound: 11.0,
                    ..default()
                }
                .build(),
            );
        }
    }
    commands.insert_resource(Venue { id, def });
}

/// Finds the parts of the scenery that move or burn, once it has loaded.
///
/// The surfaces of a part are its children and carry its name too. They follow it by themselves.
fn discover(
    mut commands: Commands,
    venue: Option<Res<Venue>>,
    parts: Query<(Entity, &Name, &Transform), (Added<Name>, Without<Drift>, Without<Mesh3d>)>,
) {
    let Some(venue) = venue else { return };
    for (entity, name, transform) in &parts {
        let phase = name.bytes().map(f32::from).sum::<f32>() * 0.37;
        let home = *transform;
        let mut part = commands.entity(entity);
        if name.starts_with("lamp_") {
            let candle = name.starts_with("lamp_candle");
            let due = 0.0;
            part.insert((
                Fire { phase, due, candle },
                PointLight {
                    color: srgb(venue.def.fire.1),
                    range: 9.0,
                    radius: 0.2,
                    ..default()
                },
            ));
        } else if name.starts_with("float_") || name.starts_with("halo_") {
            let small = name.starts_with("float_s");
            let size = if small { 0.22 } else { 0.5 };
            part.insert(Drift { home, phase, size });
        } else if let Some(way) = name.strip_prefix("fly_") {
            // The radius stands at the end, in decimetres.
            let radius = way.rsplit('_').next().and_then(|r| r.parse().ok());
            part.insert(Flight {
                home: home.translation,
                phase,
                radius: radius.unwrap_or(40.0) / 10.0,
            });
        } else if let Some(way) = name.strip_prefix("wing_") {
            let (side, number) = way.split_at(1);
            let number = number.trim_start_matches('_').parse().unwrap_or(0.0);
            part.insert(Wing {
                side: if side == "r" { 1.0 } else { -1.0 },
                phase: number * 1.9,
                // Bats have the numbers from 20.
                pace: if number >= 20.0 { 13.0 } else { 6.5 },
            });
        } else if name.starts_with("pass_") {
            let number = name.bytes().last().map_or(0, |digit| digit - b'0');
            part.insert(Waltz {
                home: home.translation,
                phase: f32::from(number) / 3.0,
            });
        } else if name.starts_with("spin_") {
            let (speed, ticks) = match name.as_str() {
                "spin_hand_minute" => (-0.1047, true),
                "spin_hand_hour" => (-0.0087, false),
                name if name.ends_with(['0', '2']) => (0.35, false),
                _ => (-0.52, false),
            };
            part.insert(Spin {
                home: home.rotation,
                speed,
                ticks,
            });
        } else if name.starts_with("swing_") {
            let (angle, pace) = if name.ends_with("blade") {
                (0.42, 1.35)
            } else {
                (0.028, 0.8)
            };
            part.insert(Swing {
                home,
                phase,
                angle,
                pace,
            });
        } else if name.as_str() == "ground" {
            part.insert(Landmark);
        }
    }
}

/// What moves in the background casts no shadows: nobody would see them, but every fire would draw them.
fn spare_shadows(mut commands: Commands, parts: Query<(Entity, &Name), Added<Mesh3d>>) {
    for (entity, name) in &parts {
        if ["fly_", "wing_", "pass_"]
            .iter()
            .any(|kind| name.starts_with(kind))
        {
            commands.entity(entity).insert(NotShadowCaster);
        }
    }
}

fn turn(time: Res<Time>, mut parts: Query<(&Spin, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (part, mut transform) in &mut parts {
        // A tick overshoots a little and falls back.
        let t = if part.ticks {
            let within = t.fract();
            let step = (within / 0.12).min(1.0);
            t.floor() + step + 0.5 * (within * 40.0).sin() * (-within * 14.0).exp() * step
        } else {
            t
        };
        transform.rotation = part.home * Quat::from_rotation_z(t * part.speed);
    }
}

fn swing(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    fight: Res<Match>,
    looks: Res<Looks>,
    mut parts: Query<(&Name, &Swing, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let scene = shown_scene(&fight, &looks, fixed.overstep_fraction());
    for (name, part, mut transform) in &mut parts {
        let angle = (t * part.pace + part.phase).sin() * part.angle;
        *transform = part.home;
        transform.rotation = part.home.rotation * Quat::from_rotation_z(angle);
        // A stage kill takes over.
        if let Some((_, scene, frame)) = scene
            && let Some(prop) = scene.props.iter().find(|prop| prop.0 == name.as_str())
        {
            let (place, angle) = prop_at(prop, part.home.translation, frame);
            transform.translation = place;
            if let Some(angle) = angle {
                transform.rotation = part.home.rotation * Quat::from_rotation_z(angle);
            }
        }
    }
}

/// Every few seconds lightning lights up clouds and arena.
fn storm(
    time: Res<Time>,
    venue: Res<Venue>,
    mut particles: ResMut<Particles>,
    mut skies: ResMut<Assets<Sky>>,
    mut lightning: ResMut<Lightning>,
    save: Res<Save>,
    mut bolt: Local<(f32, f32)>,
) {
    if !venue.def.storm {
        return;
    }
    let (due, power) = &mut *bolt;
    if save.settings.calm {
        if *power <= 0.0 {
            return;
        }
        // Ends a flash that is already visible.
        *power = 0.0;
        *due = 1.0;
    } else {
        *due -= time.delta_secs();
        if *due <= 0.0 {
            *due = particles.range(3.5, 9.0);
            *power = particles.range(0.6, 1.0);
        } else if *power <= 0.0 {
            return;
        }
        *power = (*power - time.delta_secs() * 2.2).max(0.0);
    }
    // Flickers twice before it dies.
    let flash = *power * (0.6 + 0.4 * (*power * 34.0).sin());
    for (_, sky) in skies.iter_mut() {
        sky.look.motion.y = flash;
    }
    lightning.0 = flash;
}

/// Brightness of the last flash of lightning.
#[derive(Resource, Default)]
struct Lightning(f32);

/// The sun, moon or lamps of an arena: brighter in lightning, dimmer during a Damnation.
fn shine(
    lightning: Res<Lightning>,
    dim: Res<crate::finisher::Dim>,
    mut beams: Query<(&Flare, &mut DirectionalLight)>,
) {
    let scene = 1.0 - 0.5 * dim.0;
    for (flare, mut light) in &mut beams {
        let wanted = flare.normal * (1.0 + 2.6 * lightning.0) * scene;
        if (light.illuminance - wanted).abs() > 0.01 {
            light.illuminance = wanted;
        }
    }
}

fn drift(time: Res<Time>, mut parts: Query<(&Drift, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (part, mut transform) in &mut parts {
        let rise = (t * 0.35 + part.phase).sin() * part.size;
        let sway = (t * 0.23 + part.phase * 1.7).cos() * part.size * 0.06;
        transform.translation = part.home.translation + Vec3::new(sway, rise, 0.0);
        transform.rotation = part.home.rotation * Quat::from_rotation_z(sway * 0.6);
    }
}

/// Where somebody is on their way around, `t` seconds after the start.
fn circle(part: &Flight, t: f32) -> Vec3 {
    // Large circles take longer, and every second animal flies the other way.
    let way = if part.phase.fract() < 0.5 { 1.0 } else { -1.0 };
    let angle = part.phase + way * t * 2.6 / part.radius.max(2.0);
    let rise = 0.12 * (angle * 2.0 + part.phase).sin() + 0.06 * (t * 0.31 + part.phase).sin();
    let shape = 1.0 + 0.18 * (angle * 3.0 + part.phase).cos();
    part.home + Vec3::new(angle.cos() * shape, rise, angle.sin() * shape * 0.6) * part.radius
}

fn fly(
    time: Res<Time>,
    mut parts: Query<(&Flight, &mut Transform), Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform), Without<Flight>>,
) {
    let t = time.elapsed_secs();
    for (part, mut transform) in &mut parts {
        let here = circle(part, t);
        let (before, after) = (circle(part, t - 0.15), circle(part, t + 0.15));
        let ahead = (after - before).normalize_or(Vec3::X);
        // Leans into the curve.
        let bend = (after - here).cross(here - before).y;
        *transform = Transform::from_translation(here).looking_to(ahead, Vec3::Y);
        transform.rotate_local_z((bend * 9.0).clamp(-0.6, 0.6));
    }
    for (wing, mut transform) in &mut wings {
        // Beats for a while, then glides.
        let effort = ((t * 0.43 + wing.phase).sin() * 2.0 + 1.2).clamp(0.08, 1.0);
        let beat = 0.16 + effort * 0.62 * (t * wing.pace + wing.phase * 3.0).sin();
        transform.rotation = Quat::from_rotation_z(wing.side * beat);
    }
}

fn waltz(time: Res<Time>, mut parts: Query<(&Waltz, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (part, mut transform) in &mut parts {
        // From wall to wall, then again from the start, out of sight.
        let way = (t / 46.0 + part.phase).fract();
        let step = t * 1.15 + part.phase * 20.0;
        let place = Vec3::new(way * 18.0 - 9.0, 0.03 * (step * 3.0).sin(), 0.0);
        transform.translation = part.home + place;
        transform.rotation = Quat::from_rotation_y(-step);
    }
}

fn burn(
    time: Res<Time>,
    venue: Res<Venue>,
    dim: Res<crate::finisher::Dim>,
    mut fires: Query<(&mut Fire, &mut PointLight, &GlobalTransform)>,
    mut particles: ResMut<Particles>,
) {
    let t = time.elapsed_secs();
    let (flame, _, strength) = venue.def.fire;
    for (mut fire, mut light, place) in &mut fires {
        let flicker = (t * 9.0 + fire.phase).sin() * 0.12 + (t * 23.0 + fire.phase).sin() * 0.08;
        let scene = 1.0 - 0.6 * dim.0;
        light.intensity = strength * (1.0 + flicker) * scene * if fire.candle { 0.45 } else { 1.0 };
        if fire.candle {
            continue;
        }
        // The air around the flames glows.
        let [r, g, b, _] = flame;
        particles.add(Particle {
            position: place.translation() + Vec3::Y * 0.25,
            life: 0.0001,
            size: (1.5, 1.5),
            color: [r, g, b, 0.035 * (1.0 + flicker)],
            soft: 0.6,
            ..default()
        });
        fire.due += time.delta_secs() * 64.0;
        while fire.due >= 1.0 {
            fire.due -= 1.0;
            let around = particles.flat(0.3);
            let spark = particles.chance(0.12);
            let speed = particles.range(0.9, 2.1);
            // The core is hotter and lower than the tongues around it.
            let core = particles.chance(0.35);
            let turn = particles.range(0.0, 6.3);
            let wide = particles.range(0.16, 0.29);
            let position = place.translation() + around - Vec3::Y * 0.14;
            let [r, g, b, a] = flame;
            particles.add(if spark {
                Particle {
                    position,
                    velocity: Vec3::new(around.x, speed * 1.5, around.z),
                    life: 1.6,
                    size: (0.018, 0.006),
                    color: [r * 2.8, g * 3.2, b * 4.0, 1.0],
                    drift: 1.2,
                    ..default()
                }
            } else {
                Particle {
                    position,
                    velocity: Vec3::new(-around.x * 1.1, speed, -around.z * 1.1)
                        * if core { 0.6 } else { 1.0 },
                    life: if core { 0.4 } else { 0.55 },
                    size: (if core { wide * 1.1 } else { wide }, 0.05),
                    color: if core {
                        [r * 1.3 + 0.8, g * 1.5 + 0.7, b * 1.4 + 0.4, a]
                    } else {
                        [r, g, b, a]
                    },
                    stretch: if core { 0.26 } else { 0.2 },
                    drift: 0.6,
                    sprite: fx::Sprite::Flame,
                    turn: (turn, 0.0),
                    soft: 0.15,
                    ..default()
                }
            });
        }
    }
}

/// Ash, snow, rain and whatever else is in the air.
fn weather(
    time: Res<Time>,
    venue: Res<Venue>,
    camera: Single<&Transform, With<Eye>>,
    mut particles: ResMut<Particles>,
    mut due: Local<[f32; 4]>,
) {
    for (&(kind, rate), due) in venue.def.air.iter().zip(&mut *due) {
        *due += (time.delta_secs() * rate).min(60.0);
        while *due >= 1.0 {
            *due -= 1.0;
            let mut position = Vec3::new(
                camera.translation.x + particles.range(-8.0, 8.0),
                particles.range(-0.2, 4.5),
                particles.range(-9.0, 2.4),
            );
            let mut swirl = |x: f32, low: f32, high: f32| {
                let z = particles.range(-0.1, 0.2);
                Vec3::new(particles.range(-x, x * 0.5), particles.range(low, high), z)
            };
            let mote = |velocity, life, size: f32, color, layer, drift| Particle {
                velocity,
                life,
                size: (size, size * 0.6),
                color,
                layer,
                drift,
                ..default()
            };
            let (glow, matter) = (Layer::Glow, Layer::Matter);
            let particle = match kind {
                Weather::Ember => {
                    let up = swirl(0.6, 0.15, 0.9);
                    mote(up, 5.0, 0.016, [7.0, 1.9, 0.4, 1.0], glow, 0.7)
                }
                Weather::Ash => {
                    let up = swirl(0.5, 0.05, 0.5);
                    mote(up, 5.0, 0.016, [0.32, 0.29, 0.30, 0.6], matter, 0.7)
                }
                Weather::Snow => {
                    position.y = position.y * 1.2 + 1.2;
                    let down = swirl(1.1, -1.0, -0.45);
                    mote(down, 5.5, 0.017, [0.75, 0.85, 1.0, 0.85], matter, 0.9)
                }
                Weather::Rain => {
                    position.y += 5.0;
                    let down = Vec3::new(-2.6, -15.0, 0.6);
                    Particle {
                        stretch: 0.022,
                        ..mote(down, 0.6, 0.006, [0.42, 0.5, 0.62, 0.4], matter, 0.0)
                    }
                }
                Weather::Dust => {
                    let slow = swirl(0.12, -0.08, 0.06);
                    mote(slow, 7.0, 0.009, [0.9, 0.72, 0.5, 0.5], glow, 0.12)
                }
                Weather::Wisp => {
                    position.y *= 0.5;
                    let up = swirl(0.3, 0.1, 0.5);
                    mote(up, 5.0, 0.02, [0.5, 3.6, 2.2, 0.8], glow, 1.3)
                }
                Weather::Petal => {
                    position.y += 1.4;
                    let down = swirl(0.6, -0.6, -0.25);
                    mote(down, 7.0, 0.026, [0.12, 0.02, 0.06, 0.95], matter, 1.2)
                }
            };
            particles.add(Particle {
                position,
                ..particle
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animals_stay_near_their_place_and_never_jump() {
        for number in 0..40u8 {
            let part = Flight {
                home: Vec3::new(1.0, 4.0, -10.0),
                phase: f32::from(number) * 0.83,
                radius: 1.5 + f32::from(number) * 0.2,
            };
            for tick in 0..3600u16 {
                let t = f32::from(tick) / 60.0;
                let here = circle(&part, t);
                assert!(here.distance(part.home) < part.radius * 1.25);
                assert!(here.distance(circle(&part, t + 1.0 / 60.0)) < 0.15);
            }
        }
    }

    #[test]
    fn every_fighter_has_an_arena_and_every_arena_loads() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for id in devilish_sim::campaign::ROSTER {
            assert!(ARENAS.iter().any(|(.., owner)| *owner == id), "{id}");
            let arena = home(id);
            ArenaDef::load(&assets, arena).unwrap();
            assert!(assets.join(format!("arenas/{arena}.glb")).exists());
        }
    }
}
