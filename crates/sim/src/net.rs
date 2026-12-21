//! A shared game (src/net.js): the host runs the one real simulation and sends its state; each player keeps a mirror
//! of it to draw.
//!
//! A state message is binary: [u32 length][JSON head][part transforms][part shapes]
//!   head:       time, which fighter is yours, the fighters, the giant, the robots, bolts, charges, new parts, and what
//!               happened
//!   transforms: the parts that moved since this player last heard: id, attached/on/wide flags, position, rotation;
//!               then the parts gone
//!   shapes:     only the parts this player has not seen in their current shape: the cubes, cubes pushed aside, and
//!               hot cubes
//! The host keeps a Seen for each player: what that player already has. All numbers are little-endian, as the JS
//! DataView wrote them, so the bytes are the JS wire format.
//!
//! Ported in full: Seen, encode_state, read_intent (with the input message as it travels: ToHost, Intent), Mirror.
//! Also here, from tools/host-run.mjs: `command` (what the host does with a player's command) and `by_id`.
//!
//! Differences from the JS, all from the Rust shapes of things:
//! - The JS Mirror held three.js objects and Parts; this one is plain data (`MPart`, `MCrew`, ...) that a view reads.
//!   Parts are named by their JS id (`Part::id`, the number on the wire), never by the host's `PartId`.
//! - Events come back as `sim::Event`, whose kind and names are `&'static str`: names read off the wire are interned
//!   once each (a small, bounded set).
//! - Part ids are per game in Rust (they ran on across games in JS), so after the host resets its sim the ids start
//!   again from 1. `Seen::forget` makes the next message resend everything, so no player keeps a stale piece.
//!
//! Where the Rust wire format now differs from the JS one (the Rust is the reference; the JS page is left as it was):
//! - A position travels as three i16 at 1/400 m only within 81.9 m of the middle. Past that (the great hall is 240 m
//!   across, the giant's pen 420 m out) the part's flags carry WIDE and its position goes as three i32 at the same
//!   step, 6 bytes more for that part alone. Within the old range the bytes are the JS ones.
//! - Each fighter in the head also carries `gy`, the ground under it (the camera and the deep room need it).
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::arms;
use crate::core::{Owner, PartId};
use crate::drive::{Driver, Held};
use crate::map::{Machine, ShipMap, map_named};
use crate::math::{Q4, V3, Z};
use crate::sim::{Event, Sim, Val};
use crate::systems::{Snapshot, Systems};
use crate::voxels::{Bounds, Grid, js_round};

/// seconds a cube stays visibly hot
const GLOW: f64 = 4.0;
/// positions travel in steps of 1/400 m (2.5 mm): as i16 up to 81.9 m from the middle, as i32 past that (WIDE)
pub const POS: f64 = 400.0;
/// a part's flags: attached, on, and its position travels as i32 (it is more than 81.9 m from the middle)
pub const ATTACHED: u8 = 1;
pub const ON: u8 = 2;
pub const WIDE: u8 = 4;
/// the farthest a position travels: 5000 km, far past any room (and well inside an i32 at 1/400 m)
const FAR: f64 = 5.0e6;

fn qi(v: f64) -> i32 {
    js_round(v.clamp(-1.0, 1.0) * 32767.0) as i32
}
fn pi(v: f64) -> i32 {
    let v = if v.is_finite() { v } else { 0.0 };
    js_round(v.clamp(-FAR, FAR) * POS) as i32
}
/// Whether a quantised position needs the wide form.
fn wide(x: i32) -> bool {
    !(-32767..=32767).contains(&x)
}

// ================================================================ the JSON head, written as the JS wrote it
/// A JSON value as the head is built: numbers go out rounded to 4 decimals and written as JS writes them (the JS
/// JSON.stringify replacer `round`), keys in the JS order.
enum Js {
    Null,
    B(bool),
    N(f64),
    S(String),
    A(Vec<Js>),
    O(Vec<(&'static str, Js)>),
    /// already written (the systems' snapshot)
    Raw(String),
}

fn n(v: impl Into<f64>) -> Js {
    Js::N(v.into())
}
fn s(v: &str) -> Js {
    Js::S(v.to_string())
}
fn vec3(v: V3) -> Js {
    Js::A(vec![n(v.x), n(v.y), n(v.z)])
}
fn quat(q: Q4) -> Js {
    Js::A(vec![n(q.x), n(q.y), n(q.z), n(q.w)])
}
/// A number as the JS head carries it: to 4 decimals, -0 as 0, and NaN or infinity as null.
fn num(v: f64, out: &mut String) {
    if !v.is_finite() {
        out.push_str("null");
        return;
    }
    let r = js_round(v * 1e4) / 1e4;
    if r == 0.0 {
        out.push('0');
    } else {
        out.push_str(&format!("{r}"));
    }
}
fn write(j: &Js, out: &mut String) {
    match j {
        Js::Null => out.push_str("null"),
        Js::B(b) => out.push_str(if *b { "true" } else { "false" }),
        Js::N(v) => num(*v, out),
        Js::S(t) => out.push_str(&serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into())),
        Js::A(a) => {
            out.push('[');
            for (k, v) in a.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                write(v, out);
            }
            out.push(']');
        }
        Js::O(o) => {
            out.push('{');
            for (k, (key, v)) in o.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                out.push('"');
                out.push_str(key);
                out.push_str("\":");
                write(v, out);
            }
            out.push('}');
        }
        Js::Raw(r) => out.push_str(r),
    }
}
/// An event as JSON: its type, whose it was, and its values (vectors as {x, y, z}, as three.js writes them).
fn event_js(e: &Event) -> Js {
    let v3 = |v: V3| Js::O(vec![("x", n(v.x)), ("y", n(v.y)), ("z", n(v.z))]);
    let mut o = vec![("type", s(e.kind)), ("who", n(e.who as f64))];
    for (k, v) in &e.data {
        o.push((
            *k,
            match v {
                Val::N(x) => n(*x),
                Val::B(b) => Js::B(*b),
                Val::S(t) => s(t),
                Val::V(p) => v3(*p),
                Val::Pts(ps) => Js::A(ps.iter().map(|&p| v3(p)).collect()),
            },
        ));
    }
    Js::O(o)
}
fn owner_name(o: Owner) -> &'static str {
    match o {
        Owner::F => "F",
        Owner::M => "M",
        Owner::Z => "Z",
        Owner::D => "D",
    }
}
fn owner_of(name: &str) -> Owner {
    match name {
        "F" => Owner::F,
        "M" => Owner::M,
        "Z" => Owner::Z,
        _ => Owner::D,
    }
}

// ================================================================ host side
/// What one player already has, so each message carries only what changed for them.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// part id -> shape version
    pub shape: BTreeMap<u32, u32>,
    /// part id -> [flags, x, y, z, qx, qy, qz, qw] as sent (positions in steps of 1/POS m)
    pub pose: BTreeMap<u32, [i32; 8]>,
    /// robot id -> its parts as sent
    pub mobs: BTreeMap<u32, Vec<(String, u32)>>,
}

impl Seen {
    pub fn new() -> Seen {
        Seen::default()
    }
    /// After the host's sim is reset: ids start again from 1 in Rust (they ran on in JS), so every part this player
    /// has must be sent again, and every part it had that is not there any more must go. The poses and shapes it
    /// holds can no longer match anything; the ids stay listed so the next message names the ones now gone.
    pub fn forget(&mut self) {
        for v in self.shape.values_mut() {
            *v = u32::MAX;
        }
        for v in self.pose.values_mut() {
            *v = [-1; 8];
        }
        self.mobs.clear();
    }
}

/// Little-endian writing, as the JS DataView did.
struct Out(Vec<u8>);
impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
}

/// One part's cubes as they travel: runs of the same material, the cubes pushed aside, and the hot cubes.
struct Shape {
    id: PartId,
    runs: Vec<(u8, u16)>,
    parted: Vec<u32>,
    hot: Vec<u32>,
}

/// The state message for player `me`: only what `seen` says they lack. `events`: what happened since the last message
/// to this player. The sim is bound to each fighter in turn (to ask whether it is striking) and bound back after.
pub fn encode_state(sim: &mut Sim, me: usize, seen: &mut Seen, events: &[Event]) -> Vec<u8> {
    let ids = sim.parts.ids();
    let fresh: Vec<PartId> = ids
        .iter()
        .copied()
        .filter(|&id| seen.shape.get(&sim.parts[id].id) != Some(&sim.parts[id].version))
        .collect();
    let was = sim.who;
    let mut crew = Vec::with_capacity(sim.crew.len());
    for c in 0..sim.crew.len() {
        sim.bind(c);
        let striking = sim.striking();
        let k = &sim.crew[c];
        let (f, w, sh) = (&k.f, &k.s, &k.f.sh);
        crew.push(Js::O(vec![
            ("i", n(k.i as f64)),
            ("pos", vec3(f.pos)),
            ("air", n(f.air)),
            ("gy", n(f.gy)),
            ("facing", n(f.facing)),
            ("arm", s(f.arm)),
            ("mode", s(f.mode)),
            ("t", n(f.t)),
            ("load", n(f.load)),
            ("over", Js::B(f.over)),
            ("up", Js::B(f.up)),
            ("rise", n(f.rise)),
            ("threat", Js::B(f.threat.is_some())),
            ("queued", Js::B(f.queued.is_some())),
            ("held", n(f.held)),
            ("stroke", f.stroke.map_or(Js::Null, s)),
            ("striking", Js::B(striking)),
            (
                "beam",
                f.beam
                    .as_ref()
                    .map_or(Js::Null, |b| Js::O(vec![("b", vec3(b.b)), ("r", n(b.r))])),
            ),
            (
                "sh",
                Js::O(vec![("p", vec3(sh.p)), ("q", quat(sh.q)), ("up", Js::B(sh.up))]),
            ),
            ("S", Js::O(vec![("p", vec3(w.p)), ("q", quat(w.q))])),
        ]));
    }
    sim.bind(if was < sim.crew.len() { was } else { 0 });
    let m = &sim.monster;
    let body = sim.parts.every().get(m.body.0 as usize).map_or(0, |p| p.id);
    // a robot's list of parts only when it changed since this player last heard
    let mut mobs = Vec::with_capacity(sim.mobs.live.len());
    for &zid in &sim.mobs.live {
        let z = sim.mobs.get(zid);
        let list: Vec<(String, u32)> = z.parts.iter().map(|(k, p)| (k.to_string(), sim.parts[p].id)).collect();
        let mut o = vec![
            ("id", n(z.id)),
            ("alive", Js::B(z.alive)),
            ("eye", n(z.eye)),
            ("pos", vec3(z.pos)),
        ];
        if seen.mobs.get(&z.id) != Some(&list) {
            o.push((
                "parts",
                Js::A(list.iter().map(|(k, id)| Js::A(vec![s(k), n(*id)])).collect()),
            ));
            seen.mobs.insert(z.id, list);
        }
        mobs.push(Js::O(o));
    }
    if seen.mobs.len() > sim.mobs.live.len() * 2 {
        let live: HashSet<u32> = sim.mobs.live.iter().map(|&z| sim.mobs.get(z).id).collect();
        seen.mobs.retain(|id, _| live.contains(id));
    }
    let bolts = sim
        .arms
        .bolts
        .iter()
        .map(|b| {
            Js::A(vec![
                n(b.id),
                n(b.by as f64),
                n(b.p.x),
                n(b.p.y),
                n(b.p.z),
                n(b.v.x),
                n(b.v.y),
                n(b.v.z),
                n(b.t),
            ])
        })
        .collect();
    // each fighter's rack (charges ready, the one being printed as a fraction) and whether there is air where they
    // stand, for the page's panel
    // each whip that is out: its crew member, then every other point of its line from the hand to the tip
    let whips = (0..sim.crew.len())
        .filter_map(|c| {
            let w = sim.whips.shown(c)?;
            let mut a = vec![n(c as f64)];
            for (i, p) in w.p.iter().enumerate() {
                if i % 2 == 0 || i == w.p.len() - 1 {
                    a.extend([n(p.x), n(p.y), n(p.z)]);
                }
            }
            Some(Js::A(a))
        })
        .collect();
    // each fighter's pinch bank, 0 (spent) to 1 (charged)
    let bank = (0..sim.crew.len()).map(|c| n(sim.pinch.bank(c))).collect();
    // each fighter's laser heat, 0 to 1, and whether it is shut off venting
    let heat = (0..sim.crew.len()).map(|c| n(sim.ablate.heat(c))).collect();
    let hot = (0..sim.crew.len()).map(|c| n(if sim.ablate.hot(c) { 1.0 } else { 0.0 })).collect();
    let rack = (0..sim.crew.len())
        .map(|c| Js::A(vec![n(sim.charges.held(c)), Js::B(sim.air_at(sim.crew[c].f.pos))]))
        .collect();
    let charges = sim
        .charges
        .list
        .iter()
        .map(|m| {
            let mut a = vec![
                n(m.id),
                n(m.by as f64),
                n(m.p.x),
                n(m.p.y),
                n(m.p.z),
                n(m.t),
                n(m.fuse),
                n(if m.stuck() { 1.0 } else { 0.0 }),
            ];
            if let Some(v) = m.n {
                a.extend([n(v.x), n(v.y), n(v.z)]);
            }
            Js::A(a)
        })
        .collect();
    let meta = fresh
        .iter()
        .map(|&id| {
            let p = &sim.parts[id];
            Js::A(vec![
                n(p.id),
                s(owner_name(p.owner)),
                s(&p.role),
                n(p.fi.map_or(-1.0, |i| i as f64)),
                n(p.z.map_or(0, |z| sim.mobs.get(z).id)),
                n(if p.limb.is_some() { 1.0 } else { 0.0 }),
            ])
        })
        .collect();
    let head = Js::O(vec![
        ("t", n(sim.time)),
        ("me", n(me as f64)),
        (
            "cfg",
            Js::O(vec![
                ("heat", n(sim.cfg.heat)),
                ("stroke", s(&sim.cfg.stroke)),
                ("map", s(if sim.cfg.map.is_empty() { "arena" } else { &sim.cfg.map })),
            ]),
        ),
        // the ship's walls are never sent: the page builds them from the same file. Only which locked doors are shut
        // travels.
        (
            "shut",
            Js::A(sim.map.as_ref().map_or(Vec::new(), |mp| {
                mp.doors.iter().filter(|d| d.locked).map(|d| s(&d.id)).collect()
            })),
        ),
        // the ship's systems as one small snapshot (about 150 bytes); the page only loads it, it never steps them
        (
            "sys",
            sim.systems
                .as_ref()
                .map_or(Js::Null, |sy| Js::Raw(sy.snapshot().to_json())),
        ),
        ("crew", Js::A(crew)),
        (
            "M",
            Js::O(vec![
                ("alive", Js::B(m.alive)),
                ("pos", vec3(m.pos)),
                ("body", n(body)),
                ("hp", n(m.hp)),
                ("full", n(m.full)),
            ]),
        ),
        ("mobs", Js::A(mobs)),
        ("bolts", Js::A(bolts)),
        ("charges", Js::A(charges)),
        ("rack", Js::A(rack)),
        ("bank", Js::A(bank)),
        ("lheat", Js::A(heat)),
        ("lhot", Js::A(hot)),
        ("whips", Js::A(whips)),
        ("meta", Js::A(meta)),
        ("ev", Js::A(events.iter().map(event_js).collect())),
    ]);
    let mut json = String::with_capacity(2048);
    write(&head, &mut json);
    // parts that moved (or are new) since this player last heard, and parts that are gone
    let mut moved: Vec<(u32, [i32; 8])> = Vec::new();
    let mut live = HashSet::with_capacity(ids.len());
    for &id in &ids {
        let p = &sim.parts[id];
        live.insert(p.id);
        let (x, y, z) = (pi(p.p.x), pi(p.p.y), pi(p.p.z));
        let flags = (if p.attached { ATTACHED } else { 0 })
            | (if p.on { ON } else { 0 })
            | (if wide(x) || wide(y) || wide(z) { WIDE } else { 0 });
        let now = [flags as i32, x, y, z, qi(p.q.x), qi(p.q.y), qi(p.q.z), qi(p.q.w)];
        if seen.pose.get(&p.id) == Some(&now) {
            continue;
        }
        seen.pose.insert(p.id, now);
        moved.push((p.id, now));
    }
    let gone: Vec<u32> = seen.pose.keys().copied().filter(|id| !live.contains(id)).collect();
    for id in &gone {
        seen.pose.remove(id);
        seen.shape.remove(id);
    }
    // size everything first
    let wides = moved.iter().filter(|(_, v)| v[0] as u8 & WIDE != 0).count();
    let mut size = 4 + json.len() + 2 + moved.len() * 19 + wides * 6 + 2 + gone.len() * 4 + 2;
    let since = sim.time - GLOW;
    let shapes: Vec<Shape> = fresh
        .iter()
        .map(|&id| {
            let g = &sim.parts[id].grid;
            let (mut runs, mut parted, mut hot) = (Vec::new(), Vec::new(), Vec::new());
            let mut cur = g.mat.first().copied().unwrap_or(0);
            let mut len: u16 = 0;
            for (i, &m) in g.mat.iter().enumerate() {
                if m == cur && len < 65535 {
                    len += 1;
                } else {
                    runs.push((cur, len));
                    cur = m;
                    len = 1;
                }
                if m != 0 && g.parted[i] != 0 {
                    parted.push(i as u32);
                }
                if m != 0 && (g.heat[i] as f64) > since {
                    hot.push(i as u32);
                }
            }
            runs.push((cur, len));
            size += 4 + 2 + 6 + 12 + 4 + runs.len() * 3 + 4 + parted.len() * 4 + 4 + hot.len() * 8;
            Shape { id, runs, parted, hot }
        })
        .collect();
    let mut o = Out(Vec::with_capacity(size));
    o.u32(json.len() as u32);
    o.0.extend_from_slice(json.as_bytes());
    o.u16(moved.len() as u16);
    for (id, v) in &moved {
        o.u32(*id);
        o.u8(v[0] as u8);
        for &x in &v[1..4] {
            if v[0] as u8 & WIDE != 0 {
                o.i32(x);
            } else {
                o.i16(x as i16);
            }
        }
        for &x in &v[4..] {
            o.i16(x as i16);
        }
    }
    o.u16(gone.len() as u16);
    for &id in &gone {
        o.u32(id);
    }
    o.u16(shapes.len() as u16);
    for sh in &shapes {
        let p = &sim.parts[sh.id];
        let g = &p.grid;
        o.u32(p.id);
        o.u16((p.version & 0xffff) as u16);
        o.u16(g.nx as u16);
        o.u16(g.ny as u16);
        o.u16(g.nz as u16);
        o.f32(g.ox as f32);
        o.f32(g.oy as f32);
        o.f32(g.oz as f32);
        o.u32(sh.runs.len() as u32);
        for &(m, len) in &sh.runs {
            o.u8(m);
            o.u16(len);
        }
        o.u32(sh.parted.len() as u32);
        for &i in &sh.parted {
            o.u32(i);
        }
        o.u32(sh.hot.len() as u32);
        for &i in &sh.hot {
            o.u32(i);
            o.f32(g.heat[i as usize]);
        }
        seen.shape.insert(p.id, p.version);
    }
    debug_assert_eq!(o.0.len(), size);
    o.0
}

/// Where the parts in the fight are by their JS id (the number a player sends back): the host's `byId`.
pub fn by_id(sim: &Sim) -> HashMap<u32, PartId> {
    sim.parts.iter().map(|(id, p)| (p.id, id)).collect()
}

/// A player's input, as sent: vectors as arrays, parts as ids (0 for none). The page sends it every frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intent {
    pub wish: Option<[f64; 3]>,
    pub aim: Option<[f64; 3]>,
    pub at: Option<[f64; 3]>,
    pub on: u32,
    pub mark: u32,
    pub hover: u32,
    pub rmb: bool,
    pub lmb: bool,
    pub held: bool,
    /// Q held (the whip keeps hold)
    pub q: bool,
}

/// What a player sends the host, as JSON text tagged by `t` (the JS messages): what is held down this moment, a key or
/// button pressed once (attack | q | bash | dodge ...), or a command (equip, stroke, respawn, gravity, foe, reset).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToHost {
    #[serde(rename = "in")]
    In(Intent),
    #[serde(rename = "press")]
    Press {
        k: String,
        #[serde(default)]
        rmb: bool,
    },
    #[serde(rename = "cmd")]
    Cmd {
        k: String,
        #[serde(default)]
        v: Value,
    },
}

impl ToHost {
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
    /// None for anything that is not a message (the host ignores it, as the JS did).
    pub fn from_bytes(b: &[u8]) -> Option<ToHost> {
        serde_json::from_slice(b).ok()
    }
}

/// The host turns a player's input back into what `Driver::steer` takes.
pub fn read_intent(o: &Intent, by_id: &HashMap<u32, PartId>) -> Held {
    let v = |a: Option<[f64; 3]>| a.map(V3::from_array);
    let part = |id: u32| if id != 0 { by_id.get(&id).copied() } else { None };
    Held {
        wish: v(o.wish).unwrap_or(V3::ZERO),
        aim: v(o.aim).unwrap_or(V3::ZERO),
        at: v(o.at),
        on: part(o.on),
        mark: part(o.mark),
        hover: part(o.hover).is_some(),
        rmb: o.rmb,
        lmb: o.lmb,
        held: o.held,
        q: o.q,
    }
}

/// What the host does with player `i`'s command (tools/host-run.mjs `command`). The drivers are reset with the sim.
/// Returns true when the sim was reset, so the caller can `Seen::forget` for every player.
pub fn command(sim: &mut Sim, drivers: &mut [Driver], i: usize, k: &str, v: &Value) -> bool {
    if i >= sim.crew.len() {
        return false;
    }
    let text = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    // do something as one player's fighter, then hand the names back
    let back = sim.me;
    match k {
        "equip" if ["sword", "mallet", "gun", "mines", "whip"].contains(&text.as_str()) => {
            sim.bind(i);
            sim.equip(&text);
            sim.bind(back);
        }
        "stroke" => {
            if let Some(st) = ["auto", "across", "down"].into_iter().find(|s| *s == text) {
                sim.crew[i].f.stroke = Some(st);
            }
        }
        "respawn" => sim.respawn_monster(),
        "vent" => {
            sim.bind(i);
            let p = sim.f().pos;
            sim.vent(p);
            sim.bind(back);
        }
        "gravity" => {
            let g = v.as_f64().or_else(|| text.trim().parse::<f64>().ok());
            if let Some(g) = g.filter(|g| g.is_finite()) {
                sim.set_gravity(g.clamp(0.0, 1.5));
            }
        }
        "foe" => sim.cfg.foe = text,
        "reset" => {
            // everyone keeps their weapon and their way of swinging
            let kept: Vec<(&'static str, Option<&'static str>)> =
                sim.crew.iter().map(|c| (c.f.arm, c.f.stroke)).collect();
            sim.reset();
            for (j, (arm, stroke)) in kept.into_iter().enumerate() {
                if j >= sim.crew.len() {
                    break;
                }
                sim.bind(j);
                if sim.f().arm != arm {
                    sim.equip(arm);
                }
                sim.f_mut().stroke = stroke;
            }
            sim.bind(sim.me);
            for d in drivers.iter_mut() {
                *d = Driver::new();
            }
            return true;
        }
        _ => {}
    }
    false
}

// ================================================================ player side
/// One part as the player has it: its cubes, where it is now (p, q) and was at the message before (pp, pq), and
/// whose it is.
#[derive(Clone, Debug)]
pub struct MPart {
    /// the host's part id (JS `p.id`)
    pub id: u32,
    pub grid: Grid,
    /// shape version as sent (the low 16 bits of the host's)
    pub version: u32,
    pub owner: Owner,
    pub role: String,
    /// the crew member a fighter part belongs to
    pub fi: Option<usize>,
    /// the robot (its id) a robot part belongs to
    pub z: Option<u32>,
    /// a giant's limb segment (or debris that came off one): JS `p.limb`, only its presence travels
    pub limb: bool,
    pub p: V3,
    pub q: Q4,
    pub pp: V3,
    pub pq: Q4,
    pub attached: bool,
    pub on: bool,
    pub b: Bounds,
    pub rad: f64,
    /// heard of but not yet placed: not in `Mirror::parts` until its first transform arrives
    pub fresh: bool,
}

impl MPart {
    fn new(id: u32, grid: Grid, owner: Owner, role: &str) -> MPart {
        let mut p = MPart {
            id,
            b: grid.bounds(),
            grid,
            version: 0,
            owner,
            role: role.to_string(),
            fi: None,
            z: None,
            limb: false,
            p: V3::ZERO,
            q: Q4::IDENTITY,
            pp: V3::ZERO,
            pq: Q4::IDENTITY,
            attached: false,
            on: true,
            rad: 0.0,
            fresh: true,
        };
        p.rad = rad_of(&p.b);
        p
    }
    /// A local point in the world.
    pub fn world(&self, v: V3) -> V3 {
        v.apply_quaternion(self.q) + self.p
    }
}
fn rad_of(b: &Bounds) -> f64 {
    let h = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    h(b.half) + h(b.mid)
}

/// The shield as last heard (p, q) and the time before (pp, pq).
#[derive(Clone, Debug, Default)]
pub struct MShield {
    pub p: V3,
    pub q: Q4,
    pub pp: V3,
    pub pq: Q4,
    pub up: bool,
}
/// The weapon in hand (JS `S`).
#[derive(Clone, Debug, Default)]
pub struct MSword {
    pub p: V3,
    pub q: Q4,
    pub pp: V3,
    pub pq: Q4,
}
/// The loaded beam's end and width.
#[derive(Clone, Debug)]
pub struct MBeam {
    pub b: V3,
    pub r: f64,
}
/// One fighter as the host describes it (JS `F` on the page).
#[derive(Clone, Debug, Default)]
pub struct MFighter {
    pub i: usize,
    pub pos: V3,
    /// where it was at the message before
    pub ppos: V3,
    pub air: f64,
    /// the ground under it
    pub gy: f64,
    pub facing: f64,
    pub arm: String,
    pub mode: String,
    pub t: f64,
    pub load: f64,
    pub over: bool,
    pub up: bool,
    pub rise: f64,
    pub threat: bool,
    pub queued: bool,
    pub held: f64,
    pub stroke: Option<String>,
    pub striking: bool,
    pub beam: Option<MBeam>,
    pub sh: MShield,
    /// its parts by role (part ids), rebuilt from the parts each message
    pub parts: Vec<(String, u32)>,
}
impl MFighter {
    pub fn part(&self, role: &str) -> Option<u32> {
        self.parts.iter().find(|(r, _)| r == role).map(|&(_, id)| id)
    }
}
/// One member of the crew (JS `{ i, F, S }`).
#[derive(Clone, Debug, Default)]
pub struct MCrew {
    pub i: usize,
    pub f: MFighter,
    pub s: MSword,
}
/// The giant (JS `M`): whether it stands, where, its body part's id, and its health.
#[derive(Clone, Debug)]
pub struct MGiant {
    pub alive: bool,
    pub pos: V3,
    /// where it stood at the message before
    pub ppos: V3,
    pub body: Option<u32>,
    pub hp: f64,
    pub full: f64,
}
/// One robot: listed ones are in `Mirror::mobs`, the rest are corpses or gone.
#[derive(Clone, Debug, Default)]
pub struct MMob {
    pub id: u32,
    pub alive: bool,
    pub eye: f64,
    pub pos: V3,
    /// its parts by name as last sent
    pub list: Vec<(String, u32)>,
    /// the ones of those the player has
    pub parts: Vec<(String, u32)>,
}
#[derive(Clone, Debug)]
pub struct MBolt {
    pub id: u32,
    pub by: usize,
    pub p: V3,
    pub v: V3,
    pub t: f64,
    /// where it was at the message before (or, new, where it would have been)
    pub pp: V3,
}
#[derive(Clone, Debug)]
pub struct MCharge {
    pub id: u32,
    pub by: usize,
    pub p: V3,
    pub pp: V3,
    pub t: f64,
    pub fuse: f64,
    /// stuck to something (a part or the ground)
    pub ground: bool,
    /// the face it stuck to
    pub n: Option<V3>,
}
/// The host's settings the page shows.
#[derive(Clone, Debug)]
pub struct MCfg {
    pub heat: f64,
    pub stroke: String,
    pub map: String,
}

/// Looks enough like the simulation for the view, the sound and the page to draw it and read it.
#[derive(Clone, Debug)]
pub struct Mirror {
    /// the parts in view, in the order they arrived (JS `parts`, a Set)
    pub parts: Vec<u32>,
    /// every part heard of, by id (also those not yet placed)
    pub by_id: BTreeMap<u32, MPart>,
    /// every robot heard of, by id
    pub mob_map: BTreeMap<u32, MMob>,
    /// the robots the host lists, by id (JS `mobs`)
    pub mobs: Vec<u32>,
    pub crew: Vec<MCrew>,
    pub bolts: Vec<MBolt>,
    pub charges: Vec<MCharge>,
    /// each fighter's rack: charges ready (fractional while one is printed), and air where they stand
    pub rack: Vec<(f64, bool)>,
    /// each fighter's pinch bank, 0 (spent) to 1 (charged)
    pub bank: Vec<f64>,
    /// each fighter's laser heat, 0 to 1, and whether it is shut off
    pub laser_heat: Vec<f64>,
    pub laser_hot: Vec<bool>,
    /// each whip that is out: whose, and points along its line from the hand to the tip
    pub whips: Vec<(usize, Vec<V3>)>,
    /// what happened, for the view and the sound to drain
    pub events: Vec<Event>,
    pub time: f64,
    pub t0: f64,
    pub t1: f64,
    /// how far between the last two messages things are drawn (0 at the older, 1 at the newer): see at
    pub a: f64,
    pub cfg: MCfg,
    /// the ship's rooms, built here from data/rooms.json when the host says which map it plays
    pub map: Option<ShipMap>,
    pub map_name: String,
    /// the map's machines, in data order
    pub machines: Vec<Machine>,
    pub systems: Option<Systems>,
    /// the giant (JS `M`)
    pub monster: MGiant,
    /// the crew member this player plays
    pub me: usize,
    /// the bound crew member (JS `this.F` / `this.S`): see bind
    pub who: usize,
    /// the bound fighter's weapon
    pub arm: String,
    pub ready: bool,
}

impl Default for Mirror {
    fn default() -> Self {
        Mirror::new()
    }
}

/// Little-endian reading, bounds-checked: a short message is an error, never a panic.
struct In<'a> {
    b: &'a [u8],
    o: usize,
}
impl<'a> In<'a> {
    fn take(&mut self, k: usize) -> Result<&'a [u8], String> {
        let end = self
            .o
            .checked_add(k)
            .filter(|&e| e <= self.b.len())
            .ok_or("message too short")?;
        let s = &self.b[self.o..end];
        self.o = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn i16(&mut self) -> Result<i16, String> {
        let s = self.take(2)?;
        Ok(i16::from_le_bytes([s[0], s[1]]))
    }
    fn i32(&mut self) -> Result<i32, String> {
        let s = self.take(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Result<f32, String> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

fn jf(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn jb(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64().is_some_and(|x| x != 0.0),
        _ => false,
    }
}
fn jv(v: &Value) -> V3 {
    V3::new(jf(&v[0]), jf(&v[1]), jf(&v[2]))
}
fn jq(v: &Value) -> Q4 {
    Q4::new(jf(&v[0]), jf(&v[1]), jf(&v[2]), jf(&v[3]))
}
fn js(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
fn jlist(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a.as_slice())
}

/// A name read off the wire as the `&'static str` an Event carries. Each distinct name is kept once; past a few
/// thousand (a broken or hostile host) they all read as "?".
pub fn intern(t: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut set = NAMES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(&k) = set.get(t) {
        return k;
    }
    if set.len() > 4096 {
        return "?";
    }
    let k: &'static str = Box::leak(t.to_string().into_boxed_str());
    set.insert(k);
    k
}
/// Events travel as JSON: turn {x, y, z} back into vectors.
fn revive(e: &Value) -> Option<Event> {
    let o = e.as_object()?;
    let as_v3 = |v: &Value| -> Option<V3> {
        let m = v.as_object()?;
        if m.len() == 3 && m.contains_key("x") && m.contains_key("y") && m.contains_key("z") {
            Some(V3::new(jf(&m["x"]), jf(&m["y"]), jf(&m["z"])))
        } else {
            None
        }
    };
    let mut data = Vec::new();
    for (k, v) in o {
        if k == "type" || k == "who" {
            continue;
        }
        let val = match v {
            Value::Number(x) => Val::N(x.as_f64().unwrap_or(0.0)),
            Value::Bool(b) => Val::B(*b),
            Value::String(t) => Val::S(t.clone()),
            Value::Object(_) => match as_v3(v) {
                Some(p) => Val::V(p),
                None => continue,
            },
            Value::Array(a) => match a.iter().map(as_v3).collect::<Option<Vec<V3>>>() {
                Some(ps) => Val::Pts(ps),
                None => continue,
            },
            Value::Null => continue,
        };
        data.push((intern(k), val));
    }
    Some(Event {
        kind: intern(o.get("type").and_then(Value::as_str).unwrap_or("")),
        who: o.get("who").and_then(Value::as_u64).unwrap_or(0) as usize,
        data,
    })
}

impl Mirror {
    pub fn new() -> Mirror {
        Mirror {
            parts: Vec::new(),
            by_id: BTreeMap::new(),
            mob_map: BTreeMap::new(),
            mobs: Vec::new(),
            crew: Vec::new(),
            bolts: Vec::new(),
            charges: Vec::new(),
            rack: Vec::new(),
            bank: Vec::new(),
            laser_heat: Vec::new(),
            laser_hot: Vec::new(),
            whips: Vec::new(),
            events: Vec::new(),
            time: 0.0,
            t0: 0.0,
            t1: 0.0,
            a: 1.0,
            cfg: MCfg {
                heat: 1.0,
                stroke: "auto".into(),
                map: "arena".into(),
            },
            map: None,
            map_name: "arena".into(),
            machines: Vec::new(),
            systems: None,
            monster: MGiant {
                alive: true,
                pos: V3::ZERO,
                ppos: V3::ZERO,
                body: None,
                hp: 1.0,
                full: 1.0,
            },
            me: 0,
            who: 0,
            arm: "sword".into(),
            ready: false,
        }
    }
    /// Binds crew member c, as Sim::bind does.
    pub fn bind(&mut self, c: usize) -> usize {
        self.who = c;
        if let Some(k) = self.crew.get(c) {
            self.arm = k.f.arm.clone();
        }
        c
    }
    /// The bound fighter (JS `this.F`). Only once `ready`.
    pub fn f(&self) -> &MFighter {
        &self.crew[self.who].f
    }
    /// The bound fighter's weapon (JS `this.S`). Only once `ready`.
    pub fn s(&self) -> &MSword {
        &self.crew[self.who].s
    }
    /// The bound fighter's blade, from one end to the other, for a weapon at p turned by q.
    pub fn blade(&self, p: V3, q: Q4) -> [V3; 2] {
        let d = Z.apply_quaternion(q);
        let [a, b] = arms::arm(&self.f().arm).ends;
        [p.add_scaled(d, a), p.add_scaled(d, b)]
    }
    pub fn striking(&self) -> bool {
        self.f().striking
    }
    /// The middle of a part's cubes in the world.
    pub fn spot_on(&self, id: u32) -> Option<V3> {
        let p = self.by_id.get(&id)?;
        Some(p.world(V3::from_array(p.b.mid)))
    }
    /// A part in view, by id.
    pub fn part(&self, id: u32) -> Option<&MPart> {
        self.by_id.get(&id).filter(|p| !p.fresh)
    }
    /// The parts in view, in order.
    pub fn iter(&self) -> impl Iterator<Item = &MPart> + '_ {
        self.parts.iter().filter_map(|id| self.by_id.get(id))
    }
    /// The robots the host lists, in order.
    pub fn listed(&self) -> impl Iterator<Item = &MMob> + '_ {
        self.mobs.iter().filter_map(|id| self.mob_map.get(id))
    }
    pub fn mob(&mut self, id: u32) -> &mut MMob {
        self.mob_map.entry(id).or_insert_with(|| MMob { id, ..MMob::default() })
    }
    /// Where things are between the last two messages: a = 0 at the older one, 1 at the newer. The clock moves here;
    /// a view draws each thing between its `pp` and `p` by `a`.
    pub fn at(&mut self, a: f64) {
        let a = a.clamp(0.0, 1.0);
        self.a = a;
        self.time = self.t0 + (self.t1 - self.t0) * a;
    }

    /// Reads one state message from the host. A malformed message is an error and may leave part of it applied.
    pub fn apply(&mut self, buf: &[u8]) -> Result<(), String> {
        let mut d = In { b: buf, o: 0 };
        let n = d.u32()? as usize;
        let head: Value = serde_json::from_slice(d.take(n)?).map_err(|e| e.to_string())?;
        let meta: HashMap<u32, &Value> = jlist(&head["meta"]).iter().map(|m| (jf(&m[0]) as u32, m)).collect();
        // transforms: only parts that moved; then the parts that are gone
        let mut moves = Vec::new();
        for _ in 0..d.u16()? {
            let id = d.u32()?;
            let fl = d.u8()?;
            let mut c = [0.0; 3];
            for v in &mut c {
                *v = if fl & WIDE != 0 {
                    d.i32()? as f64
                } else {
                    d.i16()? as f64
                } / POS;
            }
            let p = V3::new(c[0], c[1], c[2]);
            let q = Q4::new(
                d.i16()? as f64 / 32767.0,
                d.i16()? as f64 / 32767.0,
                d.i16()? as f64 / 32767.0,
                d.i16()? as f64 / 32767.0,
            )
            .normalize();
            moves.push((id, fl, p, q));
        }
        let mut gone = HashSet::new();
        for _ in 0..d.u16()? {
            let id = d.u32()?;
            if self.by_id.remove(&id).is_some() {
                gone.insert(id);
            }
        }
        if !gone.is_empty() {
            self.parts.retain(|id| !gone.contains(id));
        }
        // shapes: new parts, and parts whose cubes changed
        for _ in 0..d.u16()? {
            let id = d.u32()?;
            let version = d.u16()? as u32;
            let (nx, ny, nz) = (d.u16()? as usize, d.u16()? as usize, d.u16()? as usize);
            let (ox, oy, oz) = (d.f32()? as f64, d.f32()? as f64, d.f32()? as f64);
            let mut g = Grid::new(nx, ny, nz, ox, oy, oz);
            let cells = g.mat.len();
            let mut i = 0;
            for _ in 0..d.u32()? {
                let m = d.u8()?;
                let len = d.u16()? as usize;
                let end = (i + len).min(cells);
                if m != 0 && i < end {
                    g.mat[i..end].fill(m);
                }
                i += len;
            }
            g.count = g.mat.iter().filter(|&&m| m != 0).count();
            for _ in 0..d.u32()? {
                let at = d.u32()? as usize;
                if at < cells {
                    g.parted[at] = 1;
                }
            }
            for _ in 0..d.u32()? {
                let at = d.u32()? as usize;
                let h = d.f32()?;
                if at < cells {
                    g.heat[at] = h;
                }
            }
            let m = meta.get(&id);
            if let Some(p) = self.by_id.get_mut(&id) {
                p.b = g.bounds();
                p.rad = rad_of(&p.b);
                p.grid = g;
            } else {
                let (owner, role) = m.map_or((Owner::D, "chunk".to_string()), |m| (owner_of(&js(&m[1])), js(&m[2])));
                self.by_id.insert(id, MPart::new(id, g, owner, &role));
            }
            let p = self.by_id.get_mut(&id).expect("just put there");
            if let Some(m) = m {
                p.owner = owner_of(&js(&m[1]));
                p.role = js(&m[2]);
                let fi = jf(&m[3]);
                p.fi = if fi >= 0.0 { Some(fi as usize) } else { None };
                let z = jf(&m[4]) as u32;
                p.z = if z != 0 { Some(z) } else { None };
                p.limb = jf(&m[5]) != 0.0;
            }
            p.version = version;
            let z = p.z;
            if let Some(z) = z {
                self.mob(z);
            }
        }
        // what did not move stays put; what moved slides from where it was
        for id in &self.parts {
            if let Some(p) = self.by_id.get_mut(id) {
                p.pp = p.p;
                p.pq = p.q;
            }
        }
        for (id, fl, pos, q) in moves {
            let Some(p) = self.by_id.get_mut(&id) else { continue };
            p.p = pos;
            p.q = q;
            if p.fresh {
                p.pp = pos;
                p.pq = q;
                p.fresh = false;
                self.parts.push(id);
            }
            p.attached = fl & ATTACHED != 0;
            p.on = fl & ON != 0;
        }
        // the fighters
        let hc = jlist(&head["crew"]);
        for h in hc {
            let i = jf(&h["i"]) as usize;
            while self.crew.len() <= i {
                let k = self.crew.len();
                let pos = jv(&h["pos"]);
                let sp = jv(&h["sh"]["p"]);
                let sq = jq(&h["sh"]["q"]);
                let wp = jv(&h["S"]["p"]);
                let wq = jq(&h["S"]["q"]);
                self.crew.push(MCrew {
                    i: k,
                    f: MFighter {
                        i: k,
                        pos,
                        ppos: pos,
                        sh: MShield {
                            p: sp,
                            q: sq,
                            pp: sp,
                            pq: sq,
                            up: false,
                        },
                        ..MFighter::default()
                    },
                    s: MSword {
                        p: wp,
                        q: wq,
                        pp: wp,
                        pq: wq,
                    },
                });
            }
            let c = &mut self.crew[i];
            let f = &mut c.f;
            f.i = i;
            f.ppos = f.pos;
            f.pos = jv(&h["pos"]);
            f.air = jf(&h["air"]);
            f.gy = jf(&h["gy"]);
            f.facing = jf(&h["facing"]);
            f.arm = js(&h["arm"]);
            f.mode = js(&h["mode"]);
            f.t = jf(&h["t"]);
            f.load = jf(&h["load"]);
            f.over = jb(&h["over"]);
            f.up = jb(&h["up"]);
            f.rise = jf(&h["rise"]);
            f.threat = jb(&h["threat"]);
            f.queued = jb(&h["queued"]);
            f.held = jf(&h["held"]);
            f.stroke = h["stroke"].as_str().map(str::to_string);
            f.striking = jb(&h["striking"]);
            f.beam = h["beam"].as_object().map(|b| MBeam {
                b: jv(&b["b"]),
                r: jf(&b["r"]),
            });
            f.sh.pp = f.sh.p;
            f.sh.pq = f.sh.q;
            f.sh.p = jv(&h["sh"]["p"]);
            f.sh.q = jq(&h["sh"]["q"]);
            f.sh.up = jb(&h["sh"]["up"]);
            let w = &mut c.s;
            w.pp = w.p;
            w.pq = w.q;
            w.p = jv(&h["S"]["p"]);
            w.q = jq(&h["S"]["q"]);
            f.parts.clear();
        }
        self.crew.truncate(hc.len());
        for id in &self.parts {
            let p = &self.by_id[id];
            if p.owner == Owner::F
                && let Some(c) = p.fi.and_then(|fi| self.crew.get_mut(fi))
            {
                let f = &mut c.f;
                match f.parts.iter_mut().find(|(r, _)| *r == p.role) {
                    Some(e) => e.1 = p.id,
                    None => f.parts.push((p.role.clone(), p.id)),
                }
            }
        }
        // the giant
        let hm = &head["M"];
        self.monster.alive = jb(&hm["alive"]);
        self.monster.hp = jf(&hm["hp"]);
        self.monster.full = jf(&hm["full"]);
        let body = jf(&hm["body"]) as u32;
        if self.by_id.contains_key(&body) {
            self.monster.body = Some(body);
        }
        self.monster.ppos = if self.ready { self.monster.pos } else { jv(&hm["pos"]) };
        self.monster.pos = jv(&hm["pos"]);
        // the robots: the living are listed; the rest are corpses or gone
        for z in self.mob_map.values_mut() {
            z.alive = false;
        }
        let mut listed = Vec::new();
        for h in jlist(&head["mobs"]) {
            let id = jf(&h["id"]) as u32;
            let by_id = &self.by_id;
            let z = self.mob_map.entry(id).or_insert_with(|| MMob { id, ..MMob::default() });
            z.alive = jb(&h["alive"]);
            z.eye = jf(&h["eye"]);
            z.pos = jv(&h["pos"]);
            if let Some(list) = h.get("parts").and_then(Value::as_array) {
                z.list = list.iter().map(|e| (js(&e[0]), jf(&e[1]) as u32)).collect();
            }
            z.parts = z
                .list
                .iter()
                .filter(|(_, id)| by_id.contains_key(id))
                .cloned()
                .collect();
            listed.push(id);
        }
        self.mobs = listed;
        // bolts and charges keep their place from the last message, so they can be drawn moving between the two
        let t = jf(&head["t"]);
        let gap = t - self.t1;
        let last_bolt: HashMap<u32, V3> = self.bolts.iter().map(|b| (b.id, b.p)).collect();
        let last_mine: HashMap<u32, V3> = self.charges.iter().map(|m| (m.id, m.p)).collect();
        self.bolts = jlist(&head["bolts"])
            .iter()
            .map(|a| {
                let id = jf(&a[0]) as u32;
                let p = V3::new(jf(&a[2]), jf(&a[3]), jf(&a[4]));
                let v = V3::new(jf(&a[5]), jf(&a[6]), jf(&a[7]));
                let bt = jf(&a[8]);
                let pp = match last_bolt.get(&id) {
                    Some(&old) if id != 0 => old,
                    _ => p.add_scaled(v, -gap.min(bt).max(0.0)),
                };
                MBolt {
                    id,
                    by: jf(&a[1]) as usize,
                    p,
                    v,
                    t: bt,
                    pp,
                }
            })
            .collect();
        self.whips = jlist(&head["whips"])
            .iter()
            .map(|a| {
                let v: Vec<f64> = a.as_array().map_or(Vec::new(), |a| a.iter().map(jf).collect());
                let pts = v.get(1..).unwrap_or(&[]).chunks_exact(3).map(|c| V3::new(c[0], c[1], c[2])).collect();
                (v.first().copied().unwrap_or(0.0) as usize, pts)
            })
            .collect();
        self.bank = jlist(&head["bank"]).iter().map(jf).collect();
        self.laser_heat = jlist(&head["lheat"]).iter().map(jf).collect();
        self.laser_hot = jlist(&head["lhot"]).iter().map(|v| jf(v) > 0.5).collect();
        self.rack = jlist(&head["rack"])
            .iter()
            .map(|a| (jf(&a[0]), a[1].as_bool().unwrap_or(true)))
            .collect();
        self.charges = jlist(&head["charges"])
            .iter()
            .map(|a| {
                let id = jf(&a[0]) as u32;
                let p = V3::new(jf(&a[2]), jf(&a[3]), jf(&a[4]));
                MCharge {
                    id,
                    by: jf(&a[1]) as usize,
                    p,
                    pp: last_mine.get(&id).copied().unwrap_or(p),
                    t: jf(&a[5]),
                    fuse: jf(&a[6]),
                    ground: jf(&a[7]) != 0.0,
                    n: if a.get(8).is_some() {
                        Some(V3::new(jf(&a[8]), jf(&a[9]), jf(&a[10])))
                    } else {
                        None
                    },
                }
            })
            .collect();
        let hc = &head["cfg"];
        self.cfg = MCfg {
            heat: jf(&hc["heat"]),
            stroke: js(&hc["stroke"]),
            map: js(&hc["map"]),
        };
        if self.cfg.map != self.map_name {
            self.map_name = self.cfg.map.clone();
            self.map = map_named(&self.map_name);
            self.machines = self.map.as_ref().map_or(Vec::new(), |m| m.machines.clone());
        }
        if let Some(map) = &mut self.map {
            let shut: HashSet<&str> = jlist(&head["shut"]).iter().filter_map(Value::as_str).collect();
            let locks: Vec<String> = map
                .doors
                .iter()
                .filter(|d| d.lock.is_some())
                .map(|d| d.id.clone())
                .collect();
            for id in locks {
                map.set_locked(&id, shut.contains(id.as_str()));
            }
        }
        if head["sys"].is_object() {
            let snap = Snapshot::from_json(&head["sys"]);
            let sy = self.systems.get_or_insert_with(Systems::new);
            sy.load(&snap);
            sy.events.clear(); // what happened arrives as the host's 'sys' events instead
        } else {
            self.systems = None;
        }
        self.me = jf(&head["me"]) as usize;
        self.t0 = if self.ready { self.t1 } else { t };
        self.t1 = t;
        self.time = self.t0;
        if self.me < self.crew.len() {
            self.bind(self.me);
        }
        self.events.extend(jlist(&head["ev"]).iter().filter_map(revive));
        self.ready = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cfg;

    #[test]
    fn numbers_go_out_as_js_writes_them() {
        let mut o = String::new();
        for v in [1.0, -0.0, 0.123456, 12.5, -3.00004, f64::NAN, 1e-7] {
            num(v, &mut o);
            o.push(' ');
        }
        assert_eq!(o, "1 0 0.1235 12.5 -3 null 0 ");
    }

    #[test]
    fn a_mirror_follows_the_fight() {
        let mut sim = Sim::new(Cfg {
            players: 2,
            mobs: 2,
            ..Cfg::default()
        });
        let (mut seen, mut m) = (Seen::new(), Mirror::new());
        for k in 0..240 {
            sim.step();
            if k % 4 == 3 {
                let ev: Vec<Event> = sim.events.drain(..).collect();
                m.apply(&encode_state(&mut sim, 1, &mut seen, &ev)).unwrap();
            }
        }
        assert!(m.ready);
        assert_eq!(m.me, 1);
        assert_eq!(m.parts.len(), sim.parts.len());
        for (_, p) in sim.parts.iter() {
            let q = &m.by_id[&p.id];
            assert!(
                q.p.distance_to(p.p) < 3e-3,
                "part {} is {} m off",
                p.id,
                q.p.distance_to(p.p)
            );
            assert_eq!(q.grid.count, p.grid.count);
        }
        // nothing new: the next message has no shapes and no transforms for still parts
        let b = encode_state(&mut sim, 1, &mut seen, &[]);
        let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let tail = &b[4 + n..];
        assert_eq!(u16::from_le_bytes([tail[tail.len() - 2], tail[tail.len() - 1]]), 0);
    }

    #[test]
    fn far_parts_travel_wide() {
        let mut sim = Sim::new(Cfg {
            players: 2,
            ..Cfg::default()
        });
        sim.step();
        let (mut seen, mut m) = (Seen::new(), Mirror::new());
        let near = encode_state(&mut sim, 1, &mut seen, &[]);
        m.apply(&near).unwrap();
        // the giant's body far out, as in the great hall's pen; one fighter part far the other way
        let body = sim.monster.body;
        sim.parts[body].p = V3::new(420.25, 3.5, -239.5);
        let hand = sim.crew[0].f.parts.get("head").unwrap();
        sim.parts[hand].p = V3::new(-81.0, 1.0, 1000.0);
        let far = encode_state(&mut sim, 1, &mut seen, &[]);
        m.apply(&far).unwrap();
        for id in [body, hand] {
            let p = &sim.parts[id];
            let d = m.by_id[&p.id].p.distance_to(p.p);
            assert!(d < 2e-3, "part {} at {:?} arrived {d} m off", p.id, p.p);
        }
        // the rest still travel narrow: two wide transforms are 12 bytes more than two narrow ones
        let n = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let moved = |b: &[u8]| {
            let o = 4 + n(b);
            u16::from_le_bytes([b[o], b[o + 1]]) as usize
        };
        assert_eq!(moved(&far), 2);
        assert_eq!(far.len() - n(&far), 4 + 2 + 2 * 19 + 2 * 6 + 2 + 2);
    }

    #[test]
    fn input_travels_as_the_page_sent_it() {
        let js = r#"{"t":"in","wish":[1,0,0],"aim":[2,0.6,3],"at":null,"on":0,"mark":0,"hover":0,"rmb":false,"lmb":true,"held":false}"#;
        let Some(ToHost::In(i)) = ToHost::from_bytes(js.as_bytes()) else {
            panic!("not read")
        };
        assert_eq!(i.wish, Some([1.0, 0.0, 0.0]));
        assert!(i.lmb);
        let back = ToHost::from_bytes(&ToHost::In(i.clone()).to_bytes());
        assert_eq!(back, Some(ToHost::In(i)));
        let p = ToHost::from_bytes(br#"{"t":"press","k":"attack","rmb":false}"#);
        assert_eq!(
            p,
            Some(ToHost::Press {
                k: "attack".into(),
                rmb: false
            })
        );
        let c = ToHost::from_bytes(br#"{"t":"cmd","k":"gravity","v":0.5}"#);
        assert!(matches!(c, Some(ToHost::Cmd { .. })));
    }
}
