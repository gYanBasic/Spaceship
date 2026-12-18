//! Drawing the ship's conduits (laid by sim::conduits) as real things in the rooms, in the machines' cube style
//! (src/conduitview.js): coolant pipes on brackets with flanges, cables in trays with a small light on each cable, the
//! scrap conveyor in a floor slot, covered floor channels where they cross open floor or a doorway, collars where they
//! pass through a wall or meet a machine. Tidy in engineering and production (even brackets, flanges, cable ties, a
//! coolant band by each flange); rough in maintenance and storage (uneven brackets, some missing, patched and taped,
//! lips broken off). Every look is in LOOK below.
//! The flow shows on the thing itself, quietly: a pipe with coolant moving is frosted and a pale glint runs along it;
//! a live cable's lights are lit, a dead one's dark; the belt moves while scrap is delivered. The O overlay is the
//! loud view.
//! Each box follows its room's light (dark and cool when the room is shed), like the walls: the boxes of one room are
//! one mesh drawn with that room's material (ship.rs).
use std::collections::HashMap;
use std::sync::Arc;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sim::conduits::{Conduit, Conduits, Run, conduits_for};
use sim::map::ShipMap;
use sim::math::V3;

use super::ship::ShipScene;
use super::ship::paint::{self, Bx, Dice, MeshBuf, Rgb, hex, lerp, scale};
use super::{Game, Play};
use crate::net::{Live, Shared};

/// One area style's look. finish: tidy or rough.
pub struct Look {
    pub finish: &'static str,
    pub pipe: &'static str,
    pub fitting: &'static str,
    pub tray: &'static str,
    pub cable: &'static str,
    pub cover: &'static str,
    pub rail: &'static str,
    pub tie: &'static str,
    pub belt: &'static str,
}

/// One table for every look, by area style.
pub fn look(style: &str) -> &'static Look {
    const ENGINEERING: Look = Look {
        finish: "tidy",
        pipe: "#7d8986",
        fitting: "#3a4140",
        tray: "#5b6461",
        cable: "#262b2c",
        cover: "#3d4442",
        rail: "#2c3231",
        tie: "#8d8a7c",
        belt: "#24282a",
    };
    const PRODUCTION: Look = Look {
        finish: "tidy",
        pipe: "#a6afab",
        fitting: "#6c7672",
        tray: "#8c9591",
        cable: "#2b3031",
        cover: "#6f7975",
        rail: "#59625f",
        tie: "#d9d2bd",
        belt: "#2a2e30",
    };
    const MAINTENANCE: Look = Look {
        finish: "rough",
        pipe: "#6b7370",
        fitting: "#33393b",
        tray: "#4c5456",
        cable: "#24282a",
        cover: "#30363a",
        rail: "#272c2e",
        tie: "#6b6655",
        belt: "#222628",
    };
    const STORAGE: Look = Look {
        finish: "rough",
        pipe: "#74716a",
        fitting: "#3e3c37",
        tray: "#5a5852",
        cable: "#27292a",
        cover: "#45433d",
        rail: "#34332f",
        tie: "#6b6655",
        belt: "#25272a",
    };
    match style {
        "production" => &PRODUCTION,
        "maintenance" => &MAINTENANCE,
        "storage" => &STORAGE,
        _ => &ENGINEERING,
    }
}

/// How a finish lays things out. Gaps in metres; rates are chances per place.
pub struct Finish {
    pub bracket: f64,
    pub flange: f64,
    pub jitter: f64,
    pub missing: f64,
    pub patch: f64,
    pub lip_gap: f64,
    pub tie: f64,
    pub tone: f64,
}
pub const TIDY: Finish = Finish {
    bracket: 1.0,
    flange: 2.0,
    jitter: 0.0,
    missing: 0.0,
    patch: 0.0,
    lip_gap: 0.0,
    tie: 0.5,
    tone: 0.0,
};
pub const ROUGH: Finish = Finish {
    bracket: 1.2,
    flange: 3.0,
    jitter: 0.35,
    missing: 0.25,
    patch: 0.3,
    lip_gap: 0.2,
    tie: 0.0,
    tone: 0.07,
};

/// Marks of the flow on the real thing: the overlay's hues (overlay.rs FLOWS), kept quiet. Never heat red, shield
/// cyan, the giant's violet or the robots' rust.
pub mod mark {
    /// the band by each flange on a coolant pipe
    pub const COOLANT: &str = "#3b5a9c";
    /// a live pipe's sheen and its glint: pale and cold, not cyan
    pub const FROST: &str = "#d3dfe6";
    /// a live power cable's lights
    pub const POWER: &str = "#dcb44c";
    /// the gravity line's lights
    pub const GRAVITY: &str = "#b9c4cf";
    /// a light gone out
    pub const DEAD: &str = "#2a2f30";
    /// the belt's cleats: dark olive, the scrap flow's hue
    pub const CLEAT: &str = "#5f6838";
    /// pieces riding the belt
    pub const SCRAP: [&str; 3] = ["#4a4a44", "#5c5a52", "#3d3f3c"];
    /// tape, wraps and clamps on rough runs
    pub const PATCH: [&str; 3] = ["#7d6f4c", "#4b463c", "#5e584c"];
    pub const CAUTION: &str = "#b8913f";
}

/// a pipe's thickness
const PIPE: f64 = 0.26;
/// a floor channel's width
const CH: f64 = 0.36;
/// metres between glints on a live pipe
const GLINT_GAP: f64 = 3.2;
/// metres a second at full flow
const GLINT_SPEED: f64 = 0.7;
/// metres between a cable's lights on a tray (twice that in a floor channel's cover)
const LIGHT_GAP: f64 = 2.4;
const CLEAT_GAP: f64 = 0.45;
/// metres a second at full delivery
const BELT_SPEED: f64 = 0.8;

/// One static box: where, its colour, its room (-1: none), and the pipe whose frost it shows.
struct CBox {
    b: Bx,
    color: Rgb,
    room: i64,
    frost: Option<String>,
}

/// One cable light.
struct CLight {
    b: Bx,
    conduit: String,
    flow: String,
}

/// A conduit's middle line as a walkable path: points, the length up to each, the whole length.
struct PathW {
    id: String,
    pts: Vec<V3>,
    at: Vec<f64>,
    len: f64,
    phase: f64,
}

impl PathW {
    fn of(c: &Conduit) -> PathW {
        let mut at = vec![0.0];
        for i in 1..c.pts.len() {
            let (a, b) = (c.pts[i - 1], c.pts[i]);
            at.push(at[i - 1] + (b - a).length());
        }
        let len = *at.last().unwrap_or(&0.0);
        PathW {
            id: c.id.clone(),
            pts: c.pts.clone(),
            at,
            len,
            phase: 0.0,
        }
    }
    /// The point s metres along, and the way it runs there.
    fn walk(&self, s: f64) -> (Vec3, char) {
        if self.pts.len() < 2 {
            let p = self.pts.first().copied().unwrap_or(V3::ZERO);
            return (Vec3::new(p.x as f32, p.y as f32, p.z as f32), 'x');
        }
        let mut i = 1;
        while i < self.at.len() - 1 && self.at[i] < s {
            i += 1;
        }
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let l = self.at[i] - self.at[i - 1];
        let l = if l == 0.0 { 1.0 } else { l };
        let t = ((s - self.at[i - 1]) / l).clamp(0.0, 1.0);
        let p = Vec3::new(
            (a.x + (b.x - a.x) * t) as f32,
            (a.y + (b.y - a.y) * t) as f32,
            (a.z + (b.z - a.z) * t) as f32,
        );
        let ax = if (b.y - a.y).abs() > 1e-6 {
            'y'
        } else if (b.x - a.x).abs() > 1e-6 {
            'x'
        } else {
            'z'
        };
        (p, ax)
    }
}

/// How full each conduit looks: eased toward its link's amount, and the glow that follows.
#[derive(Clone, Copy, Default)]
struct St {
    shown: f64,
    glow: f64,
}

/// The drawn conduits of one map.
#[derive(Resource, Default)]
pub struct ConduitScene {
    name: Option<String>,
    root: Option<Entity>,
    c: Option<Arc<Conduits>>,
    state: HashMap<String, St>,
    boxes: Vec<CBox>,
    /// one mesh per room (index; -1 last), with the boxes in it
    groups: Vec<(i64, Handle<Mesh>, Vec<usize>)>,
    lights: Vec<CLight>,
    /// one mesh and material per conduit with lights
    light_groups: Vec<(String, Handle<StandardMaterial>)>,
    pipes: Vec<PathW>,
    belts: Vec<PathW>,
    glints: Vec<Entity>,
    cleats: Vec<Entity>,
    cleat_mats: Vec<Handle<StandardMaterial>>,
    key: String,
    time: f64,
}

pub struct ConduitsPlugin;

impl Plugin for ConduitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConduitScene>().add_systems(
            Update,
            (build, update).chain().after(super::ship::Built).in_set(Play::Draw),
        );
    }
}

/// The value of one coordinate by name.
fn get(v: &V3, ax: char) -> f64 {
    match ax {
        'x' => v.x,
        'y' => v.y,
        _ => v.z,
    }
}

/// Lays out the boxes and lights of one run (conduitview.js build).
fn build_run(map: &ShipMap, by_id: &HashMap<String, &Conduit>, r: &Run, index: usize, out: &mut Laid) {
    let room = (r.room >= 0).then(|| &map.rooms[r.room as usize]);
    let style = room
        .and_then(|r| r.style_id.clone())
        .unwrap_or_else(|| "engineering".into());
    let l = look(&style);
    let f = if l.finish == "tidy" { &TIDY } else { &ROUGH };
    let mut rnd = Dice::conduit(index as f64 * 7.0 + 3.0);
    let ax = r.axis;
    let lat = if ax == 'x' { 'z' } else { 'x' };
    let (lo, hi) = (get(&r.a, ax).min(get(&r.b, ax)), get(&r.a, ax).max(get(&r.b, ax)));
    let mut c = r.a;
    if ax != 'y' {
        if lat == 'x' {
            c.x += r.off;
        } else {
            c.z += r.off;
        }
    }
    let ri = r.room;
    let clat = get(&c, lat);
    // a colour, a little off now and then on rough runs
    let col = |rnd: &mut Dice, h: &str, k: f64| -> Rgb {
        let cc = hex(h);
        if k != 0.0 {
            scale(cc, (1.0 + (rnd.next() - 0.5) * 2.0 * k) as f32)
        } else {
            cc
        }
    };
    // a box along the run: [s0, s1] along it, across it centred at c (+ side), from y0 to y1
    let mk = |s0: f64, s1: f64, across: f64, y0: f64, y1: f64, side: f64| -> Bx {
        if ax == 'y' {
            Bx {
                x0: c.x - across / 2.0,
                x1: c.x + across / 2.0,
                z0: c.z - across / 2.0,
                z1: c.z + across / 2.0,
                y0: s0,
                y1: s1,
            }
        } else {
            let (l0, l1) = (clat + side - across / 2.0, clat + side + across / 2.0);
            if ax == 'x' {
                Bx {
                    x0: s0,
                    x1: s1,
                    z0: l0,
                    z1: l1,
                    y0,
                    y1,
                }
            } else {
                Bx {
                    z0: s0,
                    z1: s1,
                    x0: l0,
                    x1: l1,
                    y0,
                    y1,
                }
            }
        }
    };
    let push = |out: &mut Laid, b: Bx, color: Rgb, frost: Option<&String>| {
        out.boxes.push(CBox {
            b,
            color,
            room: ri,
            frost: frost.cloned(),
        });
    };
    // places at a steady gap along the run (jittered and some left out on rough runs)
    let every = |rnd: &mut Dice, gap: f64, from: f64| -> Vec<f64> {
        let mut at = Vec::new();
        let mut s = ((lo - from) / gap).ceil() * gap + from;
        while s < hi - 0.05 {
            let j = s + (rnd.next() - 0.5) * f.jitter * gap;
            let keep = !(j <= lo + 0.05 || j >= hi - 0.05) && {
                let miss = rnd.next() < f.missing;
                !miss
            };
            if keep {
                at.push(j);
            }
            s += gap;
        }
        at
    };
    // which way the wall is, across the run
    let to_wall = r.n.map_or(0.0, |n| if lat == 'z' { -n[1] } else { -n[0] });
    let flow_of = |id: &str| by_id.get(id).map_or("", |c| c.flow.as_str());
    // the face of a port: the end of the run nearer the machine
    let port_end = || match r.face {
        Some(fc) if (get(&fc, ax) - lo).abs() < (get(&fc, ax) - hi).abs() => lo,
        _ => hi,
    };
    match r.carrier {
        // ---- pipes
        "pipe" => {
            let id = &r.members[0];
            let y = c.y;
            let tone = col(&mut rnd, l.pipe, f.tone);
            if r.mount == "floor" || r.mount == "door" {
                // a covered channel: the pipe seen through a slot down the middle of the cover, a frame each side, a
                // strap now and then
                let (e0, e1, plate) = (lo - CH / 2.0, hi + CH / 2.0, (CH - 0.1) / 2.0);
                let dark = col(&mut rnd, "#1d2122", 0.0);
                push(out, mk(e0, e1, CH, 0.0, 0.016, 0.0), dark, None);
                push(out, mk(e0, e1, 0.2, 0.0, 0.021, 0.0), scale(tone, 0.7), Some(id));
                for sd in [-1.0, 1.0] {
                    let cv = col(&mut rnd, l.cover, f.tone);
                    push(out, mk(e0, e1, plate, 0.0, 0.026, sd * (0.05 + plate / 2.0)), cv, None);
                    let rl = col(&mut rnd, l.rail, 0.0);
                    push(out, mk(e0, e1, 0.03, 0.0, 0.03, sd * (CH / 2.0 - 0.015)), rl, None);
                }
                for s in every(&mut rnd, 0.8, 0.0) {
                    let rl = col(&mut rnd, l.rail, 0.0);
                    push(out, mk(s - 0.03, s + 0.03, CH, 0.0, 0.03, 0.0), rl, None);
                }
                return;
            }
            if ax == 'y' {
                push(out, mk(lo, hi + PIPE / 2.0, PIPE, 0.0, 0.0, 0.0), tone, Some(id));
                if lo < 0.01 {
                    // a collar where it goes into the floor
                    let ft = col(&mut rnd, l.fitting, 0.0);
                    push(out, mk(0.0, 0.04, 0.36, 0.0, 0.0, 0.0), ft, None);
                }
                return;
            }
            push(
                out,
                mk(
                    lo - PIPE / 2.0,
                    hi + PIPE / 2.0,
                    PIPE,
                    y - PIPE / 2.0,
                    y + PIPE / 2.0,
                    0.0,
                ),
                tone,
                Some(id),
            );
            if r.mount == "through" {
                // collars on both faces of the wall
                for fc in [lo + 0.25, hi - 0.25] {
                    let ft = col(&mut rnd, l.fitting, 0.0);
                    push(out, mk(fc - 0.04, fc + 0.04, 0.34, y - 0.17, y + 0.17, 0.0), ft, None);
                }
                return;
            }
            if r.mount == "port" {
                let fc = port_end();
                let ft = col(&mut rnd, l.fitting, 0.0);
                push(out, mk(fc - 0.05, fc + 0.05, 0.34, y - 0.17, y + 0.17, 0.0), ft, None);
                return;
            }
            // on a wall: brackets (a foot to the floor, a clamp, a plate to the wall), flanges, coolant bands, patches
            for s in every(&mut rnd, f.bracket, 0.0) {
                let ft = col(&mut rnd, l.fitting, 0.0);
                push(out, mk(s - 0.03, s + 0.03, 0.07, 0.0, y - PIPE / 2.0, 0.0), ft, None);
                push(
                    out,
                    mk(
                        s - 0.035,
                        s + 0.035,
                        PIPE + 0.05,
                        y - PIPE / 2.0 - 0.02,
                        y + PIPE / 2.0 + 0.02,
                        0.0,
                    ),
                    ft,
                    None,
                );
                if to_wall != 0.0 {
                    push(
                        out,
                        mk(s - 0.03, s + 0.03, 0.17, y - 0.03, y + 0.03, to_wall * 0.085),
                        ft,
                        None,
                    );
                }
            }
            for s in every(&mut rnd, f.flange, f.flange / 2.0) {
                let ft = col(&mut rnd, l.fitting, 0.0);
                push(out, mk(s - 0.035, s + 0.035, 0.3, y - 0.15, y + 0.15, 0.0), ft, None);
                if l.finish == "tidy" {
                    push(
                        out,
                        mk(
                            s + 0.06,
                            s + 0.2,
                            PIPE + 0.012,
                            y - PIPE / 2.0 - 0.006,
                            y + PIPE / 2.0 + 0.006,
                            0.0,
                        ),
                        hex(mark::COOLANT),
                        None,
                    );
                }
            }
            if f.patch != 0.0 {
                for s in every(&mut rnd, 0.9, 0.0) {
                    if rnd.next() < f.patch {
                        let w = 0.2 + rnd.next() * 0.3;
                        let p = mark::PATCH[(rnd.next() * mark::PATCH.len() as f64) as usize];
                        push(
                            out,
                            mk(
                                s,
                                s + w,
                                PIPE + 0.03,
                                y - PIPE / 2.0 - 0.015,
                                y + PIPE / 2.0 + 0.015,
                                0.0,
                            ),
                            hex(p),
                            None,
                        );
                    }
                }
            }
        }
        // ---- cable trays
        "tray" => {
            let n = r.members.len();
            let heavy = |id: &str| flow_of(id) == "gravity";
            let w = 0.36f64
                .min(0.17 + 0.035 * n as f64 + r.members.iter().filter(|m| heavy(m.as_str())).count() as f64 * 0.04);
            let y = c.y;
            let tone = col(&mut rnd, l.tray, f.tone);
            // each cable's place across the tray
            let slot = |j: usize| {
                if n == 1 {
                    0.0
                } else {
                    (j as f64 / (n - 1) as f64 - 0.5) * (w - 0.09)
                }
            };
            // each cable's lights: farther apart in a full tray, so a bundle never turns into a string of fairy lights
            let lights = |out: &mut Laid, s0: f64, s1: f64, y_top: f64, gap: f64| {
                for (j, id) in r.members.iter().enumerate() {
                    let num: f64 = id[1..].parse().unwrap_or(0.0);
                    let phase = ((num * 0.37) % 1.0) * gap;
                    let mut s = ((s0 - phase) / gap).ceil() * gap + phase;
                    while s < s1 {
                        let (l0, l1) = (clat + slot(j) - 0.024, clat + slot(j) + 0.024);
                        let b = if ax == 'x' {
                            Bx {
                                x0: s - 0.03,
                                x1: s + 0.03,
                                z0: l0,
                                z1: l1,
                                y0: y_top,
                                y1: y_top + 0.03,
                            }
                        } else {
                            Bx {
                                z0: s - 0.03,
                                z1: s + 0.03,
                                x0: l0,
                                x1: l1,
                                y0: y_top,
                                y1: y_top + 0.03,
                            }
                        };
                        out.lights.push(CLight {
                            b,
                            conduit: id.clone(),
                            flow: flow_of(id.as_str()).to_string(),
                        });
                        s += gap;
                    }
                }
            };
            let gap0 = LIGHT_GAP * (n as f64 / 2.0).max(1.0);
            if r.mount == "floor" || r.mount == "door" {
                // a closed channel: a cover plate with the cables' lights set into it, a frame each side
                let cv = col(&mut rnd, l.cover, f.tone);
                push(
                    out,
                    mk(lo - w / 2.0 - 0.04, hi + w / 2.0 + 0.04, w + 0.08, 0.0, 0.02, 0.0),
                    cv,
                    None,
                );
                for sd in [-1.0, 1.0] {
                    let rl = col(&mut rnd, l.rail, 0.0);
                    push(
                        out,
                        mk(
                            lo - w / 2.0 - 0.04,
                            hi + w / 2.0 + 0.04,
                            0.035,
                            0.0,
                            0.026,
                            sd * (w / 2.0 + 0.03),
                        ),
                        rl,
                        None,
                    );
                }
                if ax != 'y' {
                    lights(
                        out,
                        lo + 0.2,
                        hi - 0.2,
                        0.02,
                        LIGHT_GAP * 2.0 * (n as f64 / 2.0).max(1.0),
                    );
                }
                return;
            }
            if ax == 'y' {
                push(out, mk(lo, hi + 0.04, w * 0.7, 0.0, 0.0, 0.0), tone, None);
                if lo < 0.01 {
                    let ft = col(&mut rnd, l.fitting, 0.0);
                    push(out, mk(0.0, 0.04, w * 0.7 + 0.12, 0.0, 0.0, 0.0), ft, None);
                }
                return;
            }
            if r.mount == "through" || r.mount == "port" {
                push(
                    out,
                    mk(lo - w / 2.0, hi + w / 2.0, w, y - 0.07, y + 0.05, 0.0),
                    tone,
                    None,
                );
                let faces = if r.mount == "through" {
                    vec![lo + 0.25, hi - 0.25]
                } else {
                    vec![port_end()]
                };
                for fc in faces {
                    let ft = col(&mut rnd, l.fitting, 0.0);
                    push(out, mk(fc - 0.04, fc + 0.04, w + 0.1, y - 0.12, y + 0.1, 0.0), ft, None);
                }
                return;
            }
            // on a wall: the tray (a floor plate and two lips), cables in it, feet, ties or broken lips, the lights
            let (e0, e1) = (lo - w / 2.0, hi + w / 2.0);
            push(out, mk(e0, e1, w, y - 0.07, y - 0.045, 0.0), tone, None);
            for sd in [-1.0, 1.0] {
                if f.lip_gap != 0.0 {
                    // rough: lips in short pieces, a few missing
                    let mut s = e0;
                    while s < e1 {
                        if rnd.next() > f.lip_gap {
                            push(
                                out,
                                mk(s, e1.min(s + 0.6), 0.025, y - 0.07, y + 0.04, sd * (w / 2.0 - 0.012)),
                                tone,
                                None,
                            );
                        }
                        s += 0.6;
                    }
                } else {
                    push(
                        out,
                        mk(e0, e1, 0.025, y - 0.07, y + 0.04, sd * (w / 2.0 - 0.012)),
                        tone,
                        None,
                    );
                }
            }
            for (j, id) in r.members.iter().enumerate() {
                let t = if heavy(id.as_str()) { 0.08 } else { 0.045 };
                let cb = col(&mut rnd, l.cable, f.tone * 0.5);
                push(
                    out,
                    mk(e0 + 0.02, e1 - 0.02, t, y - 0.045, y - 0.045 + t * 0.8, slot(j)),
                    cb,
                    None,
                );
            }
            for s in every(&mut rnd, f.bracket, 0.0) {
                let ft = col(&mut rnd, l.fitting, 0.0);
                push(out, mk(s - 0.03, s + 0.03, w, 0.0, y - 0.07, 0.0), ft, None);
            }
            if f.tie != 0.0 {
                for s in every(&mut rnd, f.tie, f.tie / 2.0) {
                    let tc = col(&mut rnd, l.tie, 0.0);
                    push(
                        out,
                        mk(s - 0.012, s + 0.012, w - 0.03, y - 0.05, y + 0.012, 0.0),
                        tc,
                        None,
                    );
                }
            }
            if f.patch != 0.0 {
                for s in every(&mut rnd, 1.1, 0.0) {
                    if rnd.next() < f.patch {
                        let j = (rnd.next() * n as f64) as usize;
                        push(
                            out,
                            mk(s, s + 0.14, 0.07, y - 0.05, y + 0.03, slot(j)),
                            hex(mark::PATCH[0]),
                            None,
                        );
                    }
                }
            }
            lights(out, lo, hi, y - 0.045 + 0.045 * 0.8, gap0);
        }
        // ---- the conveyor: a slot in the floor with the belt in it, a hopper at the pile, an intake at the fabricator
        "belt" => {
            if r.mount == "port" {
                // at the machine's face, never out in the walkway: a chute on the fabricator, a pickup at the pile
                let at_face = port_end();
                let out_dir = if at_face == lo { 1.0 } else { -1.0 };
                let intake = by_id
                    .get(&r.members[0])
                    .is_some_and(|c| Some(c.to.as_str()) == machine_at(map, r.face).as_deref());
                let d = 0.24;
                let (s0, s1) = (at_face.min(at_face + out_dir * d), at_face.max(at_face + out_dir * d));
                let h = if intake { 0.7 } else { 0.4 };
                let ft = col(&mut rnd, l.fitting, 0.0);
                push(out, mk(s0, s1, 0.62, 0.0, h, 0.0), ft, None);
                push(out, mk(s0, s1, 0.66, h - 0.1, h - 0.04, 0.0), hex(mark::CAUTION), None);
                let bl = col(&mut rnd, l.belt, 0.0);
                push(out, mk(lo, hi, 0.46, 0.0, 0.016, 0.0), bl, None);
                return;
            }
            let b = 0.46;
            let bl = col(&mut rnd, l.belt, 0.0);
            push(out, mk(lo - b / 2.0, hi + b / 2.0, b, 0.0, 0.016, 0.0), bl, None);
            for sd in [-1.0, 1.0] {
                let rl = col(&mut rnd, l.rail, 0.0);
                push(
                    out,
                    mk(
                        lo - b / 2.0 - 0.03,
                        hi + b / 2.0 + 0.03,
                        0.05,
                        0.0,
                        0.034,
                        sd * (b / 2.0 + 0.025),
                    ),
                    rl,
                    None,
                );
            }
            if r.mount == "door" {
                for sd in [-1.0, 1.0] {
                    push(
                        out,
                        mk(lo - b / 2.0, hi + b / 2.0, 0.03, 0.0, 0.036, sd * (b / 2.0 + 0.06)),
                        hex(mark::CAUTION),
                        None,
                    );
                }
            }
        }
        _ => {}
    }
}

/// The machine whose box holds a point, if any.
fn machine_at(map: &ShipMap, p: Option<V3>) -> Option<String> {
    let p = p?;
    map.machines
        .iter()
        .find(|m| {
            let b = &m.bx;
            p.x >= b.x0 - 0.01 && p.x <= b.x1 + 0.01 && p.z >= b.z0 - 0.01 && p.z <= b.z1 + 0.01
        })
        .map(|m| m.id.clone())
}

/// What building the runs gives.
#[derive(Default)]
struct Laid {
    boxes: Vec<CBox>,
    lights: Vec<CLight>,
}

/// Lays the conduits the first time the systems' links are known in a drawn ship (and again for another ship).
#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    ship: Res<ShipScene>,
    mut scene: ResMut<ConduitScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cube: Local<Option<Handle<Mesh>>>,
) {
    let name = ship.name.clone().filter(|_| ship.root.is_some());
    if name != scene.name {
        if let Some(root) = scene.root.take() {
            commands.entity(root).despawn();
        }
        *scene = ConduitScene::default();
        scene.name = name.clone();
    }
    if scene.c.is_some() || name.is_none() {
        return;
    }
    let live = Live::of(&game, shared.as_deref());
    let (Some(map), Some(sys), Some(ship_root)) = (live.map(), live.systems(), ship.root) else {
        return;
    };
    let c = conduits_for(map, &sys.links());
    let by_id: HashMap<String, &Conduit> = c.list.iter().map(|k| (k.id.clone(), k)).collect();
    let mut laid = Laid::default();
    for (i, r) in c.runs.iter().enumerate() {
        build_run(map, &by_id, r, i, &mut laid);
    }
    let root = commands
        .spawn((Transform::IDENTITY, Visibility::Visible, Name::new("conduits")))
        .id();
    commands.entity(ship_root).add_child(root);
    // the static boxes: one mesh per room, drawn with that room's light
    let mut rooms: Vec<i64> = laid.boxes.iter().map(|b| b.room).collect();
    rooms.sort();
    rooms.dedup();
    let mut groups = Vec::new();
    for room in rooms {
        let list: Vec<usize> = (0..laid.boxes.len()).filter(|&i| laid.boxes[i].room == room).collect();
        let mesh = meshes.add(MeshBuf::default().mesh());
        let e = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ship.room_mat(room)),
                Transform::IDENTITY,
                Name::new("conduit boxes"),
            ))
            .id();
        commands.entity(root).add_child(e);
        groups.push((room, mesh, list));
    }
    // the cable lights: one mesh per conduit, its colour in its material
    let mut light_groups = Vec::new();
    let mut ids: Vec<String> = laid.lights.iter().map(|l| l.conduit.clone()).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let mut buf = MeshBuf::default();
        for l in laid.lights.iter().filter(|l| l.conduit == id) {
            buf.cube(&l.b, [1.0; 3], 1.0);
        }
        let mat = materials.add(StandardMaterial {
            base_color: paint::color(hex(mark::DEAD)),
            unlit: true,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(buf.mesh())),
                MeshMaterial3d(mat.clone()),
                Transform::IDENTITY,
                NotShadowCaster,
                Name::new("cable lights"),
            ))
            .id();
        commands.entity(root).add_child(e);
        light_groups.push((id, mat));
    }
    // moving things: glints on live pipes, cleats and scrap on the belt
    let pipes: Vec<PathW> = c
        .list
        .iter()
        .filter(|k| k.carrier == Some("pipe"))
        .map(PathW::of)
        .collect();
    let belts: Vec<PathW> = c
        .list
        .iter()
        .filter(|k| k.carrier == Some("belt"))
        .map(PathW::of)
        .collect();
    let glints: usize = pipes.iter().map(|p| (p.len / GLINT_GAP).ceil() as usize).sum();
    let cleats: usize = belts
        .iter()
        .map(|p| (p.len / CLEAT_GAP).ceil() as usize + (p.len / 2.0).ceil() as usize)
        .sum();
    let cube = cube.get_or_insert_with(|| meshes.add(paint::unit_cube())).clone();
    let frost = materials.add(StandardMaterial {
        base_color: paint::color(hex(mark::FROST)),
        unlit: true,
        ..default()
    });
    let pool = |commands: &mut Commands, n: usize, mat: Handle<StandardMaterial>| -> Vec<Entity> {
        (0..n)
            .map(|_| {
                let e = commands
                    .spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        NotShadowCaster,
                    ))
                    .id();
                commands.entity(root).add_child(e);
                e
            })
            .collect()
    };
    let cleat_mats: Vec<Handle<StandardMaterial>> = std::iter::once(mark::CLEAT)
        .chain(mark::SCRAP)
        .map(|h| {
            materials.add(StandardMaterial {
                base_color: paint::color(hex(h)),
                perceptual_roughness: 0.8,
                ..default()
            })
        })
        .collect();
    scene.glints = pool(&mut commands, glints, frost);
    scene.cleats = pool(&mut commands, cleats, cleat_mats[0].clone());
    scene.cleat_mats = cleat_mats;
    scene.state = c.list.iter().map(|k| (k.id.clone(), St::default())).collect();
    scene.boxes = laid.boxes;
    scene.lights = laid.lights;
    scene.groups = groups;
    scene.light_groups = light_groups;
    scene.pipes = pipes;
    scene.belts = belts;
    scene.root = Some(root);
    scene.c = Some(c.clone());
    scene.key = "none".into();
}

/// Each frame (conduitview.js update): how full each conduit looks, frost on live pipes, cable lights, glints and the
/// belt. The room's light is in the room's material.
#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut scene: ResMut<ConduitScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut items: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let live = Live::of(&game, shared.as_deref());
    let (Some(sys), Some(c)) = (live.systems(), scene.c.clone()) else {
        return;
    };
    let dt = time.delta_secs_f64();
    let links = sys.links();
    let k = (dt * 3.0).min(1.0);
    let mut key = String::new();
    for cd in &c.list {
        let (Some(li), Some(_)) = (cd.link, cd.carrier) else {
            continue;
        };
        let amt = links.get(li).map_or(0.0, |l| l.amount);
        let st = scene.state.entry(cd.id.clone()).or_default();
        st.shown += (amt - st.shown) * k;
        if (st.shown - amt).abs() < 0.003 {
            st.shown = amt;
        }
        st.glow = if st.shown > 0.02 {
            (0.4 + st.shown).min(1.0)
        } else {
            0.0
        };
        key += &format!("{},", (st.glow * 20.0).round() as i64);
    }
    let scene = &mut *scene;
    // the static boxes: base colour, frost on live pipes (the room's light is its material)
    if key != scene.key {
        let frost = hex(mark::FROST);
        for (_, mesh, list) in &scene.groups {
            let mut buf = MeshBuf::default();
            for &i in list {
                let b = &scene.boxes[i];
                let mut cc = b.color;
                if let Some(f) = &b.frost {
                    let g = scene.state.get(f).map_or(0.0, |s| s.glow);
                    cc = lerp(cc, frost, 0.3 * g as f32);
                }
                buf.cube(&b.b, cc, 1.0);
            }
            if let Some(mut m) = meshes.get_mut(mesh) {
                *m = buf.mesh();
            }
        }
        let dead = hex(mark::DEAD);
        for (id, mat) in &scene.light_groups {
            let g = scene.state.get(id).map_or(0.0, |s| s.glow);
            let flow = scene
                .lights
                .iter()
                .find(|l| &l.conduit == id)
                .map_or("power", |l| l.flow.as_str());
            let lit = hex(if flow == "gravity" { mark::GRAVITY } else { mark::POWER });
            let cc = lerp(dead, lit, if g > 0.0 { (0.55 + 0.45 * g) as f32 } else { 0.0 });
            if let Some(mut m) = materials.get_mut(mat) {
                // lit lights glow a little
                m.base_color = paint::color(if g > 0.0 { scale(cc, 1.4) } else { cc });
            }
        }
        scene.key = key;
    }
    // glints along live pipes, cleats and riding scrap on a running belt
    scene.time += dt;
    let mut n = 0;
    for p in &scene.pipes {
        let st = scene.state.get(&p.id).copied().unwrap_or_default();
        if st.glow <= 0.0 {
            continue;
        }
        let shift = (scene.time * GLINT_SPEED * (0.3 + 0.7 * st.shown)) % GLINT_GAP;
        let mut s = shift;
        while s < p.len {
            let (mut at, ax) = p.walk(s);
            let len = (0.3 * st.glow) as f32;
            s += GLINT_GAP;
            if ax == 'y' {
                continue;
            }
            at.y += if at.y > 0.01 {
                (PIPE / 2.0 + 0.006) as f32
            } else {
                0.024
            };
            let sc = Vec3::new(
                if ax == 'x' { len } else { 0.05 },
                0.012,
                if ax == 'z' { len } else { 0.05 },
            );
            if let Some(&e) = scene.glints.get(n)
                && let Ok((mut t, mut v, _)) = items.get_mut(e)
            {
                *t = Transform::from_translation(at).with_scale(sc);
                *v = Visibility::Inherited;
                n += 1;
            }
        }
    }
    for &e in &scene.glints[n.min(scene.glints.len())..] {
        if let Ok((_, mut v, _)) = items.get_mut(e) {
            *v = Visibility::Hidden;
        }
    }
    let mut n = 0;
    let mut put = |at: Vec3, sc: Vec3, mat: usize, n: &mut usize| {
        if let Some(&e) = scene.cleats.get(*n)
            && let Ok((mut t, mut v, mut m)) = items.get_mut(e)
        {
            *t = Transform::from_translation(at).with_scale(sc);
            *v = Visibility::Inherited;
            if m.0 != scene.cleat_mats[mat] {
                m.0 = scene.cleat_mats[mat].clone();
            }
            *n += 1;
        }
    };
    for b in &mut scene.belts {
        let st = scene.state.get(&b.id).copied().unwrap_or_default();
        b.phase = (b.phase + dt * BELT_SPEED * st.shown) % 1000.0;
        let sh = b.phase % CLEAT_GAP;
        let mut s = sh + 0.6;
        while s < b.len - 0.6 {
            let (mut at, ax) = b.walk(s);
            at.y = 0.022;
            let sc = if ax == 'x' {
                Vec3::new(0.05, 0.014, 0.4)
            } else {
                Vec3::new(0.4, 0.014, 0.05)
            };
            put(at, sc, 0, &mut n);
            s += CLEAT_GAP;
        }
        // scrap riding on it, now and then, while it runs
        if st.shown > 0.05 {
            let sp = b.phase % 2.0;
            let (mut s, mut k) = (sp + 0.6, 0i64);
            while s < b.len - 0.6 {
                // the same piece keeps its look as it travels
                let slot = ((b.phase - sp) / 2.0).floor() as i64 - k;
                let u = slot as i32 as u32;
                if u.wrapping_mul(2654435761) % 3 != 0 {
                    let (mut at, _) = b.walk(s);
                    let z = 0.1 + (u.wrapping_mul(40503) % 5) as f32 * 0.015;
                    at.y = 0.03 + z / 2.0;
                    put(at, Vec3::splat(z), 1 + (u as u64 * 7 % 3) as usize, &mut n);
                }
                s += 2.0;
                k += 1;
            }
        }
    }
    for &e in &scene.cleats[n.min(scene.cleats.len())..] {
        if let Ok((_, mut v, _)) = items.get_mut(e) {
            *v = Visibility::Hidden;
        }
    }
}
