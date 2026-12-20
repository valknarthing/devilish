//! Takes a picture of a model from several sides, to judge generated assets.
//!
//! ```text
//! cargo run --example view -- model.glb out.png            # front, left, back, right
//! cargo run --example view -- model.glb out.png 2 0.1,0.5  # clip 2 at 10% and 50%
//! VIEW_FOCUS=0.4,0.25,0.15 cargo run ...                  # zoom: centre x, y and height
//! VIEW_PORTRAIT=-25 VIEW_FOCUS=... cargo run ...          # one square picture in dramatic light
//! ```

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Captured, Screenshot, save_to_disk};
use bevy::world_serialization::WorldInstanceReady;

/// Frames to wait for textures and shaders after the models appeared.
const WARM_UP: u32 = 40;

#[derive(Resource)]
struct Job {
    model: String,
    output: String,
    clip: Option<usize>,
    /// Rotation in degrees and position in the clip for every copy.
    copies: Vec<(f32, f32)>,
    ready: usize,
    waited: u32,
}

#[derive(Component)]
struct Copy {
    angle: f32,
    phase: f32,
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, output, rest @ ..] = args.as_slice() else {
        eprintln!("usage: view MODEL OUTPUT [CLIP PHASE,PHASE,...]");
        return AppExit::from_code(2);
    };
    let clip = rest.first().and_then(|text| text.parse().ok());
    let copies = match rest.get(1) {
        Some(phases) => phases
            .split(',')
            .filter_map(|p| p.parse().ok())
            .map(|p| (90.0, p))
            .collect(),
        None => [0.0, 90.0, 180.0, 270.0].map(|angle| (angle, 0.0)).to_vec(),
    };
    let portrait: Option<f32> = portrait();
    let copies = portrait.map_or(copies, |angle| vec![(angle, 0.0)]);
    let side = if portrait.is_some() { 640 } else { 0 };
    let window = Window {
        resolution: if side > 0 {
            (side, side).into()
        } else {
            default()
        },
        resizable: side == 0,
        ..default()
    };
    let background = if side > 0 {
        Color::srgb(0.03, 0.006, 0.01)
    } else {
        Color::srgb(0.16, 0.16, 0.18)
    };
    let model = std::path::absolute(model).map_or(model.clone(), |p| p.display().to_string());
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: "/".into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(background))
        .insert_resource(Job {
            model: model.trim_start_matches('/').into(),
            output: output.clone(),
            clip,
            copies,
            ready: 0,
            waited: 0,
        })
        .add_systems(Startup, spawn)
        .add_systems(Update, capture)
        .run()
}

/// Angle of the portrait asked for with `VIEW_PORTRAIT`.
fn portrait() -> Option<f32> {
    std::env::var("VIEW_PORTRAIT").ok()?.parse().ok()
}

fn spawn(mut commands: Commands, assets: Res<AssetServer>, job: Res<Job>) {
    for (angle, phase) in &job.copies {
        let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(job.model.clone()));
        commands
            .spawn((
                Copy {
                    angle: *angle,
                    phase: *phase,
                },
                WorldAssetRoot(scene),
            ))
            .observe(start_clip);
    }
    let white = Color::WHITE;
    let lights = if portrait().is_some() {
        [
            ((-3.0, 4.0, 4.0), 9500.0, Color::srgb(1.0, 0.86, 0.72)),
            ((4.0, 1.0, -3.0), 16000.0, Color::srgb(1.0, 0.3, 0.12)),
        ]
    } else {
        [
            ((-3.0, 4.0, 6.0), 7000.0, white),
            ((4.0, 2.0, 3.0), 3500.0, white),
        ]
    };
    for (position, illuminance, color) in lights {
        commands.spawn((
            DirectionalLight {
                color,
                illuminance,
                ..default()
            },
            Transform::from_translation(position.into()).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

fn start_clip(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    mut job: ResMut<Job>,
    assets: Res<AssetServer>,
    copies: Query<&Copy>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    names: Query<(Entity, &Name)>,
) {
    job.ready += 1;
    // Only seen after a beheading.
    for (entity, name) in &names {
        if matches!(name.as_str(), "Stump" | "Head_loose") {
            commands.entity(entity).insert(Visibility::Hidden);
        }
    }
    let (Some(clip), Ok(_)) = (job.clip, copies.get(ready.entity)) else {
        return;
    };
    let clip = assets.load(GltfAssetLabel::Animation(clip).from_asset(job.model.clone()));
    let (graph, node) = AnimationGraph::from_clip(clip);
    let graph = graphs.add(graph);
    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            player.play(node).pause();
            commands
                .entity(child)
                .insert(AnimationGraphHandle(graph.clone()));
        }
    }
}

/// Arranges all copies side by side, frames them and takes the picture.
fn capture(
    mut commands: Commands,
    mut job: ResMut<Job>,
    assets: Res<AssetServer>,
    clips: Res<Assets<AnimationClip>>,
    meshes: Query<(Entity, &bevy::camera::primitives::Aabb, &GlobalTransform), With<Mesh3d>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut copies: Query<(Entity, &Copy, &mut Transform)>,
    mut players: Query<&mut AnimationPlayer>,
    mut size: Local<Option<Vec3>>,
) {
    if job.ready < job.copies.len() || meshes.is_empty() {
        return;
    }
    job.waited += 1;
    if let Some(index) = job.clip
        && let Some(clip) = assets
            .get_handle(GltfAssetLabel::Animation(index).from_asset(job.model.clone()))
            .and_then(|handle| clips.get(&handle))
    {
        for (entity, copy, _) in &copies {
            for child in children.iter_descendants(entity) {
                if let Ok(mut player) = players.get_mut(child) {
                    for (_, active) in player.playing_animations_mut() {
                        active.seek_to(copy.phase * clip.duration());
                    }
                }
            }
        }
    }
    if size.is_none() && job.waited > 3 {
        let Some((first, ..)) = copies.iter().next() else {
            return;
        };
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for (entity, aabb, global) in &meshes {
            if !parents.iter_ancestors(entity).any(|parent| parent == first) {
                continue;
            }
            for corner in 0..8 {
                let sign = |bit: u32| if corner & bit == 0 { -1.0 } else { 1.0 };
                let local = Vec3::from(aabb.center)
                    + Vec3::from(aabb.half_extents) * Vec3::new(sign(1), sign(2), sign(4));
                let point = global.transform_point(local);
                low = low.min(point);
                high = high.max(point);
            }
        }
        let extent = high - low;
        info!("size {extent:.3}, lowest point {:.3}", low.y);
        *size = Some(extent);
        let step = extent.x.max(extent.z) * if job.clip.is_some() { 0.9 } else { 1.05 };
        let count = job.copies.len() as f32;
        for (i, (_, copy, mut transform)) in copies.iter_mut().enumerate() {
            transform.translation.x = (i as f32 - (count - 1.0) / 2.0) * step;
            transform.rotation = Quat::from_rotation_y(copy.angle.to_radians());
        }
        let centre = (low.y + high.y) / 2.0;
        let focus = std::env::var("VIEW_FOCUS").ok().and_then(|text| {
            let mut parts = text.split(',').map(str::parse::<f32>);
            Some((
                parts.next()?.ok()?,
                parts.next()?.ok()?,
                parts.next()?.ok()?,
            ))
        });
        // A zoomed picture looks at the first copy only.
        let (x, y, scaling_mode) = match focus {
            Some((x, y, height)) => (
                x - (count - 1.0) / 2.0 * step,
                y,
                bevy::camera::ScalingMode::FixedVertical {
                    viewport_height: height,
                },
            ),
            None => (
                0.0,
                centre,
                bevy::camera::ScalingMode::AutoMin {
                    min_width: step * count,
                    min_height: extent.y * 1.1,
                },
            ),
        };
        commands.spawn((
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode,
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(x, y, 20.0 * extent.max_element()),
            AmbientLight {
                brightness: 120.0,
                ..default()
            },
        ));
    }
    if job.waited == WARM_UP {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(job.output.clone()))
            .observe(
                |_: On<Remove<Captured>>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
    }
}
