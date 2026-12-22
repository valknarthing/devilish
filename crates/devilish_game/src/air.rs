//! What effects do to their surroundings: they light them, heat the air and shake it.

use bevy::core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin};
use bevy::core_pipeline::schedule::Core3dSystems;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::BoxedSystem;
use bevy::post_process::bloom::bloom;
use bevy::post_process::motion_blur::motion_blur;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::arena::Fire;
use crate::bridge::Match;
use crate::cli::Options;
use crate::fx::{Layer, Particles};
use crate::save::{Quality, Save};
use crate::stage::Eye;

/// Lights that follow the effects: one for each fighter and one for what flies between them.
const LAMPS: usize = 3;

/// The most a light of the effects gives, in lumens.
const GLARE: f32 = 130_000.0;

/// Material of all particles, see `vapour.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Vapour {
    /// Shapes side by side, with their own shading.
    #[texture(0)]
    #[sampler(1)]
    pub shapes: Handle<Image>,
    /// 1 to add light, 0 to cover.
    #[uniform(2)]
    pub adds: Vec4,
}

impl Material for Vapour {
    fn fragment_shader() -> ShaderRef {
        "shaders/vapour.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.adds.x > 0.5 {
            AlphaMode::Add
        } else {
            AlphaMode::Blend
        }
    }
    fn depth_bias(&self) -> f32 {
        // Light on top of smoke, smoke on top of blood.
        1.0 + self.adds.x
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Everything that bends the picture, see `ripple.wesl`.
#[derive(Component, Clone, Copy, Default, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
struct Ripple {
    /// Hot air: place in the picture, size and strength.
    heat: [Vec4; 6],
    /// Shock waves: place, radius and strength.
    waves: [Vec4; 4],
    /// A heavy hit: place and strength.
    blow: Vec4,
    /// Shape of the picture and time.
    view: Vec4,
}

impl FullscreenMaterial for Ripple {
    fn fragment_shader() -> ShaderRef {
        "shaders/ripple.wesl".into()
    }
    // The passes swap the picture between two textures: without a fixed order they
    // overwrite each other. Motion blur comes first, all others after the bloom.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(motion_blur)
            .before(bloom)
    }
}

/// A light that follows an effect.
#[derive(Component)]
struct Lamp(usize);

/// Adds the lights and the bending of the picture.
pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<Vapour>::default(),
        FullscreenMaterialPlugin::<Ripple>::default(),
    ))
    .add_systems(Startup, |mut commands: Commands| {
        for index in 0..LAMPS {
            commands.spawn((
                Lamp(index),
                PointLight {
                    intensity: 0.0,
                    range: 6.0,
                    radius: 0.2,
                    ..default()
                },
            ));
        }
    })
    .add_systems(Update, illuminate)
    .add_systems(PostUpdate, bend.after(TransformSystems::Propagate));
}

/// Bright particles light the fighters and the floor.
fn illuminate(
    time: Res<Time>,
    fight: Res<Match>,
    particles: Res<Particles>,
    mut lamps: Query<(&Lamp, &mut PointLight, &mut Transform)>,
) {
    let homes = [0, 1].map(|who| fight.position(who, 1.0).x);
    let mut sums = [(Vec3::ZERO, Vec3::ZERO, 0.0f32); LAMPS];
    for particle in particles.iter() {
        // Braziers in the background have lights of their own.
        if particle.layer != Layer::Glow || particle.position.z.abs() > 1.2 {
            continue;
        }
        let part = (particle.age / particle.life).clamp(0.0, 1.0);
        let size = particle.size.0 + (particle.size.1 - particle.size.0) * part;
        let color = Vec3::from_slice(&particle.color[..3]) * particle.color[3] * (1.0 - part);
        let power = color.element_sum() * size * size;
        let far = homes.map(|x| (x - particle.position.x).abs());
        let lamp = match (far[0] < 0.7, far[1] < 0.7) {
            (true, false) => 0,
            (false, true) => 1,
            (true, true) => usize::from(far[1] < far[0]),
            _ => 2,
        };
        let sum = &mut sums[lamp];
        sum.0 += particle.position * power;
        sum.1 += color * size * size;
        sum.2 += power;
    }
    let bright = if particles.calm { 0.2 } else { 1.0 };
    let quick = 1.0 - (-time.delta_secs() * 22.0).exp();
    for (lamp, mut light, mut place) in &mut lamps {
        let (at, color, power) = sums[lamp.0];
        // Many small flames together are not as blinding as their sum.
        let wanted = (power * 260_000.0).min(GLARE) * bright;
        light.intensity += (wanted - light.intensity) * quick;
        if power > 0.002 {
            let tone = color / color.max_element().max(1e-6);
            light.color = Color::linear_rgb(tone.x, tone.y, tone.z);
            place.translation = at / power + Vec3::Z * 0.55;
            // Close to the floor it would only make a bright spot.
            place.translation.y = place.translation.y.max(0.7);
        }
    }
}

/// Collects hot air, shock waves and hits for the last pass over the picture.
fn bend(
    mut commands: Commands,
    time: Res<Time>,
    save: Res<Save>,
    options: Res<Options>,
    particles: Res<Particles>,
    fires: Query<(&Fire, &GlobalTransform)>,
    lamps: Query<(&Lamp, &PointLight, &GlobalTransform)>,
    camera: Single<(Entity, &Camera, &GlobalTransform, Has<Ripple>), With<Eye>>,
) {
    let (entity, camera, eye, shown) = camera.into_inner();
    if save.settings.quality < Quality::Medium || options.probe.is_some() {
        if shown {
            commands.entity(entity).remove::<Ripple>();
        }
        return;
    }
    // Place in the picture and height of one metre there.
    let project = |at: Vec3| {
        let ndc = camera.world_to_ndc(eye, at)?;
        let above = camera.world_to_ndc(eye, at + eye.up() * 1.0)?;
        ((0.0..1.0).contains(&ndc.z) && ndc.x.abs() < 1.5 && ndc.y.abs() < 1.5).then(|| {
            let place = Vec2::new(ndc.x, -ndc.y) * 0.5 + 0.5;
            (place, (above.y - ndc.y) * 0.5)
        })
    };
    let mut ripple = Ripple::default();
    let hot = fires
        .iter()
        .filter(|(fire, _)| !fire.candle)
        .filter_map(|(_, place)| project(place.translation()))
        .map(|(place, metre)| (place, metre, 0.5, 1.0));
    let magic = lamps.iter().filter_map(|(_, light, place)| {
        let share = light.intensity / GLARE;
        let (place, metre) = project(place.translation())?;
        (share > 0.15).then_some((place, metre, 0.7, share.min(1.0)))
    });
    for (slot, (place, metre, size, share)) in ripple.heat.iter_mut().zip(magic.chain(hot)) {
        *slot = place.extend(metre * size).extend(metre * 0.011 * share);
    }
    if !save.settings.calm {
        let waves = particles.waves.iter().filter_map(|wave| {
            let part = wave.age / wave.life;
            let (place, metre) = project(wave.at)?;
            // Fast at first, then slower and weaker.
            let radius = wave.size * (1.0 - (1.0 - part).powi(2)) * metre;
            let force = wave.size * 0.045 * (1.0 - part).powi(2) * metre;
            Some(place.extend(radius).extend(force))
        });
        for (slot, wave) in ripple.waves.iter_mut().zip(waves) {
            *slot = wave;
        }
        if let Some((at, force)) = particles.blow
            && let Some((place, _)) = project(at)
        {
            ripple.blow = place.extend(force).extend(0.0);
        }
    }
    let size = camera
        .physical_target_size()
        .unwrap_or(UVec2::ONE)
        .as_vec2();
    ripple.view = Vec4::new(size.x / size.y, time.elapsed_secs_wrapped(), 0.0, 0.0);
    commands.entity(entity).insert(ripple);
}
