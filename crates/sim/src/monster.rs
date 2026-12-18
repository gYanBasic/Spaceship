//! The monster (src/monster.js): one heavy body held up by two legs, and limbs that are chains of real bodies moved by
//! muscles.
//!
//! PHASE-2 STUB, owned by the giant agent. Ported already: the constants, the state (Monster, Limb, Act, Pair),
//! `make_monster`'s hull (root body, three hull boxes, body and head parts; the limbs need limbPose and the model
//! builders), `pose_monster`, `kill_monster`, `loosen`, `acting`, `menacing`. Stubs: `step_monster` (no-op),
//! `respawn_monster`, strike, choose, limbPose, moveLimb, slack, limbGround.
use rapier3d::prelude::*;

use crate::core::{GROUP, LimbId, Owner, PartId, groups};
use crate::gait::{Foot, Gait, Legs};
use crate::math::{Q4, V3, clamp, turn_x, wrap, yaw_of, yaw_q};
use crate::sim::Sim;
use crate::voxels::Grid;

pub const LIFE: f64 = 200.0;
/// the cube shapes are drawn at half this size
pub const K: f64 = 2.0;
pub const HIP: f64 = 1.72 * K;
pub const HULL_KG: f64 = 1440.0;
pub const HULL_I: f64 = 3120.0;
pub const LEGS: Legs = Legs {
    stride: |v| 3.0 + 0.62 * v,
    plant: |v| clamp(0.64 - 0.025 * v, 0.5, 0.62),
    lift: |v| 0.4 + 0.12 * v,
    width: 0.46 * K,
    narrow: 0.3 * K,
    start: 0.7,
    full: 2.6,
    reach: 2.4,
    loose: 0.75,
    quick: 0.36,
    toe: 0.75,
    heel: 0.3,
    ball: 0.85,
    back: 0.5,
    sole: 0.36,
};
pub const CLAW_GO: f64 = 0.28;
/// how fast it can shuffle round to face something. A runner close by is quicker
pub const TURN: f64 = 0.85;
/// room the giant keeps around its middle when finding its way: doors under 2 * GIANT_R + 1 m (4.2) are too narrow
pub const GIANT_R: f64 = 1.6;

/// One limb: a chain of segments (parts with bodies, joined by spherical joints).
#[derive(Clone, Debug)]
pub struct Limb {
    pub kind: &'static str,
    /// 1 left, -1 right, 0 the tail
    pub side: i32,
    pub anchor: V3,
    /// the segments still on the chain
    pub segs: Vec<PartId>,
    /// every segment it was born with
    pub all: Vec<PartId>,
    pub numb: f64,
    pub spread: f64,
    /// what a player calls it: claw | tail | wing | leg
    pub name: &'static str,
    pub al: f64,
    pub lw: f64,
    pub jolt: f64,
}

/// A move under way: which limb, which way round, and how far along.
#[derive(Clone, Debug)]
pub struct Act {
    pub kind: &'static str,
    pub side: i32,
    pub limb: LimbId,
    /// which way the limb travels around the body
    pub dir: f64,
    /// cock | go | end
    pub phase: &'static str,
    pub t: f64,
    pub spun: f64,
    pub eta: f64,
}

/// A left and right limb (JS objects keyed 1 and -1).
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub l: LimbId,
    pub r: LimbId,
}
impl Pair {
    pub fn get(&self, side: i32) -> LimbId {
        if side > 0 { self.l } else { self.r }
    }
}

/// The giant's state (JS `M`).
#[derive(Clone, Debug)]
pub struct Monster {
    pub alive: bool,
    pub yaw: f64,
    pub act: Option<Act>,
    pub rest: f64,
    pub daze: f64,
    pub stun: f64,
    pub down: f64,
    pub soft: f64,
    pub look: f64,
    pub nod: f64,
    pub lean: f64,
    pub speed: f64,
    pub legs: u32,
    pub pos: V3,
    pub q: Q4,
    /// `move` of the JS
    pub mov: V3,
    pub limbs: Vec<Limb>,
    pub last_foe: Option<usize>,
    pub answered: f64,
    pub hp: f64,
    pub full: f64,
    pub give: f64,
    pub rise: f64,
    pub behind: f64,
    pub weighed: bool,
    pub root: RigidBodyHandle,
    pub body: PartId,
    pub head: PartId,
    pub tail: Option<LimbId>,
    pub leg: Option<Pair>,
    pub arm: Option<Pair>,
    pub wing: Option<Pair>,
    pub gait: Gait,
    /// the root's speed before the physics step
    pub was: Option<V3>,
    /// the crew member it hunts (Sim::foe_of)
    pub foe: Option<usize>,
}

impl Default for Monster {
    fn default() -> Self {
        Monster {
            alive: false,
            yaw: 0.0,
            act: None,
            rest: 1.0,
            daze: 0.0,
            stun: 0.0,
            down: 0.0,
            soft: 1.0,
            look: 0.0,
            nod: 0.0,
            lean: 0.0,
            speed: 0.0,
            legs: 2,
            pos: V3::ZERO,
            q: Q4::IDENTITY,
            mov: V3::ZERO,
            limbs: Vec::new(),
            last_foe: None,
            answered: -1.0,
            hp: LIFE,
            full: LIFE,
            give: 1.0,
            rise: 0.0,
            behind: 0.0,
            weighed: false,
            root: RigidBodyHandle::invalid(),
            body: PartId::default(),
            head: PartId::default(),
            tail: None,
            leg: None,
            arm: None,
            wing: None,
            gait: Gait::new(LEGS, V3::ZERO, 0.0),
            was: None,
            foe: None,
        }
    }
}

impl Monster {
    /// The gait's feet by side (JS `m.feet[1]`, `m.feet[-1]`).
    pub fn foot(&self, side: i32) -> &Foot {
        &self.gait.feet[if side > 0 { 0 } else { 1 }]
    }
}

/// STAND-IN until voxels.rs lands monster_grids: body and head as small blocks, no limbs.
pub struct MonsterGrids {
    pub body: Grid,
    pub head: Grid,
    pub tail: Vec<Grid>,
    pub leg_l: Vec<Grid>,
    pub leg_r: Vec<Grid>,
    pub arm_l: Vec<Grid>,
    pub arm_r: Vec<Grid>,
    pub wing_l: Vec<Grid>,
    pub wing_r: Vec<Grid>,
}
fn monster_grids() -> MonsterGrids {
    let block = |nx: usize, ny: usize, nz: usize| {
        let mut g = Grid::new(nx, ny, nz, nx as f64 / 2.0, ny as f64 / 2.0, nz as f64 / 2.0);
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    g.set(x, y, z, crate::voxels::MAT::PLATE);
                }
            }
        }
        g
    };
    MonsterGrids {
        body: block(8, 10, 6),
        head: block(4, 4, 5),
        tail: Vec::new(),
        leg_l: Vec::new(),
        leg_r: Vec::new(),
        arm_l: Vec::new(),
        arm_r: Vec::new(),
        wing_l: Vec::new(),
        wing_r: Vec::new(),
    }
}

impl Sim {
    /// A new giant standing at spot, facing yaw. STUB in part: the hull and the body and head parts are built as in
    /// the JS; the limbs are left out until limbPose is ported.
    pub fn make_monster(&mut self, spot: V3, yaw: f64) {
        let g = monster_grids();
        let q = yaw_q(yaw);
        let root = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(
                    Vector::new(spot.x as f32, HIP as f32, spot.z as f32),
                    q.r(),
                ))
                .can_sleep(false)
                .additional_mass_properties(MassProperties::new(
                    Vector::new(0.0, 0.3, 0.0),
                    HULL_KG as f32,
                    Vector::new(HULL_I as f32, (HULL_I * 0.6) as f32, HULL_I as f32),
                )),
        );
        let hits = GROUP::GROUND | GROUP::FIGHTER | GROUP::DEBRIS | GROUP::RAG | GROUP::MOB;
        for (hx, hy, hz, y, z) in [
            (0.32, 0.4, 0.28, 0.12, 0.02),
            (0.42, 0.35, 0.28, 0.85, 0.2),
            (0.28, 0.4, 0.42, 1.75, 0.55),
        ] {
            self.world.insert_collider(
                ColliderBuilder::cuboid((hx * K) as f32, (hy * K) as f32, (hz * K) as f32)
                    .translation(Vector::new(0.0, (y * K) as f32, (z * K) as f32))
                    .density(0.0)
                    .friction(0.4)
                    .collision_groups(groups(GROUP::MONSTER, hits)),
                Some(root),
            );
        }
        let body = self.parts.make(g.body, Owner::M, "body");
        self.parts.add(body);
        let head = self.parts.make(g.head, Owner::M, "head");
        self.parts.add(head);
        let life = self.cfg.life;
        let pos = V3::new(spot.x, HIP, spot.z);
        self.monster = Monster {
            alive: true,
            yaw,
            pos,
            q,
            hp: LIFE * life,
            full: LIFE * life,
            root,
            body,
            head,
            gait: Gait::new(LEGS, pos, yaw),
            ..Monster::default()
        };
    }
    /// The body and head placed on the hull, the head turned toward the fighter.
    pub fn pose_monster(&mut self) {
        if !self.monster.alive {
            return;
        }
        let rb = &self.world.bodies[self.monster.root];
        let p = V3::from(rb.translation());
        let q = Q4::from(rb.rotation());
        let fpos = self.f().pos;
        let m = &mut self.monster;
        if self.parts[m.body].on {
            self.parts[m.body].place(p, q);
        }
        if !self.parts[m.head].on {
            return;
        }
        let face = clamp(wrap(yaw_of(fpos - p) - m.yaw), -0.7, 0.7);
        let look = if m.down > 0.0 {
            0.0
        } else {
            match &m.act {
                Some(a) if a.kind == "tail" || a.kind == "wing" => a.dir * 0.6,
                _ => face,
            }
        };
        m.look += (look - m.look) * 0.06;
        let nod = if m.stun > 0.0 { 0.5 } else { 0.22 - m.lean * 0.5 };
        m.nod += (nod - m.nod) * 0.08;
        let (look, nod) = (m.look, m.nod);
        self.parts[m.head].place(
            V3::new(0.0, 1.12 * K, 0.3 * K).apply_quaternion(q) + p,
            q.multiply(yaw_q(look)).multiply(turn_x(nod)),
        );
    }
    /// One step of the giant, before the physics. STUB: no-op.
    pub fn step_monster(&mut self) {}
    /// Sweeps the old giant away and stands a fresh one up. STUB: no-op.
    pub fn respawn_monster(&mut self) {}

    pub fn kill_monster(&mut self) {
        if !self.monster.alive {
            return;
        }
        let m = &mut self.monster;
        m.alive = false;
        m.act = None;
        m.hp = 0.0;
        self.log.down = true;
        let rb = &self.world.bodies[m.root];
        let lv = V3::from(rb.linvel());
        let av = V3::from(rb.angvel());
        let (pos, root, body, head) = (m.pos, m.root, m.body, m.head);
        self.emit("down", ev!["p" => pos]);
        for p in [body, head] {
            if self.parts[p].on {
                let rb = self.body_for(
                    p,
                    GROUP::DEBRIS,
                    GROUP::GROUND | GROUP::FIGHTER | GROUP::DEBRIS | GROUP::RAG,
                    Some(lv),
                    Some(av),
                );
                self.parts[p].rb = Some(rb);
            }
        }
        for li in 0..self.monster.limbs.len() {
            let (s, anchor, all) = {
                let l = &self.monster.limbs[li];
                (l.all[0], l.anchor, l.all.clone())
            };
            let sp = &self.parts[s];
            if sp.attached
                && let Some(j) = sp.joint
                && sp.prev.is_none()
            {
                let srb = sp.rb.expect("limb segment body");
                self.world.remove_impulse_joint(j);
                let brb = self.parts[body].rb.expect("dead body's body");
                let joint = SphericalJointBuilder::new()
                    .local_anchor1(anchor.r())
                    .local_anchor2(Vector::ZERO);
                self.parts[s].joint = Some(self.world.insert_impulse_joint(brb, srb, joint));
            }
            for x in all {
                if self.parts[x].attached {
                    self.loosen(x);
                }
            }
        }
        self.world.bodies[root].set_enabled(false);
    }
    /// Past the cut nothing obeys the monster, but it keeps its speed.
    pub fn loosen(&mut self, s: PartId) {
        let p = &mut self.parts[s];
        p.attached = false;
        p.me = GROUP::DEBRIS;
        p.hits = GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS;
        p.twitch = 1.6;
        let (rb, col, me, hits) = (p.rb, p.col, p.me, p.hits);
        if let Some(rb) = rb {
            let b = &mut self.world.bodies[rb];
            b.set_gravity_scale(1.0, true);
            b.set_angular_damping(0.8);
        }
        if let Some(col) = col {
            self.world.colliders[col].set_collision_groups(groups(me, hits));
        }
    }
    /// Is there a move behind this limb, or is it just hanging there?
    pub fn acting(&self, l: LimbId) -> bool {
        self.monster
            .act
            .as_ref()
            .is_some_and(|a| a.limb == l || (a.kind == "guard" && a.side == self.monster.limbs[l].side))
    }
    pub fn menacing(&self) -> bool {
        [
            "windup", "swing", "crouch", "leap", "brace", "bash", "charge", "beam", "draw", "thrust",
        ]
        .contains(&self.f().mode)
    }
}
