//! The one place the view reads the game: every frame `read` copies what is to be drawn out of the `Sim` into `Seen`,
//! plain data in Bevy's own types, and every other view system draws from `Seen` alone. A player in someone else's
//! game fills the same `Seen` from the network `Mirror` (sim/src/net.rs, kept in `net::Shared`) instead, each thing
//! drawn between the host's last two messages by `Mirror::a` (main.js `show`, view.draw(sim, a)).
//!
//! It also copies this frame's sim events (`Game::events`, which play/mod.rs fills after each step) into
//! `Seen::events`, once: a frame with no step (paused, or not owed a step yet) hands out none, so nothing reacts twice.
//! On a player's window net.rs puts the host's events there instead, each once.
//!
//! Keys: from the sim, a part's key is its `PartId` and a robot is its `MobId`; from the mirror, a part's key is its
//! id on the wire (the host's `Part::id`) and a robot is its `Mob::id` (as `MobId`, so play::input marks it the same
//! way). Both are stable for a whole game.
use bevy::prelude::*;
use sim::Event;
use sim::core::{DT, Owner};
use sim::math::{Q4, V3};
use sim::net::{MFighter, Mirror, intern};
use sim::voxels::Grid;
use std::collections::HashMap;

use crate::net::Shared;
use crate::play::Game;

pub fn v3(v: V3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}
pub fn quat(q: Q4) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32)
}
/// Between where a thing was at the start of the step and where it is now (the JS `lerpVectors(pp, p, a)`).
fn lerp(a: V3, b: V3, t: f32) -> Vec3 {
    v3(a).lerp(v3(b), t)
}
fn slerp(a: Q4, b: Q4, t: f32) -> Quat {
    quat(a).slerp(quat(b), t)
}

/// One part as drawn this frame.
#[derive(Clone, Debug)]
pub struct SeenPart {
    /// the part's id in the sim (stable for the whole game)
    pub key: u32,
    pub owner: Owner,
    /// bumped whenever the cubes change
    pub version: u32,
    pub p: Vec3,
    pub q: Quat,
    /// the robot it belongs to, if any
    pub mob: Option<u32>,
    /// still part of a living body: a giant's limb not cut off, a live robot's own part (what an outline goes round)
    pub whole: bool,
}

/// A part whose cubes are new or changed since the last frame.
#[derive(Clone, Debug)]
pub struct Fresh {
    pub key: u32,
    pub owner: Owner,
    pub role: String,
    /// its cube count when it was made (the JS `p.start`)
    pub start: usize,
    pub grid: Grid,
}

/// A fighter's arm parts (for the mature look's shoulders) and head (for its eye).
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub head: Option<u32>,
    pub torso: Option<u32>,
    pub uarm: [Option<u32>; 2],
    pub farm: [Option<u32>; 2],
}

#[derive(Clone, Debug)]
pub struct SeenShield {
    pub p: Vec3,
    pub q: Quat,
    /// held up on purpose
    pub up: bool,
}

#[derive(Clone, Debug)]
pub struct SeenFighter {
    pub i: usize,
    pub arm: &'static str,
    pub mode: &'static str,
    pub t: f64,
    pub load: f64,
    pub up: bool,
    pub rise: f64,
    /// noticed something coming
    pub alert: bool,
    pub facing: f64,
    pub over: bool,
    pub pos: Vec3,
    /// the ground under it, and how high its body is carried
    pub gy: f64,
    pub air: f64,
    /// the loaded beam: where it ends, and its radius
    pub beam: Option<(Vec3, f32)>,
    /// the weapon in hand
    pub wp: Vec3,
    pub wq: Quat,
    /// the stretch of the weapon that can touch things (the sim's `blade`)
    pub blade: [Vec3; 2],
    /// the blade bites now (the sim's `striking`)
    pub striking: bool,
    pub shield: SeenShield,
    pub frame: Frame,
}

#[derive(Clone, Debug, Default)]
pub struct SeenGiant {
    pub alive: bool,
    /// where it stands, or where its body lies once it is down for good
    pub at: Vec3,
}

#[derive(Clone, Debug)]
pub struct SeenMob {
    pub alive: bool,
    /// how lit its eye is, 0 to 1
    pub eye: f32,
    pub frame: Frame,
    /// a cutter's laser while it aims or fires (sim::cutter; not sent in a shared game)
    pub laser: Option<SeenLaser>,
}

/// A cutter's laser line: from its lens to where it ends; while aiming a faint line (`show` 0 to 1), firing the beam.
#[derive(Clone, Copy, Debug)]
pub struct SeenLaser {
    pub a: Vec3,
    pub b: Vec3,
    pub show: f32,
    pub firing: bool,
}

#[derive(Clone, Debug)]
pub struct SeenBolt {
    pub by: usize,
    pub p: Vec3,
    pub v: Vec3,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct SeenCharge {
    pub by: usize,
    pub p: Vec3,
    /// the face it stuck to
    pub n: Option<Vec3>,
    pub t: f32,
    /// stuck to something or lying on the ground
    pub stuck: bool,
    pub fuse: f32,
}

/// Everything the view draws this frame.
#[derive(Resource, Default)]
pub struct Seen {
    /// false until the first read
    pub ready: bool,
    /// the sim's clock
    pub time: f64,
    /// how far between the last two steps (the JS `a`)
    pub alpha: f32,
    /// sim seconds that passed this frame (0 when paused; the JS `dt`)
    pub dt: f32,
    /// real seconds this frame (the JS `real`)
    pub real: f32,
    /// arena | ship | deep | hall
    pub map: String,
    /// plasma heat (cfg.heat)
    pub heat: f64,
    /// a new game began (reset): drop everything drawn for the old one
    pub reset: bool,
    pub parts: Vec<SeenPart>,
    pub fresh: Vec<Fresh>,
    pub crew: Vec<SeenFighter>,
    /// the crew member this window plays
    pub me: usize,
    pub giant: SeenGiant,
    /// nothing solid stands between the fighter you play and the giant
    pub see_giant: bool,
    pub mobs: Vec<SeenMob>,
    pub bolts: Vec<SeenBolt>,
    pub charges: Vec<SeenCharge>,
    /// each fighter's rack, by crew index: charges ready (fractional while one is printed), and air where they stand
    pub rack: Vec<(f32, bool)>,
    /// each fighter's pinch bank, by crew index: 0 (spent) to 1 (charged)
    pub bank: Vec<f32>,
    /// each fighter's laser heat, 0 to 1, and whether it is shut off venting
    pub laser_heat: Vec<f32>,
    pub laser_hot: Vec<bool>,
    /// each whip that is out: whose (crew index), and points along its line from the hand to the tip
    pub whips: Vec<(usize, Vec<Vec3>)>,
    /// what happened since the last frame, in order
    pub events: Vec<Event>,
}

impl Seen {
    /// The fighter this window plays.
    pub fn mine(&self) -> Option<&SeenFighter> {
        self.crew.iter().find(|c| c.i == self.me).or(self.crew.first())
    }
}

/// What `read` remembers between frames: the version of every part it has handed out, and the game it was reading.
#[derive(Default)]
pub struct Memory {
    versions: HashMap<u32, u32>,
    /// the sim's clock last frame: a reset starts the clock again, and a frame where it did not move had no steps
    last_time: f64,
    /// from a mirror: each part's cube count when it was first seen (the mirror does not carry `Part::start`)
    start: HashMap<u32, usize>,
}

/// The stretch of a weapon that can touch things, at p, q (the sim's `blade`, for any fighter rather than the bound
/// one).
fn blade_of(arm: &str, p: Vec3, q: Quat) -> [Vec3; 2] {
    let d = q * Vec3::Z;
    let [a, b] = sim::arms::arm(arm).ends;
    [p + d * a as f32, p + d * b as f32]
}

/// The sim's `striking`, for any fighter.
fn striking_of(f: &sim::fighter::Fighter) -> bool {
    f.up && f.grip >= 1.0
        && (f.mode == "swing"
            || f.mode == "chop"
            || (f.mode == "leap" && f.fell)
            || (f.mode == "thrust" && f.jab > 0.2)
            || (f.mode == "recover" && f.t < 0.05 && f.struck))
}

fn frame_of(parts: &sim::core::Named) -> Frame {
    let k = |n: &str| parts.get(n).map(|id| id.0);
    Frame {
        head: k("head"),
        torso: k("torso"),
        uarm: [k("uarmL"), k("uarmR")],
        farm: [k("farmL"), k("farmR")],
    }
}

/// Reads the game into `Seen` (runs first in `Play::Sync`): the local sim, or on a player's window the host's game as
/// the mirror has it.
pub fn read(
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut seen: ResMut<Seen>,
    mut mem: Local<Memory>,
) {
    let real = time.delta_secs().min(0.05);
    match shared.as_deref() {
        Some(sh) => from_mirror(&sh.mirror, &game.events, real, &mut seen, &mut mem),
        None => {
            let alpha = (game.owed / DT).clamp(0.0, 1.0) as f32;
            from_sim(&game, alpha, real, &mut seen, &mut mem);
        }
    }
}

/// The sim into `Seen`, each thing `alpha` of the way from where it was at the start of the step to where it is.
pub fn from_sim(g: &Game, alpha: f32, real: f32, seen: &mut Seen, mem: &mut Memory) {
    let s = &g.sim;
    // Game::events holds the last steps' events until the next step: only a frame whose clock moved has new ones
    let stepped = s.time != mem.last_time;
    seen.reset = !seen.ready || s.time < mem.last_time;
    if seen.reset {
        mem.versions.clear();
    }
    mem.last_time = s.time;
    seen.ready = true;
    seen.time = s.time;
    seen.alpha = alpha;
    seen.real = real;
    seen.dt = if g.paused { 0.0 } else { real * g.speed as f32 };
    seen.map.clone_from(&s.cfg.map);
    seen.heat = s.cfg.heat;
    seen.me = s.me;

    seen.parts.clear();
    seen.fresh.clear();
    let mut live = HashMap::with_capacity(s.parts.len());
    for (id, p) in s.parts.iter() {
        let key = id.0;
        live.insert(key, p.version);
        if mem.versions.get(&key) != Some(&p.version) {
            seen.fresh.push(Fresh {
                key,
                owner: p.owner,
                role: p.role.clone(),
                start: p.start,
                grid: p.grid.clone(),
            });
        }
        seen.parts.push(SeenPart {
            key,
            owner: p.owner,
            version: p.version,
            p: lerp(p.pp, p.p, alpha),
            q: slerp(p.pq, p.q, alpha),
            mob: p.z.map(|z| z.0),
            whole: match p.z {
                Some(z) if (z.0 as usize) < s.mobs.all.len() => {
                    let m = s.mobs.get(z);
                    m.alive && m.parts.get(&p.role) == Some(id)
                }
                Some(_) => false,
                None => p.limb.is_none() || p.attached,
            },
        });
    }
    mem.versions = live;

    seen.crew.clear();
    for c in &s.crew {
        let f = &c.f;
        let wp = lerp(c.s.pp, c.s.p, alpha);
        let wq = slerp(c.s.pq, c.s.q, alpha);
        seen.crew.push(SeenFighter {
            i: c.i,
            arm: f.arm,
            mode: f.mode,
            t: f.t,
            load: f.load,
            up: f.up,
            rise: f.rise,
            alert: f.threat.is_some(),
            facing: f.facing,
            over: f.over,
            pos: v3(f.pos),
            gy: f.gy,
            air: f.air,
            beam: if f.mode == "beam" {
                f.beam.as_ref().map(|b| (v3(b.b), b.r as f32))
            } else {
                None
            },
            wp,
            wq,
            blade: blade_of(f.arm, wp, wq),
            striking: striking_of(f),
            shield: SeenShield {
                p: lerp(f.sh.pp, f.sh.p, alpha),
                q: slerp(f.sh.pq, f.sh.q, alpha),
                up: f.sh.up,
            },
            frame: frame_of(&f.parts),
        });
    }

    let m = &s.monster;
    let at = if m.alive || !s.parts.has(m.body) {
        v3(m.pos)
    } else {
        v3(s.parts[m.body].p)
    };
    seen.giant = SeenGiant { alive: m.alive, at };
    seen.see_giant = match (&s.map, s.crew.get(s.me)) {
        (Some(map), Some(c)) => {
            let to = if m.alive || !s.parts.has(m.body) {
                m.pos
            } else {
                s.parts[m.body].p
            };
            map.clear(c.f.pos, to, 0.0, None)
        }
        _ => true,
    };

    seen.mobs.clear();
    for &id in &s.mobs.live {
        let z = s.mobs.get(id);
        seen.mobs.push(SeenMob {
            alive: z.alive,
            eye: z.eye as f32,
            frame: frame_of(&z.parts),
            laser: z
                .laser
                .filter(|l| z.alive && !z.rag && (l.firing || l.show > 0.0))
                .map(|l| SeenLaser { a: v3(l.a), b: v3(l.b), show: l.show as f32, firing: l.firing }),
        });
    }

    seen.bolts.clear();
    for b in &s.arms.bolts {
        seen.bolts.push(SeenBolt {
            by: b.by,
            p: lerp(b.pp, b.p, alpha),
            v: v3(b.v),
            t: b.t as f32,
        });
    }
    seen.charges.clear();
    for mn in &s.charges.list {
        seen.charges.push(SeenCharge {
            by: mn.by,
            p: lerp(mn.pp, mn.p, alpha),
            n: mn.n.map(v3),
            t: mn.t as f32,
            stuck: mn.stuck(),
            fuse: mn.fuse as f32,
        });
    }
    seen.rack = (0..s.crew.len())
        .map(|c| (s.charges.held(c) as f32, s.air_at(s.crew[c].f.pos)))
        .collect();
    seen.bank = (0..s.crew.len()).map(|c| s.pinch.bank(c) as f32).collect();
    seen.laser_heat = (0..s.crew.len()).map(|c| s.ablate.heat(c) as f32).collect();
    seen.laser_hot = (0..s.crew.len()).map(|c| s.ablate.hot(c)).collect();
    seen.whips = (0..s.crew.len())
        .filter_map(|c| s.whips.shown(c).map(|w| (c, w.p.iter().map(|&p| v3(p)).collect())))
        .collect();

    seen.events.clear();
    if stepped {
        seen.events.extend(g.events.iter().cloned());
    }
}

/// A fighter's frame from the parts the mirror lists for it.
fn frame_named(parts: &[(String, u32)]) -> Frame {
    let k = |n: &str| parts.iter().find(|(r, _)| r == n).map(|&(_, id)| id);
    Frame {
        head: k("head"),
        torso: k("torso"),
        uarm: [k("uarmL"), k("uarmR")],
        farm: [k("farmL"), k("farmR")],
    }
}

/// The host's game as the mirror has it into `Seen`: each thing `m.a` of the way between the host's last two
/// messages (main.js `show`). `events`: the host's events not yet handed out (net.rs puts them in `Game::events`).
pub fn from_mirror(m: &Mirror, events: &[Event], real: f32, seen: &mut Seen, mem: &mut Memory) {
    let alpha = m.a as f32;
    // nothing to draw until the host's first message
    if !m.ready {
        seen.ready = false;
        seen.parts.clear();
        seen.fresh.clear();
        seen.crew.clear();
        seen.mobs.clear();
        seen.bolts.clear();
        seen.charges.clear();
        seen.rack.clear();
        seen.bank.clear();
        seen.laser_heat.clear();
        seen.laser_hot.clear();
        seen.whips.clear();
        seen.events.clear();
        return;
    }
    // the host's clock went back: a new game there (a reset), so drop everything drawn for the old one
    seen.reset = !seen.ready || m.t1 < mem.last_time;
    if seen.reset {
        mem.versions.clear();
        mem.start.clear();
    }
    mem.last_time = m.t1;
    seen.ready = true;
    seen.time = m.time;
    seen.alpha = alpha;
    seen.real = real;
    // the player's page drew with real time (view.draw(sim, a, real, real))
    seen.dt = real;
    seen.map.clone_from(&m.map_name);
    seen.heat = m.cfg.heat;
    seen.me = m.me;

    seen.parts.clear();
    seen.fresh.clear();
    let mut live = HashMap::with_capacity(m.parts.len());
    for p in m.iter() {
        let key = p.id;
        live.insert(key, p.version);
        let start = *mem.start.entry(key).or_insert(p.grid.count);
        if mem.versions.get(&key) != Some(&p.version) {
            seen.fresh.push(Fresh {
                key,
                owner: p.owner,
                role: p.role.clone(),
                start,
                grid: p.grid.clone(),
            });
        }
        seen.parts.push(SeenPart {
            key,
            owner: p.owner,
            version: p.version,
            p: lerp(p.pp, p.p, alpha),
            q: slerp(p.pq, p.q, alpha),
            mob: p.z,
            whole: match p.z {
                Some(z) => m
                    .mob_map
                    .get(&z)
                    .is_some_and(|r| r.alive && r.parts.iter().any(|(k, id)| *k == p.role && *id == p.id)),
                None => !p.limb || p.attached,
            },
        });
    }
    mem.start.retain(|k, _| live.contains_key(k));
    mem.versions = live;

    seen.crew.clear();
    for c in &m.crew {
        let f: &MFighter = &c.f;
        let arm = sim::arms::arm_named(&f.arm).unwrap_or("sword");
        let wp = lerp(c.s.pp, c.s.p, alpha);
        let wq = slerp(c.s.pq, c.s.q, alpha);
        seen.crew.push(SeenFighter {
            i: c.i,
            arm,
            mode: intern(&f.mode),
            t: f.t,
            load: f.load,
            up: f.up,
            rise: f.rise,
            alert: f.threat,
            facing: f.facing,
            over: f.over,
            pos: lerp(f.ppos, f.pos, alpha),
            gy: f.gy,
            air: f.air,
            beam: if f.mode == "beam" {
                f.beam.as_ref().map(|b| (v3(b.b), b.r as f32))
            } else {
                None
            },
            wp,
            wq,
            blade: blade_of(arm, wp, wq),
            striking: f.striking,
            shield: SeenShield {
                p: lerp(f.sh.pp, f.sh.p, alpha),
                q: slerp(f.sh.pq, f.sh.q, alpha),
                up: f.sh.up,
            },
            frame: frame_named(&f.parts),
        });
    }

    let g = &m.monster;
    let body = g.body.and_then(|b| m.part(b));
    let (at, to) = match body {
        Some(b) if !g.alive => (lerp(b.pp, b.p, alpha), b.p),
        _ => (lerp(g.ppos, g.pos, alpha), g.pos),
    };
    seen.giant = SeenGiant { alive: g.alive, at };
    seen.see_giant = match (&m.map, m.crew.get(m.me)) {
        (Some(map), Some(c)) => map.clear(c.f.pos, to, 0.0, None),
        _ => true,
    };

    seen.mobs.clear();
    for z in m.listed() {
        seen.mobs.push(SeenMob {
            alive: z.alive,
            eye: z.eye as f32,
            frame: frame_named(&z.parts),
            laser: None,
        });
    }

    seen.bolts.clear();
    for b in &m.bolts {
        seen.bolts.push(SeenBolt {
            by: b.by,
            p: lerp(b.pp, b.p, alpha),
            v: v3(b.v),
            t: b.t as f32,
        });
    }
    seen.rack = m.rack.iter().map(|&(n, air)| (n as f32, air)).collect();
    seen.bank = m.bank.iter().map(|&b| b as f32).collect();
    seen.laser_heat = m.laser_heat.iter().map(|&b| b as f32).collect();
    seen.laser_hot = m.laser_hot.clone();
    seen.whips = m.whips.iter().map(|(c, pts)| (*c, pts.iter().map(|&p| v3(p)).collect())).collect();
    seen.charges.clear();
    for mn in &m.charges {
        seen.charges.push(SeenCharge {
            by: mn.by,
            p: lerp(mn.pp, mn.p, alpha),
            n: mn.n.map(v3),
            t: mn.t as f32,
            stuck: mn.ground,
            fuse: mn.fuse as f32,
        });
    }

    seen.events.clear();
    seen.events.extend(events.iter().cloned());
}

/// Event values in Bevy's types.
pub trait EventExt {
    fn p(&self, k: &str) -> Vec3;
    fn n(&self, k: &str) -> f32;
    fn pts(&self, k: &str) -> Vec<Vec3>;
}
impl EventExt for Event {
    fn p(&self, k: &str) -> Vec3 {
        self.v3(k).map(v3).unwrap_or(Vec3::ZERO)
    }
    fn n(&self, k: &str) -> f32 {
        self.num(k).unwrap_or(0.0) as f32
    }
    fn pts(&self, k: &str) -> Vec<Vec3> {
        match self.get(k) {
            Some(sim::Val::Pts(v)) => v.iter().map(|&p| v3(p)).collect(),
            _ => Vec::new(),
        }
    }
}
