//! NVIDIA DLSS on RTX cards, as edge smoothing (DLAA): it learns from earlier pictures and keeps
//! fine edges calm. It works at the size the scene is drawn in; the game's own upscaler enlarges
//! the picture as with the other kinds of smoothing. DLSS's own enlarging is not used: the depth
//! blur, ambient occlusion and contact shadows of the engine do not yet work with it.
//!
//! Only with the cargo feature `dlss`, which needs NVIDIA's DLSS SDK at build time (see
//! `docs/DLSS.md`). Without it, or on other cards, nothing here does anything and the game smooths
//! edges with SMAA or TAA.

use bevy::prelude::*;

/// Our project at NVIDIA: DLSS asks for a fixed id.
#[cfg(feature = "dlss")]
const PROJECT: &str = "30008a5d-388d-4c15-88cd-eceb4f791da2";

/// Must be added before the engine's plugins.
pub fn before_engine(app: &mut App) {
    #[cfg(feature = "dlss")]
    {
        use bevy::anti_alias::dlss::DlssProjectId;
        use bevy::asset::uuid::Uuid;
        app.insert_resource(DlssProjectId(Uuid::parse_str(PROJECT).expect("a valid id")));
    }
    #[cfg(not(feature = "dlss"))]
    let _ = app;
}

/// Finds out whether DLSS works, and resets its memory at cuts.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, find)
        .add_systems(PostUpdate, cut.before(TransformSystems::Propagate));
}

fn find(world: &mut World) {
    #[cfg(feature = "dlss")]
    {
        use bevy::anti_alias::dlss::DlssSuperResolutionSupported;
        let ready = world.contains_resource::<DlssSuperResolutionSupported>();
        info!(
            "DLSS {}",
            if ready { "works" } else { "does not work here" }
        );
        crate::optics::set_dlss_ready(ready);
    }
    #[cfg(not(feature = "dlss"))]
    let _ = world;
}

/// Adds DLSS to the camera.
#[allow(unused_variables)]
pub fn insert(camera: &mut EntityCommands) {
    #[cfg(feature = "dlss")]
    {
        use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
        use bevy::anti_alias::dlss::{Dlss, DlssPerfQualityMode, DlssSuperResolutionFeature};
        camera.insert((
            Dlss::<DlssSuperResolutionFeature> {
                perf_quality_mode: DlssPerfQualityMode::Dlaa,
                ..default()
            },
            // DLSS softens a little; this brings back the edges of armour and faces.
            ContrastAdaptiveSharpening {
                enabled: true,
                sharpening_strength: 0.35,
                ..default()
            },
        ));
    }
}

/// Removes DLSS from the camera.
#[allow(unused_variables)]
pub fn remove(camera: &mut EntityCommands) {
    #[cfg(feature = "dlss")]
    {
        use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
        use bevy::anti_alias::dlss::Dlss;
        camera.remove::<(Dlss, ContrastAdaptiveSharpening)>();
    }
}

/// A jump of the camera is a cut: the earlier pictures must not bleed into the new view.
#[allow(clippy::type_complexity)]
fn cut(
    #[cfg(feature = "dlss")] mut camera: Query<
        (
            &GlobalTransform,
            &Transform,
            Option<&mut bevy::anti_alias::taa::TemporalAntiAliasing>,
            Option<&mut bevy::anti_alias::dlss::Dlss>,
        ),
        With<crate::stage::Eye>,
    >,
    #[cfg(not(feature = "dlss"))] mut camera: Query<
        (
            &GlobalTransform,
            &Transform,
            Option<&mut bevy::anti_alias::taa::TemporalAntiAliasing>,
        ),
        With<crate::stage::Eye>,
    >,
) {
    let Ok(found) = camera.single_mut() else {
        return;
    };
    #[cfg(feature = "dlss")]
    let (before, now, taa, dlss) = found;
    #[cfg(not(feature = "dlss"))]
    let (before, now, taa) = found;
    // Last picture's place against this picture's, before it is worked out again.
    let jumped = before.translation().distance(now.translation) > 0.6;
    if !jumped {
        return;
    }
    if let Some(mut taa) = taa {
        taa.reset = true;
    }
    #[cfg(feature = "dlss")]
    if let Some(mut dlss) = dlss {
        dlss.reset = true;
    }
}
