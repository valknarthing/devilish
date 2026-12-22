//! Effects: sparks, blood, smoke, weapon trails, projectiles and severed heads.
//!
//! All particles are kept on the CPU and drawn as two meshes, one that adds light and one that
//! covers. A fight needs a few hundred at most, so this stays cheap and easy to follow.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_1_SQRT_2, PI};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use devilish_sim::data::Kind;
use devilish_sim::{Action, Event};

use crate::air::Vapour;
use crate::arena::Fire;
use crate::bridge::{FightEvent, Fleeting, Match, to_scene};
use crate::cli::{Gore, Options};
use crate::flow::Flow;
use crate::model::{Looks, Magic, Part, PartKind, current_scene, current_strike};
use crate::save::Save;
use crate::stage::Eye;

/// Upper limit, old particles go first.
const MAX_PARTICLES: usize = 2600;
/// Positions remembered for a weapon trail.
const TRAIL: usize = 14;
/// Seconds between two points of a trail, whatever the frame rate.
const TRAIL_STEP: f32 = 0.9 / 60.0;
/// Life of particles that are made anew for every picture.
pub const ONCE: f32 = 0.0001;

/// How a particle is drawn, from the first layer to the last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Wet and shining: reflects the lights around it.
    Blood,
    /// Covers what is behind: smoke, dust, ash.
    Matter,
    /// Adds light: fire, sparks, magic.
    #[default]
    Glow,
}

/// One particle.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    /// Size at the start and at the end.
    pub size: (f32, f32),
    /// Linear colour, may exceed 1 to glow.
    pub color: [f32; 4],
    pub gravity: f32,
    /// Speed lost per second.
    pub drag: f32,
    /// Seconds of movement shown as a streak.
    pub stretch: f32,
    /// Strength of random swaying.
    pub drift: f32,
    pub layer: Layer,
    /// Becomes a stain where it lands.
    pub stains: bool,
    /// Lies flat on the floor.
    pub flat: bool,
    /// Shape of the particle.
    pub sprite: Sprite,
    /// Turn at the start and per second, in radians.
    pub turn: (f32, f32),
    /// Fades within this many metres in front of a surface, 0 for a hard edge.
    pub soft: f32,
}

/// A shock wave that bends the picture.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub struct Wave {
    pub at: Vec3,
    pub age: f32,
    pub life: f32,
    /// Radius at the end, in metres.
    pub size: f32,
}

/// Shapes in the particle atlas, from left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sprite {
    /// Soft round light or smoke.
    #[default]
    Dot,
    /// A hard drop.
    Drop,
    /// A bright star with rays.
    Flare,
    /// A ring of light, for shock waves.
    Ring,
    /// A ragged cloud.
    Smoke,
    /// A tongue of fire.
    Flame,
    /// A thin line, stretched along the movement.
    Streak,
    /// A curling ribbon of mist.
    Wisp,
}

impl Sprite {
    const ALL: [Self; 8] = [
        Self::Dot,
        Self::Drop,
        Self::Flare,
        Self::Ring,
        Self::Smoke,
        Self::Flame,
        Self::Streak,
        Self::Wisp,
    ];

    /// Texture corners of the shape.
    fn corners(self) -> [[f32; 2]; 4] {
        let index = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        strip(index, Self::ALL.len())
    }

    /// Brightness at a point: clouds are light above and dark below.
    fn shade(self, x: f32, y: f32) -> f32 {
        if self != Self::Smoke {
            return 1.0;
        }
        let cloud = |x: f32, y: f32| fractal(x * 2.2 + 3.1, y * 2.2 - 1.7);
        let slope = cloud(x, y) - cloud(x + 0.10, y + 0.16);
        (0.74 + 1.5 * slope + 0.12 * y).clamp(0.35, 1.0)
    }

    /// Opacity of the shape at a point from -1 to 1; `x` across, `y` up.
    fn alpha(self, x: f32, y: f32) -> f32 {
        let far = x.hypot(y);
        let soft = (1.0 - far.min(1.0) * far.min(1.0)).powi(2);
        match self {
            Self::Dot => soft,
            Self::Drop => ((1.0 - far) * 5.0).clamp(0.0, 1.0),
            Self::Flare => {
                let core = (-far * 7.0).exp();
                let ray =
                    |a: f32, b: f32| (-a.abs() * 38.0).exp() * (1.0 - b.abs()).max(0.0).powi(2);
                let (u, v) = ((x + y) * FRAC_1_SQRT_2, (x - y) * FRAC_1_SQRT_2);
                (core + ray(x, y) + ray(y, x) + 0.45 * (ray(u, v) + ray(v, u))).min(1.0)
                    * soft.sqrt()
            }
            Self::Ring => {
                let band = (-((far - 0.78) / 0.09).powi(2)).exp();
                (band + 0.18 * soft).min(1.0)
            }
            Self::Smoke => {
                let cloud = fractal(x * 2.2 + 3.1, y * 2.2 - 1.7);
                (soft * (0.35 + 1.1 * cloud) - 0.12).clamp(0.0, 1.0)
            }
            Self::Flame => {
                // Broad below, winding and pointed above, torn by noise the more the higher.
                let high = ((y + 1.0) * 0.5).clamp(0.0, 1.0);
                let x = x + 0.42 * high * (y * 3.4 + 0.8).sin() * (1.0 - 0.4 * high);
                let width = (1.0 - high).powf(0.7) * 0.62 + 0.05;
                let shape = (1.0 - (x / width).powi(2)).max(0.0) * (1.0 - y.abs().powi(4)).max(0.0);
                let lick = fractal(x * 4.2, y * 1.5 + 5.0);
                (shape * (0.75 + 0.9 * lick) - 0.12 - 0.5 * high * (1.0 - lick)).clamp(0.0, 1.0)
            }
            Self::Streak => (-x.abs() * 9.0).exp() * (1.0 - y * y).max(0.0),
            Self::Wisp => {
                let bend = x - 0.35 * (y * 2.4).sin();
                let band = (-(bend / 0.22).powi(2)).exp() * (1.0 - y * y).max(0.0);
                band * (0.5 + fractal(x * 2.0 + 9.0, y * 3.0))
            }
        }
    }
}

/// Corners of one of `count` pictures that stand side by side.
fn strip(index: usize, count: usize) -> [[f32; 2]; 4] {
    let (left, right) = (
        index as f32 / count as f32,
        (index + 1) as f32 / count as f32,
    );
    [[left, 1.0], [right, 1.0], [right, 0.0], [left, 0.0]]
}

/// Smooth random values around 0.5 for clouds and flames, the same on every start.
fn fractal(x: f32, y: f32) -> f32 {
    fn hash(x: i32, y: i32) -> f32 {
        let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32
    }
    fn noise(x: f32, y: f32) -> f32 {
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let top = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
        let bottom = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
        top + (bottom - top) * sy
    }
    (0..4)
        .map(|octave| {
            let scale = (1 << octave) as f32;
            noise(x * scale, y * scale) / scale
        })
        .sum::<f32>()
        / 1.875
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            age: 0.0,
            life: 1.0,
            size: (0.1, 0.0),
            color: [1.0; 4],
            gravity: 0.0,
            drag: 0.0,
            stretch: 0.0,
            drift: 0.0,
            layer: Layer::Glow,
            stains: false,
            flat: false,
            sprite: Sprite::Dot,
            turn: (0.0, 0.0),
            soft: 0.0,
        }
    }
}

/// All particles and their source of randomness.
#[derive(Resource)]
pub struct Particles {
    list: VecDeque<Particle>,
    seed: u32,
    /// Place and strength of a short light.
    pub glare: Option<(Vec3, f32)>,
    /// The calm setting: flares and rings stay dim and small.
    pub calm: bool,
    /// Shock waves on their way.
    pub waves: Vec<Wave>,
    /// Place and strength of a hit that smears the picture.
    pub blow: Option<(Vec3, f32)>,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            list: VecDeque::new(),
            seed: 0x9E37_79B9,
            glare: None,
            calm: false,
            waves: Vec::new(),
            blow: None,
        }
    }
}

impl Particles {
    /// Adds a particle.
    pub fn add(&mut self, particle: Particle) {
        if self.list.len() >= MAX_PARTICLES {
            self.list.pop_front();
        }
        self.list.push_back(particle);
    }

    /// Removes everything that is still in the air or on the floor.
    pub fn clear(&mut self) {
        self.list.clear();
        self.waves.clear();
        (self.glare, self.blow) = (None, None);
    }

    /// All particles, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Particle> {
        self.list.iter()
    }

    /// Sends a shock wave through the air.
    pub fn wave(&mut self, at: Vec3, size: f32, life: f32) {
        self.waves.push(Wave {
            at,
            age: 0.0,
            life,
            size,
        });
    }

    /// Random number between `from` and `to`.
    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        from + (to - from) * (self.seed as f32 / u32::MAX as f32)
    }

    /// True in `share` of all cases.
    pub fn chance(&mut self, share: f32) -> bool {
        self.range(0.0, 1.0) < share
    }

    /// Whole number for `amount` that is right on average, however short a frame is.
    pub fn share(&mut self, amount: f32) -> usize {
        amount as usize + usize::from(self.chance(amount.fract()))
    }

    /// Random point in a horizontal circle.
    pub fn flat(&mut self, radius: f32) -> Vec3 {
        let (angle, part) = (self.range(0.0, std::f32::consts::TAU), self.range(0.0, 1.0));
        Vec3::new(angle.cos(), 0.0, angle.sin()) * radius * part.sqrt()
    }

    /// Random direction.
    pub fn any(&mut self) -> Vec3 {
        let up = self.range(-1.0, 1.0);
        let angle = self.range(0.0, std::f32::consts::TAU);
        let flat = (1.0 - up * up).sqrt();
        Vec3::new(angle.cos() * flat, up, angle.sin() * flat)
    }

    /// Throws sparks.
    pub fn sparks(&mut self, at: Vec3, along: Vec3, count: usize, speed: f32, color: [f32; 4]) {
        for _ in 0..count {
            let velocity = (self.any() + along * 0.8) * self.range(0.25, 1.0) * speed;
            let life = self.range(0.16, 0.5);
            let size = self.range(0.012, 0.03);
            self.add(Particle {
                position: at,
                velocity,
                life,
                size: (size, size * 0.3),
                color,
                gravity: 7.0,
                drag: 2.5,
                stretch: 0.035,
                ..default()
            });
        }
    }

    /// Throws blood.
    pub fn blood(&mut self, at: Vec3, along: Vec3, count: usize, speed: f32) {
        for _ in 0..count * 2 {
            let velocity = (self.any() * 0.6 + along) * self.range(0.1, 1.0) * speed;
            let share = self.range(0.0, 1.0);
            // Many fine drops and a few big ones.
            let size = 0.0025 + 0.0105 * share * share;
            self.add(Particle {
                position: at + velocity * 0.01,
                velocity,
                life: 2.5,
                size: (size, size),
                color: [0.17, 0.001, 0.003, 1.0],
                gravity: 9.8,
                drag: 0.6,
                stretch: 0.018,
                layer: Layer::Blood,
                stains: true,
                ..default()
            });
        }
        for _ in 0..count / 6 {
            let velocity = (self.any() * 0.5 + along) * speed * 0.25;
            let (turn, life) = (self.range(0.0, 6.3), self.range(0.3, 0.55));
            self.add(Particle {
                position: at,
                velocity,
                life,
                size: (0.1, 0.46),
                color: [0.16, 0.005, 0.007, 0.6],
                drag: 3.0,
                layer: Layer::Matter,
                sprite: Sprite::Smoke,
                turn: (turn, 0.8),
                soft: 0.15,
                ..default()
            });
        }
    }

    /// A pool of blood that spreads slowly under a body.
    pub fn pool(&mut self, at: Vec3, size: f32) {
        for i in 0..3 {
            let off = self.flat(0.12 * size);
            let turn = self.range(0.0, 60.0);
            self.add(Particle {
                position: Vec3::new(at.x + off.x, 0.0105 + i as f32 * 0.0004, at.z + off.z),
                life: 18.0,
                size: (0.06 * size, [1.5, 1.1, 0.9][i] * size),
                color: [0.08, 0.0005, 0.0012, 1.0],
                layer: Layer::Blood,
                flat: true,
                turn: (turn, 0.0),
                ..default()
            });
        }
    }

    /// A tongue of flame or a spark above it.
    pub fn flame(&mut self, at: Vec3, force: f32) {
        let up = self.range(1.2, 3.4) * force;
        let velocity = Vec3::new(self.range(-0.25, 0.25), up, self.range(-0.25, 0.25));
        if self.chance(0.12) {
            self.sparks(at, Vec3::Y, 1, 3.0 * force, [14.0, 4.0, 0.7, 1.0]);
        }
        let life = self.range(0.18, 0.42);
        let (wide, turn) = (self.range(0.11, 0.24), self.range(0.0, 6.3));
        self.add(Particle {
            position: at,
            velocity,
            life,
            size: (wide * force, 0.05),
            color: [5.0, 1.0, 0.12, 0.6],
            stretch: 0.1,
            soft: 0.5,
            turn: (turn, 0.0),
            sprite: Sprite::Flame,
            ..default()
        });
        // Above the flames it smokes.
        if self.chance(0.15) {
            let (turn, spin) = (self.range(0.0, 6.3), self.range(-0.8, 0.8));
            let life = self.range(0.9, 1.7);
            self.add(Particle {
                position: at + Vec3::Y * 0.55 * force,
                velocity: velocity * 0.35 + Vec3::Y * 0.5,
                life,
                size: (0.14 * force, 0.6 * force),
                color: [0.06, 0.05, 0.047, 0.5],
                drag: 0.5,
                drift: 0.5,
                layer: Layer::Matter,
                sprite: Sprite::Smoke,
                turn: (turn, spin),
                soft: 0.4,
                ..default()
            });
        }
    }

    /// A star of light that turns while it fades.
    pub fn flare(&mut self, at: Vec3, size: f32, color: [f32; 4], life: f32) {
        let (size, color) = self.soften(size, color);
        let (turn, spin) = (self.range(0.0, 1.6), self.range(-2.5, 2.5));
        self.add(Particle {
            position: at,
            life,
            size: (size, size * 1.35),
            color,
            sprite: Sprite::Flare,
            turn: (turn, spin),
            ..default()
        });
    }

    /// Flashes for the calm setting: a fifth of the light, two thirds of the size.
    fn soften(&self, size: f32, color: [f32; 4]) -> (f32, [f32; 4]) {
        if !self.calm {
            return (size, color);
        }
        let [r, g, b, a] = color;
        let dim = |c: f32| (c * 0.2).min(1.0);
        (size * 0.65, [dim(r), dim(g), dim(b), a * 0.6])
    }

    /// A ring that races outwards: the shock of a blow.
    pub fn ring(&mut self, at: Vec3, size: f32, color: [f32; 4], life: f32) {
        let (size, color) = self.soften(size, color);
        self.add(Particle {
            position: at,
            life,
            size: (size * 0.2, size),
            color,
            sprite: Sprite::Ring,
            ..default()
        });
    }

    /// Dark clouds that swell and turn.
    pub fn smoke(&mut self, at: Vec3, count: usize, color: [f32; 4], speed: f32) {
        for _ in 0..count {
            let out = self.any();
            let (turn, spin) = (self.range(0.0, 6.3), self.range(-0.9, 0.9));
            let life = self.range(0.7, 1.7);
            let size = self.range(0.14, 0.24);
            self.add(Particle {
                position: at + out * 0.08,
                velocity: out * speed + Vec3::Y * 0.4,
                life,
                size: (size, size * 3.2),
                color,
                drag: 3.0,
                layer: Layer::Matter,
                sprite: Sprite::Smoke,
                turn: (turn, spin),
                soft: 0.3,
                ..default()
            });
        }
    }

    /// Glowing embers that drift upwards and sway.
    pub fn embers(&mut self, at: Vec3, count: usize, color: [f32; 4], speed: f32) {
        for _ in 0..count {
            let out = self.any();
            let life = self.range(0.5, 1.2);
            let size = self.range(0.008, 0.02);
            self.add(Particle {
                position: at + out * 0.05,
                velocity: out * speed + Vec3::Y * 0.6,
                life,
                size: (size, size * 0.4),
                color,
                gravity: -1.2,
                drag: 2.0,
                drift: 4.0,
                ..default()
            });
        }
    }

    /// Thin lines of light that burst out of an impact.
    pub fn streaks(&mut self, at: Vec3, along: Vec3, count: usize, speed: f32, color: [f32; 4]) {
        for _ in 0..count {
            let velocity =
                (self.any() + along * 0.6).normalize_or(Vec3::Y) * self.range(0.5, 1.0) * speed;
            let life = self.range(0.07, 0.16);
            self.add(Particle {
                position: at,
                velocity,
                life,
                size: (0.018, 0.004),
                color,
                drag: 6.0,
                stretch: 0.05,
                sprite: Sprite::Streak,
                ..default()
            });
        }
    }

    /// Everything a blow leaves in the air, in the colour of the attacker's magic.
    pub fn impact(&mut self, at: Vec3, along: Vec3, strength: f32, color: [f32; 4]) {
        let s = strength;
        let tint = |factor: f32| [color[0] * factor, color[1] * factor, color[2] * factor, 1.0];
        // In front of the bodies, so that limbs do not hide the light.
        let front = at + Vec3::Z * 0.45;
        self.flare(front, 0.24 * s, [9.0, 7.0, 5.0, 1.0], 0.1);
        self.flare(front, 0.6 * s, tint(0.5), 0.2);
        self.ring(at, 0.7 * s, tint(0.35), 0.16);
        if s > 0.8 {
            self.wave(at, 1.3 * s, 0.32);
            self.blow = Some((at, 0.034 * s.min(1.5)));
            self.ring(at, 1.15 * s, tint(0.14), 0.24);
        }
        self.streaks(at, along, (16.0 * s) as usize, 14.0 * s + 4.0, tint(1.0));
        self.sparks(
            at,
            along,
            (20.0 * s) as usize,
            7.0 * s + 2.0,
            [16.0, 6.0, 1.5, 1.0],
        );
        self.embers(at, (10.0 * s) as usize, tint(0.5), 1.6 * s);
        self.smoke(
            at,
            (6.0 * s) as usize + 2,
            [0.075, 0.065, 0.065, 0.42],
            0.8 * s,
        );
    }

    /// Steel meets steel: cold light and bright chips, no blood.
    pub fn clash(&mut self, at: Vec3, along: Vec3) {
        self.flare(at + Vec3::Z * 0.45, 0.3, [5.0, 6.5, 9.0, 1.0], 0.1);
        self.ring(at, 0.55, [1.2, 1.7, 3.0, 0.6], 0.16);
        self.streaks(at, along, 14, 10.0, [6.0, 8.0, 14.0, 1.0]);
        self.sparks(at, along, 18, 6.0, [9.0, 9.0, 12.0, 1.0]);
    }

    /// A short bright flash.
    pub fn flash(&mut self, at: Vec3, size: f32, color: [f32; 4]) {
        // White-hot in the middle, ragged further out: a large plain spot would look like a disc.
        for (share, strength, sprite) in [
            (1.0, 0.35, Sprite::Smoke),
            (0.75, 0.6, Sprite::Smoke),
            (0.4, 1.4, Sprite::Dot),
        ] {
            let turn = self.range(0.0, std::f32::consts::TAU);
            self.add(Particle {
                position: at,
                life: 0.11,
                size: (size * share, size * share * 1.9),
                color: color.map(|c| c * strength),
                sprite,
                turn: (turn, 1.5),
                ..default()
            });
        }
    }

    /// A figure dissolves into black shreds.
    pub fn vanish(&mut self, feet: Vec3, color: [f32; 4]) {
        for i in 0..70 {
            let at = feet + self.flat(0.3) + Vec3::Y * self.range(0.1, 1.9);
            let out = self.any();
            let life = self.range(0.3, 0.8);
            let shred = i % 3 > 0;
            self.add(Particle {
                position: at,
                velocity: out * 2.6 + Vec3::Y * 1.1,
                life,
                size: if shred { (0.11, 0.02) } else { (0.025, 0.0) },
                color: if shred {
                    [0.012, 0.004, 0.008, 0.9]
                } else {
                    color
                },
                drag: 2.2,
                drift: 5.0,
                stretch: if shred { 0.06 } else { 0.03 },
                layer: if shred { Layer::Matter } else { Layer::Glow },
                ..default()
            });
        }
    }

    /// Life flows from a wound to its thief.
    fn drain(&mut self, from: Vec3, to: Vec3) {
        for _ in 0..46 {
            let start = from + self.any() * 0.28;
            let life = self.range(0.25, 0.6);
            self.add(Particle {
                position: start,
                velocity: (to - start) / life,
                life,
                size: (0.03, 0.012),
                color: Magic::Blood.color(),
                stretch: 0.03,
                ..default()
            });
        }
    }

    /// Dust from the floor.
    pub fn dust(&mut self, at: Vec3, count: usize, speed: f32) {
        for _ in 0..count {
            let away = self.flat(1.0);
            let life = self.range(0.7, 1.6);
            let (turn, spin) = (self.range(0.0, 6.3), self.range(-0.7, 0.7));
            self.add(Particle {
                position: at + away * 0.15 + Vec3::Y * 0.08,
                velocity: away * speed + Vec3::Y * 0.35,
                life,
                size: (0.16, 0.7),
                color: [0.13, 0.11, 0.105, 0.4],
                drag: 3.2,
                layer: Layer::Matter,
                sprite: Sprite::Smoke,
                turn: (turn, spin),
                soft: 0.3,
                ..default()
            });
        }
    }
}

#[derive(Component)]
struct Canvas(Layer);

/// Short light of an impact.
#[derive(Component)]
pub struct ImpactLight(f32);

#[derive(Component)]
struct ProjectileLight;

/// Recent positions of a weapon: tip and middle.
#[derive(Resource, Default)]
struct Trails([VecDeque<(Vec3, Vec3)>; 2], [f32; 2]);

/// Draws all effects.
pub fn plugin(app: &mut App) {
    app.init_resource::<Particles>()
        .init_resource::<Trails>()
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (
                clean,
                react,
                raise_hands,
                grow_rubies,
                burn,
                move_hands,
                projectiles,
                frost,
                drink,
                fade,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (record_trails, draw)
                .chain()
                .after(TransformSystems::Propagate),
        );
}

/// A texture made by hand.
fn picture([width, height]: [u32; 2], pixels: Vec<u8>, format: TextureFormat) -> Image {
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        pixels,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Shapes of blood side by side: a round drop and splashes. Colours with opacity, and relief.
const SPLATS: usize = 8;

/// Height of blood at a point from -1 to 1, 0 where the floor is dry.
fn splat(kind: usize, x: f32, y: f32) -> f32 {
    let far = x.hypot(y);
    if kind == 0 {
        return (1.0 - far * far).max(0.0).sqrt();
    }
    let seed = kind as f32 * 7.3;
    // A pool with fingers, and drops that flew on.
    let angle = y.atan2(x);
    let rim = fractal(angle.cos() * 1.9 + seed, angle.sin() * 1.9 - seed);
    let finger = fractal(angle.cos() * 5.0 - seed, angle.sin() * 5.0 + seed);
    let mut height = (0.24 + 0.34 * rim + 0.5 * (finger - 0.45).max(0.0)) - far;
    for drop in 0..9 {
        let turn = drop as f32 * 2.4 + seed;
        let reach = 0.55 + 0.38 * (turn * 3.7).sin().abs();
        let size = 0.03 + 0.07 * (turn * 5.1).cos().abs();
        let (dx, dy) = (x - turn.cos() * reach, y - turn.sin() * reach);
        height = height.max(size - dx.hypot(dy));
    }
    (height.clamp(0.0, 0.09) / 0.09).sqrt()
}

/// Colours and relief of all splashes, with smaller versions: stains are mostly seen from the side.
fn splats() -> (Image, Image) {
    const SIDE: usize = 128;
    const LEVELS: u32 = 5;
    let (mut color, mut relief) = (Vec::new(), Vec::new());
    for level in 0..LEVELS {
        let side = SIDE >> level;
        let step = 2.0 / side as f32;
        let at = |v: usize| (v as f32 + 0.5) * step - 1.0;
        for (row, column) in (0..side).flat_map(|y| (0..side * SPLATS).map(move |x| (y, x))) {
            let (kind, x, y) = (column / side, at(column % side), -at(row));
            let height = splat(kind, x, y);
            let opacity = (height * 1.6).min(1.0);
            // Thin blood is brighter than a deep pool.
            let tone = 255.0 - 70.0 * height;
            color.extend([tone as u8, tone as u8, tone as u8, (opacity * 255.0) as u8]);
            let steep = if kind == 0 { 0.9 } else { 0.16 };
            let slope = |dx: f32, dy: f32| {
                (splat(kind, x - dx, y - dy) - splat(kind, x + dx, y + dy)) / (2.0 * step) * steep
            };
            let normal = Vec3::new(slope(step, 0.0), slope(0.0, step), 1.0).normalize();
            let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0) as u8;
            relief.extend([byte(normal.x), byte(normal.y), byte(normal.z), 255]);
        }
    }
    let image = |mut pixels: Vec<u8>, format| {
        let smaller = pixels.split_off(SIDE * SIDE * SPLATS * 4);
        let mut image = picture([(SIDE * SPLATS) as u32, SIDE as u32], pixels, format);
        if let Some(data) = &mut image.data {
            data.extend(smaller);
            image.texture_descriptor.mip_level_count = LEVELS;
        }
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            anisotropy_clamp: 8,
            ..ImageSamplerDescriptor::linear()
        });
        image
    };
    (
        image(color, TextureFormat::Rgba8UnormSrgb),
        image(relief, TextureFormat::Rgba8Unorm),
    )
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vapours: ResMut<Assets<Vapour>>,
    server: Res<AssetServer>,
) {
    // All shapes side by side: opacity, and brightness for shapes with their own shading.
    const SIDE: u32 = 256;
    let count = Sprite::ALL.len() as u32;
    let mut pixels = Vec::with_capacity((SIDE * SIDE * count * 4) as usize);
    let at = |v: u32| (v as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
    for y in 0..SIDE {
        for x in 0..SIDE * count {
            let sprite = Sprite::ALL[(x / SIDE) as usize];
            let (x, y) = (at(x % SIDE), -at(y));
            let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
            let shade = byte(sprite.shade(x, y));
            pixels.extend([shade, shade, shade, byte(sprite.alpha(x, y))]);
        }
    }
    let shapes = images.add(picture(
        [SIDE * count, SIDE],
        pixels,
        TextureFormat::Rgba8UnormSrgb,
    ));
    let (color, relief) = splats();
    let wet = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(color)),
        normal_map_texture: Some(images.add(relief)),
        perceptual_roughness: 0.2,
        reflectance: 0.45,
        // Its reflections are red as well, otherwise the sky makes it grey.
        specular_tint: Color::linear_rgb(1.0, 0.12, 0.1),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    for layer in [Layer::Blood, Layer::Matter, Layer::Glow] {
        let mut canvas = commands.spawn((
            Canvas(layer),
            Mesh3d(meshes.add(Quads::default().mesh())),
            NoFrustumCulling,
            NotShadowCaster,
        ));
        if layer == Layer::Blood {
            canvas.insert(MeshMaterial3d(wet.clone()));
        } else {
            let adds = f32::from(u8::from(layer == Layer::Glow));
            canvas.insert(MeshMaterial3d(vapours.add(Vapour {
                shapes: shapes.clone(),
                adds: Vec4::splat(adds),
            })));
        }
    }
    commands.insert_resource(Pieces::load(&server));
    let poses: Vec<_> = (0..POSES)
        .map(|i| meshes.add(bony_hand(i as f32 / (POSES - 1) as f32)))
        .collect();
    commands.insert_resource(Bones(
        poses[1].clone(),
        materials.add(StandardMaterial {
            // The colours are in the mesh.
            base_color: Color::WHITE,
            perceptual_roughness: 0.88,
            reflectance: 0.3,
            emissive: LinearRgba::rgb(0.012, 0.005, 0.04),
            ..default()
        }),
        poses,
    ));
    commands.spawn((
        ImpactLight(0.0),
        PointLight {
            color: Color::srgb(1.0, 0.6, 0.3),
            intensity: 0.0,
            range: 7.0,
            ..default()
        },
    ));
}

/// Turns events into particles.
fn react(
    mut events: MessageReader<FightEvent>,
    fight: Res<Match>,
    options: Res<Options>,
    looks: Res<Looks>,
    mut particles: ResMut<Particles>,
    light: Single<(&mut ImpactLight, &mut Transform)>,
) {
    let (mut light, mut place) = light.into_inner();
    let fighters = &fight.sim.state.fighters;
    let mut glow = |at: Vec3, strength: f32| {
        light.0 = strength;
        place.translation = at + Vec3::Z * 0.7;
    };
    for FightEvent(event) in events.read() {
        match *event {
            Event::Hit {
                attacker,
                at,
                heavy,
                ..
            } => {
                let at = to_scene(at.0, at.1) + Vec3::Z * 0.2;
                let along = Vec3::X * fighters[attacker].facing as f32;
                let size = if heavy { 1.0 } else { 0.55 };
                let count = (26.0 * size) as usize;
                particles.impact(at, along, size, looks.0[attacker].magic.color());
                if options.gore == Gore::Full {
                    particles.blood(at, along * 0.9 + Vec3::Y * 0.35, count, 4.6 * size + 0.8);
                }
                glow(at, size);
            }
            Event::Blocked { at, attacker } | Event::Armored { at, attacker } => {
                let at = to_scene(at.0, at.1) + Vec3::Z * 0.2;
                let along = Vec3::X * -fighters[attacker].facing as f32;
                particles.clash(at, along);
                glow(at, 0.35);
            }
            Event::ProjectileClash { at } => {
                let at = to_scene(at.0, at.1);
                particles.impact(at, Vec3::ZERO, 1.5, [8.0, 5.0, 3.0, 1.0]);
                glow(at, 1.5);
            }
            Event::Crash { who } => particles.dust(fight.position(who, 1.0), 16, 2.4),
            Event::Land { who } | Event::Jump { who } => {
                particles.dust(fight.position(who, 1.0), 4, 1.2);
            }
            Event::Enhanced { who, .. } | Event::Breaker { who } => {
                let at = fight.position(who, 1.0) + Vec3::Y;
                let color = looks.0[who].magic.color();
                particles.flash(at, 1.4, color.map(|c| c * 0.35));
                particles.flare(at, 1.1, color.map(|c| c * 0.4), 0.3);
                let feet = fight.position(who, 1.0) + Vec3::Y * 0.03;
                particles.add(Particle {
                    position: feet,
                    life: 0.45,
                    size: (0.2, 2.2),
                    color: color.map(|c| c * 0.3),
                    flat: true,
                    sprite: Sprite::Ring,
                    ..default()
                });
                particles.embers(at, 24, color.map(|c| c * 0.6), 2.5);
                for _ in 0..36 {
                    let out = particles.any();
                    particles.add(Particle {
                        position: at + out * 0.3,
                        velocity: out * 5.0,
                        life: 0.4,
                        size: (0.05, 0.0),
                        color,
                        drag: 4.0,
                        stretch: 0.04,
                        ..default()
                    });
                }
                glow(at, 1.0);
            }
            Event::Countered { who, at } => {
                let at = to_scene(at.0, at.1) + Vec3::Z * 0.2;
                let color = looks.0[who].magic.color();
                particles.impact(at, Vec3::ZERO, 1.2, color);
                particles.ring(at, 2.2, color.map(|c| c * 0.2), 0.4);
                particles.wave(at, 2.2, 0.4);
                glow(at, 1.2);
            }
            Event::MoveStart { who, index }
                if fight.sim.defs[who].moves[index].kind == Kind::Super =>
            {
                // Infernal Wrath: the whole arena feels it.
                let at = fight.position(who, 1.0) + Vec3::Y;
                let color = looks.0[who].magic.color();
                particles.flare(at, 2.4, color.map(|c| c * 0.5), 0.45);
                particles.ring(at, 4.0, color.map(|c| c * 0.25), 0.55);
                particles.wave(at, 4.5, 0.7);
                let feet = fight.position(who, 1.0) + Vec3::Y * 0.03;
                for (size, life) in [(3.5, 0.6), (5.5, 0.9)] {
                    particles.add(Particle {
                        position: feet,
                        life,
                        size: (0.3, size),
                        color: color.map(|c| c * 0.35),
                        flat: true,
                        sprite: Sprite::Ring,
                        ..default()
                    });
                }
                particles.embers(at, 60, color.map(|c| c * 0.7), 4.0);
                particles.smoke(feet, 10, [0.04, 0.03, 0.03, 0.35], 2.5);
                glow(at, 2.5);
            }
            Event::Warp { who, from } => {
                let color = looks.0[who].magic.color();
                for place in [to_scene(from.0, from.1), fight.position(who, 1.0)] {
                    particles.vanish(place, color);
                }
                glow(fight.position(who, 1.0) + Vec3::Y, 0.8);
            }
            _ => {}
        }
        if let Event::Hit { attacker, at, .. } = *event
            && let Action::Attack(i) | Action::Throwing(i) = fighters[attacker].action
        {
            let mv = &fight.sim.defs[attacker].moves[i];
            let heals = mv.hits.iter().any(|hit| hit.heal > 0)
                || mv.throw.is_some_and(|throw| throw.heal > 0);
            if heals {
                let home = fight.position(attacker, 1.0) + Vec3::Y * 1.3;
                particles.drain(to_scene(at.0, at.1), home);
            }
        }
    }
}

/// A new fight starts on a clean floor.
fn clean(
    fight: Res<Match>,
    mut last: Local<u32>,
    mut particles: ResMut<Particles>,
    mut trails: ResMut<Trails>,
) {
    if std::mem::replace(&mut *last, fight.sim.state.tick) > fight.sim.state.tick {
        particles.clear();
        trails.0 = Default::default();
    }
}

/// Cold mist around slowed fighters.
fn frost(time: Res<Time>, fight: Res<Match>, mut particles: ResMut<Particles>) {
    for who in 0..2 {
        if fight.sim.state.fighters[who].slowed == 0 {
            continue;
        }
        for _ in 0..particles.share(time.delta_secs() * 90.0) {
            let at = fight.position(who, 1.0) + particles.flat(0.4);
            let height = particles.range(0.0, 1.7);
            let life = particles.range(0.4, 0.9);
            particles.add(Particle {
                position: at + Vec3::Y * height,
                velocity: Vec3::NEG_Y * 0.35,
                life,
                size: (0.03, 0.005),
                color: [0.9, 2.2, 4.5, 0.8],
                drift: 1.0,
                ..default()
            });
        }
    }
}

/// Blood runs from a held victim to the one who drinks it.
fn drink(time: Res<Time>, fight: Res<Match>, looks: Res<Looks>, mut particles: ResMut<Particles>) {
    for who in 0..2 {
        let drinking =
            current_strike(&fight.sim, who, &looks.0[who]).is_some_and(|strike| strike.grip);
        let Action::Throwing(i) = fight.sim.state.fighters[who].action else {
            continue;
        };
        let throw = fight.sim.defs[who].moves[i].throw;
        let frame = fight.sim.state.fighters[who].frame;
        if !drinking || !throw.is_some_and(|t| (8..t.release).contains(&frame)) {
            continue;
        }
        let facing = fight.sim.state.fighters[who].facing as f32;
        // The mouth of someone who leans forward.
        let home = fight.position(who, 1.0) + Vec3::new(facing * 0.5, 1.3, 0.1);
        let from = fight.position(1 - who, 1.0) + Vec3::Y * 1.45;
        for _ in 0..particles.share(time.delta_secs() * 160.0) {
            let life = particles.range(0.25, 0.5);
            let start = from + particles.any() * 0.12;
            let swirl = particles.any() * 0.5;
            particles.add(Particle {
                position: start,
                velocity: (home - start) / life + swirl,
                life,
                size: (0.028, 0.012),
                color: Magic::Blood.color(),
                stretch: 0.035,
                ..default()
            });
        }
    }
}

/// Something that breaks through the floor: a bony arm or a ruby.
#[derive(Component)]
pub struct Riser {
    /// How far it comes out, in metres.
    height: f32,
    /// The pose shown if it is a hand, see [`Bones`].
    pose: Option<usize>,
    age: f32,
    place: Vec3,
    lean: Quat,
}

/// Seconds a grave hand stays.
const GRASP: f32 = 0.75;

/// Mesh and material of a bony arm.
#[derive(Resource)]
pub struct Bones(
    pub Handle<Mesh>,
    pub Handle<StandardMaterial>,
    /// The hand in [`POSES`] steps from open to clenched.
    pub Vec<Handle<Mesh>>,
);

/// What a piece in [`Pieces`] is made of. The numbers are those in `tools/blender/pieces.py`.
#[derive(Clone, Copy)]
pub enum Piece {
    /// A crystal, one metre long. Its foot is at the origin.
    Ruby,
    /// A stone, about one metre wide.
    Stone,
    /// Something worse, about one metre wide.
    Flesh,
    /// Shaped like a ruby.
    Ice,
}

/// Meshes and materials of what flies around or grows, three shapes of each.
#[derive(Resource)]
pub struct Pieces {
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<StandardMaterial>>,
}

impl Pieces {
    fn load(server: &AssetServer) -> Self {
        const FILE: &str = "models/pieces.glb";
        Self {
            meshes: (0..12)
                .map(|mesh| {
                    let label = GltfAssetLabel::Primitive { mesh, primitive: 0 };
                    server.load(label.from_asset(FILE))
                })
                .collect(),
            materials: (0..4)
                .map(|index| server.load(format!("{FILE}#Material{index}/std")))
                .collect(),
        }
    }

    /// One of the shapes. Every `variant` is valid.
    pub fn mesh(&self, piece: Piece, variant: usize) -> &Handle<Mesh> {
        &self.meshes[piece as usize * 3 + variant % 3]
    }

    pub fn material(&self, piece: Piece) -> &Handle<StandardMaterial> {
        &self.materials[piece as usize]
    }

    /// Every shape with its material.
    pub fn all(&self) -> impl Iterator<Item = (&Handle<Mesh>, &Handle<StandardMaterial>)> {
        let materials = self.materials.iter().flat_map(|one| [one; 3]);
        self.meshes.iter().zip(materials)
    }
}

/// Forearm, palm and five clawed fingers. The elbow is at the origin.
/// Poses of a grave hand, from open to clenched.
const POSES: usize = 6;

/// A bony forearm and hand that comes out of the ground, 60 cm long, its palm towards +z.
/// `curl` goes from 0 (open, fingers spread) to 1 (a fist that clutches).
fn bony_hand(curl: f32) -> Mesh {
    let mut parts = Vec::new();
    // A bone is thin in the middle and has knobs at its joints.
    let mut bone = |from: Vec3, to: Vec3, radius: f32| {
        let along = to - from;
        let shape = Capsule3d::new(radius, along.length() * 0.8);
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize());
        let place = Transform::from_translation((from + to) / 2.0).with_rotation(turn);
        parts.push(Mesh::from(shape.mesh().longitudes(8).latitudes(4)).transformed_by(place));
        for (end, size) in [(from, 1.7), (to, 1.45)] {
            let knob = Sphere::new(radius * size).mesh().uv(8, 6);
            parts.push(knob.translated_by(end));
        }
    };
    // The two bones of the forearm.
    bone(
        Vec3::new(-0.03, 0.0, 0.0),
        Vec3::new(-0.02, 0.42, 0.0),
        0.016,
    );
    bone(
        Vec3::new(0.032, 0.0, 0.012),
        Vec3::new(0.02, 0.42, 0.004),
        0.012,
    );
    // The wrist: a heap of small bones.
    let mut wrist = Vec::new();
    for (x, y, z) in [
        (-0.026, 0.445, 0.0),
        (0.0, 0.45, 0.009),
        (0.026, 0.445, 0.0),
        (-0.014, 0.47, 0.006),
        (0.013, 0.472, 0.006),
        (0.032, 0.468, 0.0),
        (-0.033, 0.468, 0.0),
    ] {
        wrist.push(
            Sphere::new(0.012)
                .mesh()
                .uv(8, 6)
                .translated_by(Vec3::new(x, y, z)),
        );
    }
    let curl = curl.clamp(0.0, 1.0);
    for i in 0..4 {
        let side = (i as f32 - 1.5) * 0.034;
        let long = [0.85, 1.05, 1.1, 0.95][i];
        let knuckle = Vec3::new(side * 1.3, 0.585, 0.0);
        bone(Vec3::new(side * 0.55, 0.48, 0.004), knuckle, 0.0075);
        // Open fingers spread, closing ones come together and bend towards the palm.
        let start = Vec3::new(side * 3.2 * (1.0 - 0.7 * curl), 1.0, 0.0).normalize();
        let axis = start.cross(Vec3::Z).normalize();
        let (mut at, mut bend) = (knuckle, 0.0);
        for (k, length) in [0.075, 0.05, 0.034].into_iter().enumerate() {
            bend += 0.14 + curl * [0.95, 1.3, 0.85][k];
            let next = at + Quat::from_axis_angle(axis, bend) * start * length * long;
            bone(at, next, [0.0082, 0.007, 0.0055][k]);
            at = next;
        }
    }
    // The thumb closes across the palm.
    let base = Vec3::new(0.075, 0.5, 0.028);
    bone(Vec3::new(0.035, 0.46, 0.006), base, 0.009);
    let open = Vec3::new(0.65, 0.6, 0.45).normalize();
    let shut = Vec3::new(-0.45, 0.45, 0.75).normalize();
    let way = open.lerp(shut, curl).normalize();
    let middle = base + way * 0.045;
    bone(base, middle, 0.0078);
    let way = open.lerp(shut, (curl * 1.25).min(1.0)).normalize();
    bone(middle, middle + way * 0.032, 0.006);
    parts.extend(wrist);
    let mut whole = parts.swap_remove(0);
    for part in &parts {
        // All parts have the same attributes.
        let _ = whole.merge(part);
    }
    // Old bone: pale grey ivory that stays bone under warm light, darker at the knobs and tips, stained by the soil further down,
    // grime in patches.
    let colors: Vec<[f32; 4]> = match whole.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) => points
            .iter()
            .map(|&[x, y, z]| {
                let grime = ((x * 91.0 + y * 37.0).sin() * (z * 73.0 + y * 59.0).cos()).abs();
                let soil = (1.0 - y / 0.4).clamp(0.0, 1.0);
                let tips = ((y - 0.6) / 0.08).clamp(0.0, 1.0);
                let ivory = Vec3::new(0.66, 0.61, 0.5) * (1.0 - 0.55 * grime) * (1.0 - 0.3 * tips);
                let earth = Vec3::new(0.2, 0.17, 0.14);
                // Vertex colours are linear.
                let c = ivory.lerp(earth, soil * soil).powf(2.2);
                [c.x, c.y, c.z, 1.0]
            })
            .collect(),
        _ => Vec::new(),
    };
    if !colors.is_empty() {
        whole.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    whole
}

/// Rubies grow along the path of a crystal spell and around whoever it hits.
fn grow_rubies(
    mut commands: Commands,
    mut events: MessageReader<FightEvent>,
    fight: Res<Match>,
    looks: Res<Looks>,
    pieces: Res<Pieces>,
    mut particles: ResMut<Particles>,
    mut last: Local<[f32; 2]>,
) {
    let sim = &fight.sim;
    let crystal = |who: usize, index: usize| {
        looks.0[who].spell(&sim.defs[who].moves[index]) == Magic::Crystal
    };
    // Place, count, spread and size.
    let mut spots = Vec::new();
    for FightEvent(event) in events.read() {
        match *event {
            Event::ProjectileSpawn {
                owner,
                move_index,
                at,
            } if crystal(owner, move_index) => {
                let place = to_scene(at.0, 0);
                last[owner] = place.x;
                spots.push((place, 4, 0.22, 0.7));
            }
            Event::Hit { attacker, .. } => {
                if let Action::Attack(i) = sim.state.fighters[attacker].action
                    && crystal(attacker, i)
                {
                    let mut place = fight.position(1 - attacker, 1.0);
                    place.y = 0.0;
                    spots.push((place, 9, 0.5, 1.0));
                }
            }
            _ => {}
        }
    }
    for shot in &sim.state.projectiles {
        let x = to_scene(shot.x, 0).x;
        if crystal(shot.owner, shot.move_index) && (x - last[shot.owner]).abs() > 0.2 {
            last[shot.owner] = x;
            spots.push((Vec3::X * x, 3, 0.2, 0.8));
        }
    }
    for (centre, count, spread, size) in spots {
        for i in 0..count {
            let off = particles.flat(spread);
            let place = centre + off;
            let lean = Vec3::new(off.x * 1.1, 1.0, off.z * 1.1).normalize();
            let lean = Quat::from_rotation_arc(Vec3::Y, lean)
                * Quat::from_rotation_y(particles.range(0.0, 3.0));
            particles.sparks(place, Vec3::Y, 3, 2.6, Magic::Crystal.color());
            let height = particles.range(0.5, 1.0) * size - 0.3;
            commands.spawn((
                Fleeting,
                Riser {
                    height,
                    pose: None,
                    age: 0.0,
                    place,
                    lean,
                },
                Mesh3d(pieces.mesh(Piece::Ruby, i).clone()),
                MeshMaterial3d(pieces.material(Piece::Ruby).clone()),
                Transform::from_translation(place - Vec3::Y * 2.0),
            ));
        }
    }
}

/// Hands rise where a grave spell appears.
fn raise_hands(
    mut commands: Commands,
    mut events: MessageReader<FightEvent>,
    fight: Res<Match>,
    looks: Res<Looks>,
    bones: Res<Bones>,
    mut particles: ResMut<Particles>,
) {
    for FightEvent(event) in events.read() {
        let Event::ProjectileSpawn {
            owner,
            move_index,
            at,
        } = *event
        else {
            continue;
        };
        let mv = &fight.sim.defs[owner].moves[move_index];
        if looks.0[owner].spell(mv) != Magic::Grave {
            continue;
        }
        let width = mv
            .projectile
            .as_ref()
            .map_or(0.8, |p| p.hit.area.2 as f32 / 1000.0);
        let centre = to_scene(at.0, 0);
        particles.dust(centre, 14, 1.6);
        let count = (width * 5.0) as usize + 1;
        for i in 0..count {
            let x = (i as f32 + 0.5) / count as f32 - 0.5;
            let z = particles.range(-0.3, 0.4);
            let place = centre + Vec3::new(x * width, 0.0, z);
            let lean = Quat::from_euler(
                EulerRot::YXZ,
                particles.range(-3.0, 3.0),
                particles.range(-0.1, 0.5),
                particles.range(-0.4, 0.4),
            );
            let age = particles.range(0.0, 0.03);
            particles.sparks(place, Vec3::Y, 5, 2.4, Magic::Grave.color());
            let height = particles.range(0.42, 0.78);
            commands.spawn((
                Fleeting,
                Riser {
                    height,
                    pose: Some(0),
                    age,
                    place,
                    lean,
                },
                Mesh3d(bones.2[0].clone()),
                MeshMaterial3d(bones.1.clone()),
                Transform::from_translation(place - Vec3::Y * 2.0),
            ));
        }
    }
}

/// One bony hand that grasps from below, its palm towards `toward`.
pub fn grave_hand(
    commands: &mut Commands,
    bones: &Bones,
    particles: &mut Particles,
    place: Vec3,
    toward: Vec3,
) {
    let way = toward - place;
    let yaw = way.x.atan2(way.z) + particles.range(-0.5, 0.5);
    let lean = Quat::from_rotation_y(yaw)
        * Quat::from_rotation_x(particles.range(0.2, 0.55))
        * Quat::from_rotation_z(particles.range(-0.25, 0.25));
    let height = particles.range(0.5, 0.95);
    commands.spawn((
        Fleeting,
        Riser {
            height,
            pose: Some(0),
            age: 0.0,
            place,
            lean,
        },
        Mesh3d(bones.2[0].clone()),
        MeshMaterial3d(bones.1.clone()),
        Transform::from_translation(place - Vec3::Y * 2.0),
    ));
}

fn move_hands(
    mut commands: Commands,
    time: Res<Time>,
    bones: Res<Bones>,
    mut hands: Query<(Entity, &mut Riser, &mut Transform, &mut Mesh3d)>,
) {
    for (entity, mut hand, mut transform, mut mesh) in &mut hands {
        hand.age += time.delta_secs();
        if hand.age > GRASP {
            commands.entity(entity).despawn();
            continue;
        }
        let up = (hand.age / 0.06).clamp(0.0, 1.0);
        let down = ((hand.age - GRASP + 0.25) / 0.25).clamp(0.0, 1.0);
        let shiver = (hand.age * 38.0 + hand.place.x * 9.0).sin() * 0.07;
        transform.translation = hand.place + Vec3::Y * ((up - down) * hand.height - 0.98);
        transform.rotation = hand.lean * Quat::from_rotation_z(shiver);
        transform.scale = Vec3::splat(1.4);
        if let Some(shown) = hand.pose {
            let pose = (grip(hand.age, hand.place.x) * (POSES - 1) as f32).round() as usize;
            let pose = pose.min(POSES - 1);
            if pose != shown {
                hand.pose = Some(pose);
                mesh.0 = bones.2[pose].clone();
            }
        }
    }
}

/// How far a grave hand has closed, `age` seconds after it broke through.
fn grip(age: f32, seed: f32) -> f32 {
    // Bursts out open, clutches, trembles, and lets go a little while it sinks.
    let close = ((age - 0.08) / 0.3).clamp(0.0, 1.0);
    let close = close * close * (3.0 - 2.0 * close);
    let tremble = 0.06 * (age * 31.0 + seed * 7.0).sin() * close;
    let release = ((age - GRASP + 0.25) / 0.25).clamp(0.0, 1.0) * 0.4;
    (close * 0.94 + tremble - release).clamp(0.0, 1.0)
}

pub fn fade(
    time: Res<Time>,
    mut lights: Query<(&mut ImpactLight, &mut PointLight, &mut Transform)>,
    mut particles: ResMut<Particles>,
    save: Res<Save>,
) {
    let delta = time.delta_secs();
    let bright = if save.settings.calm { 0.15 } else { 1.0 };
    particles.calm = save.settings.calm;
    for (mut impact, mut light, mut place) in &mut lights {
        if let Some((at, strength)) = particles.glare.take() {
            impact.0 = strength;
            place.translation = at + Vec3::Z * 0.7;
        }
        impact.0 = (impact.0 - delta * 6.0).max(0.0);
        light.intensity = impact.0 * impact.0 * 170_000.0 * bright;
    }
    for wave in &mut particles.waves {
        wave.age += delta;
    }
    particles.waves.retain(|wave| wave.age < wave.life);
    particles.blow = particles.blow.and_then(|(at, force)| {
        let force = force - delta * 0.24;
        (force > 0.002).then_some((at, force))
    });
    let now = time.elapsed_secs();
    let floor = |p: Vec3| p.x.abs() < 11.0 && p.z > -9.0;
    for (index, particle) in particles.list.iter_mut().enumerate() {
        // Everything is drawn once, also what is made anew for every frame.
        particle.age += if particle.age == 0.0 {
            f32::MIN_POSITIVE
        } else {
            // Also while time stands still.
            delta.max(ONCE)
        };
        if particle.flat {
            continue;
        }
        particle.velocity.y -= particle.gravity * delta;
        particle.velocity *= (1.0 - particle.drag * delta).max(0.0);
        if particle.drift > 0.0 {
            let phase = index as f32 * 1.7 + now * 2.0;
            let sway = Vec3::new(phase.sin(), 0.2, (phase * 0.8).cos());
            particle.velocity += sway * particle.drift * delta;
        }
        particle.position += particle.velocity * delta;
        if particle.gravity > 0.0 && particle.position.y < 0.012 && floor(particle.position) {
            if particle.stains {
                // Every ninth drop is a gush that leaves a pool.
                let size = particle.size.0 * if index % 9 == 0 { 24.0 } else { 9.0 };
                particle.position.y = 0.010 + (index % 16) as f32 * 0.0004;
                *particle = Particle {
                    position: particle.position,
                    life: 22.0,
                    size: (size, size * 1.15),
                    color: [0.09, 0.0006, 0.0014, 1.0],
                    layer: Layer::Blood,
                    flat: true,
                    turn: (index as f32 * 2.4, 0.0),
                    ..default()
                };
            } else {
                particle.velocity.y = particle.velocity.y.abs() * 0.35;
                particle.position.y = 0.012;
            }
        }
    }
    particles.list.retain(|p| p.age < p.life);
}

/// Projectiles are made of light.
fn projectiles(
    mut commands: Commands,
    time: Res<Time>,
    fight: Res<Match>,
    fixed: Res<Time<Fixed>>,
    looks: Res<Looks>,
    old: Query<Entity, With<ProjectileLight>>,
    pieces: Res<Pieces>,
    mut particles: ResMut<Particles>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    for projectile in &fight.sim.state.projectiles {
        let mv = &fight.sim.defs[projectile.owner].moves[projectile.move_index];
        let magic = looks.0[projectile.owner].spell(mv);
        if matches!(magic, Magic::Grave | Magic::Crystal) {
            continue;
        }
        let color = magic.color();
        let at = fight.shot(projectile, fixed.overstep_fraction());
        let size = fight
            .sim
            .projectile_def(projectile)
            .map_or(0.4, |def| def.hit.area.3 as f32 / 1000.0);
        commands.spawn((
            Fleeting,
            ProjectileLight,
            PointLight {
                color: Color::linear_rgb(color[0] / 9.0, color[1] / 9.0, color[2] / 9.0),
                intensity: 160_000.0,
                range: 6.0,
                ..default()
            },
            crate::mirror::both(),
            Transform::from_translation(at + Vec3::Z * 0.2),
        ));
        if magic == Magic::Thrown || magic == Magic::Hellfire {
            let back = Vec3::X * -projectile.facing as f32;
            for _ in 0..particles.share(time.delta_secs() * 240.0) {
                let off = particles.any() * 0.1 + back * particles.range(0.0, 0.9);
                particles.flame(at + off, 0.8);
            }
            continue;
        }
        if magic == Magic::Gale {
            whirl(&mut particles, at, size, time.delta_secs());
            continue;
        }
        // The body is redrawn every frame.
        let once = ONCE;
        let pulse = 1.0 + 0.12 * (time.elapsed_secs() * 40.0).sin();
        for (scale, strength) in [(1.5, 0.28), (0.7, 0.8), (0.3, 2.0)] {
            particles.add(Particle {
                position: at,
                life: once,
                size: (size * scale * pulse, size * scale * pulse),
                color: color.map(|c| c * strength),
                ..default()
            });
        }
        particles.add(Particle {
            position: at,
            life: once,
            size: (size * 1.1, size * 1.1),
            color: color.map(|c| c * 0.5),
            sprite: Sprite::Flare,
            turn: (time.elapsed_secs() * 3.0, 0.0),
            ..default()
        });
        if particles.chance(time.delta_secs() * 30.0) {
            particles.embers(at, 2, color.map(|c| c * 0.6), 0.8);
        }
        if magic == Magic::Ruby {
            // A fan of splinters in place of a glowing ball.
            for i in 0..7 {
                let angle = (i as f32 - 3.0) * 0.17 + 0.25;
                let along = Vec3::new(angle.cos() * projectile.facing as f32, angle.sin(), 0.0);
                let long = size * if i % 2 == 0 { 0.75 } else { 0.95 };
                let place = at + along * size * 0.25 + Vec3::Z * ((i % 3) as f32 - 1.0) * 0.08;
                commands.spawn((
                    Fleeting,
                    ProjectileLight,
                    crate::mirror::both(),
                    Mesh3d(pieces.mesh(Piece::Ruby, i).clone()),
                    MeshMaterial3d(pieces.material(Piece::Ruby).clone()),
                    Transform::from_translation(place)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, along))
                        .with_scale(Vec3::new(0.8, long, 0.8)),
                ));
                let speed = Vec3::X * projectile.facing as f32 * 4.0;
                let count = particles.share(time.delta_secs() * 60.0);
                particles.sparks(place, speed, count, 1.0, color);
            }
            continue;
        }
        if magic == Magic::Star {
            // Rays of the star, turning.
            for i in 0..4 {
                let angle = time.elapsed_secs() * 5.0 + i as f32 * std::f32::consts::FRAC_PI_4;
                let ray = Vec3::new(angle.cos(), angle.sin(), 0.0);
                particles.add(Particle {
                    position: at,
                    velocity: ray * size * if i % 2 == 0 { 2.6 } else { 1.5 },
                    life: once,
                    size: (0.05, 0.05),
                    color,
                    stretch: 1.0,
                    ..default()
                });
            }
        }
        for _ in 0..particles.share(time.delta_secs() * 160.0) {
            let off = particles.any() * size * 0.35;
            let life = particles.range(0.2, 0.55);
            particles.add(Particle {
                position: at + off,
                velocity: Vec3::new(-projectile.facing as f32 * 1.2, 0.3, 0.0) + off * 2.0,
                life,
                size: (size * 0.22, 0.0),
                color: color.map(|c| c * 0.6),
                drift: 2.0,
                ..default()
            });
        }
    }
}

/// A whirlwind that stands on `foot` and is `height` metres tall.
pub fn whirl(particles: &mut Particles, foot: Vec3, height: f32, delta: f32) {
    for _ in 0..particles.share(delta * 1500.0) {
        let up = particles.range(0.0, 1.0);
        let angle = particles.range(0.0, std::f32::consts::TAU);
        let radius = (0.05 + 0.5 * up * up) * particles.range(0.85, 1.1);
        let (sin, cos) = angle.sin_cos();
        let dust = particles.chance(0.45);
        particles.add(Particle {
            position: foot + Vec3::new(cos * radius, up * height, sin * radius),
            velocity: Vec3::new(-sin, 0.12, cos) * (4.0 + 3.0 * up),
            life: 0.16,
            size: if dust { (0.05, 0.12) } else { (0.013, 0.006) },
            color: if dust {
                [0.2, 0.2, 0.23, 0.4]
            } else {
                Magic::Gale.color()
            },
            layer: if dust {
                Layer::Matter
            } else {
                Layer::default()
            },
            stretch: 0.028,
            ..default()
        });
    }
}

/// A place on the floor that burns for a moment.
#[derive(Component)]
struct Pyre(f32);

/// Hellfire burns along its path, around its victims and under whoever charges in it.
fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut events: MessageReader<FightEvent>,
    fight: Res<Match>,
    looks: Res<Looks>,
    mut pyres: Query<(Entity, &mut Pyre, &Transform)>,
    mut particles: ResMut<Particles>,
    mut last: Local<[f32; 2]>,
    flow: Res<Flow>,
    mut anger: Local<f32>,
) {
    let sim = &fight.sim;
    let fire = |who: usize, index: usize| {
        looks.0[who].spell(&sim.defs[who].moves[index]) == Magic::Hellfire
    };
    let mut spots = Vec::new();
    for FightEvent(event) in events.read() {
        if let Event::Hit { attacker, .. } = *event
            && let Action::Attack(i) = sim.state.fighters[attacker].action
            && sim.defs[attacker].moves[i].kind != Kind::Normal
            && fire(attacker, i)
        {
            let place = fight.position(1 - attacker, 1.0);
            for _ in 0..70 {
                let at = place + particles.any() * 0.35 + Vec3::Y * particles.range(0.2, 1.5);
                particles.flame(at, 1.3);
            }
        }
    }
    // The second life of the endboss burns all the time, most of all while it begins.
    for (who, fighter) in sim.state.fighters.iter().enumerate() {
        if !fighter.enraged || flow.in_menus() {
            continue;
        }
        let rising = fighter.action == Action::Rise;
        *anger += time.delta_secs() * if rising { 260.0 } else { 42.0 };
        let place = fight.position(who, 1.0);
        let reach = if rising { 0.75 } else { 0.34 };
        while *anger >= 1.0 {
            *anger -= 1.0;
            let around = particles.any() * reach;
            let height = particles.range(0.1, 2.1);
            let size = if rising { 1.2 } else { 0.5 };
            particles.flame(place + Vec3::new(around.x, height, around.z), size);
        }
    }
    for shot in &sim.state.projectiles {
        if fire(shot.owner, shot.move_index) {
            spots.push((shot.owner, to_scene(shot.x, 0).x));
        }
    }
    for (who, fighter) in sim.state.fighters.iter().enumerate() {
        if let Action::Attack(i) = fighter.action
            && sim.defs[who].moves[i].projectile.is_none()
            && sim.defs[who].moves[i].kind != Kind::Normal
            && fire(who, i)
            && fighter.vx != 0
        {
            spots.push((who, to_scene(fighter.x, 0).x));
        }
    }
    for (who, x) in spots {
        if (x - last[who]).abs() > 0.14 {
            last[who] = x;
            commands.spawn((Fleeting, Pyre(0.75), Transform::from_xyz(x, 0.0, 0.0)));
        }
    }
    for (entity, mut pyre, place) in &mut pyres {
        pyre.0 -= time.delta_secs();
        if pyre.0 <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        for _ in 0..particles.share(time.delta_secs() * 170.0) {
            let off = particles.flat(0.16);
            particles.flame(place.translation + off, (pyre.0 * 2.2).min(1.2));
        }
    }
}

/// Remembers where weapons were while they strike.
fn record_trails(
    fight: Res<Match>,
    looks: Res<Looks>,
    time: Res<Time>,
    parts: Query<(&Part, &GlobalTransform)>,
    mut trails: ResMut<Trails>,
    mut particles: ResMut<Particles>,
) {
    let sim = &fight.sim;
    // Trails freeze with the fighters, but still catch up with the weapon.
    let frozen = sim.state.hit_stop > 0;
    for (part, place) in &parts {
        if part.kind != PartKind::Weapon {
            continue;
        }
        let look = &looks.0[part.who];
        let striking = match sim.state.fighters[part.who].action {
            Action::Damning(_) => current_scene(sim, &looks)
                .is_some_and(|(_, s, f)| (s.strike.saturating_sub(14)..s.strike + 12).contains(&f)),
            _ => current_strike(sim, part.who, look)
                .is_some_and(|strike| strike.weapon || (!look.spectral && strike.swings())),
        };
        let Trails(trails, clocks) = &mut *trails;
        let (trail, clock) = (&mut trails[part.who], &mut clocks[part.who]);
        *clock += time.delta_secs();
        // Fast screens move the newest point until the next one is due.
        let ripe = *clock >= TRAIL_STEP;
        if striking {
            let (_, length) = look.weapon;
            let point = |share| place.transform_point(Vec3::Y * length * share);
            let rests = |(tip, _): &(Vec3, Vec3)| tip.distance(point(1.0)) < 0.02;
            if frozen && trail.front().is_some_and(rests) {
                continue;
            }
            let newest = (point(1.0), point(0.55));
            if let Some(front) = trail.front_mut().filter(|_| !ripe) {
                *front = newest;
                continue;
            }
            let passed = std::mem::take(clock).min(0.1);
            trail.push_front(newest);
            // Slow screens record fewer points in the same time.
            trail.truncate(((TRAIL as f32 / 60.0 / passed) as usize).clamp(4, TRAIL));
            // The edge sheds embers, and hellfire burns along it.
            if let [new, old, ..] = trail.make_contiguous() {
                let speed = (new.0 - old.0) / (3.0 * passed);
                if speed.length() > 1.5 {
                    let color = look.magic.color();
                    let at = new.0.lerp(new.1, particles.range(0.0, 0.5));
                    particles.embers(at, 2, color.map(|c| c * 0.55), 0.6);
                    if look.magic == Magic::Hellfire {
                        particles.flame(at, 0.6);
                    }
                }
            }
        } else if !frozen && ripe {
            *clock = 0.0;
            trail.pop_back();
        }
    }
}

#[derive(Default)]
struct Quads {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    /// How far it has dissolved and how softly it touches things, see `vapour.wesl`.
    airs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Quads {
    fn quad(
        &mut self,
        corners: [Vec3; 4],
        uvs: [[f32; 2]; 4],
        colors: [[f32; 4]; 4],
        air: [f32; 2],
    ) {
        let right = (corners[1] - corners[0]).normalize_or(Vec3::X);
        let up = (corners[3] - corners[0]).normalize_or(Vec3::Y);
        let normal = right.cross(up).normalize_or(Vec3::Y);
        self.airs.extend([air; 4]);
        self.normals.extend([normal.to_array(); 4]);
        self.tangents.extend([right.extend(1.0).to_array(); 4]);
        let first = self.positions.len() as u32;
        self.positions.extend(corners.map(|c| c.to_array()));
        self.uvs.extend(uvs);
        self.colors.extend(colors);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|index| first + index));
    }

    fn mesh(mut self) -> Mesh {
        if self.positions.is_empty() {
            // An empty mesh cannot be drawn.
            self.quad([Vec3::ZERO; 4], [[0.0; 2]; 4], [[0.0; 4]; 4], [0.0; 2]);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.airs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Adds points between the recorded ones, so that fast swings are curves and not polygons.
fn rounded(trail: &VecDeque<(Vec3, Vec3)>) -> Vec<(Vec3, Vec3)> {
    const PARTS: usize = 5;
    let Some(&last) = trail.back() else {
        return Vec::new();
    };
    let at = |index: usize| trail.get(index).copied().unwrap_or(last);
    let mut points = Vec::with_capacity(trail.len() * PARTS);
    for index in 0..trail.len() - 1 {
        let four = [
            at(index.saturating_sub(1)),
            at(index),
            at(index + 1),
            at(index + 2),
        ];
        for part in 0..PARTS {
            let t = part as f32 / PARTS as f32;
            let curve = |p: [Vec3; 4]| {
                // Catmull and Rom: passes through every recorded point.
                let [a, b, c, d] = p;
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            points.push((curve(four.map(|p| p.0)), curve(four.map(|p| p.1))));
        }
    }
    points.push(last);
    points
}

/// Builds both meshes anew.
fn draw(
    particles: Res<Particles>,
    trails: Res<Trails>,
    looks: Res<Looks>,
    camera: Single<&GlobalTransform, With<Eye>>,
    canvases: Query<(&Canvas, &Mesh3d)>,
    lights: Query<(&PointLight, &GlobalTransform), Without<Fire>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let eye = camera.translation();
    let mut layers = [Quads::default(), Quads::default(), Quads::default()];
    // Flashes and flames also light the smoke around them.
    let near: Vec<_> = lights
        .iter()
        .filter(|(light, _)| light.intensity > 1000.0)
        .map(|(light, place)| {
            let color = light.color.to_linear().to_vec3() * light.intensity / 60_000.0;
            (place.translation(), color)
        })
        .collect();
    for particle in &particles.list {
        let part = (particle.age / particle.life).clamp(0.0, 1.0);
        let size = particle.size.0 + (particle.size.1 - particle.size.0) * part;
        let mut color = particle.color;
        // Stains stay until their last seconds.
        color[3] *= if particle.flat {
            ((1.0 - part) * 8.0).min(1.0)
        } else {
            1.0 - part * part
        };
        if particle.layer == Layer::Matter {
            let light: Vec3 = near
                .iter()
                .map(|(at, tone)| *tone / (1.0 + 5.0 * at.distance_squared(particle.position)))
                .sum();
            for (value, more) in color.iter_mut().zip(light.to_array()) {
                *value *= 1.0 + more.min(5.0);
            }
        }
        let view = (eye - particle.position).normalize_or(Vec3::Z);
        let streak = particle.velocity * particle.stretch;
        let (right, up) = if particle.flat {
            let (sin, cos) = particle.turn.0.sin_cos();
            let right = Vec3::new(cos, 0.0, sin);
            (right * size, Vec3::Y.cross(right) * size)
        } else if streak.length() > size {
            let side = streak.cross(view).normalize_or(Vec3::X) * size;
            // Every other flame is mirrored.
            let mirrored = particle.sprite == Sprite::Flame && particle.turn.0 > PI;
            (if mirrored { -side } else { side }, streak)
        } else {
            let angle = particle.turn.0 + particle.turn.1 * particle.age;
            let (sin, cos) = angle.sin_cos();
            let (right, up) = (camera.right() * size, camera.up() * size);
            (right * cos + up * sin, up * cos - right * sin)
        };
        let uvs = if particle.layer == Layer::Blood {
            // Stains are splashes of different shapes, what flies are round drops.
            let kind = if particle.flat {
                1 + particle.turn.0 as usize % (SPLATS - 1)
            } else {
                0
            };
            strip(kind, SPLATS)
        } else {
            particle.sprite.corners()
        };
        // Clouds and flames tear into shreds before they are gone.
        let gone = match particle.sprite {
            Sprite::Smoke => part * 0.75,
            Sprite::Flame => part * 0.6,
            _ => 0.0,
        };
        let p = particle.position;
        layers[particle.layer as usize].quad(
            [
                p - right - up,
                p + right - up,
                p + right + up,
                p - right + up,
            ],
            uvs,
            [color; 4],
            [gone, particle.soft],
        );
    }
    for (trail, look) in trails.0.iter().zip(&looks.0) {
        let trail = &rounded(trail);
        let color = look.magic.color();
        let count = trail.len() as f32;
        for (i, (new, old)) in trail.iter().zip(trail.iter().skip(1)).enumerate() {
            let tone = |step: f32| {
                let strength = (1.0 - step / count).powi(2) * 0.34;
                [color[0], color[1], color[2], strength]
            };
            let (a, b) = (tone(i as f32), tone(i as f32 + 1.0));
            // Bright in the middle of the dot, dark at its rim.
            let uvs = [[0.0625, 0.55], [0.0625, 0.0], [0.0625, 0.0], [0.0625, 0.55]];
            layers[Layer::Glow as usize].quad(
                [new.0, new.1, old.1, old.0],
                uvs,
                [a, a, b, b],
                [0.0; 2],
            );
            // A level swing is seen from its edge: a ribbon at the tip faces the camera.
            let view = (eye - new.0).normalize_or(Vec3::Z);
            let side = (new.0 - old.0).cross(view).normalize_or_zero() * 0.05;
            let wide = |step: usize| side * (1.0 - step as f32 / count);
            let (w, v) = (wide(i), wide(i + 1));
            let uvs = [[0.0625, 1.0], [0.0625, 0.0], [0.0625, 0.0], [0.0625, 1.0]];
            let [a, b] = [a, b].map(|c| [c[0], c[1], c[2], c[3] * 1.1]);
            layers[Layer::Glow as usize].quad(
                [new.0 - w, new.0 + w, old.0 + v, old.0 - v],
                uvs,
                [a, a, b, b],
                [0.0; 2],
            );
            // A white-hot core along the edge, short-lived.
            let hot = |c: [f32; 4]| {
                [
                    c[0] * 0.3 + 3.0,
                    c[1] * 0.3 + 2.6,
                    c[2] * 0.3 + 2.2,
                    c[3] * 1.6,
                ]
            };
            let (w, v) = (w * 0.3, v * 0.3);
            if (i as f32) < count * 0.5 {
                layers[Layer::Glow as usize].quad(
                    [new.0 - w, new.0 + w, old.0 + v, old.0 - v],
                    uvs,
                    [hot(a), hot(a), hot(b), hot(b)],
                    [0.0; 2],
                );
            }
        }
    }
    for (quads, layer) in layers
        .into_iter()
        .zip([Layer::Blood, Layer::Matter, Layer::Glow])
    {
        let canvas = canvases.iter().find(|(canvas, _)| canvas.0 == layer);
        if let Some((_, mesh)) = canvas {
            // Replacing an asset that exists cannot fail.
            let _ = meshes.insert(mesh.id(), quads.mesh());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_trails_pass_through_every_point() {
        assert!(rounded(&VecDeque::new()).is_empty());
        let corner = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0)].map(|p| (p, p));
        let curve = rounded(&corner.into());
        for point in corner {
            assert!(curve.iter().any(|p| p.0.distance(point.0) < 1e-5));
        }
        assert_eq!(curve.len(), 11);
    }

    #[test]
    fn old_particles_make_room() {
        let mut particles = Particles::default();
        for i in 0..MAX_PARTICLES + 5 {
            particles.add(Particle {
                age: i as f32,
                ..default()
            });
        }
        assert_eq!(particles.list.len(), MAX_PARTICLES);
        assert_eq!(particles.list[0].age, 5.0);
    }

    #[test]
    fn splashes_have_all_their_smaller_versions() {
        let (color, relief) = splats();
        for image in [color, relief] {
            let size = image.texture_descriptor.size;
            let levels = image.texture_descriptor.mip_level_count;
            let pixels: u32 = (0..levels)
                .map(|level| (size.width >> level) * (size.height >> level))
                .sum();
            assert_eq!(image.data.unwrap().len(), pixels as usize * 4);
        }
        // Nothing reaches into the shape next to it.
        for kind in 0..SPLATS {
            for step in 0..=20 {
                let along = step as f32 / 10.0 - 1.0;
                for side in [-1.0, 1.0] {
                    assert_eq!(splat(kind, side, along), 0.0);
                    assert_eq!(splat(kind, along, side), 0.0);
                }
            }
        }
    }

    #[test]
    fn every_frame_rate_makes_the_same_number_of_particles() {
        for rate in [30, 60, 144, 240] {
            let mut particles = Particles::default();
            let seconds = 50;
            let made: usize = (0..rate * seconds)
                .map(|_| particles.share(40.0 / rate as f32))
                .sum();
            let each = made as f32 / seconds as f32;
            assert!((36.0..44.0).contains(&each), "{each} at {rate}");
        }
    }

    #[test]
    fn random_numbers_stay_in_range() {
        let mut particles = Particles::default();
        for _ in 0..1000 {
            assert!((2.0..=3.0).contains(&particles.range(2.0, 3.0)));
            assert!((particles.any().length() - 1.0).abs() < 1e-3);
        }
    }
}
