//! Faces: what a fighter feels, and how the eyes show it.
//!
//! A [`Mood`] follows the fighter's action and eases from one feeling to the next, each with its
//! own pace: pain comes at once and fades slowly, a grin grows. The eyes turn it into lids,
//! pupils and glances, see `fighter.wesl`. Only the picture: the rules never read it.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use devilish_sim::data::Kind;
use devilish_sim::data::MAX_METER;
use devilish_sim::{Action, Event, MoveDef, Phase, World as Sim};

use crate::bridge::{FightEvent, Match};
use crate::cli::Options;
use crate::model::{Animator, Body, Surface};
use crate::stage::Eye;

pub fn plugin(app: &mut App) {
    app.init_resource::<Faces>()
        .add_systems(Update, (feel, look, shape).chain())
        .add_systems(
            Update,
            close_up
                .after(crate::stage::follow)
                .run_if(|options: Res<Options>| options.face.is_some()),
        );
}

/// A mood from `--face`: a name, or parts with their strength, like `anger=0.5,fear=1`.
pub fn parse_mood(text: &str) -> Option<Mood> {
    let mut mood = Mood::default();
    for part in text.split(',') {
        let (name, strength) = match part.split_once('=') {
            Some((name, value)) => (name, value.parse().ok()?),
            None => (part, 1.0),
        };
        let strength: f32 = strength;
        let slot = match name {
            "calm" => continue,
            "anger" => &mut mood.anger,
            "pain" => &mut mood.pain,
            "fear" => &mut mood.fear,
            "glee" => &mut mood.glee,
            "slack" => &mut mood.slack,
            _ => return None,
        };
        *slot = strength.clamp(0.0, 1.0);
    }
    Some(mood)
}

/// With `--face`: the camera looks player one in the face.
fn close_up(
    bodies: Query<(&Body, &Animator)>,
    places: Query<&GlobalTransform>,
    camera: Single<(&mut Transform, &mut Projection), With<Eye>>,
) {
    let neck = |who| {
        bodies
            .iter()
            .find(|(body, _)| body.who == who)
            .and_then(|(_, animator)| places.get(animator.neck).ok())
            .map(GlobalTransform::translation)
    };
    // Between the eyes and the mouth. Heads without that point: the loose head, hidden while it
    // sits on the shoulders, lies in the middle of the head; hair and crowns pull it up.
    let middle = bodies
        .iter()
        .find(|(body, _)| body.who == 0)
        .and_then(|(_, animator)| {
            let face = animator.sight.and_then(|sight| places.get(sight).ok());
            let head = animator
                .eyes
                .as_ref()
                .and_then(|eyes| places.get(eyes.1).ok());
            face.map(GlobalTransform::translation)
                .or(head.map(|head| head.translation() - Vec3::Y * 0.12))
        });
    let (Some(own), Some(other), Some(middle)) = (neck(0), neck(1), middle) else {
        return;
    };
    let (mut camera, mut projection) = camera.into_inner();
    if let Projection::Perspective(lens) = &mut *projection {
        // Close enough to see the face whole, without cutting into it.
        lens.fov = 0.5;
        lens.near = 0.05;
    }
    // In a fight the face looks at the opponent. From there, a little toward the fight camera,
    // where the arena is lit.
    let ahead = (other - own).with_y(0.0).normalize_or(Vec3::X);
    let seen = (camera.translation - middle)
        .with_y(0.0)
        .normalize_or(Vec3::Z);
    let way = (ahead + seen * 0.6).normalize_or(ahead);
    // From a little below: fighters lower their chins.
    let from = middle + way * 0.5 - Vec3::Y * 0.16;
    *camera = Transform::from_translation(from).looking_at(middle, Vec3::Y);
}

/// How strongly a fighter feels each thing, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    pub anger: f32,
    pub pain: f32,
    pub fear: f32,
    pub glee: f32,
    /// Dazed, dead or beaten: the face lets go.
    pub slack: f32,
}

impl Mood {
    fn parts(&mut self) -> [&mut f32; 5] {
        [
            &mut self.anger,
            &mut self.pain,
            &mut self.fear,
            &mut self.glee,
            &mut self.slack,
        ]
    }

    /// Moves toward `wanted`: each part rises and falls at its own pace.
    pub fn ease(&mut self, mut wanted: Mood, delta: f32) {
        // Seconds to get most of the way: rising, falling.
        const PACE: [(f32, f32); 5] = [
            (0.05, 0.3),
            (0.03, 0.4),
            (0.08, 0.45),
            (0.15, 0.5),
            (0.2, 0.3),
        ];
        for ((now, goal), (rise, fall)) in self.parts().into_iter().zip(wanted.parts()).zip(PACE) {
            let pace = if *goal > *now { rise } else { fall };
            *now += (*goal - *now) * (1.0 - (-delta / pace).exp());
        }
    }
}

/// How hard a move is meant: 0 for a jab, 1 for the heaviest blows and the Wrath.
fn strength(def: &MoveDef) -> f32 {
    if def.kind == Kind::Super {
        return 1.0;
    }
    let damage = def.hits.iter().map(|hit| hit.damage).max().unwrap_or(0);
    let special = if def.kind == Kind::Special { 0.3 } else { 0.0 };
    ((damage as f32 - 25.0) / 90.0 + special).clamp(0.0, 1.0)
}

/// What a fighter feels right now.
pub fn wanted(sim: &Sim, who: usize) -> Mood {
    let fighter = &sim.state.fighters[who];
    let def = &sim.defs[who];
    let life = fighter.health as f32 / def.health.max(1) as f32;
    let fury = fighter.meter as f32 / MAX_METER as f32;
    let mut mood = Mood {
        anger: 0.1 + 0.3 * fury,
        fear: 0.3 * (1.0 - life / 0.3).clamp(0.0, 1.0),
        ..default()
    };
    match fighter.action {
        Action::Attack(i) | Action::Throwing(i) => {
            mood.anger = mood.anger.max(0.5 + 0.5 * strength(&def.moves[i]));
        }
        Action::Breaker | Action::Rise => mood.anger = 1.0,
        Action::HitStun(_) | Action::Launched | Action::Held => {
            mood.pain = 1.0;
            mood.anger *= 0.3;
        }
        Action::BlockStun { .. } => {
            mood.anger = mood.anger.max(0.6);
            mood.pain = 0.35;
        }
        Action::Down | Action::GetUp => mood.pain = 0.5,
        Action::Dazed => {
            mood.slack = 0.6;
            mood.fear = 0.7;
            mood.anger = 0.0;
        }
        Action::Damned(_) if fighter.health > 0 => {
            mood.fear = 1.0;
            mood.anger = 0.0;
        }
        Action::Damned(_) | Action::Dead => {
            mood = Mood {
                slack: 1.0,
                ..default()
            }
        }
        Action::Damning(_) => {
            mood.glee = 0.9;
            mood.anger = 0.5;
        }
        Action::Victory => {
            mood.glee = 1.0;
            mood.anger = 0.2;
        }
        _ => {}
    }
    // The winner waits for judgment and savours it.
    if sim.state.phase == Phase::Judgment(who) && !matches!(fighter.action, Action::Damning(_)) {
        mood.glee = mood.glee.max(0.6);
    }
    mood
}

/// The lids for a mood: how far closed, slant toward the nose, lower lid raised, opened wide.
pub fn lids(mood: &Mood) -> Vec4 {
    let closed = (mood.slack * 0.45)
        .max(mood.pain * 0.5)
        .max(mood.anger * 0.12);
    let slant = mood.anger * (1.0 - 0.5 * mood.pain);
    let lower = (mood.pain * 0.7).max(mood.glee * 0.6);
    let wide = mood.fear * (1.0 - mood.pain) * (1.0 - mood.slack);
    Vec4::new(closed, slant, lower, wide)
}

/// Radius of the pupil in the picture of the eye: wide in anger and fear, small in pain.
pub fn pupil(mood: &Mood) -> f32 {
    (0.17 + 0.07 * mood.anger.max(mood.fear) - 0.06 * mood.pain).clamp(0.1, 0.26)
}

/// A number from 0 to 1 for a whole number: the same every time.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A quick glance aside, now and then: where the eyes jump while the fighter waits. It depends
/// only on the clock, so films stay the same.
pub fn glance(seconds: f32, who: usize) -> Vec2 {
    let beat = (seconds / 0.85 + who as f32 * 0.43).floor().max(0.0) as u32;
    let seed = beat.wrapping_mul(3).wrapping_add(who as u32 * 7919);
    if hash(seed) < 0.4 {
        return Vec2::ZERO;
    }
    Vec2::new(hash(seed + 1) - 0.5, (hash(seed + 2) - 0.5) * 0.5) * 0.14
}

/// How far a blink after a hit closes the lids, `since` seconds after it.
fn flinch_blink(since: f32) -> f32 {
    if since < 0.05 {
        since / 0.05
    } else {
        (1.0 - (since - 0.05) / 0.15).max(0.0)
    }
}

/// The shapes of a face, in the order `tools/face.py` writes them.
#[derive(Clone, Copy)]
enum Shape {
    BrowDownL,
    BrowDownR,
    BrowUpL,
    BrowUpR,
    SquintL,
    SquintR,
    SneerL,
    SneerR,
    Smile,
    Grimace,
    Jaw,
}

const SHAPES: usize = 11;

/// How much of each shape a mood shows. Anger knits the brows and bares the teeth, pain lifts the
/// inner brows and squeezes the face, fear lifts the brows and drops the jaw, glee grins, a little
/// crooked, and the slack face hangs open.
pub fn weights(mood: &Mood) -> [f32; SHAPES] {
    use Shape::*;
    let Mood {
        anger,
        pain,
        fear,
        glee,
        slack,
    } = *mood;
    let mut out = [0.0; SHAPES];
    let mut add = |shape: Shape, amount: f32| out[shape as usize] += amount;
    add(BrowDownL, anger);
    add(BrowDownR, anger * 0.9);
    add(SneerL, anger * 0.55);
    add(SneerR, anger * 0.4 + glee * 0.5);
    add(Jaw, anger * 0.25 + pain * 0.3 + fear * 0.45 + slack * 0.5);
    for (up, squint) in [(BrowUpL, SquintL), (BrowUpR, SquintR)] {
        add(up, pain + fear * 0.8 + slack * 0.2);
        add(squint, pain * 0.8 + glee * 0.5);
    }
    add(Grimace, pain * 0.8);
    add(Smile, glee);
    out.map(|it| it.clamp(0.0, 1.0))
}

/// Bends the heads to the mood.
fn shape(
    faces: Res<Faces>,
    bodies: Query<(&Body, &Animator)>,
    mut heads: Query<&mut MorphWeights>,
) {
    for (body, animator) in &bodies {
        let wanted = weights(&faces.0[body.who].mood);
        for &head in &animator.heads {
            let Ok(mut shapes) = heads.get_mut(head) else {
                continue;
            };
            // Only heads that were built with all the shapes.
            if shapes.weights().len() != SHAPES {
                continue;
            }
            if shapes
                .weights()
                .iter()
                .zip(&wanted)
                .any(|(shown, wanted)| (shown - wanted).abs() > 0.005)
            {
                shapes.weights_mut().copy_from_slice(&wanted);
            }
        }
    }
}

/// The face of each fighter.
#[derive(Resource, Default)]
pub struct Faces(pub [Face; 2]);

#[derive(Default)]
pub struct Face {
    pub mood: Mood,
    /// Where the eyes look and how far the lids are closed, smoothed.
    gaze: Vec3,
    /// Seconds since the last hit taken.
    hit: Option<f32>,
}

fn feel(
    fight: Res<Match>,
    time: Res<Time>,
    options: Res<Options>,
    mut events: MessageReader<FightEvent>,
    mut faces: ResMut<Faces>,
) {
    let forced = options.face.as_deref().and_then(parse_mood);
    let delta = time.delta_secs();
    for face in &mut faces.0 {
        face.hit = face.hit.map(|since| since + delta);
    }
    for FightEvent(event) in events.read() {
        if let Event::Hit { attacker, .. } = *event {
            faces.0[1 - attacker].hit = Some(0.0);
        }
    }
    for (who, face) in faces.0.iter_mut().enumerate() {
        face.mood
            .ease(forced.unwrap_or_else(|| wanted(&fight.sim, who)), delta);
    }
}

/// The eyes follow the opponent and show the mood.
fn look(
    fight: Res<Match>,
    time: Res<Time>,
    bodies: Query<(&Body, &Animator)>,
    places: Query<&GlobalTransform>,
    mut faces: ResMut<Faces>,
    mut materials: ResMut<Assets<Surface>>,
) {
    for (body, animator) in &bodies {
        let Some((eyes, head, lidded)) = &animator.eyes else {
            continue;
        };
        let face = &mut faces.0[body.who];
        let other = bodies.iter().find(|(other, _)| other.who != body.who);
        let target = other.and_then(|(_, other)| places.get(other.neck).ok());
        let (Ok(head), Some(target)) = (places.get(*head), target) else {
            continue;
        };
        let fighter = &fight.sim.state.fighters[body.who];
        let over = fighter.health <= 0 || matches!(fighter.action, Action::Damned(_));
        // Seen from the face: to its left, up and ahead.
        let way = head.rotation().inverse() * (target.translation() - head.translation());
        let way = way.normalize_or(Vec3::Z);
        let mut aim = if over || way.z < 0.1 {
            Vec2::ZERO
        } else {
            Vec2::new(way.x.clamp(-0.36, 0.36), way.y.clamp(-0.2, 0.2))
        };
        let waiting = matches!(
            fighter.action,
            Action::Idle | Action::Walk(_) | Action::Crouch | Action::Block { .. }
        );
        if waiting && !over {
            aim += glance(time.elapsed_secs(), body.who);
        }
        let mood = face.mood;
        let mut shape = lids(&mood);
        let dead = matches!(fighter.action, Action::Dead)
            || matches!(fighter.action, Action::Down if fighter.health <= 0);
        if dead {
            shape.x = 1.0;
        }
        face.gaze
            .smooth_nudge(&aim.extend(shape.x), 14.0, time.delta_secs());
        shape.x = face.gaze.z;
        if let Some(since) = face.hit {
            shape.x = shape.x.max(flinch_blink(since));
        }
        // Half, because the picture of the eye is two radii wide. Its rows count downwards.
        let wanted_eyes = Vec4::new(
            face.gaze.x * 0.5,
            face.gaze.y * -0.5,
            f32::from(u8::from(*lidded)),
            f32::from(u8::from(over)),
        );
        let flare = 0.8 * mood.anger - 0.5 * mood.pain;
        let wanted_face = Vec4::new(pupil(&mood), flare, 0.0, 0.0);
        let Some(shown) = materials.get(eyes) else {
            continue;
        };
        let shown = &shown.extension;
        // Changing a material costs time, so do it in steps.
        let changed = shown.eyes.distance(wanted_eyes) > 0.012
            || (shown.lids - shape).abs().max_element() > 0.03
            || (shown.face - wanted_face).abs().max_element() > 0.01;
        if changed && let Some(mut material) = materials.get_mut(eyes) {
            material.extension.eyes = wanted_eyes;
            material.extension.lids = shape;
            material.extension.face = wanted_face;
        }
    }
}

/// Both eyes share one picture. Moves the eye on the +x side to the right of it in the texture
/// coordinates, by 2, so the shader knows which way the nose is. Twins share the mesh: once is
/// enough.
pub fn tell_eyes_apart(mesh: &mut Mesh) {
    let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    if points.is_empty() {
        return;
    }
    let middle = points.iter().map(|p| p[0]).sum::<f32>() / points.len() as f32;
    let right: Vec<bool> = points.iter().map(|p| p[0] > middle).collect();
    let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
    else {
        return;
    };
    if uvs.iter().any(|uv| uv[0] > 1.5) {
        return;
    }
    for (uv, right) in uvs.iter_mut().zip(right) {
        if right {
            uv[0] += 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use devilish_sim::{FighterDef, Rules};

    fn sim() -> Sim {
        let def = FighterDef::from_ron(include_str!("../../../assets/fighters/queen.ron"));
        let def = Arc::new(def.unwrap());
        Sim::new([def.clone(), def], Rules::default())
    }

    #[test]
    fn each_action_has_its_feeling() {
        let mut sim = sim();
        let mut feel = |action: Action| {
            sim.state.fighters[0].action = action;
            wanted(&sim, 0)
        };
        let calm = feel(Action::Idle);
        assert!(calm.anger < 0.3 && calm.pain == 0.0 && calm.fear == 0.0);
        let strike = feel(Action::Attack(0));
        assert!(strike.anger >= 0.5);
        assert_eq!(feel(Action::HitStun(10)).pain, 1.0);
        assert_eq!(feel(Action::Victory).glee, 1.0);
        assert_eq!(feel(Action::Dead).slack, 1.0);
        assert!(feel(Action::Dazed).fear > 0.5);
        sim.state.fighters[0].health = 1;
        assert!(wanted(&sim, 0).fear > 0.2, "near death a fighter is afraid");
    }

    #[test]
    fn heavy_moves_are_angrier_than_light_ones() {
        let sim = sim();
        let all: Vec<f32> = sim.defs[0].moves.iter().map(strength).collect();
        let (low, high) = all
            .iter()
            .fold((1.0f32, 0.0f32), |(l, h), &s| (l.min(s), h.max(s)));
        assert!(low < 0.3 && high > 0.8, "{low} {high}");
    }

    #[test]
    fn moods_are_read_from_the_command_line() {
        assert_eq!(parse_mood("calm"), Some(Mood::default()));
        let mixed = parse_mood("anger=0.5,fear").unwrap();
        assert_eq!((mixed.anger, mixed.fear), (0.5, 1.0));
        assert_eq!(parse_mood("sorrow"), None);
    }

    #[test]
    fn pain_comes_at_once_and_fades_slowly() {
        let mut mood = Mood::default();
        let hurt = Mood {
            pain: 1.0,
            ..default()
        };
        for _ in 0..6 {
            mood.ease(hurt, 1.0 / 60.0);
        }
        assert!(mood.pain > 0.9, "{}", mood.pain);
        for _ in 0..6 {
            mood.ease(Mood::default(), 1.0 / 60.0);
        }
        assert!(mood.pain > 0.7, "{}", mood.pain);
        for _ in 0..120 {
            mood.ease(Mood::default(), 1.0 / 60.0);
        }
        assert!(mood.pain < 0.01);
    }

    #[test]
    fn shapes_follow_the_mood_and_stay_in_range() {
        let calm = weights(&Mood::default());
        assert!(
            calm.iter().all(|it| *it == 0.0),
            "a calm face keeps its shape"
        );
        let full = Mood {
            anger: 1.0,
            pain: 1.0,
            fear: 1.0,
            glee: 1.0,
            slack: 1.0,
        };
        assert!(weights(&full).iter().all(|it| (0.0..=1.0).contains(it)));
        let angry = weights(&parse_mood("anger").unwrap());
        assert!(angry[Shape::BrowDownL as usize] > 0.9);
        assert_eq!(angry[Shape::Smile as usize], 0.0);
        let glad = weights(&parse_mood("glee").unwrap());
        assert!(glad[Shape::Smile as usize] > 0.9);
    }

    #[test]
    fn lids_and_pupils_stay_in_their_range() {
        for anger in [0.0, 0.5, 1.0] {
            for pain in [0.0, 1.0] {
                for fear in [0.0, 1.0] {
                    for slack in [0.0, 1.0] {
                        let mood = Mood {
                            anger,
                            pain,
                            fear,
                            glee: 1.0 - pain,
                            slack,
                        };
                        let shape = lids(&mood);
                        assert!(shape.min_element() >= 0.0 && shape.max_element() <= 1.0);
                        assert!((0.1..=0.26).contains(&pupil(&mood)));
                    }
                }
            }
        }
        let angry = Mood {
            anger: 1.0,
            ..default()
        };
        let hurt = Mood {
            pain: 1.0,
            ..default()
        };
        assert!(pupil(&angry) > pupil(&Mood::default()));
        assert!(pupil(&hurt) < pupil(&Mood::default()));
        assert!(lids(&angry).y > 0.9);
    }

    #[test]
    fn glances_are_small_and_the_same_every_time() {
        let mut moved = 0;
        for step in 0..600 {
            let seconds = step as f32 / 60.0;
            let one = glance(seconds, 0);
            assert_eq!(one, glance(seconds, 0));
            assert!(one.x.abs() <= 0.07 && one.y.abs() <= 0.035);
            if one != Vec2::ZERO {
                moved += 1;
            }
        }
        // Now and then, not always.
        assert!((100..500).contains(&moved), "{moved}");
    }

    #[test]
    fn a_blink_after_a_hit_closes_and_opens() {
        assert_eq!(flinch_blink(0.0), 0.0);
        assert_eq!(flinch_blink(0.05), 1.0);
        assert_eq!(flinch_blink(0.3), 0.0);
    }
}
