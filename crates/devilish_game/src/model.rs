//! Fighter models. Every pose is a function of the simulation state, so what you see and what
//! hits are always the same, also during hitstop and in replays.

use std::collections::HashMap;
use std::path::Path;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use devilish_sim::fighter::Fighter;
use devilish_sim::{Action, FighterDef};
use serde::Deserialize;

use crate::bridge::Match;

/// Seconds to blend from one clip to the next.
const FADE: f32 = 0.08;
/// Distance covered by one cycle of the walk and run clips, in millimetres.
const STRIDE: (f32, f32) = (1500.0, 2600.0);
/// Yaw of a fighter facing right. A little less than a profile, so the chest stays visible.
const YAW: f32 = 1.35;

/// Part of a clip that shows an attack.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    clip: String,
    from: f32,
    /// Moment of impact, shown on the first frame that can connect.
    hit: f32,
    to: f32,
}

/// Presentation of one fighter, from `assets/looks/<id>.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    model: String,
    strikes: HashMap<String, Strike>,
    moves: HashMap<String, String>,
}

impl Look {
    /// Reads the look of a fighter.
    pub fn load(assets: &Path, id: &str) -> Result<Self, String> {
        let path = assets.join("looks").join(format!("{id}.ron"));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let look: Self =
            ron::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        for strike in look.moves.values().chain([&"slash".to_string()]) {
            if !look.strikes.contains_key(strike) {
                return Err(format!("{}: unknown strike {strike}", path.display()));
            }
        }
        Ok(look)
    }

    fn strike(&self, id: &str) -> &Strike {
        &self.strikes[self.moves.get(id).map_or("slash", String::as_str)]
    }
}

/// The looks of both fighters.
#[derive(Resource)]
pub struct Looks(pub [Look; 2]);

/// Root of a fighter model. Its origin is between the feet.
#[derive(Component)]
pub struct Body {
    /// Player index.
    pub who: usize,
    /// Brightness after being hit, fades out.
    pub flash: f32,
    gltf: Handle<Gltf>,
}

/// Added when the model has appeared.
#[derive(Component)]
struct Animator {
    player: Entity,
    clips: HashMap<String, (AnimationNodeIndex, f32)>,
    materials: Vec<Handle<StandardMaterial>>,
}

/// A wing that folds and spreads.
#[derive(Component)]
struct Wing {
    who: usize,
    /// 1 for the left wing, -1 for the right one.
    side: f32,
    rest: Quat,
    spread: f32,
}

/// A clip and the time in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose<'a> {
    clip: &'a str,
    time: f32,
    /// Share of the crouching pose mixed in, 0 to 1.
    crouch: f32,
}

/// Shows the fighters of the running match.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(PreUpdate, add_mipmaps)
        .add_systems(Update, (bind, place, animate, flash, move_wings).chain());
}

fn spawn(mut commands: Commands, assets: Res<AssetServer>, looks: Res<Looks>) {
    for (who, look) in looks.0.iter().enumerate() {
        let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(look.model.clone()));
        commands.spawn((
            Body {
                who,
                flash: 0.0,
                gltf: assets.load(look.model.clone()),
            },
            WorldAssetRoot(scene),
        ));
    }
}

/// Connects a freshly loaded model with its clips.
fn bind(
    mut commands: Commands,
    bodies: Query<(Entity, &Body), Without<Animator>>,
    children: Query<&Children>,
    parts: Query<(Option<&Name>, &Transform, Has<AnimationPlayer>)>,
    surfaces: Query<&MeshMaterial3d<StandardMaterial>>,
    gltfs: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut players: Query<&mut AnimationPlayer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, body) in &bodies {
        let Some(gltf) = gltfs.get(&body.gltf) else {
            continue;
        };
        let found = children
            .iter_descendants(entity)
            .find(|&part| parts.get(part).is_ok_and(|(.., player)| player));
        let Some(player_entity) = found else { continue };
        let Ok(mut player) = players.get_mut(player_entity) else {
            continue;
        };
        let mut graph = AnimationGraph::new();
        let mut nodes = HashMap::new();
        for (name, handle) in &gltf.named_animations {
            let Some(clip) = clips.get(handle) else {
                continue;
            };
            let node = graph.add_clip(handle.clone(), 1.0, graph.root);
            player.play(node).pause().set_weight(0.0);
            nodes.insert(name.to_string(), (node, clip.duration()));
        }
        commands
            .entity(player_entity)
            .insert(AnimationGraphHandle(graphs.add(graph)));
        // Own materials, so that only the fighter who was hit flashes.
        let mut own: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>> = HashMap::new();
        for part in children.iter_descendants(entity) {
            if let Ok(surface) = surfaces.get(part)
                && let Some(material) = materials.get(&surface.0).cloned()
            {
                let copy = own
                    .entry(surface.0.id())
                    .or_insert_with(|| materials.add(material));
                commands.entity(part).insert(MeshMaterial3d(copy.clone()));
            }
            let side = match parts.get(part) {
                Ok((Some(name), ..)) if name.as_str() == "WingL" => 1.0,
                Ok((Some(name), ..)) if name.as_str() == "WingR" => -1.0,
                _ => continue,
            };
            if let Ok((_, transform, _)) = parts.get(part) {
                commands.entity(part).insert(Wing {
                    who: body.who,
                    side,
                    rest: transform.rotation,
                    spread: 0.0,
                });
            }
        }
        commands.entity(entity).insert(Animator {
            player: player_entity,
            clips: nodes,
            materials: own.into_values().collect(),
        });
    }
}

fn place(
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut bodies: Query<(&Body, &mut Transform)>,
) {
    for (body, mut transform) in &mut bodies {
        let facing = fight.sim.state.fighters[body.who].facing as f32;
        transform.translation = fight.position(body.who, fixed.overstep_fraction());
        transform.rotation.smooth_nudge(
            &Quat::from_rotation_y(YAW * facing),
            25.0,
            time.delta_secs(),
        );
    }
}

/// From `a` to `b` while `part` goes from 0 to 1.
fn ramp(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part.clamp(0.0, 1.0)
}

/// Time in a strike: the impact falls on frame `startup`.
fn strike_time(strike: &Strike, frame: f32, startup: f32, total: f32) -> f32 {
    if frame < startup {
        ramp(strike.from, strike.hit, frame / startup)
    } else {
        let rest = (total - startup).max(1.0);
        ramp(strike.hit, strike.to, (frame - startup) / rest)
    }
}

/// Chooses the pose. `clock` only drives breathing and swaying.
fn pose<'a>(fighter: &Fighter, def: &FighterDef, look: &'a Look, clock: f32) -> Pose<'a> {
    let frame = f32::from(fighter.frame);
    let at = |clip, time| Pose {
        clip,
        time,
        crouch: 0.0,
    };
    let travelled = (fighter.x * fighter.facing) as f32;
    let crouch = if fighter.ducking(def) { 1.0 } else { 0.0 };
    match fighter.action {
        Action::Idle | Action::Victory => at("idle", clock),
        // Steps follow the distance, so the feet do not slide.
        Action::Walk(_) => at("walk", travelled / STRIDE.0),
        Action::Dash(_) => at("run", travelled / STRIDE.1),
        Action::Crouch => at("crouch", 0.0),
        Action::JumpSquat(_) | Action::Land => Pose {
            crouch: 0.5,
            ..at("idle", clock)
        },
        Action::Jump => at("run", 0.2),
        Action::Block { .. } => Pose {
            crouch: crouch * 0.6,
            ..at("block", 0.2)
        },
        Action::BlockStun { time, .. } => Pose {
            crouch: crouch * 0.6,
            ..at("block", ramp(1.2, 2.2, frame / f32::from(time.max(1))))
        },
        Action::Breaker => at("block", 1.5),
        Action::Attack(i) => {
            let mv = &def.moves[i];
            let strike = look.strike(mv.clip.as_deref().unwrap_or(&mv.id));
            let total = f32::from(mv.total);
            let startup = mv.startup().map_or(total / 2.0, f32::from);
            Pose {
                crouch: crouch * 0.5,
                ..at(&strike.clip, strike_time(strike, frame, startup, total))
            }
        }
        Action::Throwing(i) => {
            let strike = look.strike("throwing");
            let times = def.moves[i].throw.map(|t| (t.release, t.total));
            let (release, total) = times.unwrap_or((15, 30));
            let time = strike_time(strike, frame, release.into(), total.into());
            at(&strike.clip, time)
        }
        Action::Held => at("hit", 0.9),
        Action::Tech => at("hit", ramp(0.8, 2.4, frame / 20.0)),
        Action::HitStun(time) => {
            let part = frame / f32::from(time.max(1));
            at(
                "hit",
                if part < 0.3 {
                    ramp(0.55, 1.1, part / 0.3)
                } else {
                    ramp(1.1, 2.4, (part - 0.3) / 0.7)
                },
            )
        }
        Action::Launched if fighter.vy > 0 => at("launch", ramp(0.0, 0.36, frame / 10.0)),
        Action::Launched => at("launch", ramp(0.6, 0.36, fighter.y as f32 / 700.0)),
        Action::Down | Action::Dead => at("launch", ramp(0.65, 1.5, frame / 24.0)),
        Action::GetUp => at("get_up", ramp(4.5, 6.0, frame / 22.0)),
        Action::Dazed => at("hit", 1.3 + 0.35 * (clock * 2.2).sin()),
    }
}

fn animate(
    fight: Res<Match>,
    looks: Res<Looks>,
    time: Res<Time>,
    bodies: Query<(&Body, &Animator)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (Body { who, .. }, animator) in &bodies {
        let Ok(mut player) = players.get_mut(animator.player) else {
            continue;
        };
        let fighter = &fight.sim.state.fighters[*who];
        // The players do not breathe in step.
        let clock = time.elapsed_secs() + *who as f32 * 0.7;
        let pose = pose(fighter, &fight.sim.defs[*who], &looks.0[*who], clock);
        let step = time.delta_secs() / FADE;
        for (name, &(node, duration)) in &animator.clips {
            let (target, seek) = match name.as_str() {
                // Squatting halfway through getting up doubles as the crouch.
                "get_up" if pose.clip == "crouch" => (1.0, Some(5.05)),
                "get_up" if pose.crouch > 0.0 => (pose.crouch, Some(5.05)),
                name if name == pose.clip => {
                    let time = match name {
                        "idle" => pose.time.rem_euclid(duration),
                        "walk" | "run" => pose.time.rem_euclid(1.0) * duration,
                        _ => pose.time.min(duration),
                    };
                    (1.0 - pose.crouch, Some(time))
                }
                _ => (0.0, None),
            };
            let Some(active) = player.animation_mut(node) else {
                continue;
            };
            let weight = active.weight();
            active.set_weight(weight + (target - weight).clamp(-step, step));
            if let Some(seek) = seek {
                active.seek_to(seek);
            }
        }
    }
}

fn flash(
    time: Res<Time>,
    mut bodies: Query<(&mut Body, &Animator)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (mut body, animator) in &mut bodies {
        if body.flash <= 0.0 {
            continue;
        }
        body.flash = (body.flash - time.delta_secs() * 7.0).max(0.0);
        for handle in &animator.materials {
            if let Some(mut material) = materials.get_mut(handle) {
                material.emissive = LinearRgba::rgb(1.0, 0.25, 0.08) * (body.flash * 0.35);
            }
        }
    }
}

/// Wings fold at rest, spread in the air and in attacks, and always move a little.
fn move_wings(fight: Res<Match>, time: Res<Time>, mut wings: Query<(&mut Wing, &mut Transform)>) {
    for (mut wing, mut transform) in &mut wings {
        let fighter = &fight.sim.state.fighters[wing.who];
        let target = match fighter.action {
            Action::Jump | Action::Launched | Action::Victory | Action::Breaker => 1.0,
            Action::Attack(_) | Action::Throwing(_) | Action::Dash(_) => 0.55,
            Action::HitStun(_) | Action::Dazed => 0.35,
            _ => 0.0,
        };
        wing.spread.smooth_nudge(&target, 9.0, time.delta_secs());
        let sway = (time.elapsed_secs() * 1.7).sin() * 0.05;
        let fold = ramp(1.15, 0.15, wing.spread) + sway;
        transform.rotation = wing.rest * Quat::from_rotation_y(fold * wing.side);
    }
}

/// Textures come without smaller versions and would flicker at a distance.
fn add_mipmaps(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    use bevy::image::{ImageFilterMode, ImageSampler};
    use bevy::render::render_resource::{TextureDimension, TextureFormat};
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let fits = |image: &Image| {
            let shape = &image.texture_descriptor;
            let side = image.width();
            shape.mip_level_count == 1
                && shape.dimension == TextureDimension::D2
                && matches!(
                    shape.format,
                    TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
                )
                && side == image.height()
                && side >= 256
                && side.is_power_of_two()
                && image.data.is_some()
        };
        if !images.get(*id).is_some_and(fits) {
            continue;
        }
        let Some(mut image) = images.get_mut(*id) else {
            continue;
        };
        let side = image.width() as usize;
        if let Some(data) = &mut image.data {
            append_mipmaps(data, side);
        }
        image.texture_descriptor.mip_level_count = side.ilog2() + 1;
        if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
            sampler.mipmap_filter = ImageFilterMode::Linear;
            sampler.anisotropy_clamp = 8;
        }
    }
}

/// Appends all smaller versions of a square RGBA image.
fn append_mipmaps(data: &mut Vec<u8>, mut side: usize) {
    let mut start = 0;
    while side > 1 {
        let half = side / 2;
        let next = data.len();
        data.reserve(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for channel in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        let pixel = (2 * y + dy) * side + 2 * x + dx;
                        u16::from(data[start + pixel * 4 + channel])
                    };
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                    data.push((sum / 4) as u8);
                }
            }
        }
        start = next;
        side = half;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_is_shown_on_the_first_active_frame() {
        let strike = Strike {
            clip: "jab".into(),
            from: 0.2,
            hit: 0.5,
            to: 1.0,
        };
        assert_eq!(strike_time(&strike, 0.0, 6.0, 20.0), 0.2);
        assert_eq!(strike_time(&strike, 6.0, 6.0, 20.0), 0.5);
        assert_eq!(strike_time(&strike, 20.0, 6.0, 20.0), 1.0);
    }

    #[test]
    fn mipmaps_average_four_pixels() {
        let mut data: Vec<u8> = [0, 40, 80, 120].iter().flat_map(|&v| [v; 4]).collect();
        append_mipmaps(&mut data, 2);
        assert_eq!(data.len(), 20);
        assert_eq!(data[16..], [60; 4]);
    }

    #[test]
    fn every_look_loads() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for entry in std::fs::read_dir(assets.join("fighters")).unwrap() {
            let path = entry.unwrap().path();
            let id = path.file_stem().unwrap().to_str().unwrap();
            let look = Look::load(&assets, id).unwrap();
            assert!(assets.join(&look.model).exists(), "{id}: model missing");
        }
    }
}
