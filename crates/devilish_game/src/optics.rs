//! Light and lens: reflections of the arena, soft contact shadows, light shafts and depth blur.
//!
//! An arena asks for them with `optics` in its file. How much of it is drawn depends on the chosen
//! quality. The reflections are a picture of the arena in all directions, `arenas/<id>.probe`,
//! taken with `--arena ID --probe FILE`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::GltfMaterialName;
use bevy::light::{
    CascadeShadowConfigBuilder, EnvironmentMapLight, FogVolume, GeneratedEnvironmentMapLight,
    NotShadowCaster, PointLightShadowMap, VolumetricFog, VolumetricLight,
};
use bevy::pbr::{
    ContactShadows, DistanceFog, ScreenSpaceAmbientOcclusion,
    ScreenSpaceAmbientOcclusionQualityLevel,
};
use bevy::post_process::bloom::Bloom;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::post_process::effect_stack::Vignette;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    TextureViewDimension,
};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use serde::Deserialize;

use crate::arena::{Fire, Flare, Landmark, Scenery, Venue};
use crate::bridge::{AssetFolder, Fleeting, Match};
use crate::cli::Options;
use crate::flow::Flow;
use crate::loading::Ready;
use crate::quit::Leave;
use crate::save::{Quality, Save, Smoothing};
use crate::stage::Aim;
use crate::stage::Eye;

/// Edge of the probe in pixels.
const PROBE: u32 = 256;
/// Bytes of one side: four half floats per pixel.
const SIDE: usize = (PROBE * PROBE * 8) as usize;
/// Frames for each side, so that lights, shadows and fire follow the camera.
const SETTLE: u32 = 36;
/// Where the probe stands: between the fighters, at the height of the chest.
const STAND: Vec3 = Vec3::new(0.0, 1.3, 0.6);

/// Set once DLSS has been found to work on this machine.
static DLSS: AtomicBool = AtomicBool::new(false);

/// True if DLSS works here: an NVIDIA RTX card, Vulkan, and a build with the `dlss` feature.
pub fn dlss_ready() -> bool {
    DLSS.load(Ordering::Relaxed)
}

/// Records whether DLSS works here.
#[cfg_attr(not(feature = "dlss"), allow(dead_code))]
pub fn set_dlss_ready(ready: bool) {
    DLSS.store(ready, Ordering::Relaxed);
}

/// The edge smoothing in use: what was chosen, if it works here. Probes always use SMAA. Films
/// use SMAA too, or DLSS when it was chosen and works: the marketing media are filmed with DLSS
/// (`tools/media/shoot.py`), which keeps hair, chains and feathers calm.
pub fn smoothing(save: &Save, options: &Options) -> Smoothing {
    match save.settings.smoothing {
        _ if options.probe.is_some() => Smoothing::Smaa,
        Smoothing::Dlss if !dlss_ready() => Smoothing::Smaa,
        Smoothing::Dlss => Smoothing::Dlss,
        _ if options.film.is_some() => Smoothing::Smaa,
        chosen => chosen,
    }
}

/// True if fast movements blur: chosen, not calm, and on high or ultra quality.
pub fn blurs(save: &Save, options: &Options) -> bool {
    let set = &save.settings;
    set.motion_blur && !set.calm && set.quality >= Quality::High && options.probe.is_none()
}

/// Part of a picture at 60 a second during which movement blurs.
const SHUTTER: f32 = 0.4;

/// The blur of the engine follows the movement of one picture: with fewer pictures a second it
/// would grow long. A shorter shutter keeps it as long as at 60 pictures a second.
fn steady_blur(time: Res<Time>, mut blurs: Query<&mut MotionBlur>, mut pace: Local<f32>) {
    let delta = time.delta_secs().clamp(1.0 / 240.0, 0.25);
    *pace = if *pace == 0.0 {
        delta
    } else {
        *pace + (delta - *pace) * 0.1
    };
    for mut blur in &mut blurs {
        let wanted = shutter(*pace);
        if (blur.shutter_angle - wanted).abs() > 0.01 {
            blur.shutter_angle = wanted;
        }
    }
}

/// Shutter for pictures that take `pace` seconds.
fn shutter(pace: f32) -> f32 {
    (SHUTTER * (1.0 / 60.0) / pace).min(SHUTTER)
}

/// What an arena wants to look like.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Optics {
    /// Strength of the reflections and of the light from all around.
    reflections: f32,
    /// Number of the beam that draws shafts into the haze, colour of the haze and its density.
    shafts: Option<(usize, (f32, f32, f32), f32)>,
    /// Aperture of the lens: a small number blurs the background more.
    aperture: f32,
    /// Contrast and strength of the colours, 1 leaves them alone.
    grade: (f32, f32),
    /// Brightness of the plain light in front of the fighters, 1 is as in other arenas.
    pub key: f32,
    /// Material of the floor and its roughness: a small number makes it look wet.
    pub floor: (String, f32),
    /// Share of the floor under water.
    #[serde(default)]
    pub water: f32,
}

/// The haze in which shafts of light are visible.
#[derive(Component)]
struct Haze;

/// Applies what the arena wants and the quality allows.
pub fn plugin(app: &mut App) {
    // The depth blur of the engine frays the edges of bodies: ours takes its place.
    if let Some(shaders) = app.world().get_resource::<EmbeddedAssetRegistry>() {
        shaders.insert_asset(
            "dof.wesl".into(),
            Path::new("bevy_post_process/dof/dof.wesl"),
            include_bytes!("../../../assets/shaders/lens.wesl").as_slice(),
        );
    }
    app.add_systems(
        Update,
        (
            tune,
            steady_blur,
            torches,
            polish,
            focus.run_if(resource_exists::<Venue>),
        )
            .chain()
            .after(crate::stage::follow),
    )
    .add_systems(
        PostUpdate,
        probe
            .before(TransformSystems::Propagate)
            .before(bevy::camera::CameraUpdateSystems)
            .run_if(|options: Res<Options>| options.probe.is_some()),
    );
}

/// Reads a probe: six sides after another, half floats.
fn cube(path: &Path) -> Option<Image> {
    let data = std::fs::read(path).ok()?;
    if data.len() != 6 * SIDE {
        warn!("{}: not a probe", path.display());
        return None;
    }
    let size = Extent3d {
        width: PROBE,
        height: PROBE,
        depth_or_array_layers: 6,
    };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    Some(image)
}

type Everything = (
    TemporalAntiAliasing,
    TemporalJitter,
    MipBias,
    MotionBlur,
    MotionVectorPrepass,
    ScreenSpaceAmbientOcclusion,
    ContactShadows,
    DepthPrepass,
    NormalPrepass,
    VolumetricFog,
    DepthOfField,
    ColorGrading,
);

/// Sets up the camera and the lights for an arena or after a change of the quality.
fn tune(
    mut commands: Commands,
    venue: Option<Res<Venue>>,
    save: Res<Save>,
    options: Res<Options>,
    folder: Res<AssetFolder>,
    camera: Single<Entity, With<Eye>>,
    mut beams: Query<(Entity, &Flare, &mut DirectionalLight)>,
    haze: Query<Entity, With<Haze>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Option<(Quality, Smoothing, bool)>>,
) {
    let Some(venue) = venue else { return };
    let quality = save.settings.quality;
    let (smoothing, blurs) = (smoothing(&save, &options), blurs(&save, &options));
    let wanted = (quality, smoothing, blurs);
    if last.replace(wanted) == Some(wanted) && !venue.is_changed() {
        return;
    }
    for (entity, _, mut light) in &mut beams {
        light.contact_shadows_enabled = false;
        commands.entity(entity).remove::<VolumetricLight>();
    }
    for entity in &haze {
        commands.entity(entity).despawn();
    }
    // The fires stand far away: nobody sees the pixels of their shadows.
    commands.insert_resource(PointLightShadowMap {
        size: if quality == Quality::Ultra { 1024 } else { 512 },
    });
    let mut camera = commands.entity(*camera);
    camera.remove::<Everything>().remove::<Smaa>();
    crate::upscale::remove(&mut camera);
    match smoothing {
        Smoothing::Smaa => {
            camera.insert(Smaa {
                preset: match quality {
                    Quality::Low => SmaaPreset::Medium,
                    Quality::Ultra => SmaaPreset::Ultra,
                    _ => SmaaPreset::High,
                },
            });
        }
        Smoothing::Taa => {
            camera.insert(TemporalAntiAliasing::default());
        }
        Smoothing::Dlss => crate::upscale::insert(&mut camera),
    }
    if blurs {
        // A short shutter: fast strikes smear, standing bodies stay sharp.
        camera.insert((
            MotionBlur {
                shutter_angle: SHUTTER,
                samples: if quality == Quality::Ultra { 3 } else { 2 },
            },
            DepthPrepass,
        ));
    }
    // Generated reflections would go on replacing the plain ones of the next arena.
    camera.remove::<GeneratedEnvironmentMapLight>();
    let Some(optics) = &venue.def.optics else {
        return;
    };
    if options.probe.is_some() || quality == Quality::Low {
        // Better reflections of a higher quality may still be in place.
        camera.insert(venue.def.surroundings(&mut images));
        return;
    }
    let (contrast, colour) = optics.grade;
    let global = ColorGradingGlobal {
        post_saturation: colour,
        ..default()
    };
    let section = ColorGradingSection {
        contrast,
        ..default()
    };
    let grading = ColorGrading::with_identical_sections(global, section);
    camera.insert(grading);
    let file = folder.0.join(format!("arenas/{}.probe", venue.id));
    if let Some(image) = cube(&file) {
        // The engine makes new textures only if there are none; it cannot write to the plain ones.
        camera
            .remove::<EnvironmentMapLight>()
            .insert(GeneratedEnvironmentMapLight {
                environment_map: images.add(image),
                intensity: optics.reflections,
                ..default()
            });
    }
    camera.insert(ContactShadows {
        linear_steps: if quality == Quality::Ultra { 16 } else { 8 },
        ..default()
    });
    for (_, flare, mut light) in &mut beams {
        light.contact_shadows_enabled = flare.main;
    }
    if quality == Quality::Medium {
        return;
    }
    camera.insert(ScreenSpaceAmbientOcclusion {
        quality_level: match quality {
            Quality::Ultra => ScreenSpaceAmbientOcclusionQualityLevel::High,
            _ => ScreenSpaceAmbientOcclusionQualityLevel::Medium,
        },
        ..default()
    });
    if let Some((number, (r, g, b), density)) = optics.shafts {
        camera.insert(VolumetricFog {
            ambient_intensity: 0.0,
            step_count: if quality == Quality::Ultra { 16 } else { 8 },
            jitter: 0.25,
            ..default()
        });
        commands.spawn((
            Scenery,
            Haze,
            FogVolume {
                fog_color: Color::srgb(r, g, b),
                density_factor: density,
                // The distance fog already darkens what is far away.
                absorption: 0.0,
                scattering_asymmetry: 0.6,
                light_intensity: 0.55,
                ..default()
            },
            // Behind the fighters: in front of them it would lie like a veil.
            Transform::from_xyz(0.0, 4.0, -11.2).with_scale(Vec3::new(40.0, 14.0, 19.6)),
        ));
        for (entity, flare, mut light) in &mut beams {
            if flare.number == number {
                light.shadow_maps_enabled = true;
                commands.entity(entity).insert((
                    VolumetricLight,
                    CascadeShadowConfigBuilder {
                        num_cascades: 2,
                        maximum_distance: 34.0,
                        first_cascade_far_bound: 12.0,
                        ..default()
                    }
                    .build(),
                ));
            }
        }
    }
}

/// The two fires next to the fighters cast shadows. On Ultra they also light the haze.
fn torches(
    mut commands: Commands,
    venue: Option<Res<Venue>>,
    save: Res<Save>,
    options: Res<Options>,
    mut fires: Query<(Entity, &Name, &mut PointLight, Has<VolumetricLight>), With<Fire>>,
) {
    let quality = save.settings.quality;
    let wanted = venue.is_some_and(|venue| venue.def.optics.is_some())
        && quality >= Quality::High
        && options.probe.is_none();
    for (entity, name, mut light, hazy) in &mut fires {
        let wanted = wanted
            && matches!(
                name.as_str(),
                "lamp_0" | "lamp_1" | "lamp_candle_0" | "lamp_candle_1"
            );
        if light.shadow_maps_enabled != wanted {
            light.shadow_maps_enabled = wanted;
        }
        let glows = wanted && quality == Quality::Ultra;
        if glows && !hazy {
            commands.entity(entity).insert(VolumetricLight);
        } else if hazy && !glows {
            commands.entity(entity).remove::<VolumetricLight>();
        }
    }
}

/// Lets light through the windows and leaves out shadows that nobody would see.
fn polish(
    mut commands: Commands,
    venue: Option<Res<Venue>>,
    floors: Query<Entity, Added<Landmark>>,
    children: Query<&Children>,
    surfaces: Query<&GltfMaterialName>,
) {
    if venue.is_none_or(|venue| venue.def.optics.is_none()) {
        return;
    }
    for floor in &floors {
        for part in children.iter_descendants(floor).chain([floor]) {
            let Ok(name) = surfaces.get(part) else {
                continue;
            };
            if name.0.starts_with("Glass")
                || ["Moon", "OldIce", "LavaFall", "Coal", "BowlTrim"].contains(&name.0.as_str())
            {
                commands.entity(part).insert(NotShadowCaster);
            }
        }
    }
}

/// Keeps the fighters sharp and blurs what is far behind them.
fn focus(
    mut commands: Commands,
    venue: Res<Venue>,
    save: Res<Save>,
    fight: Res<Match>,
    aim: Res<Aim>,
    flow: Res<Flow>,
    options: Res<Options>,
    camera: Single<(Entity, &Transform, Option<&mut DepthOfField>), With<Eye>>,
) {
    let (entity, place, lens) = camera.into_inner();
    let Some(optics) = &venue.def.optics else {
        return;
    };
    if save.settings.quality < Quality::High || options.probe.is_some() || options.empty {
        return;
    }
    let bodies = [0, 1].map(|who| fight.position(who, 0.0) + Vec3::Y);
    let nearest = bodies
        .map(|body| (body - place.translation).dot(*place.forward()))
        .into_iter()
        .fold(f32::MAX, f32::min)
        .max(1.0);
    let distance = aim.0.unwrap_or(nearest);
    // Film scenes and menus use a wider aperture than the fight.
    let close = flow.in_menus() || aim.0.is_some();
    let stops = optics.aperture * if close { 0.55 } else { 1.0 };
    let wanted = DepthOfField {
        mode: if save.settings.quality == Quality::Ultra {
            DepthOfFieldMode::Bokeh
        } else {
            DepthOfFieldMode::Gaussian
        },
        focal_distance: distance,
        aperture_f_stops: stops,
        max_circle_of_confusion_diameter: 24.0,
        max_depth: 40.0,
        ..default()
    };
    match lens {
        Some(mut lens) => *lens = wanted,
        None => {
            commands.entity(entity).insert(wanted);
        }
    }
}

/// Directions of the sides and what is up there, in the order of the graphics card.
const SIDES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::NEG_Z, Vec3::Y),
    (Vec3::Z, Vec3::Y),
];

/// Limits half floats to 32: tiny glints on the floor would sparkle in every reflection.
fn tame(data: &[u8]) -> Vec<u8> {
    const MOST: u16 = 0x5000;
    // Positive half floats sort like whole numbers.
    data.as_chunks::<2>()
        .0
        .iter()
        .flat_map(|pair| u16::from_le_bytes(*pair).min(MOST).to_le_bytes())
        .collect()
}

/// Sides of the probe that have arrived.
#[derive(Resource, Default)]
struct Collected(Vec<Vec<u8>>);

/// Takes the picture for `--probe`: the camera looks in six directions, one after another.
fn probe(
    mut commands: Commands,
    ready: Res<Ready>,
    camera: Single<
        (
            Entity,
            &mut Transform,
            &mut Projection,
            &mut RenderTarget,
            &mut Tonemapping,
        ),
        With<Eye>,
    >,
    mut images: ResMut<Assets<Image>>,
    collected: Option<Res<Collected>>,
    mut others: Query<&mut Visibility, (With<PointLight>, With<Fleeting>)>,
    mut frame: Local<u32>,
    mut image: Local<Handle<Image>>,
) {
    if !ready.0 {
        return;
    }
    let (entity, mut place, mut lens, mut target, mut tone) = camera.into_inner();
    if *frame == 0 {
        let mut fresh = Image::new_target_texture(PROBE, PROBE, TextureFormat::Rgba16Float, None);
        fresh.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        *image = images.add(fresh);
        *target = RenderTarget::Image(image.clone().into());
        *tone = Tonemapping::None;
        // The lens must not add anything, and the fog is drawn again in front of the reflection.
        commands
            .entity(entity)
            .remove::<(Bloom, Vignette, DistanceFog, Smaa)>();
        commands.init_resource::<Collected>();
        // The window still needs a camera, or the displays would be in the picture.
        commands.spawn((
            Camera2d,
            Msaa::Off,
            Camera {
                order: 1,
                ..default()
            },
        ));
        // The lights of the fighters are not part of the arena.
        for mut light in &mut others {
            *light = Visibility::Hidden;
        }
    }
    let done = collected.map_or(0, |sides| sides.0.len());
    if done == 6 {
        return;
    }
    *lens = Projection::Perspective(PerspectiveProjection {
        fov: std::f32::consts::FRAC_PI_2,
        aspect_ratio: 1.0,
        ..default()
    });
    let (ahead, up) = SIDES[done];
    *place = Transform::from_translation(STAND).looking_to(ahead, up);
    *frame += 1;
    if *frame <= SETTLE {
        return;
    }
    *frame = 1;
    commands.spawn(Readback::texture(image.clone())).observe(
        |side: On<ReadbackComplete>,
         mut commands: Commands,
         options: Res<Options>,
         mut leave: MessageWriter<Leave>,
         mut sides: ResMut<Collected>| {
            commands.entity(side.entity).despawn();
            if sides.0.len() == 6 {
                return;
            }
            sides.0.push(tame(&side.data));
            if sides.0.len() == 6 {
                let file = options.probe.clone().unwrap_or_default();
                match std::fs::write(&file, sides.0.concat()) {
                    Ok(()) => info!("probe saved to {}", file.display()),
                    Err(error) => error!("cannot write {}: {error}", file.display()),
                }
                leave.write(Leave);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_stays_as_long_with_fewer_pictures() {
        assert_eq!(shutter(1.0 / 60.0), SHUTTER);
        assert_eq!(shutter(1.0 / 144.0), SHUTTER);
        // Half the pictures, half the shutter: the smear covers the same time.
        assert!((shutter(1.0 / 30.0) - SHUTTER / 2.0).abs() < 1e-6);
    }
}
