//! The mature look for the small robots and the giant (key L): drawing only. The simulation never sees these cubes.
//! Each drawn body is tied cube by cube to the simulation's own cubes. A drawn cube shows only while the cube it stands
//! on (its parent) is there and not pushed aside, and it glows when that cube was cut. So every cut, melt, hole and
//! broken-off piece shows on the drawn body too, and pieces keep their look wherever they fly (a grid's `skin` tag
//! goes with its cubes). Ported from src/skins.js.
use std::collections::HashMap;
use std::sync::OnceLock;

use sim::voxels::{FighterGrids, Grid, MAT, V, js_round, mature_grids, monster_grids, robot_frame};

use MAT as M;

/// A fixed scatter: the same cube always gets the same number. Never a random generator: the dice belong to the
/// fight.
pub fn hash(x: i64, y: i64, z: i64, k: i64) -> f64 {
    let m = |a: i64, b: u32| (a as i32 as u32).wrapping_mul(b);
    let mut h = m(x, 374761393)
        .wrapping_add(m(y, 668265263))
        .wrapping_add(m(z, 1274126177))
        .wrapping_add(m(k, 1103515245));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f64 / 4294967296.0
}

/// How deep each cube sits: 0 on the surface, 1 just under it, 2 further in (capped).
fn depths(g: &Grid) -> Vec<u8> {
    let mut d = vec![255u8; g.mat.len()];
    let mut edge = Vec::new();
    g.each(|x, y, z, _, i| {
        if g.on_surface(x as i64, y as i64, z as i64) {
            d[i] = 0;
            edge.push((x as i64, y as i64, z as i64));
        }
    });
    for k in 1..=2u8 {
        let mut next = Vec::new();
        for &(x, y, z) in &edge {
            for (a, b, c) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (nx, ny, nz) = (x + a, y + b, z + c);
                if g.get(nx, ny, nz) != 0 {
                    let j = g.i(nx as usize, ny as usize, nz as usize);
                    if d[j] == 255 {
                        d[j] = k;
                        next.push((nx, ny, nz));
                    }
                }
            }
        }
        edge = next;
    }
    for v in d.iter_mut() {
        if *v == 255 {
            *v = 2;
        }
    }
    d
}

/// A drawn body tied to the simulation's grid it is drawn over.
#[derive(Clone, Debug)]
pub struct Design {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub ox: f64,
    pub oy: f64,
    pub oz: f64,
    /// the drawn cubes' edge in metres
    pub s: f64,
    /// the origin of the simulation's grid it was tied to
    pub o: [f64; 3],
    /// each drawn cube: its index in the drawn grid, its material, its depth, and its parent's (x, y, z) in the
    /// simulation's grid
    pub di: Vec<usize>,
    pub dm: Vec<u8>,
    pub dd: Vec<u8>,
    pub pp: Vec<i64>,
    /// the simulation's rot shows through (the small robots)
    pub wire: bool,
}

/// Paints one drawn cube: (x, y, z, material, depth, px, py, pz) to a material, 0 to leave it out. p is its middle in
/// metres in the part's frame, which both grids share.
type Paint<'a> = dyn Fn(i64, i64, i64, u8, u8, f64, f64, f64) -> u8 + 'a;

/// Ties a drawn body to the simulation's grid it is drawn over: each drawn cube to the cube it lies in, or the nearest
/// one.
fn tie(look: &Grid, sim: &Grid, paint: &Paint) -> Design {
    let s = look.cube();
    let dep = depths(look);
    let mut sim_cubes = Vec::new();
    sim.each(|x, y, z, _, _| {
        sim_cubes.push((
            x as i64,
            y as i64,
            z as i64,
            sim.lx(x as f64),
            sim.ly(y as f64),
            sim.lz(z as f64),
        ))
    });
    let (mut di, mut dm, mut dd, mut pp) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    look.each(|x, y, z, m, i| {
        let px = (x as f64 + 0.5 - look.ox) * s;
        let py = (y as f64 + 0.5 - look.oy) * s;
        let pz = (z as f64 + 0.5 - look.oz) * s;
        let mut sx = (px / V + sim.ox).floor() as i64;
        let mut sy = (py / V + sim.oy).floor() as i64;
        let mut sz = (pz / V + sim.oz).floor() as i64;
        if sim.get(sx, sy, sz) == 0 {
            let mut bd = 1e9;
            for &(cx, cy, cz, lx, ly, lz) in &sim_cubes {
                let d = (lx - px).powi(2) + (ly - py).powi(2) + (lz - pz).powi(2);
                if d < bd {
                    bd = d;
                    (sx, sy, sz) = (cx, cy, cz);
                }
            }
        }
        let out = paint(x as i64, y as i64, z as i64, m, dep[i], px, py, pz);
        if out == 0 {
            return;
        }
        di.push(i);
        dm.push(out);
        dd.push(dep[i]);
        pp.extend([sx, sy, sz]);
    });
    Design {
        nx: look.nx,
        ny: look.ny,
        nz: look.nz,
        ox: look.ox,
        oy: look.oy,
        oz: look.oz,
        s,
        o: [sim.ox, sim.oy, sim.oz],
        di,
        dm,
        dd,
        pp,
        wire: false,
    }
}

/// The drawn body over a grid as it is now: only what still stands on a cube that is there.
pub fn dress(g: &Grid, d: &Design) -> Grid {
    let mut out = Grid::new(d.nx, d.ny, d.nz, d.ox, d.oy, d.oz);
    let dx = js_round(g.ox - d.o[0]) as i64;
    let dy = js_round(g.oy - d.o[1]) as i64;
    let dz = js_round(g.oz - d.o[2]) as i64;
    out.s = Some(d.s);
    for k in 0..d.di.len() {
        let (x, y, z) = (d.pp[k * 3] + dx, d.pp[k * 3 + 1] + dy, d.pp[k * 3 + 2] + dz);
        if !g.inside(x, y, z) {
            continue;
        }
        let j = g.i(x as usize, y as usize, z as usize);
        let m = g.mat[j];
        if m == 0 || g.parted[j] != 0 {
            continue;
        }
        let mut dm = d.dm[k];
        if d.wire && m == M::WIRE {
            // the simulation's rot: where its cube shows wiring, the drawn plate is gone and the wiring shows through
            if d.dd[k] == 0 {
                continue;
            }
            if d.dd[k] == 1 {
                dm = if (d.di[k] * 7) % 5 < 2 { M::WIRE } else { M::GRIME };
            }
        }
        out.mat[d.di[k]] = dm;
        out.heat[d.di[k]] = g.heat[j];
        out.count += 1;
    }
    out
}

// ------------------------------------------------------------ the small robots: the fighter's mature frame, left to rot
// Same shapes as the fighter's mature body. Plates rusted (rust and grime stay theirs), some missing over the bare
// frame, seams dead or failing, the visor cracked and broken at one corner. Each robot's own rot (the simulation's
// missing cubes and wiring) shows through on top of this, so no two look alike.
fn role_k(role: &str) -> i64 {
    match role {
        "pelvis" => 1,
        "torso" => 2,
        "head" => 3,
        "uarmL" | "uarmR" => 4,
        "farmL" | "farmR" => 5,
        "thighL" | "thighR" => 6,
        "shinL" | "shinR" => 7,
        _ => 8,
    }
}

fn robot_look(role: &str, look: &Grid, sim: &Grid) -> Design {
    let k = role_k(role);
    let s = look.cube();
    tie(look, sim, &|x, y, z, m, dep, px, py, pz| {
        // inside: a dark corroded frame, a few wires
        if dep > 0 {
            return if hash(x, y, z, k) < 0.08 {
                M::WIRE
            } else if dep > 1 {
                M::GRIME
            } else {
                M::R_FRAME
            };
        }
        let cell = |n: i64| hash(x.div_euclid(n), y.div_euclid(n), z.div_euclid(n), k * 7 + n);
        let low = role.starts_with("foot") || (role.starts_with("shin") && py < -0.3);
        if role == "head" {
            // the visor: dark, a crack across it, and a corner broken out
            if m == M::FRAME && pz > 0.02 && py > 0.1 {
                let crack = (py - 0.19 - (px + 0.03) * 0.9).abs() < s * 0.6 && pz > 0.08;
                if px < -0.035 && py < 0.16 && pz > 0.07 {
                    return 0; // the broken corner
                }
                return if crack { M::R_CRACK } else { M::R_VISOR };
            }
        }
        if m == M::SEAM {
            // dead strips; on the chest and the right forearm a stretch still flickers
            if role == "torso" && py > 0.44 {
                return M::R_LIGHT;
            }
            if role == "farmR" && py > -0.3 {
                return M::R_LIGHT;
            }
            return M::R_SEAM;
        }
        if m == M::FRAME {
            return M::GRIME;
        }
        if m == M::FRAME_L {
            return M::R_FRAME;
        }
        // plates: a few are gone, showing the frame under them; the rest rusted through, a little old paint left,
        // grime low down
        if cell(4) < 0.1 && role != "head" {
            return 0;
        }
        if low && cell(3) < 0.4 {
            return M::GRIME;
        }
        if m == M::SHELL_D {
            return if cell(3) < 0.25 { M::GRIME } else { M::RUST_D };
        }
        let c = cell(5);
        if c < 0.16 {
            M::R_PAINT
        } else if c < 0.3 {
            M::RUST_D
        } else {
            M::RUST
        }
    })
}

// ------------------------------------------------------------ the giant: a heavy war machine on the same skeleton
// Dark armour plates over a darker chassis, steel rams down the backs of the limbs, steel fingers for claws, louvred
// vanes for wings, an armoured boom for a tail. Violet is still the giant's: its optics, the vents along its back and
// a few markings. The cubes are the simulation's own (same frame and size), so only the paint and a few small cuts in
// the shape differ.
fn giant_look(role: &str, sim: &Grid) -> Design {
    let mut look = Grid::new(sim.nx, sim.ny, sim.nz, sim.ox, sim.oy, sim.oz);
    sim.each(|x, y, z, m, _| look.set(x, y, z, m));
    look.s = Some(V);
    // "legL0" is kind "leg", segment 0, left; "body" is kind "body", segment 0
    let digits = role.trim_start_matches(|c: char| !c.is_ascii_digit());
    let seg: i64 = if role.ends_with(|c: char| c.is_ascii_digit()) {
        digits.parse().unwrap_or(0)
    } else {
        0
    };
    let stem = role.trim_end_matches(|c: char| c.is_ascii_digit());
    let right = stem.ends_with('R');
    let kind = stem.strip_suffix(['L', 'R']).unwrap_or(stem);
    let look = &look;
    tie(look, sim, &|x, y, z, m, dep, px, py, pz| {
        if m == M::GUTS || m == M::GUTS_L {
            return if dep < 2 && hash(x, y, z, 9) < 0.18 {
                M::G_FRAME
            } else {
                m
            };
        }
        let ax = px.abs();
        let has = |x: i64, y: i64, z: i64| look.get(x, y, z) != 0;
        match kind {
            "body" => {
                if m == M::SPINE {
                    // the blades down the back: heat-sink fins, glowing violet where they leave the hull
                    let root = (1..=3).any(|k| {
                        let q = look.get(x, y, z + k);
                        q != 0 && q != M::SPINE
                    });
                    return if root && dep == 0 {
                        M::G_GLOW
                    } else if y % 4 == 0 {
                        M::G_FRAME
                    } else {
                        M::G_STEEL_D
                    };
                }
                if dep > 0 {
                    return M::G_FRAME;
                }
                let band = y % 6 == 0;
                if m == M::PLATE {
                    // the banded front: armour plates, a narrow violet slit at the middle of the chest
                    if ax < 0.1 && py > 1.25 && py < 1.75 {
                        return M::G_GLOW;
                    }
                    if py > 1.5 && ax > 0.55 {
                        return if z % 6 == 0 { M::G_FRAME } else { M::G_VIOLET }; // shoulder markings
                    }
                    return if band { M::G_FRAME } else { M::G_ARMOR_L };
                }
                if ax < 0.05 && pz > 0.1 {
                    return M::G_FRAME; // the centre seam down the front
                }
                if band || x % 10 == 0 { M::G_FRAME } else { M::G_ARMOR }
            }
            "head" => {
                if m == M::EYE_M {
                    return M::G_GLOW;
                }
                if m == M::CLAW {
                    return M::G_STEEL_D; // the old teeth: a grille
                }
                if m == M::SPINE {
                    // the crest: an antenna fin
                    return if pz < -0.05 && dep == 0 && y % 3 == 0 {
                        M::G_GLOW
                    } else {
                        M::G_STEEL_D
                    };
                }
                if dep > 0 {
                    return M::G_FRAME;
                }
                // a visor slit along each side of the head at the height of the optics, framed in black
                let side = !has(x - 1, y, z) || !has(x + 1, y, z) || !has(x, y, z + 1);
                let under = has(x, y + 1, z);
                if side && under && (18..=19).contains(&y) && pz > 0.55 {
                    return M::G_GLOW;
                }
                if side && under && (17..=20).contains(&y) && pz > 0.5 {
                    return M::G_FRAME;
                }
                if y < 14 {
                    return if y % 3 == 0 { M::G_FRAME } else { M::G_ARMOR }; // the jaw
                }
                if m == M::PLATE {
                    if z % 7 == 0 { M::G_FRAME } else { M::G_ARMOR_L }
                } else {
                    M::G_ARMOR
                }
            }
            "leg" | "arm" => {
                if m == M::JOINT {
                    return if dep == 0 && hash(x, y, z, 3) < 0.5 {
                        M::G_STEEL_D
                    } else {
                        M::G_JOINT
                    };
                }
                if m == M::CLAW {
                    return if z % 3 == 0 { M::G_STEEL_D } else { M::G_STEEL }; // fingers and toe clamps
                }
                if dep > 0 {
                    return M::G_FRAME;
                }
                // a ram down the back (low y) of each long segment, and plates over the front
                let back = py < -0.12 && ax < 0.14 && seg < 2;
                if back {
                    return if z % 5 == 0 { M::G_FRAME } else { M::G_STEEL };
                }
                if z % 7 == 0 {
                    return M::G_FRAME;
                }
                if kind == "arm" && seg == 1 && py > 0.15 && pz > 0.55 && pz < 0.75 {
                    return M::G_VIOLET; // a band on the forearm
                }
                if kind == "leg" && seg == 0 && py > 0.2 && pz > 0.3 && pz < 0.45 {
                    return M::G_VIOLET; // and on the thigh
                }
                if m == M::PLATE { M::G_ARMOR_L } else { M::G_ARMOR }
            }
            "wing" => {
                if m == M::JOINT {
                    return M::G_JOINT;
                }
                if m == M::CLAW {
                    return M::G_STEEL;
                }
                let out: i64 = if right { -1 } else { 1 };
                let edge = px * (out as f64) < 0.135; // the leading spar
                if m == M::SKIN {
                    // the spar, and the struts
                    return if edge && py > 0.0 { M::G_ARMOR_L } else { M::G_STEEL_D };
                }
                // the membrane: louvred vanes with gaps between, the trailing edge painted violet
                if z % 3 == 2 {
                    return 0;
                }
                if !has(x + out, y, z) {
                    return M::G_VIOLET;
                }
                if z % 3 == 0 { M::G_ARMOR } else { M::G_FRAME }
            }
            "tail" => {
                if m == M::JOINT {
                    return M::G_JOINT;
                }
                if dep > 0 {
                    return M::G_FRAME;
                }
                if m == M::SPINE {
                    // a cable run, the tip a ram's edge
                    return if seg == 7 {
                        M::G_STEEL
                    } else if y % 2 != 0 {
                        M::G_STEEL_D
                    } else {
                        M::G_FRAME
                    };
                }
                if seg < 7 && z >= 10 {
                    return M::G_ARMOR_L; // a collar at the end of each section
                }
                if seg < 7 && z <= 2 {
                    return M::G_FRAME;
                }
                M::G_ARMOR
            }
            _ => m,
        }
    })
}

// ------------------------------------------------------------ which body goes over which grid
/// Every drawn body, made once: the robots' and the giant's designs by "kind:role", the frames to know an untagged
/// grid by, and the fighter's finer body.
pub struct Skins {
    designs: HashMap<String, Design>,
    /// a robot's and the giant's frames (nx, ny, nz, ox, oy, oz) to their role: left and right share one, the first
    /// wins (left)
    frames_robot: HashMap<String, String>,
    frames_giant: HashMap<String, String>,
    /// the fighter's mature look
    pub fine: FighterGrids,
}

fn frame_key(g: &Grid) -> String {
    format!("{},{},{},{},{},{}", g.nx, g.ny, g.nz, g.ox, g.oy, g.oz)
}

impl Skins {
    fn build() -> Self {
        let fine = mature_grids();
        let frame = robot_frame();
        let giant = monster_grids();
        let mut designs = HashMap::new();
        let mut frames_robot = HashMap::new();
        let mut frames_giant = HashMap::new();
        for (role, sim) in frame.parts() {
            if let Some(look) = fine.get(role) {
                let mut d = robot_look(role, look, sim);
                d.wire = true;
                designs.insert(format!("robot:{role}"), d);
            }
            frames_robot.entry(frame_key(sim)).or_insert_with(|| role.to_string());
        }
        for (role, sim) in giant.parts() {
            designs.insert(format!("giant:{role}"), giant_look(&role, sim));
            frames_giant.entry(frame_key(sim)).or_insert(role);
        }
        Skins {
            designs,
            frames_robot,
            frames_giant,
            fine,
        }
    }
    /// The drawn body for "kind:role", if there is one.
    pub fn design(&self, tag: &str) -> Option<&Design> {
        self.designs.get(tag)
    }
    /// A shared game's page gets grids without their tag: know them by their frame (left and right share one; the
    /// part's name decides, else left), and a robot's from the giant's by their rust.
    fn guess(&self, g: &Grid, owner: &str, role: &str) -> Option<String> {
        if owner == "F" {
            return None;
        }
        let rusty = g
            .mat
            .iter()
            .any(|&m| matches!(m, M::RUST | M::RUST_D | M::GRIME | M::WIRE));
        let (kind, frames) = if rusty {
            ("robot", &self.frames_robot)
        } else {
            ("giant", &self.frames_giant)
        };
        let mut r = frames.get(&frame_key(g))?.clone();
        if kind == "robot" && role.ends_with('R') && r.ends_with('L') {
            r.pop();
            r.push('R');
        }
        Some(format!("{kind}:{r}"))
    }
}

/// The drawn bodies, made on first use.
pub fn skins() -> &'static Skins {
    static SKINS: OnceLock<Skins> = OnceLock::new();
    SKINS.get_or_init(Skins::build)
}

/// The drawn body for a part's grid, or None to draw its own cubes. `owner` and `role` are the part's (the JS
/// `p.owner`, `p.role`); they only matter for grids that lost their tag.
pub fn skin_of(g: &Grid, owner: &str, role: &str) -> Option<&'static Design> {
    let s = skins();
    match &g.skin {
        Some(t) => s.design(t),
        None => s.guess(g, owner, role).and_then(|t| s.design(&t)),
    }
}

/// The fighter's finer body part for the mature look (drawing only).
pub fn fine_grid(role: &str) -> Option<&'static Grid> {
    skins().fine.get(role)
}

/// How the bodies are drawn: the mature look (finer, adult proportions, the drawn bodies) or the classic look (each
/// part's own cubes). L switches in the JS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Mature,
    Classic,
}

/// The cubes a part is drawn from. In the mature look a whole fighter part uses the finer body; a robot's or the
/// giant's part, whole or cut, its drawn body, which the caller rebuilds whenever its own cubes change. Anything else,
/// and the classic look: its own cubes. `start` is the part's cube count when it was made (the JS `p.start`).
pub fn shape<'a>(look: Look, g: &'a Grid, owner: &str, role: &str, start: usize) -> std::borrow::Cow<'a, Grid> {
    use std::borrow::Cow;
    if look != Look::Mature {
        return Cow::Borrowed(g);
    }
    // a fighter part with a skin of its own (a grafted robot part, or nano-matter) is drawn by that skin below
    if owner == "F" && g.skin.is_none() {
        return if g.count != start {
            Cow::Borrowed(g)
        } else {
            fine_grid(role).map_or(Cow::Borrowed(g), Cow::Borrowed)
        };
    }
    match skin_of(g, owner, role) {
        Some(d) => Cow::Owned(dress(g, d)),
        None => Cow::Borrowed(g),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::voxels::robot_grids;

    fn fnv(a: &[u8]) -> u32 {
        let mut h: u32 = 0x811c9dc5;
        for &b in a {
            h ^= b as u32;
            h = h.wrapping_mul(0x01000193);
        }
        h
    }
    fn fnv_pp(pp: &[i64]) -> u32 {
        // the JS hashes its Int16Array's bytes (little-endian)
        let bytes: Vec<u8> = pp.iter().flat_map(|&v| (v as i16).to_le_bytes()).collect();
        fnv(&bytes)
    }
    fn counts(g: &Grid) -> String {
        let mut c = [0usize; 256];
        for &m in &g.mat {
            c[m as usize] += 1;
        }
        (1..256)
            .filter(|&m| c[m] > 0)
            .map(|m| format!("{m}:{}", c[m]))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The drawn bodies match the JS: dressing each fresh grid gives the same cubes, and each is tied to the same
    /// parents. The expected lines come from running src/skins.js under node.
    #[test]
    fn dress_matches_the_js() {
        let mut got = Vec::new();
        let mut add = |set: &str, name: &str, g: &Grid| {
            if let Some(d) = skin_of(g, "Z", name) {
                let dr = dress(g, d);
                got.push(format!(
                    "{set}+dress {name} {}x{}x{} n={} h={:x} di={} pp={:x} | {}",
                    dr.nx,
                    dr.ny,
                    dr.nz,
                    dr.count,
                    fnv(&dr.mat),
                    d.di.len(),
                    fnv_pp(&d.pp),
                    counts(&dr)
                ));
            }
        };
        for (k, g) in monster_grids().parts() {
            add("monster", &k, g);
        }
        for (k, g) in robot_frame().parts() {
            add("frame", k, g);
        }
        for s in [1, 2, 3, 7] {
            for (k, g) in robot_grids(s as f64).parts() {
                add(&format!("robot{s}"), k, g);
            }
        }
        let want: Vec<&str> = JS.lines().filter(|l| !l.trim().is_empty()).collect();
        let mut bad = 0;
        for w in &want {
            if !got.iter().any(|g| g == w) {
                bad += 1;
                let key: Vec<&str> = w.splitn(3, ' ').take(2).collect();
                let near = got.iter().find(|g| g.splitn(3, ' ').take(2).eq(key.iter().copied()));
                eprintln!(
                    "differs:\n  js:   {w}\n  rust: {}",
                    near.map_or("(none)", |s| s.as_str())
                );
            }
        }
        assert_eq!(got.len(), want.len());
        assert_eq!(bad, 0, "{bad} drawn bodies differ from the JS");
    }

    #[test]
    fn untagged_grids_are_known_by_their_frame() {
        let mut g = robot_frame().uarm_r.clone();
        g.skin = None;
        assert!(std::ptr::eq(
            skin_of(&g, "Z", "uarmR").unwrap(),
            skins().design("robot:uarmR").unwrap()
        ));
        let mut b = monster_grids().body.clone();
        b.skin = None;
        assert!(std::ptr::eq(
            skin_of(&b, "M", "body").unwrap(),
            skins().design("giant:body").unwrap()
        ));
        assert!(skin_of(&g, "F", "uarmR").is_none());
    }

    const JS: &str = r#"
monster+dress tail0 14x20x12 n=2048 h=33c6336f di=2048 pp=72c53acd | 7:476 9:339 39:228 40:158 41:515 43:132 46:200
monster+dress tail1 14x18x12 n=1728 h=83ec15d5 di=1728 pp=7201480d | 7:393 9:260 39:200 40:126 41:457 43:132 46:160
monster+dress tail2 12x18x12 n=1528 h=c083a6d3 di=1528 pp=e4f8f34d | 7:327 9:220 39:184 40:108 41:441 43:120 46:128
monster+dress tail3 12x16x12 n=1256 h=efa52e1d di=1256 pp=fd91dccd | 7:252 9:169 39:156 40:80 41:383 43:120 46:96
monster+dress tail4 10x16x12 n=960 h=5835673f di=960 pp=d931f8dd | 7:212 9:93 39:140 40:66 41:281 43:96 46:72
monster+dress tail5 10x14x12 n=736 h=858a3237 di=736 pp=7ee93c3d | 7:146 9:63 39:112 40:42 41:229 43:96 46:48
monster+dress tail6 8x14x12 n=634 h=96594a0f di=634 pp=d8da6efa | 7:72 9:44 39:96 40:32 41:258 43:100 46:32
monster+dress tail7 8x22x20 n=1144 h=2964ba31 di=1144 pp=9d909375 | 7:36 9:23 39:616 41:405 42:32 46:32
monster+dress body 22x38x42 n=5936 h=709a3741 di=5936 pp=ff415cd5 | 7:1713 9:1161 39:863 40:296 41:1463 43:122 44:184 45:134
monster+dress head 18x28x32 n=3942 h=6ddcdfa3 di=3942 pp=fc2c05f0 | 7:671 9:435 39:710 40:454 41:1366 43:196 45:110
monster+dress legL0 14x16x20 n=2198 h=f183c899 di=2198 pp=844baef8 | 7:500 9:323 39:518 40:102 41:555 42:96 43:24 44:40 46:40
monster+dress legL1 14x16x18 n=928 h=f393f4b0 di=928 pp=bad70545 | 7:143 9:83 39:204 40:116 41:270 42:64 43:15 46:33
monster+dress legL2 14x6x24 n=908 h=47cf78f9 di=908 pp=abcb9cf5 | 7:28 9:30 39:414 40:56 41:244 42:48 43:50 46:38
monster+dress legR0 14x16x20 n=2198 h=18d4f72b di=2198 pp=844baef8 | 7:499 9:324 39:518 40:102 41:555 42:96 43:24 44:40 46:40
monster+dress legR1 14x16x18 n=928 h=abdbe68e di=928 pp=bad70545 | 7:144 9:82 39:204 40:116 41:270 42:64 43:15 46:33
monster+dress legR2 14x6x24 n=908 h=47cf78f9 di=908 pp=abcb9cf5 | 7:28 9:30 39:414 40:56 41:244 42:48 43:50 46:38
monster+dress armL0 10x10x18 n=1100 h=229b53eb di=1100 pp=beae3f4d | 7:256 9:111 39:224 40:136 41:265 42:68 43:20 46:20
monster+dress armL1 14x10x28 n=1392 h=647af11e di=1392 pp=cda53165 | 7:154 9:92 39:190 40:182 41:366 42:250 43:131 44:6 46:21
monster+dress armR0 10x10x18 n=1100 h=be9b353f di=1100 pp=beae3f4d | 7:260 9:107 39:224 40:136 41:265 42:68 43:20 46:20
monster+dress armR1 14x10x28 n=1392 h=f95a523c di=1392 pp=cda53165 | 7:155 9:91 39:190 40:182 41:366 42:250 43:131 44:6 46:21
monster+dress wingL0 22x6x26 n=935 h=1da60897 di=935 pp=a0ab28bd | 39:216 40:95 41:160 43:404 44:28 46:32
monster+dress wingL1 22x6x36 n=809 h=67c90093 di=809 pp=147df541 | 39:122 40:119 41:84 42:16 43:406 44:30 46:32
monster+dress wingR0 22x6x26 n=935 h=b1d4e327 di=935 pp=794ad39c | 39:216 40:95 41:160 43:404 44:28 46:32
monster+dress wingR1 22x6x36 n=809 h=6122fea3 di=809 pp=9fc9a884 | 39:122 40:119 41:84 42:16 43:406 44:30 46:32
frame+dress pelvis 17x14x10 n=813 h=a20f2360 di=813 pp=b006a86d | 16:77 17:50 18:382 19:49 34:255
frame+dress torso 23x27x13 n=2115 h=d954dd5c di=2115 pp=7f9edb43 | 16:297 17:196 18:809 19:106 33:86 34:615 35:3 36:3
frame+dress head 7x15x11 n=320 h=3504e7a0 di=320 pp=34a08e4c | 16:55 17:57 18:75 19:11 34:88 37:31 38:3
frame+dress uarmL 9x21x9 n=392 h=eac0d31e di=392 pp=74ce62df | 16:125 17:46 18:43 19:10 33:13 34:155
frame+dress uarmR 9x21x9 n=381 h=777751b2 di=381 pp=c839252 | 16:108 17:48 18:51 19:11 33:8 34:155
frame+dress farmL 7x25x7 n=277 h=4bc9b48d di=277 pp=197dbbb7 | 16:36 17:56 18:26 19:8 33:12 34:127 35:12
frame+dress farmR 7x25x7 n=267 h=745cdc65 di=267 pp=74360cc7 | 16:34 17:48 18:26 19:8 33:12 34:127 35:4 36:8
frame+dress thighL 7x19x8 n=523 h=7b621842 di=523 pp=e4dcdd51 | 16:150 17:21 18:113 19:15 33:51 34:173
frame+dress thighR 7x19x8 n=527 h=4933169a di=527 pp=f9140b19 | 16:140 17:32 18:113 19:15 33:54 34:173
frame+dress shinL 5x19x7 n=168 h=d0a6f197 di=168 pp=7f1fc97b | 16:28 17:43 18:57 19:2 34:29 35:9
frame+dress shinR 5x19x7 n=168 h=7dcfdb26 di=168 pp=7f1fc97b | 16:28 17:36 18:64 19:2 34:29 35:9
frame+dress footL 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
frame+dress footR 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot1+dress pelvis 17x14x10 n=741 h=12b3841e di=813 pp=b006a86d | 16:67 17:44 18:380 19:59 34:191
robot1+dress torso 23x27x13 n=2077 h=6de105e2 di=2115 pp=7f9edb43 | 16:280 17:186 18:809 19:106 33:80 34:610 35:3 36:3
robot1+dress head 7x15x11 n=320 h=3504e7a0 di=320 pp=34a08e4c | 16:55 17:57 18:75 19:11 34:88 37:31 38:3
robot1+dress uarmL 9x21x9 n=380 h=da9b32a4 di=392 pp=74ce62df | 16:114 17:45 18:49 19:11 33:13 34:148
robot1+dress uarmR 9x21x9 n=374 h=24a11245 di=381 pp=c839252 | 16:101 17:48 18:53 19:12 33:8 34:152
robot1+dress farmL 7x25x7 n=250 h=fda2f273 di=277 pp=197dbbb7 | 16:33 17:54 18:25 19:6 33:12 34:108 35:12
robot1+dress farmR 7x25x7 n=263 h=1f5edfe6 di=267 pp=74360cc7 | 16:34 17:47 18:25 19:8 33:12 34:125 35:4 36:8
robot1+dress thighL 7x19x8 n=523 h=7b621842 di=523 pp=e4dcdd51 | 16:150 17:21 18:113 19:15 33:51 34:173
robot1+dress thighR 7x19x8 n=527 h=4933169a di=527 pp=f9140b19 | 16:140 17:32 18:113 19:15 33:54 34:173
robot1+dress shinL 5x19x7 n=165 h=440c9411 di=168 pp=7f1fc97b | 16:28 17:43 18:54 19:2 34:29 35:9
robot1+dress shinR 5x19x7 n=161 h=d3e7259c di=168 pp=7f1fc97b | 16:28 17:32 18:61 19:2 34:29 35:9
robot1+dress footL 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot1+dress footR 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot2+dress pelvis 17x14x10 n=659 h=f8400597 di=813 pp=b006a86d | 16:60 17:37 18:331 19:43 34:188
robot2+dress torso 23x27x13 n=1998 h=1805eb14 di=2115 pp=7f9edb43 | 16:286 17:173 18:774 19:106 33:75 34:578 35:3 36:3
robot2+dress head 7x15x11 n=317 h=f412bb10 di=320 pp=34a08e4c | 16:52 17:57 18:75 19:11 34:88 37:31 38:3
robot2+dress uarmL 9x21x9 n=386 h=6ff225be di=392 pp=74ce62df | 16:119 17:46 18:43 19:10 33:13 34:155
robot2+dress uarmR 9x21x9 n=355 h=430041f2 di=381 pp=c839252 | 16:95 17:47 18:51 19:9 33:5 34:148
robot2+dress farmL 7x25x7 n=277 h=4bc9b48d di=277 pp=197dbbb7 | 16:36 17:56 18:26 19:8 33:12 34:127 35:12
robot2+dress farmR 7x25x7 n=251 h=9e14ead6 di=267 pp=74360cc7 | 16:34 17:37 18:26 19:8 33:12 34:122 35:4 36:8
robot2+dress thighL 7x19x8 n=523 h=7b621842 di=523 pp=e4dcdd51 | 16:150 17:21 18:113 19:15 33:51 34:173
robot2+dress thighR 7x19x8 n=527 h=4933169a di=527 pp=f9140b19 | 16:140 17:32 18:113 19:15 33:54 34:173
robot2+dress shinL 5x19x7 n=154 h=87d6c75c di=168 pp=7f1fc97b | 16:26 17:42 18:47 19:2 34:28 35:9
robot2+dress shinR 5x19x7 n=166 h=58bd69c9 di=168 pp=7f1fc97b | 16:28 17:35 18:63 19:2 34:29 35:9
robot2+dress footL 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot2+dress footR 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot3+dress pelvis 17x14x10 n=654 h=79596a65 di=813 pp=b006a86d | 16:61 17:34 18:309 19:50 34:200
robot3+dress torso 23x27x13 n=2018 h=54ac816a di=2115 pp=7f9edb43 | 16:293 17:171 18:773 19:106 33:85 34:584 35:3 36:3
robot3+dress head 7x15x11 n=309 h=5b9433c2 di=320 pp=34a08e4c | 16:52 17:49 18:75 19:11 34:88 37:31 38:3
robot3+dress uarmL 9x21x9 n=376 h=11031b00 di=392 pp=74ce62df | 16:113 17:42 18:43 19:10 33:13 34:155
robot3+dress uarmR 9x21x9 n=348 h=daddb1dc di=381 pp=c839252 | 16:100 17:46 18:51 19:11 33:8 34:132
robot3+dress farmL 7x25x7 n=268 h=39b2b222 di=277 pp=197dbbb7 | 16:33 17:54 18:38 19:11 33:12 34:108 35:12
robot3+dress farmR 7x25x7 n=254 h=7e007e01 di=267 pp=74360cc7 | 16:34 17:38 18:25 19:8 33:12 34:125 35:4 36:8
robot3+dress thighL 7x19x8 n=523 h=7b621842 di=523 pp=e4dcdd51 | 16:150 17:21 18:113 19:15 33:51 34:173
robot3+dress thighR 7x19x8 n=527 h=4933169a di=527 pp=f9140b19 | 16:140 17:32 18:113 19:15 33:54 34:173
robot3+dress shinL 5x19x7 n=163 h=e56da676 di=168 pp=7f1fc97b | 16:28 17:42 18:53 19:2 34:29 35:9
robot3+dress shinR 5x19x7 n=167 h=4ce057b di=168 pp=7f1fc97b | 16:28 17:35 18:64 19:2 34:29 35:9
robot3+dress footL 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot3+dress footR 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot7+dress pelvis 17x14x10 n=785 h=283effe6 di=813 pp=b006a86d | 16:65 17:48 18:377 19:49 34:246
robot7+dress torso 23x27x13 n=2049 h=4cc8aad2 di=2115 pp=7f9edb43 | 16:282 17:176 18:799 19:112 33:86 34:588 35:3 36:3
robot7+dress head 7x15x11 n=290 h=cc912a73 di=320 pp=34a08e4c | 16:55 17:57 18:49 19:10 34:85 37:31 38:3
robot7+dress uarmL 9x21x9 n=387 h=5bca4eee di=392 pp=74ce62df | 16:120 17:46 18:43 19:10 33:13 34:155
robot7+dress uarmR 9x21x9 n=377 h=3df9fe27 di=381 pp=c839252 | 16:105 17:47 18:51 19:11 33:8 34:155
robot7+dress farmL 7x25x7 n=262 h=24e4a7e7 di=277 pp=197dbbb7 | 16:36 17:52 18:23 19:8 33:12 34:119 35:12
robot7+dress farmR 7x25x7 n=240 h=2f4fc3bf di=267 pp=74360cc7 | 16:31 17:46 18:25 19:6 33:12 34:108 35:4 36:8
robot7+dress thighL 7x19x8 n=523 h=7b621842 di=523 pp=e4dcdd51 | 16:150 17:21 18:113 19:15 33:51 34:173
robot7+dress thighR 7x19x8 n=527 h=4933169a di=527 pp=f9140b19 | 16:140 17:32 18:113 19:15 33:54 34:173
robot7+dress shinL 5x19x7 n=146 h=bdc76786 di=168 pp=7f1fc97b | 16:28 17:34 18:44 19:2 34:29 35:9
robot7+dress shinR 5x19x7 n=148 h=c7b33852 di=168 pp=7f1fc97b | 16:26 17:36 18:47 19:2 34:28 35:9
robot7+dress footL 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
robot7+dress footR 5x6x14 n=106 h=92378979 di=106 pp=e87d8b46 | 16:15 17:3 18:65 19:1 34:22
"#;
}
