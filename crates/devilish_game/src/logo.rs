//! The logo of the menus. Its entrance plays on the title screen, then it moves to the beat of the
//! title theme.
//!
//! `tools/build_logo.sh` renders the layers, `assets/shaders/logo.wesl` puts them together.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::audio::Beat;
use crate::flow::{Flow, Screen};
use crate::loading::Ready;
use crate::save::Save;

/// Width of the logo divided by its height.
pub const SHAPE: f32 = 1000.0 / 720.0;
/// Seconds until the entrance is over.
const ENTRANCE: f32 = 4.2;

/// A node that shows the logo.
#[derive(Component)]
pub struct Emblem;

/// Layers of the logo and its motion.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Forged {
    /// Seconds since the entrance began, beat, 1 for a calm picture.
    #[uniform(0)]
    motion: Vec4,
    #[texture(1)]
    #[sampler(2)]
    thorns: Handle<Image>,
    #[texture(3)]
    word: Handle<Image>,
    #[texture(4)]
    glow: Handle<Image>,
}

impl UiMaterial for Forged {
    fn fragment_shader() -> ShaderRef {
        "shaders/logo.wesl".into()
    }
}

/// One material for all pages: it stays when a page is drawn again.
#[derive(Resource)]
pub struct Logo {
    material: Handle<Forged>,
    clock: f32,
    before: Option<Screen>,
}

/// Moves the logo.
pub fn plugin(app: &mut App) {
    app.add_plugins(UiMaterialPlugin::<Forged>::default())
        .add_systems(Startup, load)
        .add_systems(Update, animate);
}

fn load(mut commands: Commands, assets: Res<AssetServer>, mut materials: ResMut<Assets<Forged>>) {
    let layer = |name: &str| assets.load(format!("ui/logo_{name}.png"));
    let material = materials.add(Forged {
        motion: Vec4::ZERO,
        thorns: layer("thorns"),
        word: layer("word"),
        glow: layer("glow"),
    });
    commands.insert_resource(Logo {
        material,
        clock: 0.0,
        before: None,
    });
}

/// Gives new nodes their picture. Runs right after the pages are drawn, so that nothing flickers.
pub fn dress(
    mut commands: Commands,
    logo: Res<Logo>,
    new: Query<Entity, (With<Emblem>, Without<MaterialNode<Forged>>)>,
) {
    for node in &new {
        commands
            .entity(node)
            .insert(MaterialNode(logo.material.clone()));
    }
}

fn animate(
    mut logo: ResMut<Logo>,
    mut materials: ResMut<Assets<Forged>>,
    shown: Query<(), With<Emblem>>,
    flow: Res<Flow>,
    ready: Res<Ready>,
    save: Res<Save>,
    beat: Res<Beat>,
    time: Res<Time<Real>>,
) {
    let entered = logo.before != Some(flow.screen);
    logo.before = Some(flow.screen);
    if shown.is_empty() {
        return;
    }
    // The first frames after loading are long: the entrance must not jump.
    logo.clock += time.delta_secs().min(0.05);
    if flow.screen == Screen::Title {
        if entered || !ready.0 {
            logo.clock = 0.0;
        }
    } else {
        logo.clock = logo.clock.max(ENTRANCE);
    }
    if let Some(mut material) = materials.get_mut(&logo.material) {
        let calm = f32::from(u8::from(save.settings.calm));
        material.motion = Vec4::new(logo.clock, beat.level, calm, 0.0);
    }
}
