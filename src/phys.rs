// Real bodies: what stands still, what can fall, and what hangs on a hinge, in one world that is stepped 60 times a second whatever the
// picture rate is. This is the only file that knows the physics library (Rapier); the room (stage.rs) and later the people's bodies talk to
// it in our own measures (glam, metres, kilograms, y up). docs/RAGDOLL_PLAN.md, step 1.
use glam::{Quat, Vec3};
use rapier3d::na;
use rapier3d::prelude::*;
use std::collections::HashMap;

pub const STEP: f32 = 1.0 / 60.0;
pub type Id = RigidBodyHandle;
pub type Tie = ImpulseJointHandle;

#[derive(Clone, Copy)]
pub enum Form {
    Can(f32, f32), // radius, half its height; upright along y
    Ball(f32),
    Box(Vec3), // half its size
}
// who touches whom: a door does not rub on the wall it hangs in
const STILL: Group = Group::GROUP_1;
const LOOSE: Group = Group::GROUP_2;
const HUNG: Group = Group::GROUP_3;
const FLESH: Group = Group::GROUP_4;   // upper arms, clavicles, shins, feet
const TORSO: Group = Group::GROUP_5;   // pelvis, spine, chest, neck, head, thighs
const FOREARM: Group = Group::GROUP_6; // forearms & hands: may collide with own TORSO when falling/down
const PEOPLE: Group = Group::GROUP_4.union(Group::GROUP_5).union(Group::GROUP_6);

// Per-person collision filter: different people always collide fully (limb-to-limb, torso-to-torso),
// while parts of the same person only collide when forearm self_hit (0x80) is enabled against own torso.
struct PersonHooks;
impl PhysicsHooks for PersonHooks {
    fn filter_contact_pair(&self, ctx: &PairFilterContext) -> Option<SolverFlags> {
        let u1 = ctx.colliders[ctx.collider1].user_data;
        let u2 = ctx.colliders[ctx.collider2].user_data;
        let p1 = (u1 >> 8) as u32;
        let p2 = (u2 >> 8) as u32;
        if p1 == 0 || p2 == 0 || p1 != p2 {
            return Some(SolverFlags::COMPUTE_IMPULSES);
        }
        let k1 = (u1 & 0x7f) as u8;
        let k2 = (u2 & 0x7f) as u8;
        let s1 = (u1 & 0x80) != 0;
        let s2 = (u2 & 0x80) != 0;
        if (k1 == 2 && s1 && k2 == 1) || (k2 == 2 && s2 && k1 == 1) {
            Some(SolverFlags::COMPUTE_IMPULSES)
        } else {
            None
        }
    }
}

// a part of a body, in its own measure: a rod with round ends, a ball, or a block (middle, half its size)
#[derive(Clone, Copy)]
pub enum Solid {
    Rod(Vec3, Vec3, f32),
    Ball(Vec3, f32),
    Slab(Vec3, Vec3),
}

fn v(p: Vec3) -> Vector<Real> {
    vector![p.x, p.y, p.z]
}
fn g(p: &Vector<Real>) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}
#[derive(Clone, Default)]
struct FxBuildHasher;
struct FxHasher(u64);
impl std::hash::BuildHasher for FxBuildHasher {
    type Hasher = FxHasher;
    fn build_hasher(&self) -> FxHasher {
        FxHasher(0)
    }
}
impl std::hash::Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0x517cc1b727220a95;
        let mut h = self.0;
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            h = (h.rotate_left(5) ^ u64::from_ne_bytes(c.try_into().unwrap())).wrapping_mul(K);
        }
        for &b in chunks.remainder() {
            h = (h.rotate_left(5) ^ b as u64).wrapping_mul(K);
        }
        self.0 = h;
    }
    fn write_u32(&mut self, i: u32) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x517cc1b727220a95);
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
}

fn iso(p: Vec3, q: Quat) -> Isometry<Real> {
    let p = if p.is_finite() { p } else { Vec3::ZERO };
    let len2 = q.length_squared();
    let q = if q.is_finite() && len2 > 1e-8 {
        if (len2 - 1.0).abs() < 1e-6 { q } else { q * len2.sqrt().recip() }
    } else {
        Quat::IDENTITY
    };
    Isometry::from_parts(na::Translation3::new(p.x, p.y, p.z), na::UnitQuaternion::new_unchecked(na::Quaternion::new(q.w, q.x, q.y, q.z)))
}
fn back(i: &Isometry<Real>) -> (Vec3, Quat) {
    let (t, r) = (i.translation.vector, i.rotation.coords);
    (Vec3::new(t.x, t.y, t.z), Quat::from_xyzw(r.x, r.y, r.z, r.w))
}

pub struct World {
    pipe: PhysicsPipeline,
    params: IntegrationParameters,
    islands: IslandManager,
    broad: DefaultBroadPhase,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    shapes: ColliderSet,
    joints: ImpulseJointSet,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
    still: Id,                         // everything that never moves hangs on this one
    floor: Option<ColliderHandle>,     // flat floor in creator room, or local heightfield patch in world mode
    walls: Vec<ColliderHandle>,        // houses and bridges near by (towns.rs)
    trunks: Vec<ColliderHandle>,       // nearby tree trunk cylinders in world mode
    debris: Vec<ColliderHandle>,       // nearby solid rocks, stumps, fallen logs, and boulders in world mode
    was: HashMap<Id, (Vec3, Quat), FxBuildHasher>, // where each was one step ago, for the picture in between
    left: f32,                         // time not yet stepped
}
impl World {
    // an empty world with a floor at height 0
    pub fn new() -> World {
        let mut bodies = RigidBodySet::new();
        let mut shapes = ColliderSet::new();
        let still = bodies.insert(RigidBodyBuilder::fixed());
        let floor = shapes.insert_with_parent(ColliderBuilder::cuboid(500.0, 1.0, 500.0).translation(vector![0.0, -1.0, 0.0]).friction(0.75).collision_groups(InteractionGroups::new(STILL, Group::ALL)), still, &mut bodies);
        World {
            pipe: PhysicsPipeline::new(),
            params: IntegrationParameters { dt: STEP, num_solver_iterations: std::num::NonZeroUsize::new(12).unwrap(), normalized_max_corrective_velocity: 2.5, ..Default::default() }, // what is inside something comes out gently: a leg that turns solid inside a stair must not be shot out
            islands: IslandManager::new(),
            broad: DefaultBroadPhase::new(),
            narrow: NarrowPhase::new(),
            bodies,
            shapes,
            joints: ImpulseJointSet::new(),
            multi: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            still,
            floor: Some(floor),
            walls: Vec::new(),
            trunks: Vec::new(),
            debris: Vec::new(),
            was: HashMap::with_hasher(FxBuildHasher),
            left: 0.0,
        }
    }
    // replace the floor collider with a local heightfield patch centred at (cx, cz), `size` metres wide, `n x n` samples
    pub fn set_terrain(&mut self, cx: f32, cz: f32, size: f32, n: usize, height: impl Fn(f32, f32) -> f32) {
        if let Some(old) = self.floor.take() {
            self.shapes.remove(old, &mut self.islands, &mut self.bodies, true);
        }
        let step = size / (n - 1) as f32;
        let x0 = cx - size * 0.5;
        let z0 = cz - size * 0.5;
        // Parry3D HeightField: row i = Z, col j = X
        let mat = na::DMatrix::from_fn(n, n, |i, j| height(x0 + j as f32 * step, z0 + i as f32 * step));
        let col = ColliderBuilder::heightfield(mat, vector![size, 1.0, size])
            .translation(vector![cx, 0.0, cz])
            .friction(0.80)
            .collision_groups(InteractionGroups::new(STILL, Group::ALL));
        self.floor = Some(self.shapes.insert_with_parent(col, self.still, &mut self.bodies));
    }
    // replace nearby fixed tree trunk colliders (base position, radius, height)
    pub fn set_trunks(&mut self, trunks: &[(Vec3, f32, f32)]) {
        for old in self.trunks.drain(..) {
            self.shapes.remove(old, &mut self.islands, &mut self.bodies, true);
        }
        for &(base, r, h) in trunks {
            let hh = (h * 0.5).max(1.0);
            let col = ColliderBuilder::cylinder(hh, r.max(0.10))
                .translation(vector![base.x, base.y + hh, base.z])
                .friction(0.65)
                .collision_groups(InteractionGroups::new(STILL, Group::ALL));
            self.trunks.push(self.shapes.insert_with_parent(col, self.still, &mut self.bodies));
        }
    }
    // the houses and bridges near by
    // boxes: what is solid in the houses with rooms, near by
    pub fn set_walls(&mut self, l: &[crate::towns::Solid], boxes: &[(Vec3, Vec3, Quat)]) {
        for old in self.walls.drain(..) {
            self.shapes.remove(old, &mut self.islands, &mut self.bodies, true);
        }
        for (at, half, rot) in boxes {
            let c = ColliderBuilder::cuboid(half.x, half.y, half.z).position(iso(*at, *rot)).friction(0.7).collision_groups(InteractionGroups::new(STILL, Group::ALL));
            self.walls.push(self.shapes.insert_with_parent(c, self.still, &mut self.bodies));
        }
        for s in l {
            // (of a house with rooms only the roof is one piece)
            let s = &if crate::inside::plan_of(s.k).is_some() && s.inner.is_some() { crate::towns::Solid { foot: s.eave, ..*s } } else { *s };
            let p: Vec<_> = s.corners().iter().map(|c| point![c.x, c.y, c.z]).collect();
            let Some(c) = ColliderBuilder::convex_hull(&p) else { continue };
            let c = c.friction(0.7).collision_groups(InteractionGroups::new(STILL, Group::ALL));
            self.walls.push(self.shapes.insert_with_parent(c, self.still, &mut self.bodies));
        }
    }
    // replace nearby fixed debris colliders (logs, stumps, rocks, boulders)
    pub fn set_debris(&mut self, debris: &[crate::props::Debris]) {
        for old in self.debris.drain(..) {
            self.shapes.remove(old, &mut self.islands, &mut self.bodies, true);
        }
        for d in debris {
            if !d.pos.is_finite() || !d.half.is_finite() || !d.rot.is_finite() {
                continue;
            }
            let builder = match d.kind {
                // fallen wood / branch (1) or fallen log (2): rounded oriented box so limbs roll smoothly over the bark
                1 | 2 => {
                    let br = (d.half.y * 0.18).clamp(0.03, 0.09);
                    ColliderBuilder::round_cuboid(
                        (d.half.x * 0.84 - br).max(0.03),
                        (d.half.y * 0.82 - br).max(0.03),
                        (d.half.z * 0.84 - br).max(0.03),
                        br,
                    )
                }
                // stump: upright cylinder matching trunk cut
                3 => ColliderBuilder::cylinder(
                    (d.half.y * 0.90).max(0.06),
                    (d.half.x.max(d.half.z) * 0.78).max(0.08),
                ),
                // big rock / rock / boulder: generous bevel so ragdoll limbs slide naturally
                _ => {
                    let br = (d.half.min_element() * 0.25).clamp(0.04, 0.14);
                    ColliderBuilder::round_cuboid(
                        (d.half.x * 0.76 - br).max(0.03),
                        (d.half.y * 0.78 - br).max(0.03),
                        (d.half.z * 0.76 - br).max(0.03),
                        br,
                    )
                }
            };
            let col = builder
                .position(iso(d.pos, d.rot))
                .friction(0.74)
                .collision_groups(InteractionGroups::new(STILL, Group::ALL));
            self.debris.push(self.shapes.insert_with_parent(col, self.still, &mut self.bodies));
        }
    }
    // a box that stands still
    pub fn block(&mut self, lo: Vec3, hi: Vec3) {
        let h = (hi - lo) * 0.5;
        self.shapes.insert_with_parent(ColliderBuilder::cuboid(h.x, h.y, h.z).translation(v((lo + hi) * 0.5)).friction(0.75).collision_groups(InteractionGroups::new(STILL, Group::ALL)), self.still, &mut self.bodies);
    }
    // a loose thing. It sleeps until something touches it or `put` moves it
    pub fn thing(&mut self, form: Form, kg: f32, at: Vec3, rot: Quat) -> Id {
        let (shape, spin, bounce) = match form {
            Form::Can(r, h) => (ColliderBuilder::cylinder(h, r), 0.3, 0.10),
            // a ball would roll for ever on a floor that does not give: the air and the floor take it
            Form::Ball(r) => (ColliderBuilder::ball(r), 1.6, 0.35),
            Form::Box(h) => (ColliderBuilder::cuboid(h.x, h.y, h.z), 0.1, 0.05),
        };
        let b = self.bodies.insert(RigidBodyBuilder::dynamic().position(iso(at, rot)).angular_damping(spin).ccd_enabled(true).sleeping(true));
        self.shapes.insert_with_parent(shape.mass(kg).friction(0.6).restitution(bounce).collision_groups(InteractionGroups::new(LOOSE, Group::ALL)), b, &mut self.bodies);
        b
    }
    // a leaf on an upright hinge. Its body sits on the hinge; shut, the leaf runs along `along` (level) for `size.x`, is `size.y` high and
    // `size.z` thick. It turns between `least` and `most` radians about the upright axis
    pub fn door(&mut self, hinge: Vec3, along: Vec3, size: Vec3, kg: f32, least: f32, most: f32) -> Id {
        let b = self.bodies.insert(RigidBodyBuilder::dynamic().position(iso(hinge, Quat::IDENTITY)).sleeping(true));
        let mid = along * size.x * 0.5 + Vec3::Y * size.y * 0.5;
        let leaf = ColliderBuilder::cuboid(size.x * 0.5, size.y * 0.5, size.z * 0.5).position(iso(mid, Quat::from_rotation_arc(Vec3::X, along))).mass(kg).friction(0.4);
        // (people it does not touch: a door is never in anybody's way, the hand that takes its handle swings it)
        self.shapes.insert_with_parent(leaf.collision_groups(InteractionGroups::new(HUNG, LOOSE)), b, &mut self.bodies);
        let j = RevoluteJointBuilder::new(Vector::y_axis()).local_anchor1(point![hinge.x, hinge.y, hinge.z]).local_anchor2(point![0.0, 0.0, 0.0]).limits([least, most]);
        self.joints.insert(self.still, b, j, false);
        b
    }
    // somebody has it in the hand: it goes where they say and pushes what is in its way
    pub fn hold(&mut self, id: Id, at: Vec3, rot: Quat) {
        if self.bodies[id].body_type() != RigidBodyType::KinematicPositionBased {
            self.ghost(id, true);
            let b = &mut self.bodies[id];
            b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            b.set_position(iso(at, rot), true);
        }
        let b = &mut self.bodies[id];
        b.set_next_kinematic_position(iso(at, rot));
    }
    // it is here now, going and turning this fast, and on its own from now on
    pub fn put(&mut self, id: Id, at: Vec3, rot: Quat, speed: Vec3, turning: Vec3) {
        if self.bodies[id].body_type() != RigidBodyType::Dynamic {
            self.ghost(id, false);
            self.bodies[id].set_body_type(RigidBodyType::Dynamic, true);
        }
        let b = &mut self.bodies[id];
        b.set_position(iso(at, rot), true);
        // `speed` is that of the place `at`; the library wants that of the middle of the weight, which a turning body carries round
        let c = b.mass_properties().local_mprops.local_com;
        b.set_linvel(v(speed + turning.cross(rot * Vec3::new(c.x, c.y, c.z))), true);
        b.set_angvel(v(turning), true);
        self.was.remove(&id);
    }
    // ---- people (body.rs)
    // a part of a person: never asleep, touching the room, its things, and other people; `kind`: 0 limb, 1 torso/head/thigh, 2 forearm/hand
    pub fn part(&mut self, form: Solid, kg: f32, at: Vec3, rot: Quat, grip: f32, kind: u8) -> Id {
        self.part_of(form, kg, at, rot, grip, kind, 1)
    }
    pub fn part_of(&mut self, form: Solid, kg: f32, at: Vec3, rot: Quat, grip: f32, kind: u8, person_id: u32) -> Id {
        let shape = match form {
            Solid::Rod(a, b, r) => ColliderBuilder::capsule_from_endpoints(point![a.x, a.y, a.z], point![b.x, b.y, b.z], r),
            Solid::Ball(c, r) => ColliderBuilder::ball(r).translation(v(c)),
            Solid::Slab(c, h) => ColliderBuilder::cuboid(h.x, h.y, h.z).translation(v(c)),
        };
        let mine = match kind {
            1 => TORSO,
            2 => FOREARM,
            _ => FLESH,
        };
        let filter = STILL | LOOSE | HUNG | PEOPLE;
        let tag = ((person_id.max(1) as u128) << 8) | ((kind & 0x7f) as u128);
        // No part lighter than 1.2 kg or easier to spin than a forearm so high mass-ratio chains stay calm under the solver.
        let b = self.bodies.insert(RigidBodyBuilder::dynamic().position(iso(at, rot)).can_sleep(false).linear_damping(0.04).angular_damping(0.22).additional_solver_iterations(8));
        self.shapes.insert_with_parent(
            shape
                .mass(kg.max(1.2))
                .friction(grip)
                .restitution(0.0)
                .collision_groups(InteractionGroups::new(mine, filter))
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS)
                .user_data(tag),
            b,
            &mut self.bodies,
        );
        let i = self.bodies[b].mass_properties().local_mprops.principal_inertia();
        let more = i.map(|x| (0.012 - x).max(0.0));
        if more.norm() > 0.0 {
            self.bodies[b].set_additional_mass_properties(MassProperties::new(point![0.0, 0.0, 0.0], 0.0, more), true);
            self.bodies[b].recompute_mass_properties_from_colliders(&self.shapes);
        }
        b
    }
    // whoever falls goes farther in one step than a limb is thick: what is that far ahead brakes it already
    // (no hard stop in the middle of a step: that tears at the joints)
    pub fn swift(&mut self, id: Id, on: bool) {
        self.bodies[id].set_soft_ccd_prediction(if on { 0.45 } else { 0.0 });
    }
    // how much of its speed this part of a person loses by itself, a second (0.04: the air)
    pub fn brakes(&mut self, id: Id, by: f32) {
        self.bodies[id].set_linear_damping(by);
    }
    // how hard this part of a person drags over what it lies on (shared evenly between the two)
    pub fn drags(&mut self, id: Id, grip: f32) {
        for &c in self.bodies[id].colliders() {
            self.shapes[c].set_friction(grip);
            self.shapes[c].set_friction_combine_rule(CoefficientCombineRule::Average);
        }
    }
    // whether a forearm/hand collides with its own torso/head/thighs (enabled during Fall/Down so arms rest on the body instead of clipping through)
    pub fn self_hit(&mut self, id: Id, on: bool) {
        for &c in self.bodies[id].colliders() {
            let u = self.shapes[c].user_data;
            self.shapes[c].user_data = if on { u | 0x80 } else { u & !0x80 };
        }
    }
    // does this part of a person stand on floor and blocks (it always touches loose things and doors). Feet that follow a pose which
    // already treads where the ground is must not: they would catch on every stair
    pub fn treads(&mut self, id: Id, on: bool) {
        for &c in self.bodies[id].colliders() {
            let g = self.shapes[c].collision_groups();
            let f = if on { g.filter | STILL } else { g.filter & !STILL };
            self.shapes[c].set_collision_groups(InteractionGroups::new(g.memberships, f));
        }
    }
    // how well this part of a person grips what it touches (the lesser of the two counts): a sole set down grips, one swung does not
    pub fn grip(&mut self, id: Id, grip: f32) {
        for &c in self.bodies[id].colliders() {
            self.shapes[c].set_friction(grip);
            self.shapes[c].set_friction_combine_rule(CoefficientCombineRule::Min);
        }
    }
    // a joint that turns every way, at these places of the two, with custom anatomical neutral frames for its limits
    pub fn ball_joint_framed(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, frame_a: Quat, frame_b: Quat, lim: [[f32; 2]; 3]) {
        let mut j = GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
            .local_frame1(iso(at_a, frame_a))
            .local_frame2(iso(at_b, frame_b))
            .contacts_enabled(false);
        static USE_LIMITS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *USE_LIMITS.get_or_init(|| std::env::var("BODY_NOLIMIT").is_err()) {
            j = j.limits(JointAxis::AngX, lim[0]).limits(JointAxis::AngY, lim[1]).limits(JointAxis::AngZ, lim[2]);
        }
        self.joints.insert(a, b, j, true);
    }
    pub fn ball_joint(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, lim: [[f32; 2]; 3]) {
        self.ball_joint_framed(a, b, at_a, at_b, Quat::IDENTITY, Quat::IDENTITY, lim);
    }
    // a joint that bends about one axis only, between `least` and `most`
    pub fn hinge(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, axis: Vec3, least: f32, most: f32) {
        let j = RevoluteJointBuilder::new(na::Unit::new_normalize(v(axis)))
            .local_anchor1(point![at_a.x, at_a.y, at_a.z])
            .local_anchor2(point![at_b.x, at_b.y, at_b.z])
            .limits([least, most])
            .contacts_enabled(false);
        self.joints.insert(a, b, j, true);
    }
    // a muscle between two parts: holds nothing by itself, `flex` tells it where to pull
    pub fn muscle(&mut self, a: Id, b: Id) -> Tie {
        let mut j = GenericJoint::new(JointAxesMask::empty());
        j.set_contacts_enabled(false);
        for x in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] {
            j.set_motor_model(x, MotorModel::AccelerationBased);
            j.set_motor(x, 0.0, 0.0, 0.0, 0.0);
        }
        self.joints.insert(a, b, j, true)
    }
    // pull so that the second part is turned by `aim` against the first, matching relative angular speed `vel` (in body 1's local frame);
    // `quick`: natural frequency (rad/s), `calm`: damping ratio (1 = critically damped), `most`: max torque (N m), `gain`: inertia scale
    pub fn flex(&mut self, m: Tie, aim: Quat, vel: Vec3, quick: f32, calm: f32, most: f32, gain: f32) {
        let Some(j) = self.joints.get_mut(m, false) else { return };
        j.data.set_local_frame2(iso(Vec3::ZERO, aim.inverse()));
        let gq = quick * gain;
        let stiff = gq * quick;
        let damp = 2.0 * calm * gq;
        let w = [vel.x, vel.y, vel.z];
        for (i, x) in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ].into_iter().enumerate() {
            j.data.set_motor(x, 0.0, w[i], stiff, damp);
            j.data.set_motor_max_force(x, most);
        }
    }
    // a helping hand on a part: something unseen that is moved about and draws the part after it, by springs of limited strength.
    // Being a spring inside the solver it stays calm however stiff it is, which a force worked out from outside would not
    pub fn guide(&mut self, b: Id) -> (Id, Tie) {
        let a = self.bodies.insert(RigidBodyBuilder::kinematic_position_based().position(*self.bodies[b].position()));
        let mut j = GenericJoint::new(JointAxesMask::empty());
        j.set_contacts_enabled(false);
        for x in [JointAxis::LinX, JointAxis::LinY, JointAxis::LinZ, JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] {
            j.set_motor(x, 0.0, 0.0, 0.0, 0.0);
        }
        for x in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] {
            j.set_motor_model(x, MotorModel::AccelerationBased);
        }
        (a, self.joints.insert(a, b, j, true))
    }
    // the hand goes to `at`, turned `rot` (turning at world `angvel`); pull: [stiffness, damping, max_horiz_N, max_vert_N];
    // turn: [freq, gain, max_Nm]. `jump`: teleport guide immediately with zero velocity
    pub fn lead(&mut self, g: (Id, Tie), at: Vec3, rot: Quat, angvel: Vec3, pull: [f32; 4], turn: [f32; 3], jump: bool) {
        let at = if at.is_finite() { at } else { Vec3::ZERO };
        let tr = Isometry::translation(at.x, at.y, at.z);
        if jump {
            self.bodies[g.0].set_position(tr, true);
        }
        self.bodies[g.0].set_next_kinematic_position(tr);
        let Some(j) = self.joints.get_mut(g.1, false) else { return };
        j.data.set_local_frame2(iso(Vec3::ZERO, rot.inverse()));
        for (x, most) in [(JointAxis::LinX, pull[2]), (JointAxis::LinY, pull[3]), (JointAxis::LinZ, pull[2])] {
            j.data.set_motor(x, 0.0, 0.0, pull[0], pull[1]);
            j.data.set_motor_max_force(x, most);
        }
        let gt = turn[0] * turn[1];
        let stiff = gt * turn[0];
        let damp = 2.0 * gt;
        let w = [angvel.x, angvel.y, angvel.z];
        for (i, x) in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ].into_iter().enumerate() {
            j.data.set_motor(x, 0.0, w[i], stiff, damp);
            j.data.set_motor_max_force(x, turn[2]);
        }
    }
    // two things become one, as they are now (a hand and what it holds)
    pub fn weld(&mut self, a: Id, b: Id) -> Tie {
        let rel = self.bodies[a].position().inverse() * self.bodies[b].position();
        self.joints.insert(a, b, FixedJointBuilder::new().local_frame1(rel).local_frame2(Isometry::identity()), true)
    }
    pub fn cut(&mut self, t: Tie) {
        self.joints.remove(t, true);
    }
    // a push and a turning force that last until the next call
    pub fn force(&mut self, id: Id, push: Vec3, turn: Vec3) {
        let b = &mut self.bodies[id];
        b.reset_forces(false);
        b.reset_torques(false);
        b.add_force(v(push), true);
        b.add_torque(v(turn), true);
    }
    // Somebody pulls at it: the place they hold is to go this fast, and they have so much force for it. Part of its weight hangs in their hands
    pub fn tow(&mut self, id: Id, at: Vec3, to: Vec3, most: f32, dt: f32) {
        let b = &mut self.bodies[id];
        let p = point![at.x, at.y, at.z];
        let (kg, now) = (b.mass(), g(&b.velocity_at_point(&p)));
        let want = Vec3::new(to.x - now.x, 0.0, to.z - now.z) * kg * 0.6;
        let by = want.clamp_length_max(most * dt) + Vec3::Y * (kg * 9.81 * 0.22 - now.y.max(0.0) * kg * 2.0).max(0.0) * dt;
        // (at the height of its middle, and their hands keep it from tipping over: pushed or pulled it slides)
        let m = *b.center_of_mass();
        b.apply_impulse_at_point(v(by), point![p.x, m.y, p.z], true);
        let w = *b.angvel();
        let k = (1.0 - 9.0 * dt).max(0.0);
        b.set_angvel(vector![w.x * k, w.y * (1.0 - 3.0 * dt), w.z * k], true);
    }
    // it weighs this much now (a bag with things in it)
    pub fn weigh(&mut self, id: Id, kg: f32) {
        let c: Vec<ColliderHandle> = self.bodies[id].colliders().to_vec();
        for c in c {
            self.shapes[c].set_mass(kg);
        }
    }
    // a blow: so many newton seconds, at this place in the room
    pub fn blow(&mut self, id: Id, by: Vec3, at: Vec3) {
        self.bodies[id].apply_impulse_at_point(v(by), point![at.x, at.y, at.z], true);
    }
    // a thing somebody holds goes on its own again without being moved
    pub fn loosen(&mut self, id: Id) {
        let b = &mut self.bodies[id];
        if b.body_type() != RigidBodyType::Dynamic {
            b.set_body_type(RigidBodyType::Dynamic, true);
        }
    }
    // how hard it is to turn about its own middle, kg m2 (the least of the three ways)
    pub fn inertia(&self, id: Id) -> f32 {
        let i = self.bodies[id].mass_properties().local_mprops.principal_inertia();
        i.x.min(i.y).min(i.z).max(1e-5)
    }
    pub fn kg(&self, id: Id) -> f32 {
        self.bodies[id].mass()
    }
    // the middle of its weight
    pub fn middle(&self, id: Id) -> Vec3 {
        let c = self.bodies[id].center_of_mass();
        Vec3::new(c.x, c.y, c.z)
    }
    // does it lie or stand on something that is not part of the same person
    pub fn touches(&self, id: Id) -> bool {
        let Some(body) = self.bodies.get(id) else { return false; };
        let mine = body.colliders();
        mine.iter().any(|c| {
            self.narrow.contact_pairs_with(*c).any(|p| {
                if !p.has_any_active_contact { return false; }
                let other = if p.collider1 == *c { p.collider2 } else { p.collider1 };
                let Some(sh) = self.shapes.get(other) else { return false; };
                let m = sh.collision_groups().memberships;
                m == STILL || m == LOOSE || m == HUNG
            })
        })
    }
    // how hard external things it touches pressed on it in the last step, N s (includes other people)
    pub fn pressed(&self, id: Id) -> f32 {
        let Some(body) = self.bodies.get(id) else { return 0.0; };
        let mine = body.colliders();
        let my_pid = mine.first().and_then(|c| self.shapes.get(*c)).map_or(0, |s| (s.user_data >> 8) as u32);
        let mut sum = 0.0f32;
        for c in mine {
            for p in self.narrow.contact_pairs_with(*c) {
                if !p.has_any_active_contact { continue; }
                let other = if p.collider1 == *c { p.collider2 } else { p.collider1 };
                let Some(sh) = self.shapes.get(other) else { continue; };
                let m = sh.collision_groups().memberships;
                let other_pid = (sh.user_data >> 8) as u32;
                if m == STILL || m == LOOSE || m == HUNG || (other_pid != 0 && other_pid != my_pid) {
                    sum += p.total_impulse_magnitude();
                }
            }
        }
        sum
    }
    // the same, of loose things only: a wall does not strike anybody (plus impulse direction onto this part)
    pub fn struck(&self, id: Id) -> f32 {
        self.struck_dir(id).0
    }
    pub fn struck_dir(&self, id: Id) -> (f32, Vec3) {
        let Some(body) = self.bodies.get(id) else { return (0.0, Vec3::ZERO); };
        let mine = body.colliders();
        let mut mag = 0.0f32;
        let mut dir = Vec3::ZERO;
        for c in mine {
            for p in self.narrow.contact_pairs_with(*c) {
                if !p.has_any_active_contact { continue; }
                let flip = p.collider1 == *c;
                let other = if flip { p.collider2 } else { p.collider1 };
                let Some(sh) = self.shapes.get(other) else { continue; };
                if sh.collision_groups().memberships != LOOSE { continue; }
                let imp = p.total_impulse();
                let v = Vec3::new(imp.x, imp.y, imp.z) * if flip { -1.0 } else { 1.0 };
                let l = p.total_impulse_magnitude();
                mag += l;
                dir += v;
            }
        }
        (mag, dir.normalize_or(Vec3::ZERO))
    }
    // impulse from another person's rigid bodies in the last step: (impulse N s, direction onto this part, other person_id)
    pub fn struck_person(&self, id: Id) -> (f32, Vec3, u32) {
        let Some(body) = self.bodies.get(id) else { return (0.0, Vec3::ZERO, 0); };
        let mine = body.colliders();
        let my_pid = mine.first().and_then(|c| self.shapes.get(*c)).map_or(0, |s| (s.user_data >> 8) as u32);
        let mut mag = 0.0f32;
        let mut dir = Vec3::ZERO;
        let mut best_pid = 0u32;
        let mut best_l = 0.0f32;
        for c in mine {
            for p in self.narrow.contact_pairs_with(*c) {
                if !p.has_any_active_contact { continue; }
                let flip = p.collider1 == *c;
                let other = if flip { p.collider2 } else { p.collider1 };
                let Some(sh) = self.shapes.get(other) else { continue; };
                let other_pid = (sh.user_data >> 8) as u32;
                if other_pid == 0 || other_pid == my_pid { continue; }
                let imp = p.total_impulse();
                let v = Vec3::new(imp.x, imp.y, imp.z) * if flip { -1.0 } else { 1.0 };
                let l = p.total_impulse_magnitude();
                mag += l;
                dir += v;
                if l > best_l {
                    best_l = l;
                    best_pid = other_pid;
                }
            }
        }
        (mag, dir.normalize_or(Vec3::ZERO), best_pid)
    }
    // single-pass query combining struck_dir and struck_person for hot body trigger checks
    pub fn struck_both(&self, id: Id) -> ((f32, Vec3), (f32, Vec3, u32)) {
        let Some(body) = self.bodies.get(id) else { return ((0.0, Vec3::ZERO), (0.0, Vec3::ZERO, 0)); };
        let mine = body.colliders();
        let my_pid = mine.first().and_then(|c| self.shapes.get(*c)).map_or(0, |s| (s.user_data >> 8) as u32);
        let (mut l_mag, mut l_dir) = (0.0f32, Vec3::ZERO);
        let (mut p_mag, mut p_dir) = (0.0f32, Vec3::ZERO);
        let (mut best_pid, mut best_l) = (0u32, 0.0f32);
        for c in mine {
            for p in self.narrow.contact_pairs_with(*c) {
                if !p.has_any_active_contact { continue; }
                let flip = p.collider1 == *c;
                let other = if flip { p.collider2 } else { p.collider1 };
                let Some(sh) = self.shapes.get(other) else { continue; };
                let is_loose = sh.collision_groups().memberships == LOOSE;
                let other_pid = (sh.user_data >> 8) as u32;
                let is_person = other_pid != 0 && other_pid != my_pid;
                if !is_loose && !is_person { continue; }
                let imp = p.total_impulse();
                let v = Vec3::new(imp.x, imp.y, imp.z) * if flip { -1.0 } else { 1.0 };
                let l = p.total_impulse_magnitude();
                if is_loose {
                    l_mag += l;
                    l_dir += v;
                }
                if is_person {
                    p_mag += l;
                    p_dir += v;
                    if l > best_l {
                        best_l = l;
                        best_pid = other_pid;
                    }
                }
            }
        }
        ((l_mag, l_dir.normalize_or(Vec3::ZERO)), (p_mag, p_dir.normalize_or(Vec3::ZERO), best_pid))
    }
    // a turning force that lasts for the next step
    pub fn turn(&mut self, id: Id, by: Vec3) {
        let b = &mut self.bodies[id];
        b.reset_torques(false);
        if by.length_squared() > 1e-10 {
            b.add_torque(v(by), true);
        }
    }
    // where it is, how it is turned, how fast it goes and turns: as of the last step
    pub fn now(&self, id: Id) -> (Vec3, Quat, Vec3, Vec3) {
        let b = &self.bodies[id];
        let (p, q) = back(b.position());
        (p, q, g(b.linvel()), g(b.angvel()))
    }
    // where to draw it: between the last two steps, as far as time has come
    pub fn seen(&self, id: Id) -> (Vec3, Quat) {
        let (p, q) = back(self.bodies[id].position());
        match self.was.get(&id) {
            Some((a, b)) => {
                let k = (self.left * (1.0 / STEP)).clamp(0.0, 1.0);
                (a.lerp(p, k), b.slerp(q, k))
            }
            None => (p, q),
        }
    }
    pub fn remove(&mut self, id: Id) {
        self.bodies.remove(id, &mut self.islands, &mut self.shapes, &mut self.joints, &mut self.multi, true);
        self.was.remove(&id);
    }
    // what a hand holds does not push the person who holds it
    pub fn ghost(&mut self, id: Id, on: bool) {
        for &c in self.bodies[id].colliders() {
            if self.shapes[c].collision_groups().memberships == HUNG {
                continue; // a door never touches people anyway
            }
            self.shapes[c].set_collision_groups(InteractionGroups::new(LOOSE, if on { STILL | LOOSE | HUNG } else { Group::ALL }));
        }
    }
    pub fn asleep(&self, id: Id) -> bool {
        self.bodies[id].is_sleeping()
    }
    // `dt` seconds have gone by: how many steps are due (a picture that took long is not caught up beyond four)
    pub fn begin(&mut self, dt: f32) -> usize {
        self.left += dt;
        let n = ((self.left + 1e-5) * (1.0 / STEP)) as usize;
        if n > 4 {
            self.left = 4.0 * STEP;
        }
        n.min(4)
    }
    pub fn tick_step(&mut self, record_was: bool) {
        if record_was {
            self.was.clear();
            for (id, b) in self.bodies.iter().filter(|(_, b)| !b.is_fixed() && !b.is_sleeping()) {
                self.was.insert(id, back(b.position()));
            }
        }
        self.pipe.step(&vector![0.0, -9.81, 0.0], &self.params, &mut self.islands, &mut self.broad, &mut self.narrow, &mut self.bodies, &mut self.shapes, &mut self.joints, &mut self.multi, &mut self.ccd, None, &PersonHooks, &());
        self.left = (self.left - STEP).max(0.0);
    }
    pub fn tick(&mut self) {
        self.tick_step(true);
    }
}
