//! The ship as space: rooms, doors and machines read from plain data (data/rooms.json), and what the fight needs from
//! them (src/map.js). The simulation turns the walls and machines into fixed bodies; the view draws them; the page in a
//! shared game builds the same map from the same file, so nothing static ever travels over the network.
//!   room_at(x, z)              the room a point stands in (None in a doorway or outside)
//!   route(from, to, r, keys)   the next point to walk toward, through the doors (keys open locked doors)
//!   clear(a, b, r, keys)       can a body of radius r walk straight from a to b?
//!   ray(from, dir, len)        the first wall, machine or shut door along a line: { t, p, n }
//!   free(p, r)                 moves p out of walls and machines, to the nearest spot with room for radius r
//!   set_locked(id, on)         shuts or opens a locked door (the simulation also adds or removes its body: use
//!                              Sim::lock / Sim::unlock)
//! Walls come from a grid: every cell that is not floor or doorway but lies within 'wall' metres of one is wall.
//! So any set of rectangles a person or a generator writes gets closed walls, with gaps only where a door is.
//! Important machines are protected by the layout itself: sealed side rooms (part_of), see-through walls (glass), locked
//! doors and guard posts. Which doors are shut is the only thing here that changes during a game; every game builds its
//! own map.
//!
//! Rooms, doors and machines refer to each other by index (`Door::rooms`, `Room::doors`), where the JS held objects.
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use rapier3d::prelude::ColliderHandle;
use serde_json::Value;

use crate::math::V3;

/// The ship's rooms as data, built into the executable.
pub static SHIP: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../data/rooms.json")).expect("data/rooms.json"));

const OUT: u8 = 0;
const FLOOR: u8 = 1;
const DOOR: u8 = 2;
const WALL: u8 = 3;
const MACHINE: u8 = 4;
/// the distance field stops counting here (metres)
const FAR: f64 = 4.0;
const DEG: f64 = PI / 180.0;

/// What a solid box belongs to, so a hit can be traced back to it (the JS compared box objects).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxOf {
    Wall,
    /// index in ShipMap::machines
    Machine(usize),
    /// index in ShipMap::props
    Prop(usize),
    /// index in ShipMap::doors
    Door(usize),
    Room(usize),
    Other,
}

/// An axis-aligned box: { x0, x1, y0, y1, z0, z1 }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub x0: f64,
    pub y0: f64,
    pub z0: f64,
    pub x1: f64,
    pub y1: f64,
    pub z1: f64,
    pub of: BoxOf,
}

/// A spot from the data: where something starts, and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub i: usize,
    pub id: String,
    pub name: String,
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
    pub floor: f64,
    pub height: f64,
    pub part_of: Option<String>,
    /// how it looks, for the view: the style's id, and the style's data
    pub style_id: Option<String>,
    pub style: Option<Value>,
    pub glass: bool,
    /// there is air to breathe and to carry lightning (`"air": false` in the data starts it vented). Game state, like
    /// a shut door: venting a room changes it.
    pub air: bool,
    /// indices in ShipMap::doors
    pub doors: Vec<usize>,
    pub players: Vec<Spot>,
    pub robots: Vec<Spot>,
    pub giant: Vec<Spot>,
}

/// What holds a locked door: { kind: 'power', node }: shut while that systems node works (the sim opens it; ship.rs).
#[derive(Clone, Debug, PartialEq)]
pub struct Lock {
    pub kind: String,
    pub node: String,
}

#[derive(Clone, Debug)]
pub struct Door {
    pub id: String,
    /// indices in ShipMap::rooms
    pub rooms: [usize; 2],
    pub at: V3,
    pub width: f64,
    /// the way from rooms[0] into rooms[1]
    pub n: V3,
    /// [x0, z0, x1, z1]
    pub rect: [f64; 4],
    pub lock: Option<Lock>,
    pub locked: bool,
    pub bx: Box3,
}

/// A machine (or a prop: the same, with no id): a box on the floor, turned only in quarter turns.
#[derive(Clone, Debug)]
pub struct Machine {
    pub id: String,
    pub kind: String,
    pub room: String,
    pub p: V3,
    pub size: [f64; 3],
    pub yaw: f64,
    pub bx: Box3,
    /// its fixed collider, once the simulation has built it (Sim::machines)
    pub col: Option<ColliderHandle>,
}

/// A guard post: robots stationed in front of a protected machine's door.
#[derive(Clone, Debug)]
pub struct Guard {
    pub machine: String,
    pub room: String,
    pub x: f64,
    pub z: f64,
    pub count: usize,
}

/// Which room a wall panel closes, and the way out of that room.
#[derive(Clone, Copy, Debug)]
pub struct PanelSide {
    pub room: usize,
    pub nx: f64,
    pub nz: f64,
}

/// A wall panel for drawing: no longer than about 2 m.
#[derive(Clone, Debug)]
pub struct Panel {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub h: f64,
    pub sides: Vec<PanelSide>,
}

/// One door on a way: the door, the room past it, which way that is, and points just before and just past it.
#[derive(Clone, Copy, Debug)]
pub struct Leg {
    pub door: usize,
    pub into: usize,
    pub side: V3,
    pub near: V3,
    pub far: V3,
}

/// The answer of `route`: where to walk now; direct when the way is clear or both ends share a room; stuck when only a
/// door too narrow for the walker leads there and it is sent to wait a little short of it.
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub p: V3,
    pub direct: bool,
    pub stuck: bool,
}

/// The first solid along a line: how far, where, the face's normal, and the box (None for solids that are not boxes,
/// as in the deep room).
#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub t: f64,
    pub p: V3,
    pub n: V3,
    pub bx: Option<Box3>,
}

#[derive(Clone, Debug)]
pub struct ShipMap {
    pub name: String,
    pub cell: f64,
    pub wall: f64,
    pub rooms: Vec<Room>,
    pub by_id: BTreeMap<String, usize>,
    pub doors: Vec<Door>,
    /// in data order (JS Map order)
    pub machines: Vec<Machine>,
    pub props: Vec<Machine>,
    pub guards: Vec<Guard>,
    pub gx: f64,
    pub gz: f64,
    pub nx: usize,
    pub nz: usize,
    pub kind: Vec<u8>,
    pub door_of: Vec<i8>,
    pub walls: Vec<Box3>,
    /// walls, machines and props: what never moves
    pub fixed: Vec<Box3>,
    pub panels: Vec<Panel>,
    /// free room around each cell (m): 0 inside anything solid
    pub room: Vec<f32>,
    /// fixed boxes and shut doors
    pub solids: Vec<Box3>,
}

fn num(v: &Value, k: &str, or: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(or)
}
fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn nums(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_default()
}

impl ShipMap {
    pub fn new(data: &Value, name: &str) -> Result<ShipMap, String> {
        let g = num(data, "grid", 0.5);
        let t = num(data, "wall", 1.0);
        let styles = data.get("styles").cloned().unwrap_or(Value::Null);
        let rooms_data = data["rooms"].as_array().ok_or("rooms.json: no rooms")?;
        let mut rooms = Vec::new();
        for (i, r) in rooms_data.iter().enumerate() {
            let rect = nums(&r["rect"]);
            let s = r.get("spawns").cloned().unwrap_or(Value::Null);
            let pts = |k: &str| -> Vec<Spot> {
                s.get(k)
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|p| {
                                let p = nums(p);
                                Spot {
                                    x: p[0],
                                    z: p[1],
                                    yaw: p.get(2).copied().unwrap_or(0.0) * DEG,
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let style_id = r.get("style").and_then(Value::as_str).map(str::to_string);
            let style = style_id.as_ref().and_then(|id| styles.get(id)).cloned();
            rooms.push(Room {
                i,
                id: text(r, "id"),
                name: text(r, "name"),
                x0: rect[0],
                z0: rect[1],
                x1: rect[2],
                z1: rect[3],
                floor: num(r, "floor", 0.0),
                height: r
                    .get("height")
                    .and_then(Value::as_f64)
                    .filter(|&h| h != 0.0)
                    .unwrap_or(6.0),
                part_of: r.get("part_of").and_then(Value::as_str).map(str::to_string),
                style_id: if style.is_some() { style_id } else { None },
                style,
                glass: r.get("glass").and_then(Value::as_bool).unwrap_or(false),
                air: r.get("air").and_then(Value::as_bool).unwrap_or(true),
                doors: Vec::new(),
                players: pts("players"),
                robots: pts("robots"),
                giant: pts("giant"),
            });
        }
        for r in &rooms {
            if r.floor != 0.0 {
                eprintln!(
                    "room {}: floor heights other than 0 are not supported yet; drawn at 0",
                    r.id
                );
            }
        }
        let by_id: BTreeMap<String, usize> = rooms.iter().map(|r| (r.id.clone(), r.i)).collect();
        // a door is the gap between two rooms that face each other, as wide as given, as deep as the wall between them
        let mut doors = Vec::new();
        for d in data["doors"].as_array().ok_or("rooms.json: no doors")? {
            let id = text(d, "id");
            let names = d["rooms"].as_array().ok_or(format!("door {id}: no rooms"))?;
            let find = |k: usize| names.get(k).and_then(Value::as_str).and_then(|n| by_id.get(n)).copied();
            let (Some(ai), Some(bi)) = (find(0), find(1)) else {
                return Err(format!("door {id}: unknown room"));
            };
            let (a, b) = (&rooms[ai], &rooms[bi]);
            let at = nums(&d["at"]);
            let (x, z) = (at[0], at[1]);
            let width = num(d, "width", 0.0);
            let h = width / 2.0;
            let (rect, n); // n: the way from a into b
            if a.z1 <= b.z0 || b.z1 <= a.z0 {
                let s = if a.z1 <= b.z0 { 1.0 } else { -1.0 };
                rect = [
                    x - h,
                    if s > 0.0 { a.z1 } else { b.z1 },
                    x + h,
                    if s > 0.0 { b.z0 } else { a.z0 },
                ];
                n = V3::new(0.0, 0.0, s);
                if x - h < a.x0.max(b.x0) || x + h > a.x1.min(b.x1) {
                    return Err(format!("door {id} runs past a wall"));
                }
            } else if a.x1 <= b.x0 || b.x1 <= a.x0 {
                let s = if a.x1 <= b.x0 { 1.0 } else { -1.0 };
                rect = [
                    if s > 0.0 { a.x1 } else { b.x1 },
                    z - h,
                    if s > 0.0 { b.x0 } else { a.x0 },
                    z + h,
                ];
                n = V3::new(s, 0.0, 0.0);
                if z - h < a.z0.max(b.z0) || z + h > a.z1.min(b.z1) {
                    return Err(format!("door {id} runs past a wall"));
                }
            } else {
                return Err(format!("door {id}: its rooms overlap"));
            }
            let lock = d.get("lock").filter(|l| l.is_object()).map(|l| Lock {
                kind: text(l, "kind"),
                node: text(l, "node"),
            });
            let k = doors.len();
            doors.push(Door {
                id,
                rooms: [ai, bi],
                at: V3::new(x, 0.0, z),
                width,
                n,
                rect,
                locked: lock.is_some(),
                lock,
                bx: Box3 {
                    x0: rect[0],
                    z0: rect[1],
                    x1: rect[2],
                    z1: rect[3],
                    y0: -0.5,
                    y1: a.height.max(b.height),
                    of: BoxOf::Door(k),
                },
            });
            rooms[ai].doors.push(k);
            rooms[bi].doors.push(k);
        }
        // machines: a box on the floor, turned only in quarter turns. Props (crate stacks and the like) are the same,
        // without an id.
        let boxed = |m: &Value, of: BoxOf| {
            let size = nums(&m["size"]);
            let (w, h, d) = (size[0], size[1], size[2]);
            let yaw = num(m, "facing", 0.0) * DEG;
            let side = (yaw.sin().abs()).round() == 1.0;
            let hx = (if side { d } else { w }) / 2.0;
            let hz = (if side { w } else { d }) / 2.0;
            let at = nums(&m["at"]);
            let (x, z) = (at[0], at[1]);
            Machine {
                id: text(m, "id"),
                kind: text(m, "kind"),
                room: text(m, "room"),
                p: V3::new(x, 0.0, z),
                size: [w, h, d],
                yaw,
                bx: Box3 {
                    x0: x - hx,
                    z0: z - hz,
                    x1: x + hx,
                    z1: z + hz,
                    y0: 0.0,
                    y1: h,
                    of,
                },
                col: None,
            }
        };
        let machines: Vec<Machine> = data["machines"]
            .as_array()
            .map(|a| a.iter().enumerate().map(|(k, m)| boxed(m, BoxOf::Machine(k))).collect())
            .unwrap_or_default();
        let props: Vec<Machine> = data
            .get("props")
            .and_then(Value::as_array)
            .map(|a| a.iter().enumerate().map(|(k, m)| boxed(m, BoxOf::Prop(k))).collect())
            .unwrap_or_default();
        for m in &machines {
            if !by_id.contains_key(&m.room) {
                return Err(format!("machine {}: unknown room {}", m.id, m.room));
            }
        }
        // guard posts: robots stationed in front of a protected machine's door
        let guards = data
            .get("guards")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|q| {
                        let at = nums(&q["at"]);
                        Guard {
                            machine: text(q, "machine"),
                            room: text(q, "room"),
                            x: at[0],
                            z: at[1],
                            count: q.get("count").and_then(Value::as_u64).filter(|&c| c != 0).unwrap_or(1) as usize,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        // ---- the grid
        let (mut x0, mut z0, mut x1, mut z1) = (1e9f64, 1e9f64, -1e9f64, -1e9f64);
        for r in &rooms {
            x0 = x0.min(r.x0);
            z0 = z0.min(r.z0);
            x1 = x1.max(r.x1);
            z1 = z1.max(r.z1);
        }
        let gx = x0 - t - g * 2.0;
        let gz = z0 - t - g * 2.0;
        let nx = ((x1 + t + g * 2.0 - gx) / g).ceil() as usize;
        let nz = ((z1 + t + g * 2.0 - gz) / g).ceil() as usize;
        let mut map = ShipMap {
            name: name.to_string(),
            cell: g,
            wall: t,
            rooms,
            by_id,
            doors,
            machines,
            props,
            guards,
            gx,
            gz,
            nx,
            nz,
            kind: vec![OUT; nx * nz],
            door_of: vec![-1; nx * nz],
            walls: Vec::new(),
            fixed: Vec::new(),
            panels: Vec::new(),
            room: vec![0.0; nx * nz],
            solids: Vec::new(),
        };
        let mut tall = vec![0f32; nx * nz];
        let in_rect = |cx: f64, cz: f64, r: [f64; 4]| cx > r[0] && cx < r[2] && cz > r[1] && cz < r[3];
        for j in 0..nz {
            for i in 0..nx {
                let cx = gx + (i as f64 + 0.5) * g;
                let cz = gz + (j as f64 + 0.5) * g;
                if map.rooms.iter().any(|r| in_rect(cx, cz, [r.x0, r.z0, r.x1, r.z1])) {
                    map.kind[i + j * nx] = FLOOR;
                } else if let Some(d) = map.doors.iter().position(|d| in_rect(cx, cz, d.rect)) {
                    map.kind[i + j * nx] = DOOR;
                    map.door_of[i + j * nx] = d as i8;
                }
            }
        }
        let reach = (t / g).round() as i64;
        for j in 0..nz {
            for i in 0..nx {
                if map.kind[i + j * nx] != OUT {
                    continue;
                }
                let mut near = false;
                'b: for b in -reach..=reach {
                    for a in -reach..=reach {
                        let k = map.at(i as i64 + a, j as i64 + b);
                        if k == FLOOR || k == DOOR {
                            near = true;
                            break 'b;
                        }
                    }
                }
                if near {
                    map.kind[i + j * nx] = WALL;
                }
            }
        }
        // a wall is as tall as the tallest room it closes
        for r in &map.rooms {
            for j in 0..nz {
                for i in 0..nx {
                    let cx = gx + (i as f64 + 0.5) * g;
                    let cz = gz + (j as f64 + 0.5) * g;
                    if map.kind[i + j * nx] == WALL && cx > r.x0 - t && cx < r.x1 + t && cz > r.z0 - t && cz < r.z1 + t
                    {
                        tall[i + j * nx] = tall[i + j * nx].max(r.height as f32);
                    }
                }
            }
        }
        for b in map.machines.iter().chain(map.props.iter()).map(|m| m.bx) {
            for j in 0..nz {
                for i in 0..nx {
                    let cx0 = gx + i as f64 * g;
                    let cz0 = gz + j as f64 * g;
                    if cx0 < b.x1 && cx0 + g > b.x0 && cz0 < b.z1 && cz0 + g > b.z0 && map.kind[i + j * nx] == FLOOR {
                        map.kind[i + j * nx] = MACHINE;
                    }
                }
            }
        }
        // ---- walls as few boxes as possible (for the physics and for line tests), each row of cells merged, then rows
        // stacked
        let mut used = vec![false; nx * nz];
        for j in 0..nz {
            for i in 0..nx {
                let k = i + j * nx;
                if map.kind[k] != WALL || used[k] {
                    continue;
                }
                let h = tall[k];
                let same = |used: &[bool], a: usize, b: usize| {
                    map.kind[a + b * nx] == WALL && !used[a + b * nx] && tall[a + b * nx] == h
                };
                let mut e = i;
                while e + 1 < nx && same(&used, e + 1, j) {
                    e += 1;
                }
                let mut f = j;
                while f + 1 < nz && (i..=e).all(|a| same(&used, a, f + 1)) {
                    f += 1;
                }
                for b in j..=f {
                    for a in i..=e {
                        used[a + b * nx] = true;
                    }
                }
                map.walls.push(Box3 {
                    x0: gx + i as f64 * g,
                    z0: gz + j as f64 * g,
                    x1: gx + (e + 1) as f64 * g,
                    z1: gz + (f + 1) as f64 * g,
                    y0: -0.5,
                    y1: h as f64,
                    of: BoxOf::Wall,
                });
            }
        }
        map.fixed = map
            .walls
            .iter()
            .copied()
            .chain(map.machines.iter().chain(map.props.iter()).map(|m| m.bx))
            .collect();
        // ---- wall panels for drawing: no longer than about 2 m, each knowing which room it closes and on which side
        for w in &map.walls {
            let along_x = w.x1 - w.x0 >= w.z1 - w.z0;
            let len = if along_x { w.x1 - w.x0 } else { w.z1 - w.z0 };
            let n = (len / 2.0).round().max(1.0) as usize;
            for s in 0..n {
                let (a, b) = (len * s as f64 / n as f64, len * (s + 1) as f64 / n as f64);
                let mut p = if along_x {
                    Panel {
                        x0: w.x0 + a,
                        x1: w.x0 + b,
                        z0: w.z0,
                        z1: w.z1,
                        h: w.y1,
                        sides: Vec::new(),
                    }
                } else {
                    Panel {
                        x0: w.x0,
                        x1: w.x1,
                        z0: w.z0 + a,
                        z1: w.z0 + b,
                        h: w.y1,
                        sides: Vec::new(),
                    }
                };
                let cx = (p.x0 + p.x1) / 2.0;
                let cz = (p.z0 + p.z1) / 2.0;
                for r in &map.rooms {
                    let dx = if cx < r.x0 {
                        cx - r.x0
                    } else if cx > r.x1 {
                        cx - r.x1
                    } else {
                        0.0
                    };
                    let dz = if cz < r.z0 {
                        cz - r.z0
                    } else if cz > r.z1 {
                        cz - r.z1
                    } else {
                        0.0
                    };
                    let d = dx.hypot(dz);
                    if d > 0.0 && d < t + g {
                        p.sides.push(PanelSide {
                            room: r.i,
                            nx: dx / d,
                            nz: dz / d,
                        });
                    }
                }
                map.panels.push(p);
            }
        }
        map.shut();
        Ok(map)
    }

    /// After a door opens or shuts: what is solid, and how far each cell is from anything solid (walls, machines, shut
    /// doors, outside), for clear lines and for pushing things free.
    pub fn shut(&mut self) {
        self.solids = self
            .fixed
            .iter()
            .copied()
            .chain(self.doors.iter().filter(|d| d.locked).map(|d| d.bx))
            .collect();
        let g = self.cell;
        let (nx, nz) = (self.nx, self.nz);
        let r = (FAR / g).round() as i64;
        for j in 0..nz {
            for i in 0..nx {
                self.room[i + j * nx] = 0.0;
                if !self.open(i as i64, j as i64) {
                    continue;
                }
                let mut best = FAR * FAR;
                for b in -r..=r {
                    for a in -r..=r {
                        if self.open(i as i64 + a, j as i64 + b) {
                            continue;
                        }
                        let dd = (a * a + b * b) as f64 * g * g;
                        if dd < best {
                            best = dd;
                        }
                    }
                }
                self.room[i + j * nx] = (best.sqrt() - g / 2.0).max(0.01) as f32;
            }
        }
    }
    pub fn set_locked(&mut self, id: &str, on: bool) -> Option<usize> {
        let k = self.doors.iter().position(|d| d.id == id)?;
        let d = &mut self.doors[k];
        if d.lock.is_none() || d.locked == on {
            return Some(k);
        }
        d.locked = on;
        self.shut();
        Some(k)
    }
    pub fn door(&self, id: &str) -> Option<&Door> {
        self.doors.iter().find(|d| d.id == id)
    }

    pub fn at(&self, i: i64, j: i64) -> u8 {
        if i < 0 || j < 0 || i >= self.nx as i64 || j >= self.nz as i64 {
            OUT
        } else {
            self.kind[i as usize + j as usize * self.nx]
        }
    }
    /// can something stand in this cell: floor, or a doorway that is not shut
    pub fn open(&self, i: i64, j: i64) -> bool {
        let q = self.at(i, j);
        q == FLOOR || (q == DOOR && !self.doors[self.door_of[i as usize + j as usize * self.nx] as usize].locked)
    }
    pub fn cell_of(&self, x: f64, z: f64) -> (i64, i64) {
        (
            ((x - self.gx) / self.cell).floor() as i64,
            ((z - self.gz) / self.cell).floor() as i64,
        )
    }
    /// free room around a point: 0 inside anything solid, else the distance to the nearest solid (up to 4 m)
    pub fn room_around(&self, x: f64, z: f64) -> f64 {
        let (i, j) = self.cell_of(x, z);
        if i < 0 || j < 0 || i >= self.nx as i64 || j >= self.nz as i64 {
            0.0
        } else {
            self.room[i as usize + j as usize * self.nx] as f64
        }
    }
    /// on floor or in a doorway, and not inside a wall or machine
    pub fn walkable(&self, x: f64, z: f64) -> bool {
        self.room_around(x, z) > 0.0
    }
    pub fn room_at(&self, x: f64, z: f64) -> Option<usize> {
        self.rooms
            .iter()
            .find(|r| x >= r.x0 && x <= r.x1 && z >= r.z0 && z <= r.z1)
            .map(|r| r.i)
    }
    pub fn door_at(&self, x: f64, z: f64) -> Option<usize> {
        self.doors.iter().position(|d| {
            let [a, b, c, e] = d.rect;
            x >= a && x <= c && z >= b && z <= e
        })
    }
    /// the room a point belongs to for finding the way: the one it is in, or the nearest one (in a doorway)
    pub fn near_room(&self, x: f64, z: f64) -> usize {
        if let Some(r) = self.room_at(x, z) {
            return r;
        }
        let mut best = 0;
        let mut bd = 1e9;
        for q in &self.rooms {
            let dx = (q.x0 - x).max(0.0).max(x - q.x1);
            let dz = (q.z0 - z).max(0.0).max(z - q.z1);
            let d = dx * dx + dz * dz;
            if d < bd {
                bd = d;
                best = q.i;
            }
        }
        best
    }

    /// Can a body of radius r go straight from a to b? Near either end it only has to stay out of walls, so a body
    /// pressed against a wall can still see the way out.
    pub fn clear(&self, a: V3, b: V3, r: f64, keys: Option<&[String]>) -> bool {
        let pass: Vec<&Door> = if keys.is_some() {
            self.doors.iter().filter(|d| d.locked && self.opens(d, keys)).collect()
        } else {
            Vec::new()
        };
        let through = |x: f64, z: f64| {
            pass.iter().any(|d| {
                x > d.rect[0] - r - 0.3 && x < d.rect[2] + r + 0.3 && z > d.rect[1] - r - 0.3 && z < d.rect[3] + r + 0.3
            })
        };
        let dx = b.x - a.x;
        let dz = b.z - a.z;
        let l = dx.hypot(dz);
        let n = ((l / (self.cell * 0.5)).ceil() as usize).max(1);
        for s in 0..=n {
            let t = s as f64 / n as f64;
            let x = a.x + dx * t;
            let z = a.z + dz * t;
            let room = self.room_around(x, z);
            let end = t.min(1.0 - t) * l;
            if (room <= 0.0 || (end > r && room < r)) && !through(x, z) {
                return false;
            }
        }
        true
    }

    /// The next point to walk toward on the way from `from` to `to`, for a body of radius r.
    /// Direct when the way is clear or both are in one room; otherwise the doors on the shortest way, taking the
    /// farthest point on it that can be reached in a straight line. Doors narrower than the body (2r + 1 m) are not
    /// used. If only such a door leads there, the body is sent to wait a little short of it: stuck.
    pub fn route(&self, from: V3, to: V3, r: f64, keys: Option<&[String]>) -> Route {
        if self.clear(from, to, r, keys) {
            return Route {
                p: to.set_y(0.0),
                direct: true,
                stuck: false,
            };
        }
        let a = self.near_room(from.x, from.z);
        let b = self.near_room(to.x, to.z);
        if a == b {
            return Route {
                p: to.set_y(0.0),
                direct: true,
                stuck: false,
            }; // in one room nothing but a machine can be in the way
        }
        let any = ["*".to_string()];
        let mut stuck = false;
        let pts: Vec<V3> = match self.path(a, b, r, keys) {
            Some(path) => {
                let mut pts: Vec<V3> = path.iter().flat_map(|s| [s.near, s.far]).collect();
                pts.push(to.set_y(0.0));
                pts
            }
            None => {
                let Some(path) = self.path(a, b, 0.0, Some(&any)) else {
                    return Route {
                        p: from.set_y(0.0),
                        direct: false,
                        stuck: true,
                    };
                };
                // (JS slice(0, -1) when every door fits: it drops the last)
                let k = path
                    .iter()
                    .position(|s| !self.fits(&self.doors[s.door], r, keys))
                    .unwrap_or(path.len().saturating_sub(1));
                let path = &path[..k];
                stuck = true;
                let last = path.last().map_or(a, |d| d.into);
                let Some(w) = self.path(last, b, 0.0, Some(&any)).and_then(|w| w.first().copied()) else {
                    return Route {
                        p: from.set_y(0.0),
                        direct: false,
                        stuck: true,
                    };
                };
                let mut pts: Vec<V3> = path.iter().flat_map(|s| [s.near, s.far]).collect();
                pts.push(w.near.add_scaled(w.side, -2.5));
                pts
            }
        };
        for k in (1..pts.len()).rev() {
            if self.clear(from, pts[k], r, keys) {
                return Route {
                    p: pts[k],
                    direct: false,
                    stuck,
                };
            }
        }
        Route {
            p: pts[0],
            direct: false,
            stuck,
        }
    }
    /// does a key open this door: its id, its lock's node, or '*' (any)
    pub fn opens(&self, d: &Door, keys: Option<&[String]>) -> bool {
        let Some(keys) = keys else { return false };
        keys.iter()
            .any(|k| k == "*" || *k == d.id || d.lock.as_ref().is_some_and(|l| *k == l.node))
    }
    /// can a body of radius r with these keys go through this door
    pub fn fits(&self, d: &Door, r: f64, keys: Option<&[String]>) -> bool {
        (r == 0.0 || d.width >= 2.0 * r + 1.0) && (!d.locked || self.opens(d, keys))
    }
    /// The shortest way through the doors from room a to room b, for a body of radius r (0: any width) holding keys.
    pub fn path(&self, a: usize, b: usize, r: f64, keys: Option<&[String]>) -> Option<Vec<Leg>> {
        let ok = |d: usize| self.fits(&self.doors[d], r, keys);
        let step = |k: usize, from: usize| {
            let d = &self.doors[k];
            let into = if d.rooms[0] == from { d.rooms[1] } else { d.rooms[0] };
            let side = d.n * if d.rooms[0] == from { 1.0 } else { -1.0 };
            let depth = if d.n.x != 0.0 {
                d.rect[2] - d.rect[0]
            } else {
                d.rect[3] - d.rect[1]
            };
            let off = depth / 2.0 + (r + 0.8).max(1.0);
            Leg {
                door: k,
                into,
                side,
                near: d.at.add_scaled(side, -off),
                far: d.at.add_scaled(side, off),
            }
        };
        type Key = (usize, usize); // a door, and the room it leads into
        let mut dist: BTreeMap<Key, f64> = BTreeMap::new();
        let mut prev: BTreeMap<Key, (Option<Key>, Leg)> = BTreeMap::new();
        let mut open: Vec<(f64, Key, Leg)> = Vec::new();
        for &d in &self.rooms[a].doors {
            if ok(d) {
                let s = step(d, a);
                let k = (d, s.into);
                dist.insert(k, 0.0);
                prev.insert(k, (None, s));
                open.push((0.0, k, s));
            }
        }
        let mut end = None;
        while !open.is_empty() {
            open.sort_by(|x, y| x.0.total_cmp(&y.0));
            let (c, k, s) = open.remove(0);
            if c > dist[&k] {
                continue;
            }
            if s.into == b {
                end = Some(k);
                break;
            }
            for &d in &self.rooms[s.into].doors {
                if d == s.door || !ok(d) {
                    continue;
                }
                let t = step(d, s.into);
                let nk = (d, t.into);
                let nc = c + s.far.distance_to(t.near) + 2.0;
                if nc < dist.get(&nk).copied().unwrap_or(1e9) {
                    dist.insert(nk, nc);
                    prev.insert(nk, (Some(k), t));
                    open.push((nc, nk, t));
                }
            }
        }
        let mut out = Vec::new();
        let mut k = end?;
        loop {
            let (p, leg) = prev[&k];
            out.insert(0, leg);
            match p {
                Some(p) => k = p,
                None => break,
            }
        }
        Some(out)
    }

    /// The first wall or machine along a line from `from` (a unit direction, up to len metres). The floor is not
    /// included.
    pub fn ray(&self, from: V3, dir: V3, len: f64) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        for b in &self.solids {
            let mut t0 = 0.0;
            let mut t1 = best.map_or(len, |h| h.t);
            let mut axis: i32 = -1;
            let mut sign = 0.0;
            let o = from.to_array();
            let d = dir.to_array();
            let lo = [b.x0, b.y0, b.z0];
            let hi = [b.x1, b.y1, b.z1];
            if o[0] > lo[0] && o[0] < hi[0] && o[1] > lo[1] && o[1] < hi[1] && o[2] > lo[2] && o[2] < hi[2] {
                continue;
            }
            let mut k = 0;
            while k < 3 && t0 <= t1 {
                if d[k].abs() < 1e-9 {
                    if o[k] < lo[k] || o[k] > hi[k] {
                        t1 = -1.0;
                    }
                    k += 1;
                    continue;
                }
                let mut u = (lo[k] - o[k]) / d[k];
                let mut w = (hi[k] - o[k]) / d[k];
                let mut s = -1.0;
                if u > w {
                    std::mem::swap(&mut u, &mut w);
                    s = 1.0;
                }
                if u > t0 {
                    t0 = u;
                    axis = k as i32;
                    sign = s;
                }
                t1 = f64::min(t1, w);
                k += 1;
            }
            if t0 <= t1 && axis >= 0 {
                let n = V3::ZERO.set_component(axis as usize, sign);
                best = Some(RayHit {
                    t: t0,
                    p: from.add_scaled(dir, t0),
                    n,
                    bx: Some(*b),
                });
            }
        }
        best
    }

    /// Moves p to the nearest spot with at least r of room, if it is not in one already. Returns the new p (JS changed
    /// p in place).
    pub fn free(&self, mut p: V3, r: f64) -> V3 {
        if self.room_around(p.x, p.z) >= r {
            return p;
        }
        let (i, j) = self.cell_of(p.x, p.z);
        let g = self.cell;
        let mut best = None;
        let mut bd = i64::MAX;
        for b in -12..=12i64 {
            for a in -12..=12i64 {
                if !self.open(i + a, j + b) || self.room[(i + a + (j + b) * self.nx as i64) as usize] < r as f32 {
                    continue;
                }
                let d = a * a + b * b;
                if d < bd {
                    bd = d;
                    best = Some((i + a, j + b));
                }
            }
        }
        if let Some((bi, bj)) = best {
            p.x = self.gx + (bi as f64 + 0.5) * g;
            p.z = self.gz + (bj as f64 + 0.5) * g;
        }
        p
    }
}

/// A fresh map for one game (each game shuts and opens its own doors), or None for the arena and the places with
/// ground at any height.
pub fn map_named(name: &str) -> Option<ShipMap> {
    match name {
        "ship" => Some(ShipMap::new(&SHIP, name).expect("data/rooms.json is a valid ship")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ship_builds_and_routes() {
        let m = map_named("ship").unwrap();
        assert!(!m.walls.is_empty());
        let a = m.rooms[0].clone();
        let b = m.rooms.last().unwrap().clone();
        let from = V3::new((a.x0 + a.x1) / 2.0, 0.0, (a.z0 + a.z1) / 2.0);
        let to = V3::new((b.x0 + b.x1) / 2.0, 0.0, (b.z0 + b.z1) / 2.0);
        let r = m.route(from, to, 0.4, None);
        assert!(r.p.x.is_finite());
    }
}
