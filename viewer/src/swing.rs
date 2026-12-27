use bevy::prelude::*;

use crate::skin::SkinGrid;

const SUBSTEP: f32 = 1.0 / 240.0;
const MAX_SUBSTEPS: u32 = 12;
const MOST_CLEARANCE: f32 = 0.02;
const SLACK: f32 = 0.002;
const SKIN_DRAG: f32 = 0.95;

#[derive(Debug, Clone, Copy)]
struct Feel {
    stiffness: (f32, f32),
    damping_ratio: f32,
    cohesion: f32,
    tip_follows: f32,
}

const LONG: Feel = Feel { stiffness: (260.0, 38.0), damping_ratio: 0.28, cohesion: 40.0, tip_follows: 0.45 };
const BANGS: Feel = Feel { stiffness: (2400.0, 1200.0), damping_ratio: 0.3, cohesion: 0.0, tip_follows: 1.0 };

#[derive(Debug, Clone, Copy)]
pub struct Stance {
    pub shoulders: Transform,
    pub head: Vec3,
}

const NECK: Vec3 = Vec3::new(0.0, -0.08, -0.046);

impl Stance {
    fn mix(self, other: Self, part: f32) -> Self {
        Self {
            shoulders: Transform {
                translation: self.shoulders.translation.lerp(other.shoulders.translation, part),
                rotation: self.shoulders.rotation.slerp(other.shoulders.rotation, part),
                scale: Vec3::ONE,
            },
            head: self.head.lerp(other.head, part),
        }
    }

    pub fn follow(&self, share: f32) -> Transform {
        let head = self.head * share;
        let rotation = Quat::from_euler(EulerRot::YXZ, head.y, head.x, head.z);
        Transform { translation: NECK - rotation * NECK, rotation, scale: Vec3::ONE }
    }
}

struct Joint {
    rest: Vec3,
    above: Option<usize>,
    beside: Option<[usize; 2]>,
    stiffness: f32,
    damping: f32,
    cohesion: f32,
    follows: f32,
    clearance: [f32; 2],
}

pub struct Swing {
    joints: Vec<Joint>,
    position: Vec<Vec3>,
    velocity: Vec<Vec3>,
    skin: [SkinGrid; 2],
    leftover: f32,
    previous: Stance,
}

pub struct Chains {
    pub long: Vec<Vec<Vec3>>,
    pub bangs: Vec<Vec<Vec3>>,
}

impl Swing {
    pub fn new(chains: Chains, skin: [SkinGrid; 2], stance: Stance) -> Self {
        let mut joints: Vec<Joint> = Vec::new();
        let ring = chains.long.len();
        let levels = chains.long.first().map_or(0, Vec::len);
        assert!(chains.long.iter().all(|chain| chain.len() == levels), "long chains must match in length");
        let long = chains.long.iter().map(|chain| (chain, LONG));
        for (index, (chain, feel)) in long.chain(chains.bangs.iter().map(|chain| (chain, BANGS))).enumerate() {
            for (level, &rest) in chain.iter().enumerate() {
                let down = level.saturating_sub(1) as f32 / (chain.len() - 1) as f32;
                let stiffness = feel.stiffness.0.lerp(feel.stiffness.1, down.sqrt());
                let hang = level as f32 / (chain.len() - 1) as f32;
                joints.push(Joint {
                    rest,
                    above: level.checked_sub(1).map(|_| joints.len() - 1),
                    beside: (index < ring).then(|| [(index + 1) % ring, (index + ring - 1) % ring].map(|chain| chain * levels + level)),
                    stiffness,
                    damping: 2.0 * feel.damping_ratio * stiffness.sqrt(),
                    cohesion: feel.cohesion,
                    follows: 1.0.lerp(feel.tip_follows, hang * hang * (3.0 - 2.0 * hang)),
                    clearance: [0, 1].map(|part| skin[part].distance(rest).map_or(MOST_CLEARANCE, |styled| (styled - SLACK).min(MOST_CLEARANCE))),
                });
            }
        }
        Self {
            position: joints.iter().map(|joint| stance.shoulders * (stance.follow(joint.follows) * joint.rest)).collect(),
            velocity: vec![Vec3::ZERO; joints.len()],
            joints,
            skin,
            leftover: 0.0,
            previous: stance,
        }
    }

    pub fn step(&mut self, stance: Stance, seconds: f32) {
        self.leftover += seconds;
        let steps = ((self.leftover / SUBSTEP) as u32).min(MAX_SUBSTEPS);
        self.leftover = (self.leftover - steps as f32 * SUBSTEP).clamp(0.0, SUBSTEP);
        let from = self.previous;
        for step in 1..=steps {
            self.substep(from.mix(stance, step as f32 / steps as f32));
        }
        if steps > 0 {
            self.previous = stance;
        }
    }

    fn substep(&mut self, stance: Stance) {
        let goal: Vec<Vec3> = self.joints.iter().map(|joint| stance.shoulders * (stance.follow(joint.follows) * joint.rest)).collect();
        let offset: Vec<Vec3> = self.position.iter().zip(&goal).map(|(position, goal)| position - goal).collect();
        let bodies = [stance.shoulders, stance.shoulders * stance.follow(1.0)];
        for (i, joint) in self.joints.iter().enumerate() {
            let Some(above) = joint.above else {
                self.position[i] = goal[i];
                self.velocity[i] = Vec3::ZERO;
                continue;
            };
            let mut force = -offset[i] * joint.stiffness - self.velocity[i] * joint.damping;
            if let Some([left, right]) = joint.beside {
                force += ((offset[left] + offset[right]) / 2.0 - offset[i]) * joint.cohesion;
            }
            let pulled = self.velocity[i] + force * SUBSTEP;
            let before = self.position[i];
            let length = joint.rest.distance(self.joints[above].rest);
            let above = self.position[above];
            let reach = |next: Vec3| above + (next - above).normalize_or(Vec3::NEG_Y) * length;
            let mut next = reach(before + pulled * SUBSTEP);
            let mut velocity = (next - before) / SUBSTEP;
            for ((body, grid), clearance) in bodies.iter().zip(&self.skin).zip(joint.clearance) {
                let inside = body.rotation.inverse() * (next - body.translation);
                if let Some(push) = grid.push(inside, clearance) {
                    let push = body.rotation * push;
                    let out = push.normalize_or_zero();
                    next = reach(next + push);
                    velocity = (velocity - out * velocity.dot(out).min(0.0)) * SKIN_DRAG;
                }
            }
            self.velocity[i] = velocity;
            self.position[i] = next;
        }
    }

    pub fn local(&self, index: usize, stance: &Stance) -> Transform {
        let into = stance.shoulders.rotation.inverse();
        let local = |i: usize| into * (self.position[i] - stance.shoulders.translation);
        let joint = &self.joints[index];
        let turned = stance.follow(joint.follows).rotation;
        let bend = joint.above.map_or(Quat::IDENTITY, |above| {
            let styled = turned * (joint.rest - self.joints[above].rest).normalize_or(Vec3::NEG_Y);
            Quat::from_rotation_arc(styled, (local(index) - local(above)).normalize_or(styled))
        });
        Transform { translation: local(index), rotation: bend * turned, scale: Vec3::ONE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    struct Hair {
        swing: Swing,
        rest: Vec<Vec3>,
        vertices: Vec<(Vec3, [u8; 4], [f32; 4])>,
        first_bang: usize,
    }

    fn standing(head: Vec3) -> Stance {
        Stance { shoulders: Transform::from_rotation(Quat::from_rotation_y(head.y * 0.1)), head }
    }

    fn grids() -> [SkinGrid; 2] {
        SkinGrid::read_pair(&std::fs::read(format!("{HEAD}/skin_sdf.bin")).unwrap())
    }

    fn hair() -> Hair {
        let file = gltf::Gltf::open(format!("{HEAD}/vera_hair.glb")).unwrap();
        let blob = file.blob.as_deref().unwrap();
        let mut long: Vec<Vec<Vec3>> = Vec::new();
        let mut bangs: Vec<Vec<Vec3>> = Vec::new();
        for joint in file.skins().next().unwrap().joints() {
            let name = joint.name().unwrap();
            let chains = if name.starts_with("bang_") { &mut bangs } else { &mut long };
            if name.ends_with("_0") {
                chains.push(Vec::new());
            }
            chains.last_mut().unwrap().push(joint.transform().decomposed().0.into());
        }
        let rest = long.iter().chain(&bangs).flatten().copied().collect();
        let first_bang = long.iter().map(Vec::len).sum();
        let mesh = file.meshes().next().unwrap();
        let primitive = mesh.primitives().next().unwrap();
        let reader = primitive.reader(|_| Some(blob));
        let gltf::mesh::util::ReadJoints::U8(joints) = reader.read_joints(0).unwrap() else { panic!("expected byte joints") };
        let vertices = reader.read_positions().unwrap().map(Vec3::from).zip(joints).zip(reader.read_weights(0).unwrap().into_f32())
            .map(|((at, joints), weights)| (at, joints, weights)).collect();
        Hair { swing: Swing::new(Chains { long, bangs }, grids(), standing(Vec3::ZERO)), rest, vertices, first_bang }
    }

    impl Hair {
        fn buried(&self, stance: &Stance) -> (f32, usize) {
            let skin = &self.swing.skin;
            let poses: Vec<Transform> = (0..self.rest.len()).map(|i| self.swing.local(i, stance)).collect();
            let head = stance.follow(1.0);
            let depths = self.vertices.iter().map(|(at, joints, weights)| {
                let drawn: Vec3 = joints.iter().zip(weights).map(|(&joint, &weight)| {
                    let joint = usize::from(joint);
                    (poses[joint] * (at - self.rest[joint])) * weight
                }).sum();
                let on_head = head.rotation.inverse() * (drawn - head.translation);
                [skin[0].distance(drawn), skin[1].distance(on_head)].into_iter().flatten().fold(1.0, f32::min)
            });
            depths.fold((0.0, 0), |(deepest, count), depth| (f32::max(deepest, -depth), count + usize::from(depth < -0.002)))
        }

        fn sway(&self, stance: &Stance, joints: std::ops::Range<usize>) -> f32 {
            joints.map(|i| self.swing.local(i, stance).translation.distance(stance.follow(self.swing.joints[i].follows) * self.rest[i])).fold(0.0, f32::max)
        }
    }

    #[test]
    fn still_head_keeps_the_style() {
        let mut hair = hair();
        (0..240).for_each(|_| hair.swing.step(standing(Vec3::ZERO), 1.0 / 60.0));
        let sway = hair.sway(&standing(Vec3::ZERO), 0..hair.rest.len());
        assert!(sway < 5e-4, "drifted {sway}");
    }

    #[test]
    fn a_quick_turn_swings_bangs_and_lengths_then_settles() {
        for (frame_rate, way) in [(30.0, 1.0), (72.0, 1.0), (144.0, 1.0), (72.0, -1.0)] {
            let mut hair = hair();
            let (all, bangs) = (hair.rest.len(), hair.first_bang);
            let at_rest = hair.buried(&standing(Vec3::ZERO));
            let (mut long_sway, mut bang_sway, mut worst) = (0.0_f32, 0.0_f32, (0.0, 0));
            let mut stance = standing(Vec3::ZERO);
            for frame in 0..(5.0 * frame_rate) as u32 {
                let part = (frame as f32 / frame_rate / 0.4).min(1.0);
                stance = standing(Vec3::Y * way * part * part * (3.0 - 2.0 * part));
                hair.swing.step(stance, 1.0 / frame_rate);
                long_sway = long_sway.max(hair.sway(&stance, 0..bangs));
                bang_sway = bang_sway.max(hair.sway(&stance, bangs..all));
                let buried = hair.buried(&stance);
                worst = if buried.1 > worst.1 { buried } else { worst };
            }
            let mut trembling = 0.0_f32;
            for _ in 0..(0.5 * frame_rate) as u32 {
                let before = hair.swing.position.clone();
                hair.swing.step(stance, 1.0 / frame_rate);
                trembling = before.iter().zip(&hair.swing.position).map(|(a, b)| a.distance(*b)).fold(trembling, f32::max);
            }
            println!("{frame_rate} fps way {way}: lengths {:.0} mm, bangs {:.1} mm, trembling {:.3} mm per frame, buried rest {at_rest:?} worst {worst:?} end {:?}",
                long_sway * 1000.0, bang_sway * 1000.0, trembling * 1000.0, hair.buried(&stance));
            assert!((0.02..0.2).contains(&long_sway), "lengths swing {long_sway}");
            assert!((0.003..0.015).contains(&bang_sway), "bangs swing {bang_sway}");
            assert!(trembling < 1e-4, "trembles by {trembling}");
            assert!(worst.1 < 60, "hair sinks into her skin: {worst:?}");
        }
    }

    #[test]
    fn nods_and_tilts_keep_hair_out_of_her_skin() {
        for goal in [Vec3::X * 0.35, Vec3::X * -0.3, Vec3::Z * 0.3, Vec3::Z * -0.3, Vec3::new(0.25, 0.8, 0.2)] {
            let mut hair = hair();
            let mut worst = (0.0, 0);
            for frame in 0..360 {
                let part = (frame as f32 / 72.0 / 0.4).min(1.0);
                let stance = standing(goal * part * part * (3.0 - 2.0 * part));
                hair.swing.step(stance, 1.0 / 72.0);
                let buried = hair.buried(&stance);
                worst = if buried.1 > worst.1 { buried } else { worst };
            }
            println!("{goal}: worst {worst:?} end {:?}", hair.buried(&standing(goal)));
            assert!(worst.1 < 60, "hair sinks into her skin at {goal}: {worst:?}");
        }
    }
}
