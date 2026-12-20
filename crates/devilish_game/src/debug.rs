//! Development helpers. F1 shows boxes, Escape pauses, F3 steps one frame while paused.

use bevy::prelude::*;
use devilish_sim::{Action, Rect as SimRect};

use crate::bridge::{Match, to_scene};
use crate::cli::Options;
use crate::flow::{Flow, Mode};

#[derive(Resource)]
struct ShowBoxes(bool);

/// Adds the debug view.
pub fn plugin(app: &mut App) {
    let show = app
        .world()
        .get_resource::<Options>()
        .is_some_and(|options| options.boxes);
    app.insert_resource(ShowBoxes(show))
        .add_systems(Startup, always_in_front)
        .add_systems(
            Update,
            frame_rate.run_if(|options: Res<Options>| options.fps),
        )
        .add_systems(Update, (toggle, draw.run_if(wanted)));
}

fn wanted(show: Res<ShowBoxes>, flow: Res<Flow>) -> bool {
    let visible = flow.fighting() || flow.paused();
    visible && (show.0 || flow.mode == Mode::Training && flow.drill.boxes)
}

/// Reports average and worst frame every two seconds.
fn frame_rate(time: Res<Time<Real>>, window: Single<&Window>, mut frames: Local<Vec<f32>>) {
    frames.push(time.delta_secs());
    let sum: f32 = frames.iter().sum();
    if sum >= 2.0 {
        frames.sort_by(f32::total_cmp);
        let slow = frames[frames.len() * 99 / 100];
        info!(
            "{:.0} fps, 99% of frames under {:.1} ms, {}x{}",
            frames.len() as f32 / sum,
            slow * 1000.0,
            window.physical_width(),
            window.physical_height()
        );
        frames.clear();
    }
}

fn always_in_front(mut config: ResMut<GizmoConfigStore>) {
    let (config, _) = config.config_mut::<DefaultGizmoConfigGroup>();
    config.depth_bias = -1.0;
    config.line.width = 3.0;
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut show: ResMut<ShowBoxes>) {
    if keys.just_pressed(KeyCode::F1) {
        show.0 = !show.0;
    }
}

fn draw(fight: Res<Match>, mut gizmos: Gizmos) {
    let mut outline = |area: SimRect, color: Color| {
        let (min, max) = (
            to_scene(area.left, area.bottom),
            to_scene(area.right, area.top),
        );
        gizmos.rect((min + max) / 2.0, (max - min).truncate(), color);
    };
    let sim = &fight.sim;
    for (who, fighter) in sim.state.fighters.iter().enumerate() {
        let def = &sim.defs[who];
        // Blue can be hit, grey cannot, yellow is the space nobody else can enter.
        let color = if fighter.invincible(def) {
            Color::srgb(0.5, 0.5, 0.5)
        } else {
            Color::srgb(0.2, 0.6, 1.0)
        };
        for area in fighter.hurt_boxes(def) {
            outline(area, color);
        }
        outline(
            SimRect {
                left: fighter.x - def.push_half,
                right: fighter.x + def.push_half,
                bottom: fighter.y,
                top: fighter.y + 60,
            },
            Color::srgb(1.0, 0.9, 0.2),
        );
        for (_, _, area) in sim.hit_boxes(who) {
            outline(area, Color::srgb(1.0, 0.1, 0.1));
        }
        if let Action::Attack(index) = fighter.action
            && let Some(throw) = def.moves[index].throw
            && throw.active.contains(fighter.frame)
        {
            let reach = fighter.x + throw.range * fighter.facing;
            outline(
                SimRect {
                    left: fighter.x.min(reach),
                    right: fighter.x.max(reach),
                    bottom: 800,
                    top: 1200,
                },
                Color::srgb(0.2, 1.0, 0.3),
            );
        }
    }
    for projectile in &sim.state.projectiles {
        if let Some(area) = sim.projectile_box(projectile) {
            outline(area, Color::srgb(1.0, 0.1, 0.1));
        }
    }
}
