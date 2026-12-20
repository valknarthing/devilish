//! The arena: scenery, sky and light.

use bevy::anti_alias::smaa::Smaa;
use bevy::light::{CascadeShadowConfigBuilder, EnvironmentMapLight, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::fx::{Layer, Particle, Particles};

/// Draws the sky.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
struct Sky {}

impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        "shaders/firmament_sky.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Something that floats on the spot.
#[derive(Component)]
struct Drift {
    home: Transform,
    phase: f32,
    size: f32,
}

/// A fire bowl.
#[derive(Component)]
pub struct Fire {
    phase: f32,
    due: f32,
}

#[derive(Component)]
struct Scenery;

/// Builds the arena.
pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Sky>::default())
        .add_systems(Startup, spawn)
        .add_systems(Update, (discover, drift, burn, ashes));
}

/// Camera settings that belong to the arena.
pub fn camera(images: &mut Assets<Image>) -> impl Bundle {
    (
        Msaa::Off,
        Smaa::default(),
        DistanceFog {
            color: Color::srgb(0.055, 0.016, 0.026),
            falloff: FogFalloff::ExponentialSquared { density: 0.026 },
            ..default()
        },
        // Gives metal something to reflect.
        EnvironmentMapLight {
            intensity: 190.0,
            ..EnvironmentMapLight::hemispherical_gradient(
                images,
                Color::srgb(0.30, 0.27, 0.42),
                Color::srgb(0.85, 0.42, 0.26),
                Color::srgb(0.12, 0.05, 0.05),
            )
        },
    )
}

fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: ResMut<Assets<Sky>>,
) {
    commands.spawn((
        Scenery,
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("arenas/firmament.glb"))),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(400.0).mesh().uv(48, 24))),
        MeshMaterial3d(skies.add(Sky::default())),
        Transform::from_scale(Vec3::splat(-1.0)),
        NotShadowCaster,
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.87, 0.74),
            illuminance: 7600.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 34.0,
            first_cascade_far_bound: 11.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-4.0, 7.0, 6.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // A weak light from the camera keeps faces readable.
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.92, 0.88, 0.95),
            illuminance: 1500.0,
            ..default()
        },
        Transform::from_xyz(2.5, 2.5, 8.0).looking_at(Vec3::Y, Vec3::Y),
    ));
    // The wound in the sky lights everything from behind.
    for (x, color, illuminance) in [
        (1.5, Color::srgb(1.0, 0.55, 0.28), 2100.0),
        (-7.0, Color::srgb(0.42, 0.5, 1.0), 3000.0),
    ] {
        commands.spawn((
            DirectionalLight {
                color,
                illuminance,
                ..default()
            },
            Transform::from_xyz(x, 5.0, -8.0).looking_at(Vec3::Y, Vec3::Y),
        ));
    }
}

/// Finds the parts of the scenery that move or burn, once it has loaded.
fn discover(
    mut commands: Commands,
    parts: Query<(Entity, &Name, &Transform), (Added<Name>, Without<Drift>)>,
) {
    for (entity, name, transform) in &parts {
        let phase = name.bytes().map(f32::from).sum::<f32>() * 0.37;
        if name.starts_with("lamp_") {
            commands.entity(entity).insert((
                Fire { phase, due: 0.0 },
                PointLight {
                    color: Color::srgb(1.0, 0.42, 0.14),
                    range: 9.0,
                    radius: 0.2,
                    ..default()
                },
            ));
        } else if name.starts_with("float_") || name.starts_with("halo_") {
            let size = if name.starts_with("float_stone") {
                0.22
            } else {
                0.5
            };
            commands.entity(entity).insert(Drift {
                home: *transform,
                phase,
                size,
            });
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

fn burn(
    time: Res<Time>,
    mut fires: Query<(&mut Fire, &mut PointLight, &GlobalTransform)>,
    mut particles: ResMut<Particles>,
) {
    let t = time.elapsed_secs();
    for (mut fire, mut light, place) in &mut fires {
        let flicker = (t * 9.0 + fire.phase).sin() * 0.12 + (t * 23.0 + fire.phase).sin() * 0.08;
        light.intensity = 95_000.0 * (1.0 + flicker);
        fire.due += time.delta_secs() * 46.0;
        while fire.due >= 1.0 {
            fire.due -= 1.0;
            let around = particles.flat(0.3);
            let spark = particles.chance(0.12);
            let speed = particles.range(0.9, 1.9);
            let position = place.translation() + around - Vec3::Y * 0.14;
            particles.add(if spark {
                Particle {
                    position,
                    velocity: Vec3::new(around.x, speed * 1.5, around.z),
                    life: 1.6,
                    size: (0.018, 0.006),
                    color: [14.0, 4.0, 0.7, 1.0],
                    drift: 1.2,
                    ..default()
                }
            } else {
                Particle {
                    position,
                    velocity: Vec3::new(-around.x * 1.2, speed, -around.z * 1.2),
                    life: 0.5,
                    size: (0.3, 0.06),
                    color: [5.0, 1.15, 0.14, 0.6],
                    stretch: 0.14,
                    ..default()
                }
            });
        }
    }
}

/// Ash and embers in the air.
fn ashes(
    time: Res<Time>,
    camera: Single<&Transform, With<Camera3d>>,
    mut particles: ResMut<Particles>,
    mut due: Local<f32>,
) {
    *due += time.delta_secs() * 16.0;
    while *due >= 1.0 {
        *due -= 1.0;
        let ember = particles.chance(0.45);
        let position = Vec3::new(
            camera.translation.x + particles.range(-7.0, 7.0),
            particles.range(-0.2, 4.5),
            particles.range(-7.0, 2.2),
        );
        let velocity = Vec3::new(particles.range(-0.5, 0.2), particles.range(0.05, 0.5), 0.1);
        particles.add(Particle {
            position,
            velocity,
            life: 5.0,
            size: (0.016, 0.01),
            color: if ember {
                [7.0, 1.9, 0.4, 1.0]
            } else {
                [0.32, 0.29, 0.30, 0.6]
            },
            layer: if ember { Layer::Glow } else { Layer::Matter },
            drift: 0.7,
            ..default()
        });
    }
}
