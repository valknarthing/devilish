//! Leaving the game.
//!
//! Some graphics drivers crash if the program ends while they still compile shaders, which
//! happens in the background. So the game waits for them, but not for long.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp};
use bevy::window::WindowCloseRequested;

/// Seconds to wait at most.
const PATIENCE: f32 = 4.0;

/// Asks the game to end.
#[derive(Message)]
pub struct Leave;

/// Number of shaders that are being compiled.
#[derive(Resource, Clone, Default)]
struct Busy(Arc<AtomicUsize>);

/// Ends the game properly.
pub fn plugin(app: &mut App) {
    let busy = Busy::default();
    app.add_message::<Leave>()
        .insert_resource(busy.clone())
        .add_systems(Last, leave);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(busy).add_systems(Render, count);
    }
}

fn count(cache: Res<PipelineCache>, busy: Res<Busy>) {
    busy.0
        .store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

fn leave(
    mut wishes: MessageReader<Leave>,
    mut closed: MessageReader<WindowCloseRequested>,
    time: Res<Time<Real>>,
    busy: Res<Busy>,
    mut waited: Local<Option<f32>>,
    mut windows: Query<&mut Window>,
    mut exit: MessageWriter<AppExit>,
) {
    if wishes.read().count() + closed.read().count() > 0 && waited.is_none() {
        *waited = Some(0.0);
        for mut window in &mut windows {
            window.visible = false;
        }
        // Looks at the counter in the next frame, when it is up to date.
        return;
    }
    if let Some(waited) = &mut *waited {
        *waited += time.delta_secs();
        if busy.0.load(Ordering::Relaxed) == 0 || *waited > PATIENCE {
            exit.write(AppExit::Success);
        }
    }
}
