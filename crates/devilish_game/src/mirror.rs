//! Floors that mirror what stands on them.
//!
//! A second camera looks at the arena from below the floor and draws a small picture without
//! shadows. The floor shows it, clearly in puddles and blurred where the stone is rough.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::gltf::GltfMaterialName;
use bevy::math::reflection_matrix;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::shader::ShaderRef;

use crate::arena::{Flare, Landmark, Scenery, Venue, Weather};
use crate::cli::Options;
use crate::save::{Quality, Save};
use crate::stage::Eye;

/// What the mirror sees: everything but the floor, with lights of its own.
const LAYER: usize = 2;

/// Material of the floors, see `floor.wesl`.
type Floor = ExtendedMaterial<StandardMaterial, Wet>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Wet {
    /// Strength of the mirror image, share under water, roughness of the dry floor, rain.
    #[uniform(100)]
    look: Vec4,
    #[texture(101)]
    #[sampler(102)]
    mirror: Handle<Image>,
}

impl MaterialExtension for Wet {
    fn fragment_shader() -> ShaderRef {
        "shaders/floor.wesl".into()
    }
}

/// The camera below the floor and its picture.
#[derive(Component)]
struct Mirror(Handle<Image>);

/// Lights the mirror like the beam with this number, but without shadows.
#[derive(Component)]
struct Twin(usize);

/// Adds the mirror.
pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Floor>::default())
        .add_systems(Startup, spawn)
        .add_systems(Update, (lay, light, measure, share).chain())
        .add_systems(
            PostUpdate,
            reflect
                .before(TransformSystems::Propagate)
                .before(bevy::camera::CameraUpdateSystems),
        );
}

fn picture(size: UVec2) -> Image {
    Image::new_target_texture(size.x, size.y, TextureFormat::Rgba16Float, None)
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = images.add(picture(UVec2::splat(16)));
    commands.spawn((
        Mirror(image.clone()),
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            // In a mirror left and right are swapped, and with them front and back of all faces.
            invert_culling: true,
            ..default()
        },
        RenderTarget::Image(image.into()),
        Projection::Perspective(PerspectiveProjection::default()),
        Hdr,
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(LAYER),
    ));
}

/// Gives a new floor its material.
fn lay(
    mut commands: Commands,
    venue: Option<Res<Venue>>,
    mirror: Single<&Mirror>,
    grounds: Query<Entity, Added<Landmark>>,
    children: Query<&Children>,
    surfaces: Query<(&MeshMaterial3d<StandardMaterial>, &GltfMaterialName)>,
    materials: Res<Assets<StandardMaterial>>,
    mut floors: ResMut<Assets<Floor>>,
) {
    let Some(venue) = venue else { return };
    let Some(optics) = &venue.def.optics else {
        return;
    };
    let rain = venue
        .def
        .air
        .iter()
        .any(|(kind, _)| matches!(kind, Weather::Rain));
    for ground in &grounds {
        for part in children.iter_descendants(ground).chain([ground]) {
            if let Ok((surface, name)) = surfaces.get(part)
                && name.0 == optics.floor.0
                && let Some(base) = materials.get(&surface.0)
            {
                let mut base = base.clone();
                base.perceptual_roughness = optics.floor.1;
                let extension = Wet {
                    look: Vec4::new(0.0, optics.water, optics.floor.1, f32::from(u8::from(rain))),
                    mirror: mirror.0.clone(),
                };
                commands
                    .entity(part)
                    .remove::<MeshMaterial3d<StandardMaterial>>()
                    .insert((
                        MeshMaterial3d(floors.add(Floor { base, extension })),
                        RenderLayers::layer(0),
                    ));
            }
        }
    }
}

/// Layers of what appears in the picture and in the mirror. Things that live for a single picture
/// need it from the start, everything else gets it from [`share`].
pub fn both() -> RenderLayers {
    RenderLayers::from_layers(&[0, LAYER])
}

/// Everything else can be seen in the mirror.
fn share(
    mut commands: Commands,
    new: Query<
        Entity,
        (
            Or<(Added<Mesh3d>, Added<PointLight>)>,
            Without<RenderLayers>,
        ),
    >,
) {
    for entity in &new {
        commands.entity(entity).try_insert(both());
    }
}

/// Copies the beams, which would draw all their shadows a second time.
fn light(
    mut commands: Commands,
    beams: Query<(&Flare, &DirectionalLight, &Transform), Without<Twin>>,
    mut twins: Query<(&Twin, &mut DirectionalLight), Without<Flare>>,
    new: Query<(&Flare, &DirectionalLight, &Transform), Added<Flare>>,
) {
    for (flare, light, place) in &new {
        commands.spawn((
            Scenery,
            Twin(flare.number),
            DirectionalLight {
                shadow_maps_enabled: false,
                contact_shadows_enabled: false,
                ..*light
            },
            *place,
            RenderLayers::layer(LAYER),
        ));
    }
    for (twin, mut light) in &mut twins {
        if let Some((_, beam, _)) = beams.iter().find(|(flare, ..)| flare.number == twin.0) {
            light.illuminance = beam.illuminance;
        }
    }
}

/// Turns the mirror on and off and keeps the size of its picture.
fn measure(
    save: Res<Save>,
    options: Res<Options>,
    venue: Option<Res<Venue>>,
    eye: Single<&Camera, (With<Eye>, Without<Mirror>)>,
    mirror: Single<(&Mirror, &mut Camera)>,
    mut images: ResMut<Assets<Image>>,
    mut floors: ResMut<Assets<Floor>>,
    mut last: Local<(UVec2, f32)>,
) {
    let (mirror, mut camera) = mirror.into_inner();
    let share = match save.settings.quality {
        Quality::Low | Quality::Medium => 0.0,
        Quality::High => 0.33,
        Quality::Ultra => 0.6,
    };
    let wanted = share > 0.0
        && options.probe.is_none()
        && venue.is_some_and(|venue| venue.def.optics.is_some());
    if camera.is_active != wanted {
        camera.is_active = wanted;
    }
    let size = eye.physical_target_size().unwrap_or(UVec2::ONE);
    let size = (size.as_vec2() * share).as_uvec2().max(UVec2::splat(16));
    let strength = f32::from(u8::from(wanted));
    let resized = last.0 != size;
    if resized {
        // Replacing an asset that exists cannot fail.
        let _ = images.insert(mirror.0.id(), picture(size));
        camera.set_changed();
    }
    *last = (size, strength);
    let stale: Vec<_> = floors
        .iter()
        .filter(|(_, floor)| resized || floor.extension.look.x != strength)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        // Also binds the new picture.
        if let Some(mut floor) = floors.get_mut(id) {
            floor.extension.look.x = strength;
        }
    }
}

/// Follows the camera on the other side of the floor.
fn reflect(
    mut commands: Commands,
    eye: Single<
        (
            &Transform,
            &Projection,
            Ref<DistanceFog>,
            Option<Ref<EnvironmentMapLight>>,
        ),
        (With<Eye>, Without<Mirror>),
    >,
    mirror: Single<(Entity, &mut Transform, &mut Projection), With<Mirror>>,
) {
    let (place, lens, fog, around) = eye.into_inner();
    let (entity, mut below, mut mirrored) = mirror.into_inner();
    let turned = Mat4::from_mat3a(reflection_matrix(Vec3::Y)) * place.to_matrix();
    *below = Transform::from_matrix(turned);
    if let Projection::Perspective(lens) = lens {
        // Cuts off what lies below the floor: the plane y = 0 as the camera sees it.
        let plane = turned.transpose() * Vec4::new(0.0, 1.0, 0.0, -0.005);
        *mirrored = Projection::Perspective(PerspectiveProjection {
            near_clip_plane: plane,
            ..lens.clone()
        });
    }
    if fog.is_changed() {
        commands.entity(entity).insert(DistanceFog::clone(&fog));
    }
    if let Some(around) = around.filter(|around| around.is_changed()) {
        commands
            .entity(entity)
            .insert(EnvironmentMapLight::clone(&around));
    }
}
