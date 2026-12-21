//! Effects of Damnations and stage kills. The choreographies are data, see [`Scene`].

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use devilish_sim::Phase;

use crate::bridge::{Fleeting, Match};
use crate::cli::{Gore, Options};
use crate::fx::{Bones, Layer, Particle, Particles, Piece, Pieces, grave_hand, whirl};
use crate::model::{Act, Animator, Body, Looks, Magic, Part, PartKind, Scene, current_scene};

/// Everything that a scene leaves behind. Removed before the next match.
#[derive(Component)]
struct Debris;

/// Flies, bounces and rolls.
#[derive(Component)]
struct Flying {
    velocity: Vec3,
    spin: Vec3,
    radius: f32,
    bloody: bool,
}

/// Grows out of the floor and stays.
#[derive(Component)]
struct Growing {
    due: f32,
    scale: Vec3,
}

/// Circles the victim.
#[derive(Component)]
struct Bat {
    phase: f32,
    radius: f32,
    height: f32,
    speed: f32,
    until: u16,
}

/// A hole in the floor with fire below.
#[derive(Component)]
struct Hole(u16, u16);

/// Meshes and materials of everything that flies around.
#[derive(Resource)]
pub struct Stock {
    bat: Handle<Mesh>,
    hole: Handle<Mesh>,
    night: Handle<StandardMaterial>,
    lava: Handle<StandardMaterial>,
}

impl Stock {
    /// Every shape with its material.
    pub fn all(&self) -> [(&Handle<Mesh>, &Handle<StandardMaterial>); 2] {
        [(&self.bat, &self.night), (&self.hole, &self.lava)]
    }
}

/// Shows finishers.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, stock).add_systems(
        Update,
        (perform, fly, grow, flutter, open)
            .chain()
            .after(crate::model::place)
            .before(crate::fx::fade)
            .run_if(resource_exists::<Looks>),
    );
}

fn surface(points: Vec<Vec3>, colors: Option<Vec<[f32; 4]>>) -> Mesh {
    let count = points.len() as u32;
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_computed_flat_normals();
    if let Some(colors) = colors {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    mesh.insert_indices(Indices::U32((0..count).collect()));
    mesh
}

/// Both wings of a bat, spread, 40 cm wide.
fn bat() -> Mesh {
    let mut points = Vec::new();
    for side in [1.0, -1.0] {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z) * 0.2;
        let (body, tail) = (p(0.0, 0.0, 0.25), p(0.0, 0.0, -0.3));
        let (joint, tip) = (p(0.45, 0.28, 0.25), p(1.0, 0.0, -0.1));
        let (low, rim) = (p(0.35, 0.05, -0.22), p(0.65, 0.08, -0.12));
        points.extend([
            body, joint, low, body, low, tail, joint, rim, low, joint, tip, rim,
        ]);
    }
    surface(points, None)
}

/// A jagged disc that glows in the middle.
fn hole() -> Mesh {
    const SIDES: usize = 22;
    let (mut points, mut colors) = (Vec::new(), Vec::new());
    let rim = |i: usize, size: f32| {
        let i = i % SIDES;
        let angle = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        let rough = 1.0 + 0.13 * (i as f32 * 2.3).sin() + 0.1 * (i as f32 * 5.1).cos();
        Vec3::new(angle.cos(), 0.0, -angle.sin()) * size * rough
    };
    let (hot, warm, dark) = (
        [9.0, 2.6, 0.35, 1.0],
        [2.6, 0.3, 0.02, 1.0],
        [0.004, 0.002, 0.002, 1.0],
    );
    for i in 0..SIDES {
        let (a, b) = (rim(i, 0.72), rim(i + 1, 0.72));
        let (c, d) = (rim(i, 1.0), rim(i + 1, 1.0));
        points.extend([Vec3::ZERO, a, b, a, c, d, a, d, b]);
        colors.extend([hot, warm, warm, warm, dark, dark, warm, dark, warm]);
    }
    surface(points, Some(colors))
}

fn stock(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |color: Color, rough: f32, glow: LinearRgba, unlit: bool| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: rough,
            emissive: glow,
            unlit,
            cull_mode: None,
            ..default()
        })
    };
    let none = LinearRgba::BLACK;
    commands.insert_resource(Stock {
        night: paint(Color::srgb(0.02, 0.012, 0.018), 0.8, none, false),
        lava: paint(Color::WHITE, 1.0, none, true),
        bat: meshes.add(bat()),
        hole: meshes.add(hole()),
    });
}

/// Who and where in the scene.
struct Cast {
    /// Loser: feet, hips and neck.
    feet: Vec3,
    hips: Vec3,
    neck: Vec3,
    /// Winner: chest and weapon or hand.
    chest: Vec3,
    hand: Vec3,
    facing: f32,
}

impl Cast {
    /// A point of the loser's body in any pose: 1 is the neck, 0 the hips, -1.6 the feet.
    fn body(&self, part: f32) -> Vec3 {
        self.hips + (self.neck - self.hips) * part
    }
}

/// True if a beat that falls on every `every`th frame of `from..to` came since the last picture.
fn due(last: u16, now: u16, (from, to): (u16, u16), every: u16) -> bool {
    (last.saturating_add(1).max(from)..now.saturating_add(1).min(to))
        .any(|frame| (frame - from).is_multiple_of(every))
}

fn perform(
    mut commands: Commands,
    time: Res<Time>,
    fight: Res<Match>,
    looks: Res<Looks>,
    options: Res<Options>,
    parts: Query<(Entity, &Part, &GlobalTransform)>,
    bodies: Query<(&Body, &Transform, &GlobalTransform, &Animator)>,
    places: Query<&GlobalTransform>,
    children: Query<&Children>,
    skins: Query<(&Mesh3d, &MeshMaterial3d<crate::model::Surface>)>,
    old: Query<Entity, With<Debris>>,
    stores: (Res<Stock>, Res<Bones>, Res<Pieces>),
    mut particles: ResMut<Particles>,
    mut before: Local<u16>,
    mut flight: Local<Vec3>,
) {
    let (stock, bones, pieces) = stores;
    let Some((winner, scene, frame)) = current_scene(&fight.sim, &looks) else {
        if *before > 0 {
            for entity in &old {
                commands.entity(entity).despawn();
            }
        }
        *before = 0;
        return;
    };
    let last = std::mem::replace(&mut *before, frame);
    let mut cast = Cast {
        feet: fight.position(1 - winner, 1.0),
        hips: fight.position(1 - winner, 1.0) + Vec3::Y,
        neck: fight.position(1 - winner, 1.0) + Vec3::Y * 1.5,
        chest: fight.position(winner, 1.0) + Vec3::Y * 1.3,
        hand: fight.position(winner, 1.0) + Vec3::Y * 1.3,
        facing: fight.sim.state.fighters[winner].facing as f32,
    };
    // Bones are known from the last frame and the body has moved on.
    let mut ahead = Vec3::ZERO;
    for (body, transform, shown, animator) in &bodies {
        if body.who == winner {
            cast.chest = transform.translation + Vec3::Y * 1.3;
        } else {
            cast.feet = transform.translation;
            ahead = transform.translation - shown.translation();
            if let Ok(hips) = places.get(animator.hips) {
                cast.hips = hips.translation() + ahead;
            }
        }
    }
    let mut head = None;
    for (entity, part, place) in &parts {
        match part.kind {
            PartKind::LooseHead if part.who != winner => {
                cast.neck = place.translation() - place.up() * 0.17 + ahead;
                let mut place = place.compute_transform();
                place.translation += ahead;
                head = Some((entity, place));
            }
            PartKind::Weapon if part.who == winner => {
                let (_, length) = looks.0[winner].weapon;
                cast.hand = place.transform_point(Vec3::Y * length * 0.8);
            }
            _ => {}
        }
    }
    let seconds = |from: u16| f32::from(frame.saturating_sub(from)) / 60.0;
    let delta = time.delta_secs();
    let gore = options.gore;
    let mut throw = |mesh: &Handle<Mesh>,
                     material: &Handle<StandardMaterial>,
                     place: Transform,
                     flying: Flying| {
        commands.spawn((
            Fleeting,
            Debris,
            flying,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            place,
        ));
    };
    let along = Vec3::new(cast.facing, 0.5, 0.0);
    let mut holes = Vec::new();
    let mut hands = Vec::new();
    let mut crystals = Vec::new();
    let mut bats = Vec::new();
    let mut takes_head = false;
    for &(from, to, act) in &scene.acts {
        let starts = last < from && frame >= from;
        // Screenshots jump ahead: old sparks must not all fly at once.
        let fresh = starts && frame < from + 20;
        let runs = (from..to).contains(&frame);
        match act {
            Act::Sever => {
                if fresh && gore != Gore::Off {
                    particles.flash(cast.neck, 0.45, [4.0, 1.3, 0.4, 0.8]);
                    particles.sparks(cast.neck, along, 60, 11.0, [18.0, 6.0, 1.4, 1.0]);
                }
                if gore != Gore::Full {
                    continue;
                }
                takes_head |= starts;
                if fresh {
                    particles.blood(cast.neck, along, 170, 7.5);
                }
                // The pulse weakens.
                let age = seconds(from);
                if frame >= from && age < 2.6 && fight.sim.state.phase != Phase::Intro {
                    let pulse = (0.55 + 0.45 * (age * 11.0).sin()) * (1.0 - age / 2.6);
                    let count = particles.share(delta * 420.0 * pulse);
                    let up = Vec3::new(cast.facing * 0.22, 1.0, 0.1);
                    particles.blood(cast.neck, up, count, 3.6 * pulse + 0.4);
                }
            }
            Act::Burst if gore == Gore::Reduced => {
                if fresh {
                    particles.vanish(cast.hips - Vec3::Y, looks.0[winner].magic.color());
                }
            }
            Act::Burst if gore == Gore::Full && starts => {
                takes_head = true;
                if fresh {
                    particles.flash(cast.hips, 0.9, [5.0, 0.7, 0.3, 0.9]);
                    particles.glare = Some((cast.hips, 1.6));
                    for up in [-0.3, 0.1, 0.5] {
                        particles.blood(cast.hips + Vec3::Y * up, Vec3::Y * 0.9, 130, 6.5);
                    }
                }
                for i in 0..34 {
                    let out = particles.any();
                    let size = particles.range(0.05, 0.17);
                    let bone = i % 6 == 0;
                    let scale = if bone {
                        Vec3::splat(particles.range(0.6, 1.0))
                    } else {
                        Vec3::new(size, size * 0.7, size * 1.3)
                    };
                    let place = Transform::from_translation(cast.hips + out * 0.28)
                        .with_rotation(Quat::from_scaled_axis(out * 3.0))
                        .with_scale(scale);
                    let velocity = Vec3::new(out.x * 3.6, out.y.abs() * 5.5 + 1.0, out.z * 2.6);
                    let (mesh, material) = if bone {
                        (&bones.0, &bones.1)
                    } else {
                        (pieces.mesh(Piece::Flesh, i), pieces.material(Piece::Flesh))
                    };
                    let flying = Flying {
                        velocity,
                        spin: out * 9.0,
                        radius: 0.06,
                        bloody: !bone,
                    };
                    throw(mesh, material, place, flying);
                }
            }
            Act::Shatter if gore != Gore::Off && starts => {
                if fresh {
                    particles.flash(cast.hips, 0.8, [1.5, 3.0, 6.0, 0.9]);
                    particles.sparks(cast.hips, along, 120, 9.0, [3.0, 6.0, 12.0, 1.0]);
                    particles.glare = Some((cast.hips, 1.4));
                }
                for i in 0..64 {
                    let out = particles.any();
                    let up = particles.range(-0.9, 0.75);
                    let size = particles.range(0.05, 0.2);
                    let shard = i % 3 == 0;
                    let scale = if shard {
                        Vec3::new(size * 6.0, size * 2.6, size * 6.0)
                    } else {
                        Vec3::new(size * 1.1, size * 0.8, size)
                    };
                    let wide = Vec3::new(out.x * 0.24, up, out.z * 0.2);
                    let place = Transform::from_translation(cast.hips + wide)
                        .with_rotation(Quat::from_scaled_axis(out * 3.0))
                        .with_scale(scale);
                    let push = Vec3::new(cast.facing * particles.range(0.5, 4.0), 2.2, 0.0);
                    let flying = Flying {
                        velocity: push + out * Vec3::new(2.2, 2.4, 1.8),
                        spin: out * 8.0,
                        radius: 0.05,
                        bloody: false,
                    };
                    let shape = if shard { Piece::Ice } else { Piece::Stone };
                    let mesh = pieces.mesh(shape, i / 3 + i);
                    throw(mesh, pieces.material(Piece::Ice), place, flying);
                }
            }
            Act::Dissolve if runs && gore != Gore::Off => {
                let part = seconds(from) / (f32::from(to - from) / 60.0);
                for _ in 0..particles.share(delta * 700.0) {
                    // From the head down.
                    let height = 1.1 - part * 2.6 + particles.range(-0.4, 0.4);
                    let at = cast.body(height) + particles.any() * 0.2;
                    let life = particles.range(0.6, 1.6);
                    let glows = particles.chance(0.1);
                    let mut velocity = particles.any() * 0.5;
                    velocity.x += cast.facing * 1.1;
                    particles.add(Particle {
                        position: at,
                        velocity,
                        life,
                        size: if glows { (0.014, 0.0) } else { (0.04, 0.09) },
                        color: if glows {
                            looks.0[winner].magic.color()
                        } else {
                            [0.17, 0.15, 0.13, 0.5]
                        },
                        drift: 2.0,
                        layer: if glows { Layer::Glow } else { Layer::Matter },
                        ..default()
                    });
                }
            }
            Act::Blast(magic) if starts => {
                let at = Vec3::new(cast.feet.x, cast.feet.y.max(0.05), cast.feet.z);
                if fresh {
                    let color = magic.color();
                    particles.flash(at + Vec3::Y * 0.3, 2.2, color.map(|c| c * 0.4));
                    particles.sparks(at, Vec3::Y, 130, 11.0, color);
                    for _ in 0..3 {
                        particles.dust(at, 26, 4.5);
                    }
                    particles.glare = Some((at + Vec3::Y * 0.4, 2.0));
                    scorch(&mut particles, at);
                }
                for i in 0..22 {
                    let out = particles.any();
                    let size = particles.range(0.06, 0.2);
                    let place = Transform::from_translation(at + out * 0.3 + Vec3::Y * 0.2)
                        .with_rotation(Quat::from_scaled_axis(out * 3.0))
                        .with_scale(Vec3::new(size, size * 0.7, size * 1.2));
                    let flying = Flying {
                        velocity: Vec3::new(out.x * 4.0, out.y.abs() * 5.0 + 1.5, out.z * 3.0),
                        spin: out * 9.0,
                        radius: size * 0.4,
                        bloody: false,
                    };
                    let mesh = pieces.mesh(Piece::Stone, i);
                    throw(mesh, pieces.material(Piece::Stone), place, flying);
                }
            }
            Act::Splash if fresh => {
                particles.sparks(cast.hips, along, 24, 6.0, [16.0, 6.0, 1.5, 1.0]);
                if gore == Gore::Full {
                    particles.blood(cast.hips, along + Vec3::Y * 0.5, 150, 6.0);
                }
            }
            Act::Cut if due(last, frame, (from, to), 7) => {
                let up = particles.range(-0.35, 0.5);
                let at = cast.hips + Vec3::new(0.0, up, 0.22);
                let slant = particles.range(-0.9, 0.9);
                let ray = Vec3::new(slant.cos(), slant.sin(), 0.0);
                particles.add(Particle {
                    position: at,
                    velocity: ray * 0.62,
                    life: 0.16,
                    size: (0.028, 0.0),
                    color: [9.0, 7.5, 8.0, 1.0],
                    stretch: 1.0,
                    ..default()
                });
                particles.sparks(at, ray, 8, 5.0, [14.0, 8.0, 6.0, 1.0]);
                if gore == Gore::Full {
                    particles.blood(at, ray + Vec3::Y * 0.3, 22, 3.8);
                }
            }
            Act::Impale if starts => {
                for (x, z, lean, size) in [
                    (0.0, -0.05, 0.1, 1.75),
                    (0.2, -0.22, -0.2, 1.4),
                    (-0.2, -0.16, 0.28, 1.3),
                    (0.1, 0.22, -0.32, 0.75),
                    (-0.24, 0.2, 0.42, 0.7),
                ] {
                    let foot = Vec3::new(cast.hips.x + x, 0.0, cast.hips.z + z);
                    crystals.push((foot, lean, size, 2.4));
                }
                if fresh {
                    particles.sparks(cast.hips, Vec3::Y, 60, 7.0, Magic::Crystal.color());
                    particles.glare = Some((cast.hips, 1.2));
                    if gore == Gore::Full {
                        particles.blood(cast.hips, Vec3::Y, 190, 5.0);
                    }
                }
            }
            Act::Thorns if starts => {
                for i in 0..18 {
                    let angle = i as f32 / 18.0 * std::f32::consts::TAU;
                    let far = particles.range(0.65, 1.0);
                    let out = Vec3::new(angle.cos(), 0.0, angle.sin() * 0.75) * far;
                    let foot = Vec3::new(cast.hips.x, 0.0, cast.hips.z) + out;
                    let size = particles.range(0.4, 0.95);
                    crystals.push((foot, -out.x * 0.45, size, 1.8));
                }
                if fresh {
                    particles.dust(cast.feet, 20, 2.6);
                }
            }
            Act::Burn if runs => {
                for _ in 0..particles.share(delta * 330.0) {
                    let part = particles.range(-1.5, 1.1);
                    let force = particles.range(0.5, 1.0);
                    let at = cast.body(part) + particles.any() * 0.2;
                    if at.y > 0.0 {
                        particles.flame(at, force);
                    }
                }
                particles.glare = Some((cast.hips, 0.75));
            }
            Act::Freeze if runs => {
                for _ in 0..particles.share(delta * 240.0) {
                    let around = particles.flat(0.42);
                    let part = particles.range(-1.6, 1.3);
                    let mist = particles.chance(0.2);
                    particles.add(Particle {
                        position: cast.body(part) + around,
                        velocity: Vec3::new(around.z, -0.3, -around.x),
                        life: 0.8,
                        size: if mist { (0.1, 0.3) } else { (0.022, 0.004) },
                        color: if mist {
                            [0.5, 0.65, 0.8, 0.12]
                        } else {
                            [1.2, 2.8, 5.5, 0.9]
                        },
                        layer: if mist { Layer::Matter } else { Layer::Glow },
                        ..default()
                    });
                }
            }
            Act::Drain | Act::Soul if runs => {
                let soul = act == Act::Soul;
                let (color, target) = if soul {
                    (Magic::Soul.color(), cast.hand)
                } else {
                    (
                        Magic::Blood.color(),
                        cast.chest + Vec3::new(cast.facing * 0.12, 0.33, 0.0),
                    )
                };
                for _ in 0..particles.share(delta * 260.0) {
                    let start = if soul {
                        cast.hips + particles.flat(0.2) + Vec3::Y * particles.range(-0.5, 0.6)
                    } else {
                        cast.neck + particles.any() * 0.1
                    };
                    let life = particles.range(0.35, 0.8);
                    let swirl = particles.any() * if soul { 1.1 } else { 0.22 };
                    particles.add(Particle {
                        position: start,
                        velocity: (target - start) / life + swirl,
                        life,
                        size: (0.034, 0.01),
                        color,
                        stretch: 0.05,
                        ..default()
                    });
                }
            }
            Act::Whirl if runs => {
                let foot = Vec3::new(cast.hips.x, 0.0, cast.hips.z);
                whirl(&mut particles, foot, cast.hips.y + 1.2, delta);
            }
            Act::Bats if starts => bats.push(to),
            Act::Hands if due(last, frame, (from, to), 5) => {
                let off = particles.flat(0.62);
                let foot = Vec3::new(cast.feet.x, 0.0, cast.feet.z) + off;
                particles.sparks(foot, Vec3::Y, 5, 2.4, Magic::Grave.color());
                particles.dust(foot, 2, 1.0);
                hands.push(foot);
            }
            Act::Pit if starts => holes.push((from, to, cast.feet)),
            Act::Light(magic) if runs => {
                let color = magic.color();
                particles.add(Particle {
                    position: cast.hand,
                    life: crate::fx::ONCE,
                    size: (0.3, 0.3),
                    color: color.map(|c| c * 0.5),
                    ..default()
                });
                for _ in 0..particles.share(delta * 90.0) {
                    let out = particles.any() * 0.5;
                    particles.add(Particle {
                        position: cast.hand + out,
                        velocity: -out * 2.0,
                        life: 0.45,
                        size: (0.02, 0.005),
                        color,
                        ..default()
                    });
                }
            }
            Act::Trail(magic) if runs => {
                // Fire that streams behind the body, like the tail of a comet.
                let moved = cast.hips - *flight;
                *flight = cast.hips;
                let wind = if (0.001..2.0).contains(&moved.length()) {
                    -moved.normalize()
                } else {
                    Vec3::Y
                };
                let [r, g, b, _] = magic.color();
                for _ in 0..particles.share(delta * 300.0) {
                    let along = particles.range(0.0, 1.0);
                    let at = cast.hips - moved * along * f32::from(moved.length() < 2.0)
                        + particles.any() * 0.26;
                    let core = particles.chance(0.3);
                    let (speed, turn) = (particles.range(2.0, 5.0), particles.range(0.0, 6.3));
                    let velocity = wind * speed + particles.any() * 0.5;
                    let shine = if core { 0.6 } else { 0.28 };
                    particles.add(Particle {
                        position: at,
                        velocity,
                        life: if core { 0.35 } else { 0.55 },
                        size: (if core { 0.17 } else { 0.26 }, 0.05),
                        color: [r * shine, g * shine, b * shine, 0.55],
                        stretch: 0.2,
                        drag: 1.0,
                        drift: 0.8,
                        sprite: crate::fx::Sprite::Flame,
                        turn: (turn, 0.0),
                        ..default()
                    });
                }
                let count = particles.share(delta * 70.0);
                particles.embers(cast.hips, count, [r, g, b, 1.0], 1.6);
            }
            Act::Shard if runs => {
                let part = seconds(from) / (f32::from(to - from) / 60.0);
                let start = cast.chest + Vec3::Y * 1.1;
                let at = start.lerp(cast.neck, part);
                let way = (cast.neck - start).normalize_or(Vec3::X);
                particles.add(Particle {
                    position: at,
                    velocity: way * 0.45,
                    life: crate::fx::ONCE,
                    size: (0.11, 0.11),
                    color: [16.0, 0.8, 1.4, 1.0],
                    stretch: 1.0,
                    ..default()
                });
                let count = particles.share(delta * 180.0);
                particles.sparks(at, -way, count, 2.0, Magic::Ruby.color());
            }
            Act::Bolt if due(last, frame, (from, to), 6) => {
                bolt(&mut particles, cast.hips);
            }
            Act::Feathers if runs => {
                for _ in 0..particles.share(delta * 40.0) {
                    let at = cast.hips + particles.any() * 0.6;
                    let velocity = particles.any() * 1.2;
                    particles.add(Particle {
                        position: at,
                        velocity,
                        life: 2.6,
                        size: (0.035, 0.03),
                        color: [0.03, 0.03, 0.04, 0.95],
                        gravity: 0.7,
                        drag: 1.2,
                        drift: 2.4,
                        stretch: 0.08,
                        layer: Layer::Matter,
                        ..default()
                    });
                }
            }
            _ => {}
        }
    }
    if gore == Gore::Off {
        burn_away(&mut particles, scene, frame, cast.hips, delta);
    }
    for (i, (foot, lean, size, thick)) in crystals.into_iter().enumerate() {
        let due = particles.range(0.0, 0.05);
        let lean = Quat::from_rotation_z(lean) * Quat::from_rotation_y(foot.x * 7.0);
        commands.spawn((
            Fleeting,
            Debris,
            Growing {
                due: -due,
                scale: Vec3::new(thick, size, thick),
            },
            Mesh3d(pieces.mesh(Piece::Ruby, i).clone()),
            MeshMaterial3d(pieces.material(Piece::Ruby).clone()),
            Transform::from_translation(foot)
                .with_rotation(lean)
                .with_scale(Vec3::splat(0.001)),
        ));
    }
    for until in bats {
        for _ in 0..46 {
            commands.spawn((
                Fleeting,
                Debris,
                Bat {
                    phase: particles.range(0.0, 6.3),
                    radius: particles.range(0.35, 1.25),
                    height: particles.range(-0.9, 1.1),
                    speed: particles.range(3.5, 8.0),
                    until,
                },
                Mesh3d(stock.bat.clone()),
                MeshMaterial3d(stock.night.clone()),
                Transform::from_translation(cast.chest),
            ));
        }
    }
    for foot in hands {
        grave_hand(&mut commands, &bones, &mut particles, foot);
    }
    for (from, to, feet) in holes {
        commands.spawn((
            Fleeting,
            Debris,
            Hole(from, to),
            Mesh3d(stock.hole.clone()),
            MeshMaterial3d(stock.lava.clone()),
            Transform::from_xyz(feet.x, 0.014, feet.z).with_scale(Vec3::splat(0.001)),
        ));
    }
    if let Some((entity, place)) = head.filter(|_| takes_head) {
        let facing = cast.facing;
        commands
            .spawn((
                Fleeting,
                Debris,
                Flying {
                    velocity: Vec3::new(facing * 2.3, 3.4, 0.9),
                    spin: Vec3::new(2.0, 4.0, -facing * 9.0),
                    radius: 0.13,
                    bloody: true,
                },
                place,
                Visibility::Visible,
            ))
            .with_children(|head| {
                for piece in children.iter_descendants(entity).chain([entity]) {
                    if let Ok((mesh, material)) = skins.get(piece) {
                        head.spawn((mesh.clone(), material.clone()));
                    }
                }
            });
    }
}

/// Without gore the victim burns to ashes at the decisive moment.
fn burn_away(particles: &mut Particles, scene: &Scene, frame: u16, hips: Vec3, delta: f32) {
    if !(scene.strike..scene.strike + 96).contains(&frame) {
        return;
    }
    for _ in 0..particles.share(delta * 420.0) {
        let at = hips + particles.flat(0.4) + Vec3::Y * particles.range(-0.9, 0.4);
        particles.add(Particle {
            position: at,
            velocity: Vec3::Y * 1.4,
            life: 1.0,
            size: (0.085, 0.0),
            color: [3.2, 0.7, 0.1, 0.5],
            stretch: 0.06,
            drift: 3.0,
            ..default()
        });
    }
}

/// Burnt floor.
fn scorch(particles: &mut Particles, at: Vec3) {
    for i in 0..46 {
        let off = particles.flat(1.1);
        let size = particles.range(0.12, 0.4) * (1.3 - off.length());
        particles.add(Particle {
            position: Vec3::new(at.x + off.x, 0.009 + i as f32 * 0.0001, at.z + off.z),
            life: 22.0,
            size: (size.max(0.04), size.max(0.04)),
            color: [0.004, 0.003, 0.003, 0.55],
            layer: Layer::Matter,
            flat: true,
            ..default()
        });
    }
}

/// Lightning from the sky to `target`.
fn bolt(particles: &mut Particles, target: Vec3) {
    let mut from = target + Vec3::new(particles.range(-2.5, 2.5), 11.0, particles.range(-2.0, 0.0));
    const STEPS: usize = 14;
    for step in 1..=STEPS {
        let left = (STEPS - step) as f32 / STEPS as f32;
        let wild = particles.any() * 0.75 * left.min(0.5);
        let to = from.lerp(target, 1.0 / (STEPS - step + 1) as f32) + wild;
        for (size, strength) in [(0.16, 0.10), (0.035, 1.0)] {
            particles.add(Particle {
                position: (from + to) / 2.0,
                velocity: (to - from) * 0.62,
                life: 0.13,
                size: (size, size * 0.5),
                color: [9.0 * strength, 11.0 * strength, 18.0 * strength, 1.0],
                stretch: 1.0,
                ..default()
            });
        }
        from = to;
    }
    particles.sparks(target, Vec3::Y, 30, 8.0, [8.0, 10.0, 16.0, 1.0]);
    particles.glare = Some((target, 2.2));
}

fn fly(
    time: Res<Time>,
    options: Res<Options>,
    mut pieces: Query<(&mut Flying, &mut Transform)>,
    mut particles: ResMut<Particles>,
) {
    let delta = time.delta_secs();
    for (mut piece, mut transform) in &mut pieces {
        piece.velocity.y -= 9.8 * delta;
        transform.translation += piece.velocity * delta;
        let turn = Quat::from_scaled_axis(piece.spin * delta);
        transform.rotation = turn * transform.rotation;
        let bleeds = piece.bloody && options.gore == Gore::Full;
        if transform.translation.y < piece.radius {
            transform.translation.y = piece.radius;
            if bleeds && piece.velocity.y < -1.0 {
                particles.blood(transform.translation, Vec3::Y * 0.5, 9, 1.8);
            }
            piece.velocity.y *= -0.32;
            // Rolls on and comes to rest.
            let rub = (1.0 - 2.6 * delta).max(0.0);
            piece.velocity.x *= rub;
            piece.velocity.z *= rub;
            let roll = Vec3::new(piece.velocity.z, 0.0, -piece.velocity.x) / piece.radius;
            piece.spin = roll.clamp_length_max(14.0);
        } else if bleeds && piece.velocity.length() > 1.5 {
            // Few enough that the drops of the burst itself are not crowded out.
            let count = particles.share(delta * 30.0);
            particles.blood(transform.translation, -piece.velocity * 0.12, count, 1.0);
        }
    }
}

fn grow(time: Res<Time>, mut crystals: Query<(&mut Growing, &mut Transform)>) {
    for (mut crystal, mut transform) in &mut crystals {
        crystal.due += time.delta_secs();
        let part = (crystal.due / 0.09).clamp(0.001, 1.0);
        transform.scale = crystal.scale * part;
    }
}

fn flutter(
    mut commands: Commands,
    time: Res<Time>,
    fight: Res<Match>,
    looks: Res<Looks>,
    bodies: Query<(&Body, &Transform), Without<Bat>>,
    mut bats: Query<(Entity, &Bat, &mut Transform)>,
) {
    let Some((winner, _, frame)) = current_scene(&fight.sim, &looks) else {
        return;
    };
    let victim = bodies.iter().find(|(body, _)| body.who != winner);
    let Some((_, victim)) = victim else { return };
    let t = time.elapsed_secs();
    for (entity, bat, mut transform) in &mut bats {
        // At the end they scatter.
        let left = f32::from(frame.saturating_sub(bat.until)) / 60.0;
        if left > 0.9 {
            commands.entity(entity).despawn();
            continue;
        }
        let angle = t * bat.speed + bat.phase;
        let far = bat.radius + left * 9.0;
        let sway = (t * 5.0 + bat.phase * 3.0).sin() * 0.15;
        let place = Vec3::new(
            angle.cos() * far,
            1.05 + bat.height + sway + left * 2.5,
            angle.sin() * far * 0.7,
        );
        let target = victim.translation + place;
        let close = 1.0 - (-time.delta_secs() * 9.0).exp();
        transform.translation = transform.translation.lerp(target, close);
        transform.rotation = Quat::from_rotation_y(-angle);
        let flap = (t * 34.0 + bat.phase).sin();
        transform.scale = Vec3::new(1.5 - 0.7 * flap.abs(), flap * 3.0, 1.5);
    }
}

/// Opens and closes holes in the floor.
fn open(
    time: Res<Time>,
    fight: Res<Match>,
    looks: Res<Looks>,
    mut holes: Query<(&Hole, &mut Transform)>,
    mut particles: ResMut<Particles>,
) {
    let Some((.., frame)) = current_scene(&fight.sim, &looks) else {
        return;
    };
    let frame = f32::from(frame);
    for (&Hole(from, to), mut transform) in &mut holes {
        let opened = ((frame - f32::from(from)) / 30.0).min((f32::from(to) - frame) / 24.0);
        let size = opened.clamp(0.0, 1.0) * 0.95;
        transform.scale = Vec3::new(size.max(0.001), 1.0, size.max(0.001));
        if size < 0.05 {
            continue;
        }
        for _ in 0..particles.share(time.delta_secs() * 190.0 * size) {
            let off = particles.flat(1.0).normalize_or(Vec3::X) * size * 0.85;
            particles.flame(transform.translation + off, 0.8);
        }
        particles.glare = Some((transform.translation + Vec3::Y * 0.5, 0.8 * size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_beat_is_lost_between_two_pictures() {
        let run = (100, 130);
        for pace in 1..=4 {
            let mut last = 90;
            let mut beats = 0;
            while last < 160 {
                beats += i32::from(due(last, last + pace, run, 7));
                last += pace;
            }
            assert_eq!(beats, 5, "{pace} steps per picture");
        }
        // Nothing new while the picture stands still.
        assert!(!due(107, 107, run, 7));
    }
}
