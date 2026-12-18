//! The ship's conduits (src/conduits.js): every link of the systems graph as a real thing in the rooms, laid once per
//! map from plain data. Power and the gravity control line are cables in trays, coolant runs in pipes, scrap on a
//! conveyor belt. They run along the foot of the walls, dive into covered floor channels to cross open floor and
//! doorways, pass through a wall where there is no door (the reactor core's glass), and end at a port on each machine.
//! Everything stays below the cutaway's wall stub, so a sunk wall never leaves a conduit hanging, and nothing stands
//! where anyone walks: the floor channels are flush.
//! Shield links and the lines that hold doors shut have no body (a field, a signal): they get a path for the overlay
//! only. Pure data, no drawing and no randomness: the view and the overlay both draw from it, so the overlay lights up
//! the very pipe the rooms show.
//!   conduits_for(map, links)  the laid conduits for a map and the systems' links (Systems::links), cached per map and
//!     link set: { list, runs } (by_key finds one by its key)
//!     list[i]: one conduit per link: { id, key, link (index into links, None for a door hold), from, to, flow,
//!       carrier, top, pts, segs }. pts: its middle line, from -> to. top: from the middle line to its top (metres).
//!       segs: its straight pieces { id, conduit, i, a, b, kind, room, len }; kind 'port' (into a machine), 'wall'
//!       (along a wall), 'floor' (in a floor channel), 'door' (a channel through a doorway), 'through' (inside a wall),
//!       'riser' (up or down). room: the room id the piece is in (a door's id for 'door'). A later step can give each
//!       seg health and a body.
//!     key is `{index}:{from}>{to}` for a link, `hold:{door}` for a lock's hold on its door.
//!     runs: what is built, merged: straight pieces of one carrier shared by the same conduits (a tray carries several
//!       cables): { carrier, axis 'x' | 'z' | 'y', a, b, mount, n, face, off, members, room }. mount: 'wall' | 'floor'
//!       | 'door' | 'through' | 'port' | 'riser'. n: for 'wall', the way from the wall into the room. face: for 'port',
//!       the point on the machine. off: sideways shift when two carriers share a cell. members: conduit ids, in order.
//!       room: the map's room index (-1: none).
//! Hints, if a route needs one: data/rooms.json may hold "conduits": { "hints": { "<from>><to>": { "via": [[x, z], ...]
//! } } }.
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use serde_json::Value;

use crate::map::ShipMap;
use crate::math::V3;
use crate::systems::{LinkInfo, js_num, r3};

const OUT: u8 = 0;
const DOOR: u8 = 2;
const WALL: u8 = 3;
const MACHINE: u8 = 4;

/// What carries each flow; flows not listed have no body.
pub fn carrier_of(flow: &str) -> Option<&'static str> {
    match flow {
        "power" | "gravity" => Some("tray"),
        "coolant" => Some("pipe"),
        "matter" => Some("belt"),
        _ => None,
    }
}
/// Where a carrier's middle line runs, by where it is: on a wall, in a floor channel or doorway, inside a wall, at a
/// port.
pub fn height(carrier: &str, mount: &str) -> f64 {
    match (carrier, mount) {
        ("pipe", "wall" | "through" | "port") => 0.3,
        ("tray", "wall" | "through" | "port") => 0.15,
        _ => 0.0,
    }
}
/// middle line to top
pub fn top(carrier: &str) -> f64 {
    match carrier {
        "pipe" => 0.13,
        "tray" => 0.08,
        "belt" => 0.03,
        _ => 0.0,
    }
}
/// on a wall: from the wall's face to the middle line (a cell's middle is 0.25)
fn wall_gap(carrier: &str) -> Option<f64> {
    match carrier {
        "pipe" => Some(0.17),
        "tray" => Some(0.2),
        _ => None,
    }
}
/// sideways spacing when two carriers share a cell
const LANE: f64 = 0.3;

/// The carriers by number, for the occupancy grids.
const CARRIERS: [&str; 4] = ["pipe", "tray", "belt", "none"];
fn carrier_index(c: &str) -> usize {
    CARRIERS.iter().position(|&k| k == c).unwrap_or(3)
}

/// One line to lay: a systems link, or a lock's hold on its door.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkIn {
    pub key: String,
    /// index into the systems' links; None for a door hold
    pub link: Option<usize>,
    pub from: String,
    pub to: String,
    pub flow: String,
}

/// One straight piece of a conduit.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub id: String,
    pub conduit: String,
    pub i: usize,
    pub a: V3,
    pub b: V3,
    pub kind: &'static str,
    /// the room id the piece is in, a door's id for 'door'
    pub room: Option<String>,
    pub len: f64,
}

/// One laid conduit, tied to its link.
#[derive(Clone, Debug, PartialEq)]
pub struct Conduit {
    pub id: String,
    pub key: String,
    pub link: Option<usize>,
    pub from: String,
    pub to: String,
    pub flow: String,
    /// tray, pipe or belt; None for a line with no body
    pub carrier: Option<&'static str>,
    pub top: f64,
    /// its middle line, which the overlay follows
    pub pts: Vec<V3>,
    pub segs: Vec<Seg>,
}

/// What gets built: a straight run of one carrier, shared by the same conduits.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub carrier: &'static str,
    /// 'x', 'y' or 'z'
    pub axis: char,
    pub a: V3,
    pub b: V3,
    pub mount: &'static str,
    /// for 'wall': the way from the wall into the room (x, z)
    pub n: Option<[f64; 2]>,
    /// for 'port': the point on the machine
    pub face: Option<V3>,
    pub off: f64,
    pub members: Vec<String>,
    /// the map's room index, -1 for none
    pub room: i64,
}

/// Every conduit of one map.
#[derive(Clone, Debug, PartialEq)]
pub struct Conduits {
    pub list: Vec<Conduit>,
    pub runs: Vec<Run>,
}

impl Conduits {
    /// The conduit laid for this key, if any.
    pub fn by_key(&self, key: &str) -> Option<&Conduit> {
        self.list.iter().find(|c| c.key == key)
    }
}

static CACHE: LazyLock<Mutex<HashMap<String, Arc<Conduits>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The route hints for a map, from its data (only the ship has data).
pub fn hints_for(map: &ShipMap) -> Value {
    if map.name == "ship" {
        crate::map::SHIP
            .get("conduits")
            .and_then(|c| c.get("hints"))
            .cloned()
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    }
}

/// The lines to lay for a map and the systems' links: every link, then every lock's hold on its door.
pub fn lines_for(map: &ShipMap, links: &[LinkInfo]) -> Vec<LinkIn> {
    let mut list: Vec<LinkIn> = links
        .iter()
        .enumerate()
        .map(|(i, l)| LinkIn {
            key: format!("{i}:{}>{}", l.from, l.to),
            link: Some(i),
            from: l.from.clone(),
            to: l.to.clone(),
            flow: l.flow.clone(),
        })
        .collect();
    for d in &map.doors {
        if let Some(lock) = &d.lock
            && !lock.node.is_empty()
        {
            list.push(LinkIn {
                key: format!("hold:{}", d.id),
                link: None,
                from: lock.node.clone(),
                to: d.id.clone(),
                flow: "hold".into(),
            });
        }
    }
    list
}

/// The laid conduits for a map and the systems' links, cached per map and link set.
pub fn conduits_for(map: &ShipMap, links: &[LinkInfo]) -> Arc<Conduits> {
    let list = lines_for(map, links);
    let tag = format!(
        "{}|{}",
        map.name,
        list.iter()
            .map(|l| format!("{}{}", l.key, l.flow))
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(tag)
        .or_insert_with(|| Arc::new(lay_conduits(map, &list, &hints_for(map))))
        .clone()
}

// ================================================================ laying them
#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: f64,
    z0: f64,
    x1: f64,
    z1: f64,
}

/// A piece's door, as the JS had it: never set (ports, risers), set to nothing, or a door (index in map.doors).
/// Pieces only merge when this matches exactly, as the JS compared undefined, null and ids.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DoorTag {
    Unset,
    Null,
    Id(usize),
}

/// One straight piece while laying.
#[derive(Clone, Debug)]
struct Piece {
    a: V3,
    b: V3,
    kind: &'static str,
    room: Option<usize>,
    face: Option<V3>,
    n: Option<[f64; 2]>,
    door: DoorTag,
}

struct Laid {
    carrier: &'static str,
    cells: Vec<usize>,
    a: Rect,
    b: Rect,
}

/// The least-cost search's open list: a binary heap on [f, state], ties broken by the state, exactly as the JS one.
struct Heap(Vec<(f64, usize)>);
impl Heap {
    fn push(&mut self, f: f64, s: usize) {
        let h = &mut self.0;
        h.push((f, s));
        let mut i = h.len() - 1;
        while i > 0 {
            let p = (i - 1) >> 1;
            if h[p].0 < h[i].0 || (h[p].0 == h[i].0 && h[p].1 <= h[i].1) {
                break;
            }
            h.swap(p, i);
            i = p;
        }
    }
    fn less(&self, a: usize, b: usize) -> bool {
        let h = &self.0;
        h[a].0 < h[b].0 || (h[a].0 == h[b].0 && h[a].1 < h[b].1)
    }
    fn pop(&mut self) -> (f64, usize) {
        let top = self.0[0];
        let last = self.0.pop().unwrap();
        if !self.0.is_empty() {
            self.0[0] = last;
            let mut i = 0;
            loop {
                let l = i * 2 + 1;
                let r = l + 1;
                let mut m = i;
                if l < self.0.len() && self.less(l, m) {
                    m = l;
                }
                if r < self.0.len() && self.less(r, m) {
                    m = r;
                }
                if m == i {
                    break;
                }
                self.0.swap(m, i);
                i = m;
            }
        }
        top
    }
}

fn p3(x: f64, y: f64, z: f64) -> V3 {
    V3::new(r3(x), r3(y), r3(z))
}
fn clampf(v: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(v))
}
fn sign(v: f64) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}
fn comp(p: V3, axis: char) -> f64 {
    match axis {
        'x' => p.x,
        'y' => p.y,
        _ => p.z,
    }
}

/// Lays every line on the map: the cheapest way for each, then each conduit's shape, then the runs to build.
pub fn lay_conduits(map: &ShipMap, links: &[LinkIn], hints: &Value) -> Conduits {
    let (nx, nz, gx, gz, g) = (map.nx, map.nz, map.gx, map.gz, map.cell);
    let kind = &map.kind;
    let n_cells = nx * nz;
    let mut block = vec![0u8; n_cells];
    let mut wd = vec![255u8; n_cells]; // cells to the nearest wall
    let mut occ = [
        vec![0u8; n_cells],
        vec![0u8; n_cells],
        vec![0u8; n_cells],
        vec![0u8; n_cells],
    ];
    let mut queue = Vec::new();
    for k in 0..n_cells {
        block[k] = (kind[k] == OUT || kind[k] == MACHINE) as u8;
        if kind[k] == WALL || kind[k] == OUT {
            wd[k] = 0;
            queue.push(k);
        }
    }
    const DX: [i64; 4] = [1, -1, 0, 0];
    const DZ: [i64; 4] = [0, 0, 1, -1];
    const BACK: [usize; 4] = [1, 0, 3, 2];
    let mut q = 0;
    while q < queue.len() {
        let k = queue[q];
        q += 1;
        let (i, j) = ((k % nx) as i64, (k / nx) as i64);
        for d in 0..4 {
            let (u, w) = (i + DX[d], j + DZ[d]);
            if u < 0 || w < 0 || u >= nx as i64 || w >= nz as i64 {
                continue;
            }
            let n = (u + w * nx as i64) as usize;
            if wd[n] as i32 > wd[k] as i32 + 1 {
                wd[n] = wd[k] + 1;
                queue.push(n);
            }
        }
    }
    let centre = |k: usize| (gx + ((k % nx) as f64 + 0.5) * g, gz + ((k / nx) as f64 + 0.5) * g);
    let cell_at = |x: f64, z: f64| {
        let i = ((x - gx) / g).floor().clamp(0.0, nx as f64 - 1.0) as usize;
        let j = ((z - gz) / g).floor().clamp(0.0, nz as f64 - 1.0) as usize;
        i + j * nx
    };
    // outside the grid counts as not solid, as the JS read undefined there
    let solid = |k: i64| k >= 0 && (k as usize) < n_cells && (kind[k as usize] == WALL || kind[k as usize] == OUT);
    // a door's cells are crossed straight, along the way through the door, never along the threshold
    let door_axis = |k: usize| -> i32 {
        if kind[k] == DOOR {
            if map.doors[map.door_of[k] as usize].n.x.abs() > 0.5 {
                0
            } else {
                1
            }
        } else {
            -1
        }
    };
    // free cells right beside a box (not at its corners), within reach of it
    let beside = |b: Rect| -> Vec<usize> {
        let mut out = Vec::new();
        for k in 0..n_cells {
            if block[k] != 0 || kind[k] == WALL {
                continue;
            }
            let (cx, cz) = centre(k);
            let in_x = cx > b.x0 && cx < b.x1;
            let in_z = cz > b.z0 && cz < b.z1;
            let dx = (b.x0 - cx).max(cx - b.x1);
            let dz = (b.z0 - cz).max(cz - b.z1);
            if (in_x && dz > 0.0 && dz < 0.8) || (in_z && dx > 0.0 && dx < 0.8) {
                out.push(k);
            }
        }
        out
    };
    // a bodiless line: a little off the wall, as the overlay always drew it
    const HUG: [f64; 5] = [0.0, 0.4, 0.0, 0.3, 1.1];

    // The cheapest way between two sets of cells. A body runs best right against a wall, less well in a floor
    // channel; cables seek each other's trays, pipes and belts keep their own lane, different carriers keep apart.
    let search = |occ: &[Vec<u8>; 4], starts: &[usize], goal: &[bool], b: Rect, carrier: usize| -> Option<Vec<usize>> {
        let s_n = n_cells * 5;
        let mut cost = vec![f64::INFINITY; s_n];
        let mut prev = vec![-1i64; s_n];
        let mut heap = Heap(Vec::new());
        let body = carrier != 3;
        let h = |k: usize| {
            let (cx, cz) = centre(k);
            0.35 * (0.0f64
                .max(((0.0f64).max(b.x0 - cx).max(cx - b.x1) + (0.0f64).max(b.z0 - cz).max(cz - b.z1)) / g - 1.6))
        };
        for &k in starts {
            cost[k * 5 + 4] = 0.0;
            heap.push(h(k), k * 5 + 4);
        }
        let mut end: i64 = -1;
        while !heap.0.is_empty() {
            let (f, s) = heap.pop();
            let k = s / 5;
            let dir = s % 5;
            let c = cost[s];
            if f - h(k) > c + 1e-9 {
                continue;
            }
            if goal[k] {
                end = s as i64;
                break;
            }
            let (i, j) = ((k % nx) as i64, (k / nx) as i64);
            for d in 0..4 {
                if dir < 4 && d == BACK[dir] {
                    continue;
                }
                if dir < 4 && d != dir && kind[k] == WALL {
                    continue; // straight through a wall, never along inside it
                }
                let (u, w) = (i + DX[d], j + DZ[d]);
                if u < 0 || w < 0 || u >= nx as i64 || w >= nz as i64 {
                    continue;
                }
                let n = (u + w * nx as i64) as usize;
                if block[n] != 0 {
                    continue;
                }
                let ax = if d < 2 { 0 } else { 1 };
                if (door_axis(n) >= 0 && door_axis(n) != ax) || (door_axis(k) >= 0 && door_axis(k) != ax) {
                    continue;
                }
                let mut step =
                    1.0 + if kind[n] == WALL { 40.0 } else { 0.0 } + if dir < 4 && d != dir { 3.0 } else { 0.0 };
                if !body {
                    step += HUG[(wd[n] as usize).min(4)] + occ[3][n] as f64 * 3.0;
                } else {
                    step += if wd[n] == 1 {
                        0.0
                    } else if wd[n] == 2 {
                        1.2
                    } else {
                        2.5
                    };
                    let mine = occ[carrier][n];
                    let other = (0..3).any(|c| c != carrier && occ[c][n] != 0);
                    if other {
                        step += 6.0;
                    }
                    if mine != 0 {
                        step += if carrier == 1 { -0.6 } else { 4.0 };
                    }
                }
                let t = n * 5 + d;
                if c + step < cost[t] - 1e-9 {
                    cost[t] = c + step;
                    prev[t] = s as i64;
                    heap.push(c + step + h(n), t);
                }
            }
        }
        if end < 0 {
            return None;
        }
        let mut cells = Vec::new();
        let mut s = end;
        while s >= 0 {
            cells.push(s as usize / 5);
            s = prev[s as usize];
        }
        cells.reverse();
        Some(cells)
    };

    let spot = |id: &str| -> Option<Rect> {
        if let Some(m) = map.machines.iter().find(|m| m.id == id) {
            return Some(Rect {
                x0: m.bx.x0,
                z0: m.bx.z0,
                x1: m.bx.x1,
                z1: m.bx.z1,
            });
        }
        map.doors.iter().find(|d| d.id == id).map(|d| {
            let [x0, z0, x1, z1] = d.rect;
            Rect { x0, z0, x1, z1 }
        })
    };
    let route = |occ: &[Vec<u8>; 4], a: Rect, b: Rect, carrier: usize, via: &[[f64; 2]]| -> Option<Vec<usize>> {
        let mut starts = beside(a);
        let mut cells: Vec<usize> = Vec::new();
        if starts.is_empty() {
            return None;
        }
        let mut stops: Vec<(Vec<usize>, Rect)> = via
            .iter()
            .map(|&[x, z]| {
                (
                    vec![cell_at(x, z)],
                    Rect {
                        x0: x,
                        x1: x,
                        z0: z,
                        z1: z,
                    },
                )
            })
            .collect();
        stops.push((beside(b), b));
        for (goal, bx) in stops {
            if goal.is_empty() {
                return None;
            }
            let mut set = vec![false; n_cells];
            for k in goal {
                set[k] = true;
            }
            let part = search(occ, &starts, &set, bx, carrier)?;
            if cells.is_empty() {
                cells = part.clone();
            } else {
                cells.extend_from_slice(&part[1..]);
            }
            starts = vec![*part.last().unwrap()];
        }
        Some(cells)
    };

    // cables first, so the breaker's trays are laid and the rest keeps clear of them; bodiless lines last
    let rank = |l: &LinkIn| match carrier_of(&l.flow) {
        Some("tray") => 0,
        Some("pipe") => 1,
        Some("belt") => 2,
        _ => 3,
    };
    let mut order: Vec<usize> = (0..links.len()).collect();
    order.sort_by(|&a, &b| rank(&links[a]).cmp(&rank(&links[b])).then(a.cmp(&b)));
    let mut out: Vec<Option<Laid>> = (0..links.len()).map(|_| None).collect();
    for i in order {
        let l = &links[i];
        let carrier = carrier_of(&l.flow).unwrap_or("none");
        let (Some(a), Some(b)) = (spot(&l.from), spot(&l.to)) else {
            continue;
        };
        let via: Vec<[f64; 2]> = hints
            .get(format!("{}>{}", l.from, l.to))
            .and_then(|h| h.get("via"))
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
                    .collect()
            })
            .unwrap_or_default();
        let ci = carrier_index(carrier);
        let Some(cells) = route(&occ, a, b, ci, &via) else {
            continue;
        };
        for &k in &cells {
            occ[ci][k] = (occ[ci][k] + 1).min(250);
        }
        out[i] = Some(Laid { carrier, cells, a, b });
    }

    // ---- each conduit's shape: unit steps between cell centres, with a mount and a height each
    let mut list: Vec<Conduit> = Vec::new();
    let mut pieces: Vec<(&'static str, String, Piece)> = Vec::new(); // carrier, conduit id, piece
    let room_of = |x: f64, z: f64| -> Option<usize> {
        if map.rooms.is_empty() {
            None
        } else {
            Some(map.near_room(x, z))
        }
    };
    // where a step from cell k to cell n runs: through a wall, through a doorway, along a wall, or across the floor
    let mount_of = |k: usize, n: usize, ax: i32| -> (&'static str, Option<usize>, Option<[f64; 2]>) {
        if kind[k] == WALL || kind[n] == WALL {
            return ("through", None, None);
        }
        if kind[k] == DOOR || kind[n] == DOOR {
            let c = if kind[k] == DOOR { k } else { n };
            return ("door", Some(map.door_of[c] as usize), None);
        }
        // the same wall on one side of both cells: run along it
        for s in [1i64, -1] {
            let side = |c: usize| {
                if ax == 0 {
                    c as i64 + s * nx as i64
                } else {
                    c as i64 + s
                }
            };
            if solid(side(k)) && solid(side(n)) {
                let nn = if ax == 0 { [0.0, -s as f64] } else { [-s as f64, 0.0] };
                return ("wall", None, Some(nn));
            }
        }
        ("floor", None, None)
    };
    for (li, o) in out.iter().enumerate() {
        let Some(o) = o else { continue };
        let l = &links[li];
        let carrier = o.carrier;
        let cells = &o.cells;
        let id = format!("c{li}");
        let mut segs: Vec<Piece> = Vec::new();
        let add = |segs: &mut Vec<Piece>, p: Piece| {
            if (p.a.x - p.b.x).abs() + (p.a.y - p.b.y).abs() + (p.a.z - p.b.z).abs() < 1e-6 {
                return;
            }
            segs.push(p);
        };
        let near = |b: Rect, x: f64, z: f64| (clampf(x, b.x0, b.x1), clampf(z, b.z0, b.z1));
        // the port on the first machine, the stub to the first cell
        let (c0x, c0z) = centre(cells[0]);
        let (s0x, s0z) = near(o.a, c0x, c0z);
        let port = height(carrier, "port");
        let mut y = port;
        add(
            &mut segs,
            Piece {
                a: p3(s0x, y, s0z),
                b: p3(c0x, y, c0z),
                kind: "port",
                room: room_of(c0x, c0z),
                face: Some(p3(s0x, y, s0z)),
                n: None,
                door: DoorTag::Unset,
            },
        );
        for q in 0..cells.len().saturating_sub(1) {
            let (k, n) = (cells[q], cells[q + 1]);
            let ax = if (n as i64 - k as i64).abs() == 1 { 0 } else { 1 };
            let (mount, door, nn) = mount_of(k, n, ax);
            let (ax_, az_) = centre(k);
            let (bx_, bz_) = centre(n);
            let h = if carrier == "none" { 0.0 } else { height(carrier, mount) };
            let mid = ((ax_ + bx_) / 2.0, (az_ + bz_) / 2.0);
            let room = if door.is_some() { None } else { room_of(mid.0, mid.1) };
            if h != y {
                add(
                    &mut segs,
                    Piece {
                        a: p3(ax_, y, az_),
                        b: p3(ax_, h, az_),
                        kind: "riser",
                        room: room_of(ax_, az_),
                        face: None,
                        n: None,
                        door: DoorTag::Unset,
                    },
                );
            }
            y = h;
            add(
                &mut segs,
                Piece {
                    a: p3(ax_, y, az_),
                    b: p3(bx_, y, bz_),
                    kind: mount,
                    room,
                    face: None,
                    n: nn,
                    door: door.map_or(DoorTag::Null, DoorTag::Id),
                },
            );
        }
        let (clx, clz) = centre(*cells.last().unwrap());
        let (ex, ez) = near(o.b, clx, clz);
        if port != y {
            add(
                &mut segs,
                Piece {
                    a: p3(clx, y, clz),
                    b: p3(clx, port, clz),
                    kind: "riser",
                    room: room_of(clx, clz),
                    face: None,
                    n: None,
                    door: DoorTag::Unset,
                },
            );
        }
        add(
            &mut segs,
            Piece {
                a: p3(clx, port, clz),
                b: p3(ex, port, ez),
                kind: "port",
                room: room_of(clx, clz),
                face: Some(p3(ex, port, ez)),
                n: None,
                door: DoorTag::Unset,
            },
        );
        // hug the wall: a piece on a wall sits nearer to it than the cell's middle, and the joints follow
        if let Some(gap) = wall_gap(carrier) {
            let half = g / 2.0;
            let mut sh: Vec<Option<(f64, f64)>> = segs
                .iter()
                .map(|s| match (s.kind, s.n) {
                    ("wall", Some(n)) => Some((-n[0] * (half - gap), -n[1] * (half - gap))),
                    _ => None,
                })
                .collect();
            // a riser takes the shift of the wall piece it leaves or meets
            for i in 0..segs.len() {
                if segs[i].kind != "riser" {
                    continue;
                }
                let w = [i as i64 - 1, i as i64 + 1]
                    .into_iter()
                    .find(|&j| j >= 0 && (j as usize) < segs.len() && segs[j as usize].kind == "wall");
                if let Some(w) = w {
                    sh[i] = sh[w as usize];
                }
            }
            let mut moved: Vec<Piece> = segs
                .iter()
                .zip(&sh)
                .map(|(s, d)| {
                    let (dx, dz) = d.unwrap_or((0.0, 0.0));
                    Piece {
                        a: p3(s.a.x + dx, s.a.y, s.a.z + dz),
                        b: p3(s.b.x + dx, s.b.y, s.b.z + dz),
                        ..s.clone()
                    }
                })
                .collect();
            let flat = |s: &Piece| (s.a.y - s.b.y).abs() < 1e-6;
            let axis_of = |s: &Piece| if (s.b.x - s.a.x).abs() > 1e-6 { 'x' } else { 'z' };
            let same = |p: V3, q: V3| (p.x - q.x).abs() + (p.y - q.y).abs() + (p.z - q.z).abs() < 1e-6;
            let mut joined: Vec<Piece> = Vec::new();
            for i in 0..moved.len() {
                let s = moved[i].clone();
                joined.push(s.clone());
                let Some(t) = moved.get(i + 1).cloned() else { continue };
                if same(s.b, t.a) {
                    continue;
                }
                if flat(&s) && flat(&t) && axis_of(&s) != axis_of(&t) {
                    // a corner: the two lines meet where they cross
                    let j = if axis_of(&s) == 'x' {
                        p3(t.a.x, s.b.y, s.b.z)
                    } else {
                        p3(s.b.x, s.b.y, t.a.z)
                    };
                    joined.last_mut().unwrap().b = j;
                    moved[i + 1].a = j;
                    continue;
                }
                // else a short jog between them, one way at a time
                let mut p = s.b;
                for ax in ['x', 'z'] {
                    if (comp(t.a, ax) - comp(p, ax)).abs() > 1e-6 {
                        let qp = p3(
                            if ax == 'x' { t.a.x } else { p.x },
                            p.y,
                            if ax == 'z' { t.a.z } else { p.z },
                        );
                        joined.push(Piece {
                            kind: if t.kind == "riser" || t.kind == "port" {
                                s.kind
                            } else {
                                t.kind
                            },
                            a: p,
                            b: qp,
                            face: None,
                            ..t.clone()
                        });
                        p = qp;
                    }
                }
            }
            segs = joined;
        }
        // the unit pieces, for building; then the conduit's own straight pieces, merged
        for s in &segs {
            pieces.push((carrier, id.clone(), s.clone()));
        }
        let dir = |v: &Piece| {
            (
                sign(r3(v.b.x - v.a.x)),
                sign(r3(v.b.y - v.a.y)),
                sign(r3(v.b.z - v.a.z)),
            )
        };
        let mut merged: Vec<Piece> = Vec::new();
        for s in &segs {
            if let Some(t) = merged.last_mut()
                && t.kind == s.kind
                && dir(t) == dir(s)
                && t.room == s.room
                && t.door == s.door
            {
                t.b = s.b;
            } else {
                merged.push(s.clone());
            }
        }
        let mut pts = Vec::new();
        if let Some(m) = merged.first() {
            pts.push(m.a);
        }
        pts.extend(merged.iter().map(|s| s.b));
        list.push(Conduit {
            id: id.clone(),
            key: l.key.clone(),
            link: l.link,
            from: l.from.clone(),
            to: l.to.clone(),
            flow: l.flow.clone(),
            carrier: if carrier == "none" { None } else { Some(carrier) },
            top: top(carrier),
            pts,
            segs: merged
                .iter()
                .enumerate()
                .map(|(i, s)| Seg {
                    id: format!("{id}.{i}"),
                    conduit: id.clone(),
                    i,
                    a: s.a,
                    b: s.b,
                    kind: s.kind,
                    room: match s.door {
                        DoorTag::Id(d) => Some(map.doors[d].id.clone()),
                        _ => s.room.map(|r| map.rooms[r].id.clone()),
                    },
                    len: r3(((s.b.x - s.a.x).powi(2) + (s.b.y - s.a.y).powi(2) + (s.b.z - s.a.z).powi(2)).sqrt()),
                })
                .collect(),
        });
    }

    // ---- runs: the unit pieces of bodies, bundled (one tray for many cables) and merged into straight runs
    let place_key = |p: &Piece| {
        let (lo, hi) = if p.a.x + p.a.y + p.a.z <= p.b.x + p.b.y + p.b.z {
            (p.a, p.b)
        } else {
            (p.b, p.a)
        };
        format!(
            "{},{},{}|{},{},{}",
            js_num(lo.x),
            js_num(lo.y),
            js_num(lo.z),
            js_num(hi.x),
            js_num(hi.y),
            js_num(hi.z)
        )
    };
    let mut places: Vec<(String, Vec<usize>)> = Vec::new();
    let mut place_at: HashMap<String, usize> = HashMap::new();
    for (k, (carrier, _, p)) in pieces.iter().enumerate() {
        if *carrier == "none" {
            continue;
        }
        let key = place_key(p);
        let at = *place_at.entry(key.clone()).or_insert_with(|| {
            places.push((key, Vec::new()));
            places.len() - 1
        });
        places[at].1.push(k);
    }
    struct Lane {
        carrier: &'static str,
        members: Vec<String>,
        p: usize,
    }
    let mut units: Vec<Run> = Vec::new();
    for (key, ps) in &places {
        // lanes in this place: one tray holds every cable; each pipe and belt is its own
        let mut lanes: Vec<Lane> = Vec::new();
        for &k in ps {
            let (carrier, conduit, _) = &pieces[k];
            let lane = if *carrier == "tray" {
                lanes.iter_mut().find(|q| q.carrier == "tray")
            } else {
                None
            };
            if let Some(lane) = lane {
                if !lane.members.contains(conduit) {
                    lane.members.push(conduit.clone());
                }
            } else {
                lanes.push(Lane {
                    carrier,
                    members: vec![conduit.clone()],
                    p: k,
                });
            }
        }
        lanes.sort_by(|a, b| a.carrier.cmp(b.carrier).then_with(|| a.members[0].cmp(&b.members[0])));
        let count = lanes.len();
        let lo: Vec<f64> = key
            .split('|')
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        for (i, q) in lanes.iter_mut().enumerate() {
            let p = &pieces[q.p].2;
            let a = V3::new(lo[0], lo[1], lo[2]);
            let b = if r3(a.x) == r3(p.a.x) && r3(a.y) == r3(p.a.y) && r3(a.z) == r3(p.a.z) {
                p.b
            } else {
                p.a
            };
            let axis = if (b.y - a.y).abs() > 1e-6 {
                'y'
            } else if (b.x - a.x).abs() > 1e-6 {
                'x'
            } else {
                'z'
            };
            q.members.sort_by_key(|u| u[1..].parse::<i64>().unwrap_or(0));
            units.push(Run {
                carrier: q.carrier,
                axis,
                a,
                b,
                mount: p.kind,
                n: p.n,
                face: p.face,
                off: if count > 1 {
                    r3((i as f64 - (count as f64 - 1.0) / 2.0) * LANE)
                } else {
                    0.0
                },
                members: q.members.clone(),
                room: match (p.room, p.door) {
                    (Some(r), _) => map.rooms[r].i as i64,
                    (None, DoorTag::Id(d)) => map.doors[d].rooms[0] as i64,
                    _ => -1,
                },
            });
        }
    }
    // merge units that continue each other: same carrier, line, mount, shift and members
    let line = |u: &Run| {
        [
            u.carrier.to_string(),
            u.axis.to_string(),
            u.mount.to_string(),
            js_num(u.off),
            u.n.map_or("-".into(), |n| format!("{},{}", js_num(n[0]), js_num(n[1]))),
            u.members.join("+"),
            match u.axis {
                'x' => format!("{},{}", js_num(u.a.y), js_num(u.a.z)),
                'z' => format!("{},{}", js_num(u.a.x), js_num(u.a.y)),
                _ => format!("{},{}", js_num(u.a.x), js_num(u.a.z)),
            },
        ]
        .join("|")
    };
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut group_at: HashMap<String, usize> = HashMap::new();
    for (k, u) in units.iter().enumerate() {
        let key = line(u);
        let at = *group_at.entry(key.clone()).or_insert_with(|| {
            groups.push((key, Vec::new()));
            groups.len() - 1
        });
        groups[at].1.push(k);
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    let mut runs: Vec<Run> = Vec::new();
    for (_, mut us) in groups {
        us.sort_by(|&u, &v| {
            comp(units[u].a, units[u].axis)
                .partial_cmp(&comp(units[v].a, units[v].axis))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut cur: Option<usize> = None; // index in runs
        for u in us {
            let u = &units[u];
            if let Some(c) = cur
                && (comp(runs[c].b, runs[c].axis) - comp(u.a, u.axis)).abs() < 1e-6
                && u.mount != "port"
            {
                runs[c].b = u.b;
            } else {
                runs.push(u.clone());
                cur = Some(runs.len() - 1);
            }
        }
    }
    Conduits { list, runs }
}
