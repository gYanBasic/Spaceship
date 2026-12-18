//! The ship's systems as one graph (src/systems.js): machines (nodes) joined by lines (links) that carry power,
//! coolant, scrap or gravity. Pure logic: no drawing, no physics, no randomness. The simulation calls step(dt) and
//! drains events; the host sends snapshot() to the other player, whose page calls load() to mirror it.
//! Everything tunable lives in data/systems.json; how it all works is written in its notes fields.
//!
//! The JS held nodes and links as objects that pointed at each other; here they sit in two lists and point by index.
//! What `node(id)` returns is a plain copy (`Node`), with 0, false or None for the fields its kind does not have.
use std::sync::{Arc, LazyLock};

use serde_json::Value;

use crate::sim::Val;

/// The ship's systems as data, built into the executable.
pub static DATA: LazyLock<Arc<Data>> = LazyLock::new(|| {
    let v: Value = serde_json::from_str(include_str!("../../../data/systems.json")).expect("data/systems.json");
    Arc::new(Data::from_json(&v))
});

/// health levels that make a "damaged" event when crossed on the way down
const BANDS: [f64; 3] = [0.75, 0.5, 0.25];
/// a node or room counts as having lost power below this fraction
const OFF_BELOW: f64 = 0.5;
/// and as having it back above this one (the gap stops flicker)
const ON_ABOVE: f64 = 0.95;
/// kinds whose work follows the power they get
const NEEDS_POWER: [&str; 7] = ["pump", "charger", "station", "fabricator", "gravity", "shield", "lock"];

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(v))
}
fn clamp01(v: f64) -> f64 {
    clamp(v, 0.0, 1.0)
}
fn toward(v: f64, to: f64, step: f64) -> f64 {
    if v < to { to.min(v + step) } else { to.max(v - step) }
}
/// JS Math.round: halves go up, toward +infinity.
pub fn js_round(v: f64) -> f64 {
    if v - v.floor() == 0.5 { v.ceil() } else { v.round() }
}
pub fn r1(v: f64) -> f64 {
    js_round(v * 10.0) / 10.0
}
pub fn r2(v: f64) -> f64 {
    js_round(v * 100.0) / 100.0
}
pub fn r3(v: f64) -> f64 {
    js_round(v * 1000.0) / 1000.0
}
/// A number as JS writes it (String(v), JSON.stringify): the shortest form that reads back the same, and -0 as 0.
pub fn js_num(v: f64) -> String {
    if v == 0.0 { "0".into() } else { format!("{v}") }
}

// ================================================================ the data
/// One room of the graph: its priority (higher goes first when power is short).
#[derive(Clone, Debug)]
pub struct RoomData {
    pub id: String,
    pub priority: f64,
}

/// One node as written in data/systems.json. Fields its kind does not use are 0, None or empty.
#[derive(Clone, Debug, Default)]
pub struct NodeData {
    pub id: String,
    pub kind: String,
    pub room: String,
    pub hp: f64,
    pub need: f64,
    pub priority: f64,
    pub armor: f64,
    pub sealed: bool,
    // reactor
    pub power: f64,
    pub coolant_need: f64,
    pub warm: f64,
    pub floor: f64,
    pub heat_up: f64,
    pub cool_down: f64,
    // router: what it can pass on (JS undefined: no limit)
    pub capacity: Option<f64>,
    // throttle
    pub level: Option<f64>,
    pub max: Option<f64>,
    pub rate: f64,
    // gravity device
    pub side: Option<[f64; 3]>,
    /// gravity device: how fast its field follows its power; shield: how fast it fades without power (JS `?? 1`)
    pub fade: Option<f64>,
    // valve
    pub open: Option<f64>,
    // fabricator and scrap pile
    pub scrap: Option<f64>,
    pub scrap_max: Option<f64>,
    pub build_time: f64,
    pub cost: f64,
    // shield
    pub strength: f64,
    pub regen: f64,
    pub delay: f64,
    pub covers: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LinkData {
    pub from: String,
    pub to: String,
    pub flow: String,
    pub capacity: f64,
}

/// data/systems.json, read.
#[derive(Clone, Debug)]
pub struct Data {
    pub tick: f64,
    pub down: [f64; 3],
    pub patch_level: f64,
    pub patch_time: f64,
    pub matter_window: f64,
    pub rooms: Vec<RoomData>,
    pub nodes: Vec<NodeData>,
    pub links: Vec<LinkData>,
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}
fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn vec3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

impl Data {
    pub fn from_json(v: &Value) -> Data {
        let list = |k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        Data {
            tick: num(v, "tick").unwrap_or(0.1),
            down: v.get("down").and_then(vec3).unwrap_or([0.0, -1.0, 0.0]),
            patch_level: v.get("patch").and_then(|p| num(p, "level")).unwrap_or(0.5),
            patch_time: v.get("patch").and_then(|p| num(p, "time")).unwrap_or(30.0),
            matter_window: num(v, "matterWindow").unwrap_or(3.0),
            rooms: list("rooms")
                .iter()
                .map(|r| RoomData {
                    id: text(r, "id"),
                    priority: num(r, "priority").unwrap_or(0.0),
                })
                .collect(),
            nodes: list("nodes")
                .iter()
                .map(|d| NodeData {
                    id: text(d, "id"),
                    kind: text(d, "kind"),
                    room: text(d, "room"),
                    hp: num(d, "hp").unwrap_or(0.0),
                    need: num(d, "need").unwrap_or(0.0),
                    priority: num(d, "priority").unwrap_or(0.0),
                    armor: num(d, "armor").unwrap_or(0.0),
                    sealed: d.get("sealed").and_then(Value::as_bool).unwrap_or(false),
                    power: num(d, "power").unwrap_or(0.0),
                    coolant_need: num(d, "coolantNeed").unwrap_or(1.0),
                    warm: num(d, "warm").unwrap_or(0.0),
                    floor: num(d, "floor").unwrap_or(0.0),
                    heat_up: num(d, "heatUp").unwrap_or(0.0),
                    cool_down: num(d, "coolDown").unwrap_or(0.0),
                    capacity: num(d, "capacity"),
                    level: num(d, "level"),
                    max: num(d, "max"),
                    rate: num(d, "rate").unwrap_or(0.0),
                    side: d.get("side").and_then(vec3),
                    fade: num(d, "fade"),
                    open: num(d, "open"),
                    scrap: num(d, "scrap"),
                    scrap_max: num(d, "scrapMax"),
                    build_time: num(d, "buildTime").unwrap_or(0.0),
                    cost: num(d, "cost").unwrap_or(0.0),
                    strength: num(d, "strength").unwrap_or(0.0),
                    regen: num(d, "regen").unwrap_or(0.0),
                    delay: num(d, "delay").unwrap_or(0.0),
                    covers: d
                        .get("covers")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(|c| c.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                })
                .collect(),
            links: list("links")
                .iter()
                .map(|l| LinkData {
                    from: text(l, "from"),
                    to: text(l, "to"),
                    flow: text(l, "flow"),
                    capacity: num(l, "capacity").unwrap_or(0.0),
                })
                .collect(),
        }
    }
}

// ================================================================ live state
/// One node's live state (JS the node object); `d` is its index in data.nodes.
#[derive(Clone, Debug)]
struct Unit {
    d: usize,
    kind: String,
    /// 0: cannot be damaged
    max: f64,
    hp: f64,
    priority: f64,
    /// power it wants
    need: f64,
    on: f64,
    /// seconds of stopgap left
    patch: f64,
    patch_level: f64,
    /// power it received this tick
    got: f64,
    outs: Vec<usize>,
    ins: Vec<usize>,
    /// has power, as far as events are concerned
    lit: bool,
    /// a hit no stronger than this does nothing; a stronger one loses this much
    armor: f64,
    /// cannot be damaged at all
    sealed: bool,
    /// the shield machine that covers it, if any
    shield: Option<usize>,
    // reactor
    heat: f64,
    coolant: f64,
    made: f64,
    band: f64,
    hot: bool,
    // throttle
    level: f64,
    strength: f64,
    moving: bool,
    // gravity device
    field: f64,
    side: [f64; 3],
    held: bool,
    // valve
    open: f64,
    // fabricator
    progress: f64,
    building: bool,
    starved: bool,
    /// fabricator and scrap pile only (JS undefined elsewhere)
    scrap: Option<f64>,
    // shield
    charge: f64,
    calm: f64,
    up: bool,
}

#[derive(Clone, Debug)]
struct Link {
    from: usize,
    to: usize,
    flow: String,
    capacity: f64,
    /// its current amount in flow units
    amount: f64,
    /// matter only: scrap delivered lately, fading over matterWindow seconds
    recent: f64,
}

#[derive(Clone, Debug)]
struct RoomState {
    id: String,
    priority: f64,
    lit: bool,
}

/// Something a player should notice: its type, the node (or room) and its room, the time (to a tenth of a second),
/// and what else the JS put on it (`heat`, `output`, `scrap`, `covers`, `level`, `time`, `strength`, `health`, `open`).
#[derive(Clone, Debug, PartialEq)]
pub struct SysEvent {
    pub kind: &'static str,
    pub id: String,
    pub room: String,
    pub t: f64,
    pub more: Vec<(&'static str, Val)>,
}

/// What the last `damage` did: { id, sealed, shield (soaked), armor (stopped), dealt }.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub id: String,
    pub sealed: bool,
    pub shield: f64,
    pub armor: bool,
    pub dealt: f64,
}

/// Everything about one node (JS `node(id)`). Fields that do not apply to its kind are 0, false, None or empty.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub room: String,
    pub health: f64,
    pub broken: bool,
    pub patch: f64,
    pub on: f64,
    /// how much of its job it does, 0 to 1
    pub working: f64,
    /// power it gets against what it needs (only nodes that need power)
    pub power: Option<f64>,
    pub armor: f64,
    pub sealed: bool,
    /// the shield over it, and that shield's charge 0..1
    pub shield: Option<String>,
    pub shield_charge: f64,
    /// a shield: its charge 0..1, and what it covers
    pub charge: f64,
    pub covers: Vec<String>,
    // reactor
    pub heat: f64,
    pub coolant: f64,
    pub output: f64,
    pub made: f64,
    /// a router: what it passes on
    pub through: f64,
    /// a valve
    pub open: f64,
    /// the engine throttle: what it is set to (the gravity asked for), and the gravity in force, as a multiple of normal
    pub level: f64,
    pub strength: f64,
    // gravity device
    pub field: f64,
    pub side: [f64; 3],
    /// fabricator and scrap pile
    pub scrap: Option<f64>,
    pub scrap_max: Option<f64>,
    // fabricator
    pub building: bool,
    pub progress: f64,
    pub starved: bool,
}

/// A room: its power (0..1) and its gravity as a vector in multiples of normal gravity.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomInfo {
    pub id: String,
    pub power: f64,
    pub gravity: [f64; 3],
    pub strength: f64,
    pub field: f64,
}

/// A link and how full it is right now, 0..1 of its capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkInfo {
    pub from: String,
    pub to: String,
    pub flow: String,
    pub capacity: f64,
    pub amount: f64,
}

/// A node that is not whole (for repair robots later).
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub id: String,
    pub room: String,
    pub health: f64,
    pub broken: bool,
    pub patch: f64,
}

/// A small plain copy of the state (JS `snapshot()`), nodes in data order. Each node is [hp, ...] with its kind's
/// extras: reactor [hp, heat], throttle [hp, level, strength], gravity [hp, field], valve [hp, open],
/// fabricator [hp, scrap, progress, building, starved], scrap pile [0, scrap], shield [hp, charge], others [hp] (written
/// as a bare number). Rare things only when present: p patches {id: [level, seconds]}, off [ids switched off],
/// pr changed priorities {id: n}. m: scrap lately delivered on each matter link, in data order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub t: f64,
    pub n: Vec<Vec<f64>>,
    pub p: Vec<(String, [f64; 2])>,
    pub off: Vec<String>,
    pub pr: Vec<(String, f64)>,
    pub m: Option<Vec<f64>>,
}

impl Snapshot {
    /// The snapshot as JSON text, written as the JS JSON.stringify writes it.
    pub fn to_json(&self) -> String {
        let list = |a: &[f64]| a.iter().map(|&v| js_num(v)).collect::<Vec<_>>().join(",");
        let n: Vec<String> = self
            .n
            .iter()
            .map(|a| {
                if a.len() == 1 {
                    js_num(a[0])
                } else {
                    format!("[{}]", list(a))
                }
            })
            .collect();
        let mut s = format!("{{\"t\":{},\"n\":[{}]", js_num(self.t), n.join(","));
        if !self.p.is_empty() {
            let p: Vec<String> = self.p.iter().map(|(k, v)| format!("\"{k}\":[{}]", list(v))).collect();
            s += &format!(",\"p\":{{{}}}", p.join(","));
        }
        if !self.off.is_empty() {
            let o: Vec<String> = self.off.iter().map(|k| format!("\"{k}\"")).collect();
            s += &format!(",\"off\":[{}]", o.join(","));
        }
        if !self.pr.is_empty() {
            let p: Vec<String> = self.pr.iter().map(|(k, v)| format!("\"{k}\":{}", js_num(*v))).collect();
            s += &format!(",\"pr\":{{{}}}", p.join(","));
        }
        if let Some(m) = &self.m {
            s += &format!(",\"m\":[{}]", list(m));
        }
        s + "}"
    }
    /// A snapshot read back from its JSON text.
    pub fn from_text(text: &str) -> Result<Snapshot, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Ok(Snapshot::from_json(&v))
    }
    /// A snapshot read back from its JSON (as a parsed value).
    pub fn from_json(v: &Value) -> Snapshot {
        let f = |v: &Value| v.as_f64().unwrap_or(0.0);
        let pairs = |k: &str| -> Vec<(String, Value)> {
            v.get(k)
                .and_then(Value::as_object)
                .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default()
        };
        Snapshot {
            t: v.get("t").map(f).unwrap_or(0.0),
            n: v.get("n")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| match x.as_array() {
                            Some(a) => a.iter().map(f).collect(),
                            None => vec![f(x)],
                        })
                        .collect()
                })
                .unwrap_or_default(),
            p: pairs("p").into_iter().map(|(k, v)| (k, [f(&v[0]), f(&v[1])])).collect(),
            off: v
                .get("off")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            pr: pairs("pr").into_iter().map(|(k, v)| (k, f(&v))).collect(),
            m: v.get("m").and_then(Value::as_array).map(|a| a.iter().map(f).collect()),
        }
    }
}

/// The ship's systems: the graph and its live state.
#[derive(Clone, Debug)]
pub struct Systems {
    pub data: Arc<Data>,
    pub tick: f64,
    pub time: f64,
    /// what a player should notice; the caller drains it
    pub events: Vec<SysEvent>,
    pub down: [f64; 3],
    /// what the last damage() did
    pub last_hit: Hit,
    /// nodes in data order (the snapshot relies on this order)
    list: Vec<Unit>,
    rooms: Vec<RoomState>,
    /// every link, with its current amount in flow units
    links: Vec<Link>,
    /// time not yet spent on a tick
    acc: f64,
}

impl Default for Systems {
    fn default() -> Self {
        Systems::new()
    }
}

impl Systems {
    /// The ship's systems from data/systems.json.
    pub fn new() -> Systems {
        Systems::with(DATA.clone())
    }
    pub fn with(data: Arc<Data>) -> Systems {
        let mut list: Vec<Unit> = Vec::new();
        for (i, d) in data.nodes.iter().enumerate() {
            let mut n = Unit {
                d: i,
                kind: d.kind.clone(),
                max: d.hp,
                hp: d.hp,
                priority: d.priority,
                need: d.need,
                on: 1.0,
                patch: 0.0,
                patch_level: 0.0,
                got: 0.0,
                outs: Vec::new(),
                ins: Vec::new(),
                lit: true,
                armor: d.armor,
                sealed: d.sealed,
                shield: None,
                heat: 0.0,
                coolant: 0.0,
                made: 0.0,
                band: 0.0,
                hot: false,
                level: 0.0,
                strength: 0.0,
                moving: false,
                field: 0.0,
                side: [0.0; 3],
                held: false,
                open: 0.0,
                progress: 0.0,
                building: false,
                starved: false,
                scrap: None,
                charge: 0.0,
                calm: 0.0,
                up: false,
            };
            match d.kind.as_str() {
                "reactor" => {
                    n.heat = 0.0;
                    n.coolant = 1.0;
                    n.made = d.power;
                    n.band = 10.0;
                    n.hot = false;
                }
                "throttle" => {
                    n.level = d.level.unwrap_or(1.0);
                    n.strength = d.level.unwrap_or(1.0);
                    n.moving = false;
                }
                "gravity" => {
                    n.field = 1.0;
                    n.side = d.side.unwrap_or([1.0, 0.0, 0.0]);
                    n.held = true;
                }
                "valve" => n.open = d.open.unwrap_or(0.0),
                "fabricator" => {
                    n.progress = 0.0;
                    n.building = false;
                    n.starved = false;
                }
                "shield" => {
                    n.charge = d.strength;
                    n.calm = 0.0;
                    n.up = true;
                }
                _ => {}
            }
            if d.kind == "fabricator" || d.kind == "scrap" {
                n.scrap = Some(d.scrap.unwrap_or(0.0));
            }
            list.push(n);
        }
        let mut s = Systems {
            tick: data.tick,
            time: 0.0,
            events: Vec::new(),
            down: data.down,
            last_hit: Hit::default(),
            list,
            rooms: data
                .rooms
                .iter()
                .map(|r| RoomState {
                    id: r.id.clone(),
                    priority: r.priority,
                    lit: true,
                })
                .collect(),
            links: Vec::new(),
            acc: 0.0,
            data: data.clone(),
        };
        // a shield covers the machines it lists: their hits go to its charge first
        for i in 0..s.list.len() {
            if s.list[i].kind == "shield" {
                for id in &data.nodes[s.list[i].d].covers {
                    let k = s.get(id);
                    s.list[k].shield = Some(i);
                }
            }
        }
        for l in &data.links {
            let (from, to) = (s.get(&l.from), s.get(&l.to));
            let k = s.links.len();
            s.links.push(Link {
                from,
                to,
                flow: l.flow.clone(),
                capacity: l.capacity,
                amount: 0.0,
                recent: 0.0,
            });
            s.list[from].outs.push(k);
            s.list[to].ins.push(k);
        }
        s.quietly(|s| s.run(0.0));
        s
    }

    fn d(&self, n: usize) -> &NodeData {
        &self.data.nodes[self.list[n].d]
    }

    // ================================================================ stepping
    /// Advance by dt seconds. The graph itself moves in fixed ticks (data.tick, 0.1 s), so 120 calls a second cost
    /// little.
    pub fn step(&mut self, dt: f64) {
        self.acc += dt;
        while self.acc >= self.tick - 1e-9 {
            self.acc -= self.tick;
            self.time += self.tick;
            self.run(self.tick);
        }
    }

    /// One tick: heat from the coolant that came last tick, power from the heat, power out through the breaker,
    /// coolant back, then gravity and building. Everything after the heat follows from the state alone, so a loaded
    /// snapshot gives the same picture.
    fn run(&mut self, dt: f64) {
        let reactors: Vec<usize> = (0..self.list.len())
            .filter(|&i| self.list[i].kind == "reactor")
            .collect();
        for &r in &reactors {
            let goal = (1.0 - self.list[r].coolant) * self.health(r);
            let d = self.d(r);
            let rate = if goal > self.list[r].heat {
                d.heat_up
            } else {
                d.cool_down
            };
            self.list[r].heat = toward(self.list[r].heat, goal, rate * dt);
        }
        for n in &mut self.list {
            n.got = 0.0;
        }
        for l in &mut self.links {
            if l.flow == "power" || l.flow == "coolant" {
                l.amount = 0.0;
            }
        }
        for &r in &reactors {
            let made = self.d(r).power * self.health(r) * self.throttled(r);
            self.list[r].made = made;
            self.feed(r, made);
        }
        for k in 0..self.links.len() {
            if self.links[k].flow == "coolant" {
                self.links[k].amount = self.links[k].capacity * self.working(self.links[k].from);
            }
        }
        for &r in &reactors {
            let got = self.list[r]
                .ins
                .iter()
                .filter(|&&l| self.links[l].flow == "coolant")
                .fold(0.0, |s, &l| s + self.links[l].amount);
            self.list[r].coolant = clamp01(got / self.d(r).coolant_need);
        }
        for i in 0..self.list.len() {
            let kind = self.list[i].kind.clone();
            if kind == "throttle" {
                let before = self.list[i].strength;
                let step = self.d(i).rate * self.health(i) * dt;
                let n = &mut self.list[i];
                n.strength = toward(n.strength, n.level, step);
                n.moving = n.moving || n.strength != before;
            }
            if kind == "gravity" {
                let step = self.d(i).fade.unwrap_or(0.0) * dt;
                let w = self.working(i);
                self.list[i].field = toward(self.list[i].field, w, step);
            }
            if kind == "fabricator" && dt > 0.0 {
                self.build(i, dt);
            }
            if kind == "shield" && dt > 0.0 {
                self.recharge(i, dt);
            }
            if self.list[i].patch > 0.0 {
                self.list[i].patch = (self.list[i].patch - dt).max(0.0);
                if self.list[i].patch == 0.0 {
                    self.emit("patch_expired", i, Vec::new());
                }
            }
        }
        let window = self.data.matter_window;
        let strength = self.strength();
        for k in 0..self.links.len() {
            let from = self.links[k].from;
            let l = &mut self.links[k];
            if l.flow == "matter" {
                l.recent *= (-dt / window).exp(); // scrap delivered lately fades away
            }
            if l.flow == "gravity" {
                l.amount = strength;
            }
            if l.flow == "shield" {
                l.amount = l.capacity * (self.list[from].charge / self.data.nodes[self.list[from].d].strength);
            }
        }
        self.notice();
    }

    /// Hand out power along a node's power links, most important first. A router passes on what it gets, up to what
    /// its health allows.
    fn feed(&mut self, n: usize, mut avail: f64) {
        let mut out: Vec<usize> = self.list[n]
            .outs
            .iter()
            .copied()
            .filter(|&l| self.links[l].flow == "power")
            .collect();
        out.sort_by(|&a, &b| {
            let (ra, rb) = (self.rank(self.links[a].to), self.rank(self.links[b].to));
            rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
        });
        for l in out {
            let to = self.links[l].to;
            let give = avail.min(self.links[l].capacity).min(self.demand(to));
            self.links[l].amount = give;
            avail -= give;
            self.list[to].got += give;
            if self.list[to].kind == "router" {
                self.feed(to, give);
            }
        }
    }
    /// Room priority first, then the node's own.
    fn rank(&self, n: usize) -> f64 {
        let room = &self.d(n).room;
        let p = self.rooms.iter().find(|r| &r.id == room).map_or(0.0, |r| r.priority);
        p * 1000.0 + self.list[n].priority
    }
    /// Power a node would take right now: its need, or none when switched off (a broken machine's line stays live).
    /// A router: what it can pass on to those behind it.
    fn demand(&self, n: usize) -> f64 {
        let u = &self.list[n];
        if u.kind == "router" {
            let behind = u
                .outs
                .iter()
                .filter(|&&l| self.links[l].flow == "power")
                .fold(0.0, |s, &l| {
                    s + self.links[l].capacity.min(self.demand(self.links[l].to))
                });
            return behind.min(self.d(n).capacity.unwrap_or(f64::INFINITY) * self.health(n));
        }
        if u.on != 0.0 { u.need } else { 0.0 }
    }
    /// How whole a node is: its health, raised to the stopgap's level while a patch holds, and 0 when switched off.
    fn health(&self, n: usize) -> f64 {
        let u = &self.list[n];
        let h = if u.max != 0.0 { u.hp / u.max } else { 1.0 };
        u.on * (if u.patch > 0.0 { h.max(u.patch_level) } else { h })
    }
    /// Reactor output as a fraction, from its heat: full up to warm, then down to floor at full heat.
    fn throttled(&self, r: usize) -> f64 {
        let d = self.d(r);
        1.0 - (1.0 - d.floor) * clamp01((self.list[r].heat - d.warm) / (1.0 - d.warm))
    }
    fn power(&self, n: usize) -> f64 {
        let u = &self.list[n];
        if u.need != 0.0 { u.got / u.need } else { 1.0 }
    }
    /// How much of its job a node is doing, 0..1.
    fn working(&self, n: usize) -> f64 {
        let u = &self.list[n];
        if u.kind == "reactor" {
            return u.made / self.d(n).power;
        }
        if u.kind == "valve" {
            return self.health(n) * u.open;
        }
        if NEEDS_POWER.contains(&u.kind.as_str()) {
            return self.health(n) * self.power(n);
        }
        self.health(n)
    }
    fn strength(&self) -> f64 {
        self.list
            .iter()
            .find(|n| n.kind == "throttle")
            .map_or(1.0, |n| n.strength)
    }

    /// The fabricator takes scrap when it starts a robot, then builds as fast as its health and power allow.
    fn build(&mut self, i: usize, dt: f64) {
        let (cost, build_time) = (self.d(i).cost, self.d(i).build_time);
        if !self.list[i].building && self.list[i].on != 0.0 {
            let scrap = self.list[i].scrap.unwrap_or(0.0);
            if scrap >= cost {
                let left = scrap - cost;
                self.list[i].scrap = Some(left);
                self.list[i].building = true;
                if self.list[i].starved {
                    self.emit("supplied", i, vec![("scrap", Val::N(r1(left)))]);
                }
                self.list[i].starved = false;
            } else if !self.list[i].starved {
                self.list[i].starved = true;
                self.emit("starved", i, vec![("scrap", Val::N(r1(scrap)))]);
            }
        }
        if !self.list[i].building {
            return;
        }
        let w = self.working(i);
        self.list[i].progress += w * dt;
        if self.list[i].progress >= build_time - 1e-9 {
            self.list[i].progress = 0.0;
            self.list[i].building = false;
            self.emit("robot_ready", i, Vec::new());
        }
    }

    /// A shield holds as much charge as its health and power allow. Without power it fades fast; after a hit it waits
    /// a moment (delay), then charges back up (regen a second).
    fn recharge(&mut self, i: usize, dt: f64) {
        self.list[i].calm += dt;
        let d = self.d(i);
        let (strength, fade, delay, regen) = (d.strength, d.fade.unwrap_or(1.0), d.delay, d.regen);
        let cap = strength * self.working(i);
        let n = &mut self.list[i];
        if n.charge > cap {
            n.charge = toward(n.charge, cap, strength * fade * dt);
        } else if n.calm >= delay {
            n.charge = toward(n.charge, cap, regen * dt);
        }
    }

    // ================================================================ events
    fn emit(&mut self, kind: &'static str, n: usize, more: Vec<(&'static str, Val)>) {
        let d = self.d(n);
        let e = SysEvent {
            kind,
            id: d.id.clone(),
            room: d.room.clone(),
            t: r1(self.time),
            more,
        };
        self.events.push(e);
    }
    fn quietly(&mut self, f: impl FnOnce(&mut Self)) {
        let was = self.events.len();
        f(self);
        self.events.truncate(was);
    }
    /// Compare this tick with the flags from earlier ones and report what changed.
    fn notice(&mut self) {
        for i in 0..self.list.len() {
            let kind = self.list[i].kind.clone();
            if kind == "reactor" {
                let warm = self.d(i).warm;
                if !self.list[i].hot && self.list[i].heat >= warm {
                    self.list[i].hot = true;
                    let heat = r2(self.list[i].heat);
                    self.emit("overheating", i, vec![("heat", Val::N(heat))]);
                }
                let out = self.throttled(i);
                let band = (out * 10.0 - 1e-6).ceil(); // output in tens of percent
                if band < self.list[i].band {
                    self.emit("throttled", i, vec![("output", Val::N(r2(out)))]);
                }
                self.list[i].band = self.list[i].band.min(band);
                if self.list[i].hot && self.list[i].heat < warm * 0.67 {
                    self.list[i].hot = false;
                    self.list[i].band = 10.0;
                    let heat = r2(self.list[i].heat);
                    self.emit("cooled", i, vec![("heat", Val::N(heat))]);
                }
            }
            if self.list[i].need != 0.0 && self.demand(i) > 0.0 {
                let p = self.power(i);
                let lit = self.list[i].lit;
                if lit && p < OFF_BELOW {
                    self.emit("unpowered", i, Vec::new());
                }
                if !lit && p >= ON_ABOVE {
                    self.emit("powered", i, Vec::new());
                }
                self.list[i].lit = if lit { p >= OFF_BELOW } else { p >= ON_ABOVE };
            }
            if kind == "gravity" {
                let (held, field) = (self.list[i].held, self.list[i].field);
                if held && field < OFF_BELOW {
                    self.emit("gravity_lost", i, Vec::new());
                }
                if !held && field >= ON_ABOVE {
                    self.emit("gravity_restored", i, Vec::new());
                }
                self.list[i].held = if held { field >= OFF_BELOW } else { field >= ON_ABOVE };
            }
            if kind == "shield" {
                let (up, charge) = (self.list[i].up, self.list[i].charge);
                let strength = self.d(i).strength;
                let covers = Val::S(self.d(i).covers.join(","));
                if up && charge <= 0.0 {
                    self.emit("shield_down", i, vec![("covers", covers.clone())]);
                }
                if !up && charge >= strength * OFF_BELOW {
                    self.emit("shield_up", i, vec![("covers", covers)]);
                }
                self.list[i].up = if up {
                    charge > 0.0
                } else {
                    charge >= strength * OFF_BELOW
                };
            }
            if kind == "throttle" && self.list[i].moving && self.list[i].strength == self.list[i].level {
                self.list[i].moving = false;
                let s = r2(self.list[i].strength);
                self.emit("gravity", i, vec![("strength", Val::N(s))]);
            }
        }
        for k in 0..self.rooms.len() {
            let id = self.rooms[k].id.clone();
            let Some(p) = self.room_power(&id) else { continue };
            let lit = self.rooms[k].lit;
            let t = r1(self.time);
            if lit && p < OFF_BELOW {
                self.events.push(SysEvent {
                    kind: "shed",
                    id: id.clone(),
                    room: id.clone(),
                    t,
                    more: Vec::new(),
                });
            }
            if !lit && p >= ON_ABOVE {
                self.events.push(SysEvent {
                    kind: "restored",
                    id: id.clone(),
                    room: id.clone(),
                    t,
                    more: Vec::new(),
                });
            }
            self.rooms[k].lit = if lit { p >= OFF_BELOW } else { p >= ON_ABOVE };
        }
    }
    /// Power a room gets against what its machines ask for. Switched off machines do not count; None when nothing in
    /// the room is asking.
    fn room_power(&self, id: &str) -> Option<f64> {
        let mut need = 0.0;
        let mut got = 0.0;
        for i in 0..self.list.len() {
            let n = &self.list[i];
            if self.d(i).room == id && n.need != 0.0 && self.demand(i) > 0.0 {
                need += n.need;
                got += n.got;
            }
        }
        if need != 0.0 { Some(got / need) } else { None }
    }

    // ================================================================ acting on the ship
    fn find(&self, id: &str) -> Option<usize> {
        self.list.iter().position(|n| self.data.nodes[n.d].id == id)
    }
    fn get(&self, id: &str) -> usize {
        self.find(id).unwrap_or_else(|| panic!("no system called {id}"))
    }
    /// A hit on a node. Important machines are hard to hurt: a sealed one takes nothing; a shield over it soaks the
    /// hit until its charge runs out (the rest goes through); then armour stops weak hits and blunts strong ones.
    /// Returns its health 0..1 after; last_hit says what happened.
    pub fn damage(&mut self, id: &str, mut amount: f64) -> f64 {
        let i = self.get(id);
        self.last_hit = Hit {
            id: id.to_string(),
            sealed: self.list[i].sealed,
            shield: 0.0,
            armor: false,
            dealt: 0.0,
        };
        let n = &self.list[i];
        if n.max == 0.0 || n.sealed || n.hp <= 0.0 || amount.is_nan() || amount <= 0.0 {
            return if n.max != 0.0 { n.hp / n.max } else { 1.0 };
        }
        if let Some(s) = n.shield
            && self.list[s].charge > 0.0
        {
            let soak = self.list[s].charge.min(amount);
            self.last_hit.shield = soak;
            self.list[s].charge -= soak;
            self.list[s].calm = 0.0;
            amount -= soak;
        }
        let n = &self.list[i];
        if amount <= 0.0 {
            return n.hp / n.max;
        }
        if amount <= n.armor {
            self.last_hit.armor = amount > 0.0;
            return n.hp / n.max;
        }
        amount -= n.armor;
        self.last_hit.dealt = amount.min(n.hp);
        let was = n.hp / n.max;
        let n = &mut self.list[i];
        n.hp = (n.hp - amount).max(0.0);
        let now = n.hp / n.max;
        if now == 0.0 {
            self.emit("broken", i, Vec::new());
        } else if BANDS.iter().any(|&b| was > b && now <= b) {
            self.emit("damaged", i, vec![("health", Val::N(r2(now)))]);
        }
        now
    }
    /// Give hp back. A node works as well as its health, so a half repaired pump pumps half. Returns its health 0..1
    /// after.
    pub fn repair(&mut self, id: &str, amount: f64) -> f64 {
        let i = self.get(id);
        let n = &mut self.list[i];
        if n.max == 0.0 || n.hp >= n.max || amount.is_nan() || amount <= 0.0 {
            return if n.max != 0.0 { n.hp / n.max } else { 1.0 };
        }
        n.hp = n.max.min(n.hp + amount);
        let h = n.hp / n.max;
        if n.hp == n.max {
            self.emit("repaired", i, Vec::new());
        }
        h
    }
    /// A stopgap with the defaults from data.patch.
    pub fn patch(&mut self, id: &str) {
        let (level, time) = (self.data.patch_level, self.data.patch_time);
        self.patch_with(id, level, time);
    }
    /// A stopgap: the node works at least at level (0..1) for seconds, whatever its health.
    pub fn patch_with(&mut self, id: &str, level: f64, seconds: f64) {
        let i = self.get(id);
        self.list[i].patch_level = clamp01(level);
        self.list[i].patch = seconds;
        let l = r2(self.list[i].patch_level);
        self.emit("patched", i, vec![("level", Val::N(l)), ("time", Val::N(seconds))]);
    }
    /// Controls. Keys: on (any node, 0 or 1), open (valve, 0..1), level (throttle, 0..max), priority (any node).
    /// Returns false for a key the node does not have. The gravity device's side is `set_side`.
    pub fn set(&mut self, id: &str, key: &str, value: f64) -> bool {
        let i = self.get(id);
        let kind = self.list[i].kind.clone();
        if key == "on" {
            self.list[i].on = if value != 0.0 && !value.is_nan() { 1.0 } else { 0.0 };
        } else if key == "priority" {
            self.list[i].priority = value;
        } else if key == "open" && kind == "valve" {
            let was = self.list[i].open;
            self.list[i].open = clamp01(value);
            let open = self.list[i].open;
            if was == 0.0 && open != 0.0 {
                self.emit("rerouted", i, vec![("open", Val::N(r2(open)))]);
            }
            if was != 0.0 && open == 0.0 {
                self.emit("closed", i, Vec::new());
            }
        } else if key == "level" && kind == "throttle" {
            let max = self.d(i).max.unwrap_or(1.5);
            self.list[i].level = clamp(value, 0.0, max);
        } else {
            return false;
        }
        true
    }
    /// Turns the gravity device toward side (a direction [x, y, z]). Returns false for a node that is not one.
    pub fn set_side(&mut self, id: &str, side: [f64; 3]) -> bool {
        let i = self.get(id);
        if self.list[i].kind != "gravity" {
            return false;
        }
        self.list[i].side = side;
        true
    }
    /// Haulers bring scrap: to the fabricator, or dead robots' scrap to the hold's pile. Returns how much fitted.
    pub fn deliver(&mut self, id: &str, amount: f64) -> f64 {
        let i = self.get(id);
        let Some(scrap) = self.list[i].scrap else { return 0.0 };
        if amount.is_nan() || amount <= 0.0 {
            return 0.0;
        }
        let took = amount.min(self.d(i).scrap_max.unwrap_or(f64::INFINITY) - scrap);
        self.list[i].scrap = Some(scrap + took);
        for k in self.list[i].ins.clone() {
            if self.links[k].flow == "matter" {
                self.links[k].recent += took;
            }
        }
        took
    }
    /// Haulers pick scrap up. Returns how much they got.
    pub fn take(&mut self, id: &str, amount: f64) -> f64 {
        let i = self.get(id);
        let Some(scrap) = self.list[i].scrap else { return 0.0 };
        if amount.is_nan() || amount <= 0.0 {
            return 0.0;
        }
        let got = amount.min(scrap);
        self.list[i].scrap = Some(scrap - got);
        got
    }

    // ================================================================ asking
    /// Everything about one node, or None if there is no node called id.
    pub fn node(&self, id: &str) -> Option<Node> {
        let i = self.find(id)?;
        let n = &self.list[i];
        let d = self.d(i);
        let mut o = Node {
            id: d.id.clone(),
            kind: n.kind.clone(),
            room: d.room.clone(),
            health: if n.max != 0.0 { n.hp / n.max } else { 1.0 },
            broken: n.max > 0.0 && n.hp <= 0.0,
            patch: n.patch,
            on: n.on,
            working: self.working(i),
            ..Node::default()
        };
        if n.need != 0.0 {
            o.power = Some(self.power(i));
        }
        o.armor = n.armor;
        o.sealed = n.sealed;
        if let Some(s) = n.shield {
            o.shield = Some(self.d(s).id.clone());
            o.shield_charge = self.list[s].charge / self.d(s).strength;
        }
        match n.kind.as_str() {
            "shield" => {
                o.charge = n.charge / d.strength;
                o.covers = d.covers.clone();
            }
            "reactor" => {
                o.heat = n.heat;
                o.coolant = n.coolant;
                o.output = self.throttled(i);
                o.made = n.made;
            }
            "router" => o.through = n.outs.iter().fold(0.0, |s, &l| s + self.links[l].amount),
            "valve" => o.open = n.open,
            "throttle" => {
                o.level = n.level;
                o.strength = n.strength;
            }
            "gravity" => {
                o.field = n.field;
                o.side = n.side;
            }
            "fabricator" => {
                o.building = n.building;
                o.progress = n.progress / d.build_time;
                o.starved = n.starved;
            }
            _ => {}
        }
        if n.scrap.is_some() {
            o.scrap = n.scrap;
            o.scrap_max = d.scrap_max;
        }
        Some(o)
    }
    pub fn nodes(&self) -> Vec<Node> {
        self.list
            .iter()
            .filter_map(|n| self.node(&self.data.nodes[n.d].id))
            .collect()
    }
    /// A room: its power (0..1) and its gravity as a vector in multiples of normal gravity. In the shaft the gravity
    /// device bends "down" toward its side; as its field fades, gravity swings back down the shaft.
    pub fn room(&self, id: &str) -> RoomInfo {
        if !self.rooms.iter().any(|r| r.id == id) {
            panic!("no room called {id}");
        }
        let s = self.strength();
        let dev = (0..self.list.len()).find(|&i| self.list[i].kind == "gravity" && self.d(i).room == id);
        let mut g = self.down;
        if let Some(dv) = dev {
            let f = self.list[dv].field;
            let side = self.list[dv].side;
            let v = [0, 1, 2].map(|i| g[i] * (1.0 - f) + side[i] * f);
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let len = if len == 0.0 || len.is_nan() { 1.0 } else { len };
            g = v.map(|c| c / len);
        }
        let p = self.room_power(id);
        let wants = (0..self.list.len()).any(|i| self.d(i).room == id && self.list[i].need != 0.0);
        RoomInfo {
            id: id.to_string(),
            power: p.unwrap_or(if wants { 0.0 } else { 1.0 }),
            gravity: g.map(|c| c * s),
            strength: s,
            field: dev.map_or(0.0, |d| self.list[d].field),
        }
    }
    pub fn rooms(&self) -> Vec<RoomInfo> {
        self.rooms.iter().map(|r| self.room(&r.id)).collect()
    }
    /// Every link and how full it is right now, 0..1 of its capacity, for drawing flows on the map.
    pub fn links(&self) -> Vec<LinkInfo> {
        let window = self.data.matter_window;
        self.links
            .iter()
            .map(|l| LinkInfo {
                from: self.d(l.from).id.clone(),
                to: self.d(l.to).id.clone(),
                flow: l.flow.clone(),
                capacity: l.capacity,
                amount: clamp01(
                    (if l.flow == "matter" {
                        l.recent / window
                    } else {
                        l.amount
                    }) / l.capacity,
                ),
            })
            .collect()
    }
    /// For repair robots later: every node that is not whole, most important first.
    pub fn troubles(&self) -> Vec<Trouble> {
        let mut t: Vec<usize> = (0..self.list.len())
            .filter(|&i| self.list[i].max != 0.0 && self.list[i].hp < self.list[i].max)
            .collect();
        t.sort_by(|&a, &b| {
            self.rank(b)
                .partial_cmp(&self.rank(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        t.into_iter()
            .map(|i| {
                let n = &self.list[i];
                Trouble {
                    id: self.d(i).id.clone(),
                    room: self.d(i).room.clone(),
                    health: n.hp / n.max,
                    broken: n.hp <= 0.0,
                    patch: n.patch,
                }
            })
            .collect()
    }

    // ================================================================ sharing
    /// A small plain copy of the state, nodes in data order (see Snapshot).
    pub fn snapshot(&self) -> Snapshot {
        let mut s = Snapshot {
            t: r1(self.time),
            n: (0..self.list.len()).map(|i| self.pack(i)).collect(),
            ..Snapshot::default()
        };
        for n in &self.list {
            let d = &self.data.nodes[n.d];
            if n.patch > 0.0 {
                s.p.push((d.id.clone(), [r2(n.patch_level), r1(n.patch)]));
            }
            if n.on == 0.0 {
                s.off.push(d.id.clone());
            }
            if n.priority != d.priority {
                s.pr.push((d.id.clone(), n.priority));
            }
        }
        let m: Vec<f64> = self
            .links
            .iter()
            .filter(|l| l.flow == "matter")
            .map(|l| r1(l.recent))
            .collect();
        if m.iter().any(|&v| v != 0.0) {
            s.m = Some(m);
        }
        s
    }
    fn pack(&self, i: usize) -> Vec<f64> {
        let n = &self.list[i];
        let hp = r1(n.hp);
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        match n.kind.as_str() {
            "reactor" => vec![hp, r3(n.heat)],
            "throttle" => vec![hp, r2(n.level), r3(n.strength)],
            "gravity" => vec![hp, r3(n.field)],
            "valve" => vec![hp, r2(n.open)],
            "fabricator" => vec![
                hp,
                r1(n.scrap.unwrap_or(0.0)),
                r1(n.progress),
                b(n.building),
                b(n.starved),
            ],
            "scrap" => vec![hp, r1(n.scrap.unwrap_or(0.0))],
            "shield" => vec![hp, r1(n.charge)],
            _ => vec![hp],
        }
    }
    /// Take a snapshot as the current state and work out everything that follows from it, without moving time or
    /// making events.
    pub fn load(&mut self, s: &Snapshot) {
        self.time = s.t;
        for (i, a) in s.n.iter().enumerate() {
            let Some(n) = self.list.get_mut(i) else { break };
            let at = |k: usize| a.get(k).copied().unwrap_or(0.0);
            n.hp = at(0);
            match n.kind.as_str() {
                "reactor" => n.heat = at(1),
                "throttle" => {
                    n.level = at(1);
                    n.strength = at(2);
                }
                "gravity" => n.field = at(1),
                "valve" => n.open = at(1),
                "fabricator" => {
                    n.scrap = Some(at(1));
                    n.progress = at(2);
                    n.building = at(3) != 0.0;
                    n.starved = at(4) != 0.0;
                }
                "scrap" => n.scrap = Some(at(1)),
                "shield" => n.charge = at(1),
                _ => {}
            }
            let d = &self.data.nodes[n.d];
            let p = s.p.iter().find(|(k, _)| *k == d.id).map(|(_, v)| *v);
            n.patch = p.map_or(0.0, |v| v[1]);
            n.patch_level = p.map_or(0.0, |v| v[0]);
            n.on = if s.off.contains(&d.id) { 0.0 } else { 1.0 };
            n.priority = s.pr.iter().find(|(k, _)| *k == d.id).map_or(d.priority, |(_, v)| *v);
        }
        let mut k = 0;
        for l in &mut self.links {
            if l.flow == "matter" {
                l.recent = s.m.as_ref().and_then(|m| m.get(k).copied()).unwrap_or(0.0);
                k += 1;
            }
        }
        // a zero-length tick: power, coolant and flows follow from the state; heat, gravity and building stay put
        self.quietly(|s| s.run(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_steps() {
        let mut s = Systems::new();
        assert!(s.events.is_empty());
        s.step(30.0);
        let n = s.node("throttle").unwrap();
        assert_eq!(n.strength, 1.0);
        assert_eq!(n.level, 1.0);
        assert!(s.node("nothing").is_none());
    }

    #[test]
    fn snapshot_reads_back() {
        let mut s = Systems::new();
        s.damage("pump", 1000.0);
        s.step(10.0);
        let text = s.snapshot().to_json();
        let v: Value = serde_json::from_str(&text).unwrap();
        let mut c = Systems::new();
        c.load(&Snapshot::from_json(&v));
        assert_eq!(c.snapshot().to_json(), text);
        assert!(c.events.is_empty());
    }
}
