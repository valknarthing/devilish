//! Loose cloth and hair of the fighters: strands of bones with weight that swing behind the body.
//!
//! The strands come from `tools/cloth.py`. They only change the picture, never the fight.

use bevy::app::AnimationSystems;
use bevy::math::Affine3A;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;

use crate::model::{Animator, Body, Bones, place_limbs, world};

/// Places of a strand: three bones and the hem.
const PLACES: usize = 4;
/// Longest step of the simulation in seconds. Longer pictures are split.
const STEP: f32 = 1.0 / 120.0;
/// More steps than this are not worth it: the game itself is stuttering.
const STEPS: f32 = 12.0;
/// Cloth stays this far above the floor, in metres.
const FLOOR: f32 = 0.015;
/// A body that moves farther than this in one picture was put there.
const LEAP: f32 = 0.6;
/// Legs are never thicker than this, in metres.
const THICK: f32 = 0.17;

/// How a strand moves.
#[derive(Clone, Copy)]
struct Stuff {
    /// Pull towards its shape at rest, per second squared.
    stiff: f32,
    /// Speed lost to the air per second.
    drag: f32,
    /// Share of the movement of the body that it simply joins in.
    carry: f32,
    /// Largest turn away from its shape at rest, in radians.
    turn: f32,
}

/// Largest bend between two bones of a strand, in radians.
const BEND: f32 = 0.7;

const CLOTH: Stuff = Stuff {
    stiff: 22.0,
    drag: 5.0,
    carry: 0.5,
    turn: 1.45,
};
const HAIR: Stuff = Stuff {
    stiff: 60.0,
    drag: 6.0,
    carry: 0.65,
    turn: 0.8,
};

/// A part of the body that pushes cloth aside: a line between two bones.
struct Limb {
    ends: [Entity; 2],
    /// Distances of the places of the strand at rest, in the units of the parent bone.
    clear: [f32; PLACES],
}

struct Strand {
    parent: Entity,
    bones: [Entity; PLACES],
    /// Places at rest, seen from the parent.
    rest: [Vec3; PLACES],
    limbs: Vec<Limb>,
    stuff: Stuff,
    places: [Vec3; PLACES],
    speeds: [Vec3; PLACES],
    /// Parent and limbs in the last picture.
    before: Option<(Affine3A, Vec<[Vec3; 2]>)>,
}

/// All strands of a fighter.
#[derive(Component)]
struct Cloth(Vec<Strand>);

/// Makes cloth swing.
pub fn plugin(app: &mut App) {
    app.add_systems(Update, bind).add_systems(
        PostUpdate,
        swing
            .after(AnimationSystems)
            .after(place_limbs)
            .before(TransformSystems::Propagate),
    );
}

/// Finds the strands of a fighter who has just appeared.
fn bind(
    mut commands: Commands,
    bodies: Query<Entity, (With<Animator>, Without<Cloth>)>,
    children: Query<&Children>,
    skins: Query<&SkinnedMesh>,
    binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    parts: Query<(&Name, &Transform, &ChildOf)>,
) {
    for body in &bodies {
        // The largest skin has all bones, a tail has its own.
        let skin = children
            .iter_descendants(body)
            .filter_map(|part| skins.get(part).ok())
            .max_by_key(|skin| skin.joints.len());
        let Some((skin, binds)) = skin.and_then(|skin| {
            let binds = binds.get(&skin.inverse_bindposes)?;
            Some((skin, binds))
        }) else {
            continue;
        };
        let named = |name: &str| {
            children
                .iter_descendants(body)
                .find(|&part| parts.get(part).is_ok_and(|(it, ..)| it.as_str() == name))
        };
        let mut strands = Vec::new();
        for number in 0.. {
            let bones = std::array::from_fn(|step| named(&format!("Cloth{number}_{step}")));
            let [Some(a), Some(b), Some(c), Some(d)] = bones else {
                break;
            };
            let bones = [a, b, c, d];
            let Ok((.., parent)) = parts.get(a) else {
                break;
            };
            let parent = parent.parent();
            let rest = bones.map(|bone| {
                parts
                    .get(bone)
                    .map_or(Vec3::ZERO, |(_, place, _)| place.translation)
            });
            let hair = parts
                .get(parent)
                .is_ok_and(|(name, ..)| name.as_str() == "Head");
            let lines: &[[&str; 2]] = if hair {
                &[["neck", "Spine"], ["Spine", "Spine01"]]
            } else {
                &[
                    ["LeftUpLeg", "LeftLeg"],
                    ["LeftLeg", "LeftFoot"],
                    ["RightUpLeg", "RightLeg"],
                    ["RightLeg", "RightFoot"],
                ]
            };
            // Where a bone is at rest, seen from the parent.
            let joint = |bone| skin.joints.iter().position(|&it| it == bone);
            let home = joint(parent).and_then(|at| binds.get(at));
            let seen = |bone| {
                let bind = binds.get(joint(bone)?)?;
                Some((*home? * bind.inverse()).w_axis.truncate())
            };
            let limbs = lines
                .iter()
                .filter_map(|names| {
                    let ends = [named(names[0])?, named(names[1])?];
                    let line = [seen(ends[0])?, seen(ends[1])?];
                    let clear = rest.map(|place| place.distance(nearest(line, place)));
                    Some(Limb { ends, clear })
                })
                .collect();
            strands.push(Strand {
                parent,
                bones,
                rest,
                limbs,
                stuff: if hair { HAIR } else { CLOTH },
                places: rest,
                speeds: [Vec3::ZERO; PLACES],
                before: None,
            });
        }
        commands.entity(body).insert(Cloth(strands));
    }
}

/// The point of a line that is nearest to `place`.
fn nearest([a, b]: [Vec3; 2], place: Vec3) -> Vec3 {
    let line = b - a;
    a + line * ((place - a).dot(line) / line.length_squared().max(1e-9)).clamp(0.0, 1.0)
}

/// Turns `way` towards `middle` until they are at most `most` radians apart.
fn within(way: Vec3, middle: Vec3, most: f32) -> Vec3 {
    let angle = way.angle_between(middle);
    if angle <= most {
        return way;
    }
    let axis = middle
        .cross(way)
        .try_normalize()
        .unwrap_or_else(|| middle.any_orthonormal_vector());
    Quat::from_axis_angle(axis, most) * middle
}

impl Strand {
    /// Moves on to where the body is now.
    fn follow(&mut self, home: Affine3A, limbs: Vec<[Vec3; 2]>, wind: Vec3, delta: f32) {
        let target = self.rest.map(|place| home.transform_point3(place));
        let before = self
            .before
            .take()
            .filter(|(old, _)| old.translation.distance(home.translation) < LEAP);
        let Some((old, old_limbs)) = before else {
            self.places = target;
            self.speeds = [Vec3::ZERO; PLACES];
            self.before = Some((home, limbs));
            return;
        };
        let from = self.rest.map(|place| old.transform_point3(place));
        let scale = home.transform_vector3(Vec3::Y).length();
        let moved = from[0].distance(target[0]) > 1e-5;
        // Single steps through a paused fight move the body although no time passes.
        let delta = if delta == 0.0 && moved {
            1.0 / 60.0
        } else {
            delta
        };
        if delta > 0.0 {
            let steps = (delta / STEP).ceil().min(STEPS);
            let step = (delta / steps).min(STEP * 2.0);
            // What the body does in one step.
            let back = old.inverse();
            for i in 0..steps as usize {
                for place in &mut self.places {
                    let joined = home.transform_point3(back.transform_point3(*place));
                    *place = place.lerp(joined, self.stuff.carry / steps);
                }
                let part = (i + 1) as f32 / steps;
                let goal = std::array::from_fn(|k| from[k].lerp(target[k], part));
                let lines = limbs
                    .iter()
                    .zip(&old_limbs)
                    .map(|(new, old)| [old[0].lerp(new[0], part), old[1].lerp(new[1], part)]);
                self.step(goal, &lines.collect::<Vec<_>>(), scale, wind, step);
            }
        }
        self.before = Some((home, limbs));
    }

    fn step(
        &mut self,
        goal: [Vec3; PLACES],
        lines: &[[Vec3; 2]],
        scale: f32,
        wind: Vec3,
        step: f32,
    ) {
        let old = self.places;
        self.places[0] = goal[0];
        for k in 1..PLACES {
            let pull = (goal[k] - self.places[k]) * self.stuff.stiff;
            let speed = self.speeds[k] + (pull + wind - Vec3::Y * 9.8) * step;
            let speed = speed * (-self.stuff.drag * step).exp();
            self.places[k] += speed * step;
        }
        let mut touched = [false; PLACES];
        for _ in 0..2 {
            let mut above = None;
            for k in 1..PLACES {
                for (line, limb) in lines.iter().zip(&self.limbs) {
                    let clear = (limb.clear[k] * scale).min(THICK) * 0.94;
                    let near = nearest(*line, self.places[k]);
                    let away = self.places[k] - near;
                    if away.length_squared() < clear * clear {
                        self.places[k] = near + away.normalize_or(Vec3::Z) * clear;
                        touched[k] = true;
                    }
                }
                // Cloth does not stretch.
                let long = goal[k].distance(goal[k - 1]);
                let shape = (goal[k] - goal[k - 1]).normalize_or(Vec3::NEG_Y);
                let way = (self.places[k] - self.places[k - 1]).normalize_or(shape);
                let mut way = within(way, shape, self.stuff.turn);
                if let Some(above) = above {
                    way = within(way, above, BEND);
                }
                // Down on the floor it spreads out.
                let deep = (self.places[k - 1].y - FLOOR).max(0.0) / long.max(1e-6);
                if -way.y > deep {
                    let out = way.with_y(0.0).try_normalize().unwrap_or(Vec3::Z);
                    way = out * (1.0 - deep * deep).max(0.0).sqrt() - Vec3::Y * deep;
                }
                above = Some(way);
                self.places[k] = self.places[k - 1] + way * long;
            }
        }
        for k in 0..PLACES {
            let speed = ((self.places[k] - old[k]) / step).clamp_length_max(8.0);
            // A push does not throw it.
            self.speeds[k] = if touched[k] { speed * 0.6 } else { speed };
        }
    }
}

fn swing(
    time: Res<Time>,
    mut bodies: Query<&mut Cloth>,
    roots: Query<&Transform, With<Body>>,
    mut bones: Bones,
) {
    let clock = time.elapsed_secs();
    for mut cloth in &mut bodies {
        for (number, strand) in cloth.0.iter_mut().enumerate() {
            let home = world(&bones, &roots, strand.parent).affine();
            let limbs = strand
                .limbs
                .iter()
                .map(|limb| {
                    limb.ends
                        .map(|bone| world(&bones, &roots, bone).translation())
                })
                .collect();
            // The air is never quite still.
            let phase = number as f32 * 1.3;
            let wind = Vec3::new(
                (clock * 1.7 + phase).sin() + 0.5 * (clock * 4.1 + phase * 2.0).sin(),
                0.0,
                0.6 * (clock * 1.3 + phase).cos(),
            ) * 0.55;
            strand.follow(home, limbs, wind, time.delta_secs());
            let back = home.inverse();
            for k in 0..PLACES - 1 {
                let rest = strand.rest[k + 1] - strand.rest[k];
                let now = back.transform_vector3(strand.places[k + 1] - strand.places[k]);
                if let Ok((mut bone, _)) = bones.get_mut(strand.bones[k]) {
                    bone.translation = back.transform_point3(strand.places[k]);
                    bone.rotation = Quat::from_rotation_arc(
                        rest.normalize_or(Vec3::NEG_Y),
                        now.normalize_or(Vec3::NEG_Y),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strand() -> Strand {
        Strand {
            parent: Entity::PLACEHOLDER,
            bones: [Entity::PLACEHOLDER; PLACES],
            rest: std::array::from_fn(|k| Vec3::new(0.0, -0.2 * k as f32, 0.15)),
            limbs: Vec::new(),
            stuff: CLOTH,
            places: [Vec3::ZERO; PLACES],
            speeds: [Vec3::ZERO; PLACES],
            before: None,
        }
    }

    fn at(x: f32, y: f32) -> Affine3A {
        Affine3A::from_translation(Vec3::new(x, y, 0.0))
    }

    #[test]
    fn cloth_trails_behind_and_comes_to_rest_again() {
        let mut strand = strand();
        strand.follow(at(0.0, 1.0), vec![], Vec3::ZERO, 1.0 / 60.0);
        for i in 1..=20 {
            strand.follow(at(i as f32 * 0.05, 1.0), vec![], Vec3::ZERO, 1.0 / 60.0);
        }
        assert!(strand.places[3].x < 0.95, "the hem trails");
        for _ in 0..240 {
            strand.follow(at(1.0, 1.0), vec![], Vec3::ZERO, 1.0 / 60.0);
        }
        assert!((strand.places[3] - Vec3::new(1.0, 0.4, 0.15)).length() < 0.02);
    }

    #[test]
    fn cloth_stays_above_the_floor_and_does_not_stretch() {
        let mut strand = strand();
        for i in 0..120 {
            let height = 1.0 - (i as f32 * 0.02).min(0.8);
            strand.follow(at(0.0, height), vec![], Vec3::ZERO, 1.0 / 60.0);
        }
        for k in 1..PLACES {
            assert!(strand.places[k].y > -0.01, "{:?}", strand.places);
            let long = strand.places[k].distance(strand.places[k - 1]);
            assert!((long - 0.2).abs() < 1e-3);
        }
    }

    #[test]
    fn a_leg_pushes_cloth_aside() {
        let mut strand = strand();
        let leg = |forward: f32| vec![[Vec3::Y, Vec3::new(0.0, 0.6, forward)]];
        let clear = [0.15; PLACES];
        strand.limbs = vec![Limb {
            ends: [Entity::PLACEHOLDER; 2],
            clear,
        }];
        strand.follow(at(0.0, 1.0), leg(0.0), Vec3::ZERO, 1.0 / 60.0);
        for i in 0..60 {
            let raised = leg((i as f32 * 0.02).min(0.4));
            strand.follow(at(0.0, 1.0), raised, Vec3::ZERO, 1.0 / 60.0);
        }
        assert!(strand.places[2].z > 0.3, "{:?}", strand.places);
    }

    #[test]
    fn cloth_lies_still_on_a_raised_leg() {
        let mut strand = strand();
        strand.limbs = vec![Limb {
            ends: [Entity::PLACEHOLDER; 2],
            clear: [0.15; PLACES],
        }];
        let leg = vec![[Vec3::Y, Vec3::new(0.0, 0.7, 0.4)]];
        for _ in 0..300 {
            strand.follow(at(0.0, 1.0), leg.clone(), Vec3::ZERO, 1.0 / 60.0);
        }
        let mut most: f32 = 0.0;
        for i in 0..120 {
            let before = strand.places[3];
            // Pictures do not all take the same time.
            let delta = if i % 3 == 0 { 1.0 / 50.0 } else { 1.0 / 75.0 };
            strand.follow(at(0.0, 1.0), leg.clone(), Vec3::ZERO, delta);
            most = most.max(before.distance(strand.places[3]));
        }
        assert!(most < 0.002, "{most}");
    }
}
