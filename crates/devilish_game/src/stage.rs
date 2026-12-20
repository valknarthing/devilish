//! Camera, light and stand-in scenery and fighters. Real models replace the capsules later.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use devilish_sim::{Action, Event};

use crate::bridge::{FightEvent, Match, to_scene};

/// Colours of the visual identity.
pub mod palette {
    use bevy::prelude::Color;

    /// Black iron.
    pub const IRON: Color = Color::srgb(0.043, 0.039, 0.047);
    /// Dried blood.
    pub const BLOOD: Color = Color::srgb(0.431, 0.059, 0.078);
    /// Ember.
    pub const EMBER: Color = Color::srgb(1.0, 0.29, 0.11);
    /// Tarnished gold.
    pub const GOLD: Color = Color::srgb(0.69, 0.541, 0.243);
    /// Bone.
    pub const BONE: Color = Color::srgb(0.851, 0.804, 0.706);
}

/// Body height of the stand-in in metres.
const HEIGHT: f32 = 1.85;
/// Space kept free between a fighter and the edge of the screen, in metres.
const MARGIN: f32 = 1.1;

#[derive(Component)]
struct Body {
    who: usize,
    material: Handle<StandardMaterial>,
    color: Color,
    /// Brightness after being hit, fades out.
    flash: f32,
}

/// Shows where the fighter looks.
#[derive(Component)]
struct Visor(usize);

#[derive(Component)]
struct ProjectileView;

/// Camera shake, in metres.
#[derive(Resource, Default)]
struct Shake(f32);

/// Builds the scene and keeps it in step with the simulation.
pub fn plugin(app: &mut App) {
    app.init_resource::<Shake>()
        .insert_resource(ClearColor(palette::IRON))
        .add_systems(Startup, (spawn_scene, spawn_fighters))
        .add_systems(
            Update,
            (react, show_fighters, show_projectiles, follow).chain(),
        );
}

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 34f32.to_radians(),
            ..default()
        }),
        Transform::from_xyz(0.0, 1.4, 8.0),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.05, 0.015, 0.02),
            falloff: FogFalloff::Linear {
                start: 9.0,
                end: 26.0,
            },
            ..default()
        },
        AmbientLight {
            color: palette::BONE,
            brightness: 60.0,
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.86, 0.72),
            illuminance: 3500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-3.0, 7.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.115, 0.12),
        perceptual_roughness: 0.8,
        ..default()
    });
    let fire = materials.add(StandardMaterial {
        base_color: palette::EMBER,
        emissive: LinearRgba::rgb(30.0, 6.0, 1.0),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(40.0, 0.4, 14.0))),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(0.0, -0.2, -3.0),
    ));
    let pillar = meshes.add(Cylinder::new(0.45, 7.0));
    let flame = meshes.add(Sphere::new(0.16));
    for i in -3..=3 {
        let x = i as f32 * 3.4;
        commands.spawn((
            Mesh3d(pillar.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(x, 3.5, -5.0),
        ));
        if i % 2 != 0 {
            commands.spawn((
                Mesh3d(flame.clone()),
                MeshMaterial3d(fire.clone()),
                Transform::from_xyz(x, 2.6, -4.2),
                PointLight {
                    color: palette::EMBER,
                    intensity: 260_000.0,
                    range: 12.0,
                    ..default()
                },
            ));
        }
    }
    // Arena borders.
    let edge = meshes.add(Cuboid::new(0.06, 0.02, 2.4));
    for side in [-1.0, 1.0] {
        commands.spawn((
            Mesh3d(edge.clone()),
            MeshMaterial3d(fire.clone()),
            Transform::from_translation(to_scene(devilish_sim::world::STAGE_HALF, 0) * side),
        ));
    }
}

fn spawn_fighters(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // The capsule's origin is its centre, so the parent keeps the feet.
    let body = meshes.add(Capsule3d::new(0.26, HEIGHT - 0.52));
    let visor = meshes.add(Cuboid::new(0.16, 0.08, 0.3));
    for (who, color) in [palette::GOLD, palette::BLOOD].into_iter().enumerate() {
        let material = materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.45,
            metallic: 0.4,
            ..default()
        });
        commands
            .spawn((
                Body {
                    who,
                    material: material.clone(),
                    color,
                    flash: 0.0,
                },
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(body.clone()),
                    MeshMaterial3d(material),
                    Transform::from_xyz(0.0, HEIGHT / 2.0, 0.0),
                ));
                parent.spawn((
                    Visor(who),
                    Mesh3d(visor.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: palette::BONE,
                        emissive: LinearRgba::rgb(0.8, 0.7, 0.5),
                        ..default()
                    })),
                    Transform::default(),
                ));
            });
    }
}

/// Impacts shake the camera and make the victim flash.
fn react(
    mut events: MessageReader<FightEvent>,
    mut bodies: Query<&mut Body>,
    mut shake: ResMut<Shake>,
) {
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
            Event::Crash { .. } => shake.0 = shake.0.max(0.05),
            _ => {}
        }
    }
}

fn show_fighters(
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut bodies: Query<(&mut Body, &mut Transform), Without<Visor>>,
    mut visors: Query<(&Visor, &mut Transform), Without<Body>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let state = &fight.sim.state;
    for (mut body, mut transform) in &mut bodies {
        let fighter = &state.fighters[body.who];
        let def = &fight.sim.defs[body.who];
        transform.translation = fight.position(body.who, fixed.overstep_fraction());
        let facing = fighter.facing as f32;
        // Positive leans forward.
        let (lean, height) = match fighter.action {
            Action::HitStun(_) | Action::Held => (-0.3, 1.0),
            Action::Launched => (-1.1, 1.0),
            Action::Down | Action::Dead => (-1.5, 1.0),
            Action::GetUp => (-0.7, 0.9),
            Action::Dazed => (0.15 * (time.elapsed_secs() * 3.0).sin(), 0.97),
            Action::Dash(dir) => (0.3 * dir as f32, 1.0),
            Action::Attack(_) if fighter.ducking(def) => (0.2, 0.65),
            Action::Attack(_) | Action::Throwing(_) => (0.25, 1.0),
            Action::JumpSquat(_) | Action::Land => (0.0, 0.8),
            _ if fighter.ducking(def) => (0.05, 0.62),
            Action::Block { .. } | Action::BlockStun { .. } => (-0.1, 0.96),
            _ => (0.0, 1.0),
        };
        transform.rotation = Quat::from_rotation_z(-lean * facing);
        transform.scale = Vec3::new(1.0, height, 1.0);
        body.flash = (body.flash - time.delta_secs() * 6.0).max(0.0);
        let light = body.color.to_linear() * (body.flash * 12.0);
        if let Some(mut material) = materials.get_mut(&body.material) {
            material.emissive = light;
        }
    }
    for (Visor(who), mut transform) in &mut visors {
        let facing = state.fighters[*who].facing as f32;
        transform.translation = Vec3::new(0.22 * facing, HEIGHT - 0.22, 0.0);
    }
}

fn show_projectiles(
    mut commands: Commands,
    fight: Res<Match>,
    old: Query<Entity, With<ProjectileView>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shared: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (mesh, material) = shared.get_or_insert_with(|| {
        let glow = StandardMaterial {
            emissive: LinearRgba::rgb(40.0, 14.0, 2.0),
            ..default()
        };
        (meshes.add(Sphere::new(0.17)), materials.add(glow))
    });
    for projectile in &fight.sim.state.projectiles {
        commands.spawn((
            ProjectileView,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(to_scene(projectile.x, projectile.y)),
        ));
    }
}

/// Keeps both fighters in view.
fn follow(
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut shake: ResMut<Shake>,
    camera: Single<(&mut Transform, &Projection), With<Camera3d>>,
    mut smooth: Local<Option<Vec3>>,
) {
    let (mut transform, projection) = camera.into_inner();
    let Projection::Perspective(lens) = projection else {
        return;
    };
    let blend = fixed.overstep_fraction();
    let (a, b) = (fight.position(0, blend), fight.position(1, blend));
    let centre = (a + b) / 2.0;
    let distance = (a.x - b.x).abs();
    // Far enough that both fighters fit, whatever the shape of the window.
    let half_width = (distance / 2.0 + MARGIN).max(2.6);
    let z = (half_width / ((lens.fov / 2.0).tan() * lens.aspect_ratio)).max(5.6);
    let target = Vec3::new(centre.x, 1.25 + centre.y * 0.45, z);
    let position = smooth.get_or_insert(target);
    position.smooth_nudge(&target, 9.0, time.delta_secs());
    let t = time.elapsed_secs() * 60.0;
    transform.translation = *position + Vec3::new((t * 1.3).sin(), (t * 1.7).cos(), 0.0) * shake.0;
    shake.0 = (shake.0 - time.delta_secs() * 0.4).max(0.0);
}
