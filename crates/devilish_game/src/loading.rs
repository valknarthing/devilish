//! Holds the match back until everything can be drawn.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp};

use crate::arena::Landmark;
use crate::finisher::Stock;
use crate::fx::{Bones, Pieces};
use crate::model::Animator;
use crate::stage::Eye;

/// Frames without any shader left to compile before the curtain rises.
const CALM: u32 = 12;

/// True once the match may run.
#[derive(Resource, Default)]
pub struct Ready(pub bool);

/// Number of shaders that are still being compiled, reported by the renderer.
#[derive(Resource, Clone, Default)]
struct Waiting(Arc<AtomicUsize>);

/// Black cover.
#[derive(Component)]
struct Curtain;

/// Something that appears only later in a match. It stands before the camera behind the curtain, so
/// its shaders are ready when it is needed. Otherwise it would stay invisible for up to a second.
#[derive(Component)]
struct Rehearsal;

/// Watches the loading progress.
pub fn plugin(app: &mut App) {
    let waiting = Waiting::default();
    app.init_resource::<Ready>()
        .insert_resource(waiting.clone())
        .add_systems(
            PreUpdate,
            spawn
                .after(crate::bridge::begin)
                .run_if(resource_exists_and_changed::<crate::model::Looks>),
        )
        .add_systems(Update, (rehearse, watch, lift).chain());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(waiting).add_systems(
            Render,
            |cache: Res<PipelineCache>, waiting: Res<Waiting>| {
                let count = cache.waiting_pipelines().count();
                waiting.0.store(count, Ordering::Relaxed);
            },
        );
    }
}

fn spawn(mut commands: Commands, old: Query<Entity, With<Curtain>>) {
    for curtain in &old {
        commands.entity(curtain).despawn();
    }
    commands.spawn((
        Curtain,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::BLACK),
        GlobalZIndex(100),
    ));
}

fn rehearse(
    mut commands: Commands,
    ready: Res<Ready>,
    curtains: Query<(), Added<Curtain>>,
    old: Query<Entity, With<Rehearsal>>,
    eye: Single<Entity, With<Eye>>,
    (pieces, bones, stock): (Res<Pieces>, Res<Bones>, Res<Stock>),
) {
    if ready.0 {
        for entity in &old {
            commands.entity(entity).despawn();
        }
    } else if !curtains.is_empty() && old.is_empty() {
        let bones = [(&bones.0, &bones.1)];
        for (mesh, material) in pieces.all().chain(bones).chain(stock.all()) {
            commands.spawn((
                Rehearsal,
                ChildOf(*eye),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(0.0, 0.0, -4.0).with_scale(Vec3::splat(0.05)),
                NoFrustumCulling,
            ));
        }
    }
}

fn watch(
    mut ready: ResMut<Ready>,
    waiting: Res<Waiting>,
    fighters: Query<(), With<Animator>>,
    arenas: Query<(), With<Landmark>>,
    later: Query<&Mesh3d, With<Rehearsal>>,
    server: Res<AssetServer>,
    mut calm: Local<u32>,
) {
    if ready.0 {
        *calm = 0;
        return;
    }
    // Meshes made by the program are not known to the server, and a missing file must not wait forever.
    let missing = |mesh: &Mesh3d| {
        server
            .get_load_state(&mesh.0)
            .is_some_and(|s| s.is_loading())
    };
    let loaded = fighters.count() == 2 && !arenas.is_empty() && !later.iter().any(missing);
    *calm = if loaded && waiting.0.load(Ordering::Relaxed) == 0 {
        *calm + 1
    } else {
        0
    };
    ready.0 = *calm >= CALM;
}

fn lift(
    mut commands: Commands,
    ready: Res<Ready>,
    time: Res<Time<Real>>,
    mut curtains: Query<(Entity, &mut BackgroundColor), With<Curtain>>,
) {
    for (entity, mut color) in &mut curtains {
        if ready.0 {
            let alpha = color.0.alpha() - time.delta_secs() * 2.5;
            if alpha > 0.0 {
                color.0.set_alpha(alpha);
            } else {
                commands.entity(entity).despawn();
            }
        }
    }
}
