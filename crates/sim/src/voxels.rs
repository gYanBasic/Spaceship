//! Voxel parts: grid storage, robot shapes, splitting a part into loose pieces (src/voxels.js).
//! The grid, the materials and the constants are ported here; the model builders (fighter, mature look, giant,
//! robots) are added below by the voxels agent, keeping the JS names in snake_case.

/// Cube edge in metres.
pub const V: f64 = 0.09;

/// Few colours, each with one owner: bone and ink for the fighter, violet for the monster, rust for the small robots,
/// green for the ground. Red with a white core belongs to heat (fire, plasma, laser), cyan to the laser shield.
#[allow(non_snake_case)]
pub mod MAT {
    pub const BONE: u8 = 1;
    pub const BONE_D: u8 = 2;
    pub const INK: u8 = 3;
    pub const INK_L: u8 = 4;
    pub const JOINT: u8 = 5;
    pub const EYE: u8 = 6;
    pub const GUTS: u8 = 7;
    pub const EYE_M: u8 = 8;
    pub const GUTS_L: u8 = 9;
    pub const WEB: u8 = 10;
    pub const HULL: u8 = 11;
    pub const PLATE: u8 = 12;
    pub const CLAW: u8 = 13;
    pub const SKIN: u8 = 14;
    pub const SPINE: u8 = 15;
    pub const RUST: u8 = 16;
    pub const RUST_D: u8 = 17;
    pub const GRIME: u8 = 18;
    pub const WIRE: u8 = 19;
    // the ship's machines: muted hull tones, brass, a pale warm light, a dull caution yellow
    pub const STEEL: u8 = 20;
    pub const STEEL_D: u8 = 21;
    pub const PANEL: u8 = 22;
    pub const BRASS: u8 = 23;
    pub const LAMP: u8 = 24;
    pub const CAUTION: u8 = 25;
    pub const SCREEN: u8 = 26;
    pub const PIPE: u8 = 27;
    // the fighter's finer, drawing-only body: plates, the frame under them, joints, and thin lines of light
    pub const SHELL: u8 = 28;
    pub const SHELL_D: u8 = 29;
    pub const FRAME: u8 = 30;
    pub const FRAME_L: u8 = 31;
    pub const SEAM: u8 = 32;
    // the small robots' drawing-only body (mature look): old paint, a corroded frame, dead seams, a failing light,
    // a cracked visor
    pub const R_PAINT: u8 = 33;
    pub const R_FRAME: u8 = 34;
    pub const R_SEAM: u8 = 35;
    pub const R_LIGHT: u8 = 36;
    pub const R_VISOR: u8 = 37;
    pub const R_CRACK: u8 = 38;
    // the giant's drawing-only body (mature look): dark armour over a darker chassis, steel rams and fingers, violet
    // markings and lights
    pub const G_ARMOR: u8 = 39;
    pub const G_ARMOR_L: u8 = 40;
    pub const G_FRAME: u8 = 41;
    pub const G_STEEL: u8 = 42;
    pub const G_STEEL_D: u8 = 43;
    pub const G_VIOLET: u8 = 44;
    pub const G_GLOW: u8 = 45;
    pub const G_JOINT: u8 = 46;
    // the flyer's sensor lenses: violet-blue glass
    pub const ION: u8 = 47;
}

/// How hard each material is to cut, by material index. 33 to 46 are drawn only and never reach the simulation; the
/// values are those of the materials they stand in for.
pub const TOUGH: [f64; 48] = [
    0.0, 1.0, 1.0, 1.0, 1.0, 2.5, 0.5, 0.65, 0.5, 0.65, 0.3, 1.6, 4.0, 3.0, 1.0, 1.0, 0.8, 0.8, 0.8, 0.5, 4.0, 4.0, 4.0,
    4.0, 2.0, 4.0, 2.0, 4.0, 1.0, 1.0, 1.0, 1.0, 1.0, //
    0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 1.6, 4.0, 1.6, 3.0, 3.0, 4.0, 1.6, 2.5, //
    0.5,
];

/// Colour of each material, by index (0xRRGGBB).
pub const COLOR: [u32; 48] = [
    0x000000, 0xf3e9d2, 0xcdbf9f, 0x20222e, 0x343848, 0x59606b, 0x0f1016, 0x8d94a0, 0xf3e9d2, 0xb9bec6, 0xa593dc,
    0x463a78, 0x6f5fb0, 0xe2d6b8, 0x54478c, 0xc3b4ef, 0x8c4c35, 0x5e3328, 0x2b2422, 0xb9a27a, 0x8f9a96, 0x4b5553,
    0x6b7773, 0xb49360, 0xf0e6c6, 0xbfa048, 0x2b3534, 0x667a6c, 0xd9d3c5, 0x9f998c, 0x2a2d34, 0x4a4f58, 0xfff2d8,
    // 33: robots, mature
    0x6e6558, 0x3a302b, 0x463a2c, 0xc8e04a, 0x141312, 0x8a8a7a,
    // 39: the giant, mature
    0x46435a, 0x605c78, 0x201f29, 0x8a8e9a, 0x555866, 0x6a56b8, 0xb8a0ff, 0x2c2b36,
    // 47: the flyer's sensor lenses
    0x8ea2ff,
];

/// A cube a blade has pushed aside for a moment: still there, still holding, but not in the way, until `until`.
#[derive(Clone, Copy, Debug)]
pub struct Wound {
    pub i: usize,
    pub until: f64,
}

/// The bounds of a grid's cubes in local metres: half sizes and middle.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub half: [f64; 3],
    pub mid: [f64; 3],
}

/// Connected groups of cubes: a label per cube (-1 for empty) and each group's size.
#[derive(Clone, Debug)]
pub struct Components {
    pub label: Vec<i16>,
    pub sizes: Vec<usize>,
}

/// One rigid piece's cubes. Cube (x, y, z) sits at local ((x + 0.5 - ox) * V, ...); the origin may fall between cubes.
#[derive(Clone, Debug)]
pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub ox: f64,
    pub oy: f64,
    pub oz: f64,
    pub mat: Vec<u8>,
    /// time this cube was last heated
    pub heat: Vec<f32>,
    pub dmg: Vec<f32>,
    pub parted: Vec<u8>,
    pub wounds: Vec<Wound>,
    pub count: usize,
    /// drawing only: which body the mature look draws over these cubes (see skins.js); pieces cut off keep it
    pub skin: Option<String>,
    /// `g.s` in the JS: a grid's side or scale tag that mirror() carries over; the voxels agent fills in its meaning
    pub s: Option<f64>,
    /// how much bigger or smaller than V these cubes are in the simulation (1: robot-sized). A body of another size
    /// class (crate::body) keeps its parts' cubes but scales them; lx/ly/lz and bounds include it, the view draws it.
    pub k: f64,
    /// a further stretch along each axis on top of k (1, 1, 1: as modelled): a part of another build (crate::body)
    /// is longer or thicker. lx/ly/lz and bounds include it, the view draws it.
    pub form: [f64; 3],
}

impl Grid {
    pub fn new(nx: usize, ny: usize, nz: usize, ox: f64, oy: f64, oz: f64) -> Self {
        let n = nx * ny * nz;
        Grid {
            nx,
            ny,
            nz,
            ox,
            oy,
            oz,
            mat: vec![0; n],
            heat: vec![-1e3; n],
            dmg: vec![0.0; n],
            parted: vec![0; n],
            wounds: Vec::new(),
            count: 0,
            skin: None,
            s: None,
            k: 1.0,
            form: [1.0; 3],
        }
    }
    #[inline]
    pub fn i(&self, x: usize, y: usize, z: usize) -> usize {
        x + self.nx * (y + self.ny * z)
    }
    /// The material at (x, y, z), 0 outside the grid (signed, so neighbours of the edge can be asked).
    #[inline]
    pub fn get(&self, x: i64, y: i64, z: i64) -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= self.nx as i64 || y >= self.ny as i64 || z >= self.nz as i64 {
            return 0;
        }
        self.mat[self.i(x as usize, y as usize, z as usize)]
    }
    /// The material at (x, y, z) unless a blade has pushed it aside.
    pub fn seen(&self, x: i64, y: i64, z: i64) -> u8 {
        let m = self.get(x, y, z);
        if m != 0 && self.parted[self.i(x as usize, y as usize, z as usize)] == 0 { m } else { 0 }
    }
    pub fn part(&mut self, i: usize, until: f64) {
        if self.parted[i] == 0 {
            self.parted[i] = 1;
            self.wounds.push(Wound { i, until });
        }
    }
    /// Close what is due; the new surface comes back white hot and cools.
    pub fn mend(&mut self, now: f64) -> bool {
        let mut any = false;
        let mut keep = Vec::with_capacity(self.wounds.len());
        for w in std::mem::take(&mut self.wounds) {
            if w.until > now {
                keep.push(w);
                continue;
            }
            self.parted[w.i] = 0;
            self.heat[w.i] = now as f32;
            self.dmg[w.i] *= 0.6;
            any = true;
        }
        self.wounds = keep;
        any
    }
    pub fn set(&mut self, x: usize, y: usize, z: usize, m: u8) {
        let i = self.i(x, y, z);
        if self.mat[i] == 0 && m != 0 {
            self.count += 1;
        }
        if self.mat[i] != 0 && m == 0 {
            self.count -= 1;
        }
        self.mat[i] = m;
    }
    pub fn lx(&self, x: f64) -> f64 {
        (x + 0.5 - self.ox) * V * self.k * self.form[0]
    }
    pub fn ly(&self, y: f64) -> f64 {
        (y + 0.5 - self.oy) * V * self.k * self.form[1]
    }
    pub fn lz(&self, z: f64) -> f64 {
        (z + 0.5 - self.oz) * V * self.k * self.form[2]
    }
    /// Every solid cube, in storage order: (x, y, z, material, index).
    pub fn each(&self, mut f: impl FnMut(usize, usize, usize, u8, usize)) {
        let mut i = 0;
        for z in 0..self.nz {
            for y in 0..self.ny {
                for x in 0..self.nx {
                    let m = self.mat[i];
                    if m != 0 {
                        f(x, y, z, m, i);
                    }
                    i += 1;
                }
            }
        }
    }
    /// The index range of solid cubes along each axis, or None for an empty grid.
    fn extent(&self) -> ([i64; 3], [i64; 3]) {
        let mut a = [1_000_000_000i64; 3];
        let mut b = [-1i64; 3];
        self.each(|x, y, z, _, _| {
            for (k, v) in [x as i64, y as i64, z as i64].into_iter().enumerate() {
                a[k] = a[k].min(v);
                b[k] = b[k].max(v);
            }
        });
        (a, b)
    }
    pub fn bounds(&self) -> Bounds {
        let (a, b) = self.extent();
        let o = [self.ox, self.oy, self.oz];
        let mut half = [0.0; 3];
        let mut mid = [0.0; 3];
        for k in 0..3 {
            half[k] = ((b[k] - a[k] + 1) as f64 * V * self.k * self.form[k]) / 2.0;
            mid[k] = ((a[k] + b[k] + 1) as f64 / 2.0 - o[k]) * V * self.k * self.form[k];
        }
        Bounds { half, mid }
    }
    /// Nearest solid cube to a local point, or None if none is within max_dist.
    pub fn nearest(&self, px: f64, py: f64, pz: f64, max_dist: f64) -> Option<usize> {
        let mut best = None;
        let mut bd = max_dist * max_dist;
        self.each(|x, y, z, _, i| {
            let d = (self.lx(x as f64) - px).powi(2) + (self.ly(y as f64) - py).powi(2) + (self.lz(z as f64) - pz).powi(2);
            if d < bd {
                bd = d;
                best = Some(i);
            }
        });
        best
    }
    /// Connected groups of cubes (faces touching).
    pub fn components(&self) -> Components {
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        let mat = &self.mat;
        let mut label = vec![-1i16; mat.len()];
        let mut sizes = Vec::new();
        let mut st = Vec::new();
        for s in 0..mat.len() {
            if mat[s] == 0 || label[s] >= 0 {
                continue;
            }
            let id = sizes.len() as i16;
            let mut n = 0;
            st.push(s);
            label[s] = id;
            while let Some(i) = st.pop() {
                n += 1;
                let x = i % nx;
                let y = (i / nx) % ny;
                let z = i / (nx * ny);
                let mut go = |j: usize| {
                    if mat[j] != 0 && label[j] < 0 {
                        label[j] = id;
                        st.push(j);
                    }
                };
                if x > 0 {
                    go(i - 1);
                }
                if x < nx - 1 {
                    go(i + 1);
                }
                if y > 0 {
                    go(i - nx);
                }
                if y < ny - 1 {
                    go(i + nx);
                }
                if z > 0 {
                    go(i - nx * ny);
                }
                if z < nz - 1 {
                    go(i + nx * ny);
                }
            }
            sizes.push(n);
        }
        Components { label, sizes }
    }
    /// The same cubes in the smallest grid that holds them.
    pub fn crop(&self) -> Grid {
        let (a, b) = self.extent();
        let mut g = Grid::new(
            (b[0] - a[0] + 1) as usize,
            (b[1] - a[1] + 1) as usize,
            (b[2] - a[2] + 1) as usize,
            self.ox - a[0] as f64,
            self.oy - a[1] as f64,
            self.oz - a[2] as f64,
        );
        self.each(|x, y, z, m, i| {
            let (gx, gy, gz) = (x - a[0] as usize, y - a[1] as usize, z - a[2] as usize);
            g.set(gx, gy, gz, m);
            let gi = g.i(gx, gy, gz);
            g.heat[gi] = self.heat[i];
        });
        g.skin = self.skin.clone();
        g.k = self.k;
        g.form = self.form;
        g
    }
    /// Move one component out into its own grid (same frame, so transforms carry over).
    pub fn extract(&mut self, label: &[i16], id: i16) -> Grid {
        let mut g = Grid::new(self.nx, self.ny, self.nz, self.ox, self.oy, self.oz);
        g.skin = self.skin.clone();
        g.k = self.k;
        g.form = self.form;
        for i in 0..label.len() {
            if label[i] == id {
                g.mat[i] = self.mat[i];
                g.heat[i] = self.heat[i];
                g.dmg[i] = self.dmg[i];
                g.count += 1;
                self.mat[i] = 0;
                self.count -= 1;
            }
        }
        g
    }
}

// ---- the model builders (make, mirror, fighter_grids, mature_grids, finer, monster_grids, robot_frame,
// robot_grids, and their helpers) go below; owned by the voxels agent.

use MAT as M;

impl Grid {
    /// The edge of this grid's cubes in metres. `s` is `g.s` in the JS: the cube size of a drawing-only grid, which may
    /// be finer (carve sets FINE, the skins set V); None means V. mirror() carries it over.
    pub fn cube(&self) -> f64 {
        self.s.unwrap_or(V)
    }
    /// Is (x, y, z) inside the grid's bounds?
    pub fn inside(&self, x: i64, y: i64, z: i64) -> bool {
        x >= 0 && y >= 0 && z >= 0 && x < self.nx as i64 && y < self.ny as i64 && z < self.nz as i64
    }
    /// Is any of the six neighbours of (x, y, z) empty (or outside)?
    pub fn on_surface(&self, x: i64, y: i64, z: i64) -> bool {
        self.get(x - 1, y, z) == 0
            || self.get(x + 1, y, z) == 0
            || self.get(x, y - 1, z) == 0
            || self.get(x, y + 1, z) == 0
            || self.get(x, y, z - 1) == 0
            || self.get(x, y, z + 1) == 0
    }
}

/// Math.round as JS does it: halves round up, toward +infinity.
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Math.hypot as V8 computes it (scaled by the largest value, Kahan-summed), so the shapes cut by distance land on
/// the same cubes as in the JS.
pub fn js_hypot(v: &[f64]) -> f64 {
    let mut max = 0.0f64;
    for a in v {
        let a = a.abs();
        if a.is_nan() {
            return f64::NAN;
        }
        if a > max {
            max = a;
        }
    }
    if max == 0.0 {
        return 0.0;
    }
    if max.is_infinite() {
        return f64::INFINITY;
    }
    let mut sum = 0.0;
    let mut compensation = 0.0;
    for a in v {
        let n = a.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// A grid filled by asking `f` for the material of each cube. With `guts`, anything fully buried becomes pale
/// machinery, so a cut face reads clearly.
#[allow(clippy::too_many_arguments)]
pub fn make(
    nx: usize,
    ny: usize,
    nz: usize,
    ox: f64,
    oy: f64,
    oz: f64,
    f: impl Fn(i64, i64, i64) -> u8,
    guts: bool,
) -> Grid {
    let mut g = Grid::new(nx, ny, nz, ox, oy, oz);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let m = f(x as i64, y as i64, z as i64);
                if m != 0 {
                    g.set(x, y, z, m);
                }
            }
        }
    }
    if guts {
        let mut inner = Vec::new();
        g.each(|x, y, z, _, i| {
            if !g.on_surface(x as i64, y as i64, z as i64) {
                inner.push(i);
            }
        });
        for i in inner {
            g.mat[i] = if (i * 7) % 5 < 2 { M::GUTS_L } else { M::GUTS };
        }
    }
    g
}

/// The left/right copy.
pub fn mirror(g: &Grid) -> Grid {
    let mut r = Grid::new(g.nx, g.ny, g.nz, g.nx as f64 - g.ox, g.oy, g.oz);
    r.s = g.s;
    r.k = g.k;
    r.form = g.form;
    g.each(|x, y, z, m, _| r.set(g.nx - 1 - x, y, z, m));
    r
}

/// The parts of a fighter (or a small robot, which is the fighter's frame), by the JS names. +z is forward, +x is
/// its left.
#[derive(Clone, Debug)]
pub struct FighterGrids {
    pub pelvis: Grid,
    pub torso: Grid,
    pub head: Grid,
    pub uarm_l: Grid,
    pub uarm_r: Grid,
    pub farm_l: Grid,
    pub farm_r: Grid,
    pub thigh_l: Grid,
    pub thigh_r: Grid,
    pub shin_l: Grid,
    pub shin_r: Grid,
    pub foot_l: Grid,
    pub foot_r: Grid,
}

impl FighterGrids {
    /// The part names, as the JS (and the skins) know them, in the JS order.
    pub const ROLES: [&'static str; 13] = [
        "pelvis", "torso", "head", "uarmL", "uarmR", "farmL", "farmR", "thighL", "thighR", "shinL", "shinR", "footL",
        "footR",
    ];
    /// Builds the set from the left-hand parts, mirroring them for the right.
    #[allow(clippy::too_many_arguments)]
    fn from_left(
        pelvis: Grid,
        torso: Grid,
        head: Grid,
        uarm: Grid,
        farm: Grid,
        thigh: Grid,
        shin: Grid,
        foot: Grid,
    ) -> Self {
        FighterGrids {
            pelvis,
            torso,
            head,
            uarm_r: mirror(&uarm),
            uarm_l: uarm,
            farm_r: mirror(&farm),
            farm_l: farm,
            thigh_r: mirror(&thigh),
            thigh_l: thigh,
            shin_r: mirror(&shin),
            shin_l: shin,
            foot_r: mirror(&foot),
            foot_l: foot,
        }
    }
    /// Every part with its name, in the JS order.
    pub fn parts(&self) -> [(&'static str, &Grid); 13] {
        [
            ("pelvis", &self.pelvis),
            ("torso", &self.torso),
            ("head", &self.head),
            ("uarmL", &self.uarm_l),
            ("uarmR", &self.uarm_r),
            ("farmL", &self.farm_l),
            ("farmR", &self.farm_r),
            ("thighL", &self.thigh_l),
            ("thighR", &self.thigh_r),
            ("shinL", &self.shin_l),
            ("shinR", &self.shin_r),
            ("footL", &self.foot_l),
            ("footR", &self.foot_r),
        ]
    }
    pub fn parts_mut(&mut self) -> [(&'static str, &mut Grid); 13] {
        [
            ("pelvis", &mut self.pelvis),
            ("torso", &mut self.torso),
            ("head", &mut self.head),
            ("uarmL", &mut self.uarm_l),
            ("uarmR", &mut self.uarm_r),
            ("farmL", &mut self.farm_l),
            ("farmR", &mut self.farm_r),
            ("thighL", &mut self.thigh_l),
            ("thighR", &mut self.thigh_r),
            ("shinL", &mut self.shin_l),
            ("shinR", &mut self.shin_r),
            ("footL", &mut self.foot_l),
            ("footR", &mut self.foot_r),
        ]
    }
    /// The part with this JS name.
    pub fn get(&self, role: &str) -> Option<&Grid> {
        self.parts().into_iter().find(|(k, _)| *k == role).map(|(_, g)| g)
    }
    pub fn get_mut(&mut self, role: &str) -> Option<&mut Grid> {
        self.parts_mut().into_iter().find(|(k, _)| *k == role).map(|(_, g)| g)
    }
}

// ---- Fighter: narrow wedge, thin legs, tiny head, oversized forearms. +z is forward, +x is its left.
pub fn fighter_grids() -> FighterGrids {
    let pelvis = make(
        7,
        4,
        5,
        3.5,
        2.0,
        2.5,
        |x, y, z| {
            let c = (x - 3).abs();
            if y == 3 {
                return if c <= 1 && z > 0 && z < 4 { M::INK } else { 0 };
            }
            if y == 2 {
                return if c <= 3 && z > 0 && z < 4 { M::BONE } else { 0 };
            }
            if y == 1 {
                return if c <= 2 && (z == 0 || z == 4 || c == 2) {
                    M::BONE_D
                } else if c <= 1 {
                    M::INK
                } else {
                    0
                };
            }
            if c <= 1 && (z == 0 || z == 4) { M::BONE_D } else { 0 }
        },
        false,
    );
    let torso = make(
        9,
        8,
        6,
        4.5,
        0.0,
        3.0,
        |x, y, z| {
            let c = (x - 4).abs();
            let w = [1, 1, 2, 3, 3, 4, 4, 3][y as usize];
            if c > w {
                return 0;
            }
            let front = if (3..=6).contains(&y) { 5 } else { 4 };
            if z < 1 || z > front {
                return if z == 0 && (4..=6).contains(&y) && c <= 2 {
                    M::BONE_D
                } else {
                    0
                };
            }
            if y < 2 {
                return M::INK;
            }
            if z == front && c == 0 && y > 2 {
                return M::INK;
            }
            if y == 2 { M::BONE_D } else { M::BONE }
        },
        false,
    );
    let head = make(
        5,
        8,
        7,
        2.5,
        0.0,
        3.0,
        |x, y, z| {
            let c = (x - 2).abs();
            if y == 0 {
                return if c <= 1 && (2..=4).contains(&z) { M::INK } else { 0 };
            }
            if y <= 4 {
                if c > (if y == 4 { 1 } else { 2 }) || !(1..=5).contains(&z) {
                    return 0;
                }
                if z == 5 && c == 2 {
                    return 0;
                }
                if y == 3 && (z == 5 || (z == 4 && c == 2)) {
                    return M::EYE;
                }
                return if y == 1 { M::BONE_D } else { M::BONE };
            }
            // crest: a tall swept blade on the skull
            if c == 0 && z <= 5 - (y - 4) && z >= 1 - (y - 5) {
                M::BONE
            } else {
                0
            }
        },
        false,
    );
    let uarm = make(
        5,
        7,
        5,
        2.5,
        5.5,
        2.5,
        |x, y, z| {
            let c = (x - 2).abs();
            let d = (z - 2).abs();
            if y >= 4 {
                return if c <= 2 && d <= (if y == 6 { 1 } else { 2 }) && !(y == 6 && c == 2) {
                    M::BONE
                } else {
                    0
                };
            }
            if y == 3 {
                return if (c == 2 || d == 2) && c + d < 4 {
                    M::BONE_D
                } else if c <= 1 && d <= 1 {
                    M::INK
                } else {
                    0
                };
            }
            if c <= 1 && d <= 1 && c + d < 2 { M::INK } else { 0 }
        },
        false,
    );
    let farm = make(
        5,
        8,
        5,
        2.5,
        7.5,
        2.5,
        |x, y, z| {
            let c = (x - 2).abs();
            let d = (z - 2).abs();
            if y == 7 {
                return if c <= 1 && d <= 1 { M::INK } else { 0 };
            }
            if y <= 1 {
                return if c <= 1 && d <= 1 { M::INK } else { 0 };
            }
            let w = if y >= 3 { 2 } else { 1 };
            if c > w || d > w || (c == 2 && d == 2) {
                return 0;
            }
            if y == 2 { M::BONE_D } else { M::BONE }
        },
        false,
    );
    let thigh = make(
        3,
        6,
        3,
        1.5,
        5.5,
        1.5,
        |x, y, z| {
            let c = (x - 1).abs();
            let d = (z - 1).abs();
            if y >= 3 && z == 2 {
                return M::BONE_D;
            }
            if c + d < 2 { M::INK } else { 0 }
        },
        false,
    );
    let shin = make(
        3,
        6,
        5,
        1.5,
        5.5,
        2.5,
        |x, y, z| {
            if y == 0 {
                return if x == 1 && (1..=3).contains(&z) { M::INK } else { 0 };
            }
            if y == 5 {
                return if z >= 2 { M::BONE } else { 0 };
            }
            if (1..=3).contains(&z) {
                if y < 2 && z == 1 { M::BONE_D } else { M::BONE }
            } else {
                0
            }
        },
        false,
    );
    let foot = make(
        3,
        3,
        6,
        1.5,
        1.5,
        2.0,
        |x, y, z| {
            if y == 0 {
                M::INK
            } else if y == 1 {
                if z <= 4 { M::BONE } else { 0 }
            } else if x == 1 && (1..=2).contains(&z) {
                M::INK
            } else {
                0
            }
        },
        false,
    );
    FighterGrids::from_left(pelvis, torso, head, uarm, farm, thigh, shin, foot)
}

// ---- The fighter's mature look: the same parts drawn finer, with adult proportions. Drawing only: the simulation
// keeps fighter_grids. Each part is carved from cubes a third the usual size, measured in metres in the part's own
// frame (joint at 0, limbs hang along -y).
pub const FINE: f64 = V / 3.0;
/// Where the mature look draws each shoulder, out from the middle (the simulation's joint is at 0.47).
pub const SHOULDER: f64 = 0.29;

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}
/// Inside a rounded box (p 2 is a ball, higher is squarer).
#[allow(clippy::too_many_arguments)]
fn blob(x: f64, y: f64, z: f64, hx: f64, hy: f64, hz: f64, p: f64) -> bool {
    (x / hx).abs().powf(p) + (y / hy).abs().powf(p) + (z / hz).abs().powf(p) <= 1.0
}
/// Inside a rounded cross-section.
fn ring(x: f64, z: f64, hx: f64, hz: f64, p: f64) -> bool {
    (x / hx).abs().powf(p) + (z / hz).abs().powf(p) <= 1.0
}
/// The usual roundness of blob and ring.
const ROUND: f64 = 2.6;

/// A part carved from FINE cubes: `f` gets each cube's middle in metres. hx is half the width; keep it an odd number
/// of half cubes so a column sits on the middle line.
pub fn carve(hx: f64, y0: f64, y1: f64, z0: f64, z1: f64, f: impl Fn(f64, f64, f64) -> u8) -> Grid {
    let s = FINE;
    let nx = js_round((2.0 * hx) / s) as usize;
    let ny = js_round((y1 - y0) / s) as usize;
    let nz = js_round((z1 - z0) / s) as usize;
    let mut g = Grid::new(nx, ny, nz, nx as f64 / 2.0, -y0 / s, -z0 / s);
    g.s = Some(s);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let m = f(
                    (x as f64 + 0.5 - nx as f64 / 2.0) * s,
                    y0 + (y as f64 + 0.5) * s,
                    z0 + (z as f64 + 0.5) * s,
                );
                if m != 0 {
                    g.set(x, y, z, m);
                }
            }
        }
    }
    g
}

pub fn mature_grids() -> FighterGrids {
    use std::f64::consts::PI;
    let s = FINE;
    let hyp = js_hypot;
    let p = ROUND;
    // hips: narrow where the waist sits, widest across the hip joints, a belt, plates over the sides
    let pelvis = carve(0.255, -0.21, 0.21, -0.15, 0.15, |x, y, z| {
        let ax = x.abs();
        if hyp(&[ax - 0.15, y + 0.06, z]) < 0.07 {
            return M::FRAME_L;
        }
        if y > 0.19 || y < -0.17 {
            return 0;
        }
        let w = if y > 0.06 {
            mix(0.16, 0.13, (y - 0.06) / 0.13)
        } else if y > -0.07 {
            0.19
        } else {
            mix(0.19, 0.09, (-0.07 - y) / 0.1)
        };
        let d = if y > -0.07 {
            0.11
        } else {
            mix(0.11, 0.08, (-0.07 - y) / 0.1)
        };
        if !ring(x, z, w, d, p) {
            return 0;
        }
        if y > 0.07 && y < 0.1 {
            return M::SHELL_D;
        }
        if ax > w - 0.055 && y < 0.07 && y > -0.12 {
            return M::SHELL;
        }
        if ax < 0.075 && y < -0.03 {
            return M::FRAME;
        }
        if y > 0.1 {
            M::FRAME
        } else if z < -0.05 {
            M::SHELL
        } else {
            M::SHELL_D
        }
    });
    // chest: a slim waist widening to the ribs, a plated chest, shoulders sloping up to a neck.
    // The arms are drawn from SHOULDER, not from the joints the simulation uses (see bend_arm in the game's voxels).
    let torso = carve(0.345, -0.03, 0.78, -0.18, 0.21, |x, y, z| {
        let ax = x.abs();
        if hyp(&[ax - SHOULDER, y - 0.56, z]) < 0.065 {
            return M::FRAME_L;
        }
        if y > 0.6 && y < 0.78 && hyp(&[x, z + 0.01]) < 0.046 {
            return M::FRAME;
        }
        if y > 0.71 {
            return 0;
        }
        let w = if y < 0.08 {
            0.14
        } else if y < 0.3 {
            mix(0.14, 0.2, (y - 0.08) / 0.22)
        } else if y < 0.5 {
            mix(0.2, 0.222, (y - 0.3) / 0.2)
        } else if y < 0.6 {
            mix(0.222, 0.27, (y - 0.5) / 0.1)
        } else {
            mix(0.27, 0.08, (y - 0.6) / 0.11)
        };
        let d = if y < 0.08 {
            0.1
        } else if y < 0.32 {
            mix(0.1, 0.13, (y - 0.08) / 0.24)
        } else if y < 0.5 {
            0.135
        } else {
            mix(0.135, 0.075, (y - 0.5) / 0.21)
        };
        let zc = if y > 0.25 { 0.015 } else { 0.0 };
        let f = (z - zc) / d;
        if !ring(x, z - zc, w, d, p) {
            return 0;
        }
        // the slope from the neck to the shoulders: a plate on top
        if y > 0.6 {
            return if ax > 0.07 { M::SHELL } else { M::SHELL_D };
        }
        // chest plate, split down the middle by a thin line of light
        if f > 0.3 && y > 0.31 && y < 0.58 {
            return if ax < s / 2.0 && y > 0.36 && y < 0.54 {
                M::SEAM
            } else {
                M::SHELL
            };
        }
        if f > 0.3 && y > 0.29 && y < 0.31 + s {
            return M::SHELL_D;
        }
        // stomach: plates in bands over the dark frame
        if f > 0.45 && y < 0.29 && ax < 0.11 {
            return if ((y + 0.02) / 0.075) % 1.0 < 0.68 {
                M::SHELL
            } else {
                M::FRAME
            };
        }
        // back plate with a spine line
        if f < -0.35 && y > 0.22 {
            return if ax < s / 2.0 { M::SHELL_D } else { M::SHELL };
        }
        if y > 0.18 {
            return M::SHELL_D;
        }
        if f < -0.3 { M::SHELL_D } else { M::FRAME }
    });
    // head: small, a rounded skull over a narrower jaw, a dark visor band where the eye line shows
    let head = carve(0.105, -0.06, 0.39, -0.15, 0.18, |x, y, z| {
        let ax = x.abs();
        if y < 0.09 {
            return if hyp(&[x, z + 0.01]) < 0.048 { M::FRAME } else { 0 };
        }
        let skull = blob(x, y - 0.225, z + 0.005, 0.092, 0.13, 0.118, p);
        let jaw = y < 0.2
            && blob(
                x,
                y - 0.15,
                z - 0.012,
                mix(0.058, 0.085, (y - 0.08) / 0.11),
                0.075,
                0.095,
                p,
            );
        if !skull && !jaw {
            return 0;
        }
        // the face is one dark visor plate, framed by the helmet; the sensor line (the eye, drawn by the view) sits
        // in it
        if z > 0.02 && y > 0.115 && y < 0.268 && ax < 0.066 {
            return M::FRAME;
        }
        if y < 0.13 {
            return M::SHELL_D;
        }
        if z < -0.07 && y < 0.25 {
            return M::SHELL_D;
        }
        M::SHELL
    });
    // upper arm (left; +x is outward): a shoulder cap over the joint, an arm that thins to the elbow
    let uarm = carve(0.135, -0.51, 0.12, -0.135, 0.135, |x, y, z| {
        if hyp(&[x, y + 0.47, z]) < 0.05 {
            return M::FRAME_L;
        }
        if blob(x - 0.015, y + 0.03, z, 0.105, 0.115, 0.1, p) {
            return if y > -0.08 || x > 0.02 { M::SHELL } else { M::FRAME };
        }
        if y > 0.0 || y < -0.47 {
            return 0;
        }
        let t = -y / 0.47;
        if !ring(x, z, mix(0.076, 0.056, t), mix(0.08, 0.058, t), p) {
            return 0;
        }
        if x > -0.015 || z > 0.03 { M::SHELL } else { M::SHELL_D }
    });
    // forearm (left): thicker below the elbow, a plate along the back, a closed hand around the grip
    let farm = carve(0.105, -0.69, 0.06, -0.105, 0.105, |x, y, z| {
        if y < -0.525 {
            if !blob(x, y + 0.6, z - 0.005, 0.048, 0.075, 0.062, 3.2) {
                return 0;
            }
            if x > 0.025 {
                return M::SHELL_D;
            }
            return if z > 0.02 && ((y + 0.6) / s).floor() % 2.0 != 0.0 {
                M::FRAME_L
            } else {
                M::FRAME
            };
        }
        if y < -0.49 {
            return if hyp(&[x, z]) < 0.038 { M::FRAME_L } else { 0 };
        }
        if y > 0.035 {
            return 0;
        }
        let t = (-y / 0.49).max(0.0);
        let bulge = (PI * (t * 2.2 + 0.1).min(1.0)).sin() * 0.014;
        if !ring(x, z, mix(0.058, 0.042, t) + bulge, mix(0.064, 0.045, t) + bulge, p) {
            return 0;
        }
        if x > 0.02 {
            return if z.abs() < s / 2.0 && t > 0.15 && t < 0.85 {
                M::SEAM
            } else {
                M::SHELL
            };
        }
        if z > 0.03 { M::SHELL_D } else { M::FRAME_L }
    });
    // thigh: strong at the hip, slimmer at the knee, a plate over the front
    let thigh = carve(0.105, -0.51, 0.06, -0.12, 0.12, |x, y, z| {
        if hyp(&[x, y + 0.47, z]) < 0.052 {
            return M::FRAME_L;
        }
        if y > 0.05 || y < -0.47 {
            return 0;
        }
        let t = (-y / 0.47).max(0.0);
        let zc = mix(0.012, 0.0, t);
        if !ring(x, z - zc, mix(0.1, 0.066, t), mix(0.106, 0.07, t), p) {
            return 0;
        }
        // plated outside and front; the inner side, toward the other leg, is bare frame
        if x < -0.035 && z - zc < 0.03 {
            return M::FRAME;
        }
        if x > 0.075 && t > 0.1 && t < 0.8 {
            M::SHELL_D
        } else {
            M::SHELL
        }
    });
    // shin: a guard down the front, the calf fuller behind, narrowing to the ankle
    let shin = carve(0.075, -0.51, 0.06, -0.105, 0.105, |x, y, z| {
        if y > 0.03 || y < -0.49 {
            return 0;
        }
        let t = (-y / 0.49).max(0.0);
        let back = 0.048 + 0.034 * (PI * (t * 1.6).min(1.0)).sin();
        let front = mix(0.062, 0.046, t);
        if !ring(
            x,
            if z < 0.0 { z * (front / back) } else { z },
            mix(0.064, 0.045, t),
            front,
            p,
        ) {
            return 0;
        }
        if z > 0.01 {
            return if t < 0.12 {
                M::SHELL_D
            } else if x.abs() < s / 2.0 && t > 0.25 && t < 0.8 {
                M::SEAM
            } else {
                M::SHELL
            };
        }
        if x < -0.02 { M::FRAME } else { M::SHELL_D }
    });
    // foot: low and long enough to stand on, a dark sole, a toe cap; the ankle joint above
    let foot = carve(0.075, -0.135, 0.045, -0.12, 0.3, |x, y, z| {
        if hyp(&[x, y, z]) < 0.042 {
            return M::FRAME_L;
        }
        if !(-0.09..=0.27).contains(&z) {
            return 0;
        }
        let top = if z < 0.04 {
            -0.015
        } else {
            mix(-0.015, -0.09, (z - 0.04) / 0.23)
        };
        let w = if z < 0.0 {
            0.045
        } else if z < 0.17 {
            mix(0.045, 0.058, z / 0.17)
        } else {
            mix(0.058, 0.044, (z - 0.17) / 0.1)
        };
        if y > top || x.abs() > w {
            return 0;
        }
        if z < -0.06 && y > -0.05 {
            return 0;
        }
        if y < -0.11 {
            return M::FRAME;
        }
        if z > 0.18 { M::SHELL_D } else { M::SHELL }
    });
    FighterGrids::from_left(pelvis, torso, head, uarm, farm, thigh, shin, foot)
}

/// The same shape at twice the size, from cubes of the same size: eight for each one, with the outer corners knocked
/// off.
pub fn finer(a: &Grid) -> Grid {
    let mut g = Grid::new(a.nx * 2, a.ny * 2, a.nz * 2, a.ox * 2.0, a.oy * 2.0, a.oz * 2.0);
    a.each(|x, y, z, m, _| {
        let (xi, yi, zi) = (x as i64, y as i64, z as i64);
        for k in 0..8usize {
            let i = k & 1;
            let j = (k >> 1) & 1;
            let l = k >> 2;
            if m != M::WEB
                && m != M::JOINT
                && m != M::CLAW
                && a.get(xi + i as i64 * 2 - 1, yi, zi) == 0
                && a.get(xi, yi + j as i64 * 2 - 1, zi) == 0
                && a.get(xi, yi, zi + l as i64 * 2 - 1) == 0
            {
                continue;
            }
            g.set(x * 2 + i, y * 2 + j, z * 2 + l, m);
        }
    });
    g
}

/// The giant's parts. Limb grids run along +z from the joint; +y is their outer/front side.
#[derive(Clone, Debug)]
pub struct MonsterGrids {
    pub body: Grid,
    pub head: Grid,
    /// thigh, shin, foot
    pub leg_l: Vec<Grid>,
    pub leg_r: Vec<Grid>,
    /// upper arm, forearm with the claws
    pub arm_l: Vec<Grid>,
    pub arm_r: Vec<Grid>,
    pub wing_l: Vec<Grid>,
    pub wing_r: Vec<Grid>,
    /// eight sections from the root to the cleaver tip
    pub tail: Vec<Grid>,
}

impl MonsterGrids {
    /// The limbs and the tail with their JS keys, in the JS order (the tail first).
    pub fn groups(&self) -> [(&'static str, &Vec<Grid>); 7] {
        [
            ("tail", &self.tail),
            ("legL", &self.leg_l),
            ("legR", &self.leg_r),
            ("armL", &self.arm_l),
            ("armR", &self.arm_r),
            ("wingL", &self.wing_l),
            ("wingR", &self.wing_r),
        ]
    }
    fn groups_mut(&mut self) -> [(&'static str, &mut Vec<Grid>); 7] {
        [
            ("tail", &mut self.tail),
            ("legL", &mut self.leg_l),
            ("legR", &mut self.leg_r),
            ("armL", &mut self.arm_l),
            ("armR", &mut self.arm_r),
            ("wingL", &mut self.wing_l),
            ("wingR", &mut self.wing_r),
        ]
    }
    /// Every grid with its role (the name the skins know it by: `body`, `head`, `legL0`, `tail7`), in the JS order.
    pub fn parts(&self) -> Vec<(String, &Grid)> {
        let mut out: Vec<(String, &Grid)> = Vec::new();
        let [tail, rest @ ..] = self.groups();
        for (i, g) in tail.1.iter().enumerate() {
            out.push((format!("tail{i}"), g));
        }
        out.push(("body".into(), &self.body));
        out.push(("head".into(), &self.head));
        for (k, list) in rest {
            for (i, g) in list.iter().enumerate() {
                out.push((format!("{k}{i}"), g));
            }
        }
        out
    }
}

/// `|a|^2.6 + |b|^2.6 < 1`: the monster's rounded-square cross-sections.
fn sq(a: f64, b: f64) -> bool {
    a.abs().powf(2.6) + b.abs().powf(2.6) < 1.0
}

// ---- Monster: upright on two legs, narrow hips, deep chest, spine of blades running down into the tail.
// Limb grids run along +z from the joint; +y is their outer/front side.
pub fn monster_grids() -> MonsterGrids {
    use std::f64::consts::PI;
    let lerp = mix;
    let body = make(
        11,
        19,
        21,
        5.5,
        3.0,
        10.0,
        |x, y, z| {
            let (xf, yf, zf) = (x as f64, y as f64, z as f64);
            let c = xf - 5.0;
            let u = yf / 15.0;
            if y > 15 {
                return 0;
            }
            let w = if y < 3 {
                3.7
            } else if y < 8 {
                lerp(3.7, 3.2, (yf - 3.0) / 3.0)
            } else {
                lerp(3.2, 5.2, (yf - 8.0) / 4.0) - if y > 13 { (yf - 13.0) * 0.9 } else { 0.0 }
            };
            let d = if y < 4 {
                3.5
            } else if y < 9 {
                3.3
            } else {
                3.5 - if y > 13 { (yf - 13.0) * 0.6 } else { 0.0 }
            };
            let zc = 9.6 + u * u * 4.2;
            let back = zc - d;
            if c == 0.0 && zf < back + 0.6 {
                // spine blades
                let k = y % 5;
                let r = 2.0 + 3.2 * (PI * (u * 0.9 + 0.12).min(1.0)).sin();
                return if zf > back - r + k as f64 * 1.1 && k < 4 {
                    M::SPINE
                } else {
                    0
                };
            }
            if !sq(c / w, (zf - zc) / d) {
                return 0;
            }
            if zf > zc + d * 0.45 && c.abs() <= w * 0.62 {
                return if y % 3 == 0 { M::HULL } else { M::PLATE }; // banded front
            }
            if y >= 11 && c.abs() > w - 1.6 {
                M::PLATE
            } else {
                M::HULL
            }
        },
        true,
    );
    let head = make(
        9,
        14,
        16,
        4.5,
        1.0,
        4.0,
        |x, y, z| {
            let (yf, zf) = (y as f64, z as f64);
            let c = (x - 4).abs() as f64;
            if y <= 5 {
                let zc = 4.0 + yf * 0.45;
                if sq(c / 2.6, (zf - zc) / 2.6) {
                    return if y % 2 != 0 { M::HULL } else { M::PLATE };
                }
                if y < 5 {
                    return if c == 0.0 && zf == js_round(zc - 3.0) && y % 4 != 3 {
                        M::SPINE
                    } else {
                        0
                    };
                }
            }
            let t = (zf - 4.0) / 11.0;
            let w = lerp(3.6, 1.9, t);
            let top = js_round(lerp(11.0, 8.4, t));
            if z < 3 {
                return if c <= 1.0 && y > 8 && y < 13 && z >= 12 - y {
                    M::SPINE
                } else {
                    0
                }; // swept crest
            }
            if c > w || yf > top || y < 5 {
                return 0;
            }
            if y == 7 && z > 6 {
                return if c > w - 1.0 && z % 2 != 0 { M::CLAW } else { 0 }; // open jaw with a few teeth
            }
            if y < 7 {
                return if z < 14 && c <= w - 0.6 { M::HULL } else { 0 };
            }
            if y == 9 && (8..=9).contains(&z) && c > w - 1.1 {
                return M::EYE_M;
            }
            if yf >= top - 0.5 || c > w - 1.0 {
                M::PLATE
            } else {
                M::HULL
            }
        },
        true,
    );
    let leg0 = make(
        7,
        8,
        10,
        3.5,
        4.0,
        0.0,
        |x, y, z| {
            let (xf, yf, zf) = (x as f64, y as f64, z as f64);
            let r = lerp(3.5, 2.1, zf / 9.0);
            if z == 0 {
                return if js_hypot(&[xf - 3.0, yf - 3.5]) < 1.6 {
                    M::JOINT
                } else {
                    0
                };
            }
            if !sq((xf - 3.0) / r, (yf - 3.5 + zf * 0.06) / (r + 0.4)) {
                return 0;
            }
            if y > 5 { M::PLATE } else { M::HULL }
        },
        true,
    );
    let leg1 = make(
        7,
        8,
        9,
        3.5,
        4.0,
        0.0,
        |x, y, z| {
            let (yf, zf) = (y as f64, z as f64);
            let c = (x - 3).abs() as f64;
            if z == 0 {
                return if js_hypot(&[c, yf - 3.5]) < 1.4 { M::JOINT } else { 0 };
            }
            let r = lerp(2.4, 1.7, zf / 8.0);
            if !sq(c / r, (yf - 3.5) / r) {
                return 0;
            }
            if y > 4 { M::PLATE } else { M::HULL }
        },
        true,
    );
    // long flat foot on its own ankle, three claws in front
    let foot = make(
        7,
        3,
        12,
        3.5,
        2.0,
        4.0,
        |x, y, z| {
            let c = (x - 3).abs();
            if y == 2 {
                return if js_hypot(&[c as f64, z as f64 - 3.5]) < 1.7 {
                    M::JOINT
                } else {
                    0
                };
            }
            if z < 1 {
                return 0;
            }
            if z > 9 {
                return if (c == 0 || c == 3) && (y == 0 || z == 10) {
                    M::CLAW
                } else {
                    0
                };
            }
            if y == 1 && z > 6 {
                if c < 3 && c != 1 { M::PLATE } else { 0 }
            } else if (z > 7 && c == 1) || (y == 1 && c == 3) {
                0
            } else {
                M::HULL
            }
        },
        true,
    );
    let arm0 = make(
        5,
        5,
        9,
        2.5,
        2.5,
        0.0,
        |x, y, z| {
            let cx = (x - 2) as f64;
            let cy = (y - 2) as f64;
            if z == 0 {
                return if cx.abs() + cy.abs() < 2.0 { M::JOINT } else { 0 };
            }
            let r = lerp(2.6, 1.9, z as f64 / 8.0);
            if !sq(cx / r, cy / r) {
                return 0;
            }
            if y > 2 && z < 6 { M::PLATE } else { M::HULL }
        },
        true,
    );
    let arm1 = make(
        7,
        5,
        14,
        3.5,
        2.5,
        0.0,
        |x, y, z| {
            let (yf, zf) = (y as f64, z as f64);
            let c = (x - 3).abs();
            let cy = (y - 2).abs();
            if z == 0 {
                return if c + cy < 2 { M::JOINT } else { 0 };
            }
            if z >= 10 {
                let claw = (c % 2 == 1 || c == 3)
                    && yf <= 3.0 - (zf - 10.0) * 0.5
                    && yf >= 1.0 - (zf - 10.0) * 0.5
                    && !(c == 3 && z == 13);
                return if claw { M::CLAW } else { 0 };
            }
            let r = if z < 7 { 1.9 } else { 3.4 };
            if !sq(c as f64 / r, cy as f64 / if z < 7 { 1.9 } else { 2.2 }) {
                return 0;
            }
            if y > 2 { M::PLATE } else { M::HULL }
        },
        true,
    );
    // wings: a bone leading edge with a thin web that tears and melts easily
    let wing = |l: usize, deep: &dyn Fn(f64) -> f64, tip_claw: bool| {
        let li = l as i64;
        make(
            11,
            3,
            l,
            1.5,
            1.5,
            0.0,
            |x, y, z| {
                if x < 2 {
                    return if z > li - 3 && tip_claw {
                        if x == 0 && y == 1 { M::CLAW } else { 0 }
                    } else if y < 2 {
                        if z == 0 { M::JOINT } else { M::SKIN }
                    } else {
                        0
                    };
                }
                if y == 1 && z > 0 && x as f64 <= deep(z as f64) - if z % 6 < 2 { 0.0 } else { 1.0 } {
                    if z % 6 == 5 { M::SKIN } else { M::WEB }
                } else {
                    0
                }
            },
            false,
        )
    };
    let wing0 = wing(13, &|z| 4.0 + z.min(6.0), false);
    let wing1 = wing(18, &|z| 10.0 - z * 0.58, true);
    const TW: [usize; 8] = [7, 7, 6, 6, 5, 5, 4, 4];
    const TH: [i64; 8] = [7, 6, 6, 5, 5, 4, 4, 4];
    let mut tail = Vec::new();
    for s in 0..8 {
        let (w, h) = (TW[s], TH[s]);
        let last = s == 7;
        let l = if last { 10 } else { 6 };
        let up = if last { 4 } else { 3 };
        let dn = if last { 3 } else { 0 };
        let (wf, hf) = (w as f64, h as f64);
        tail.push(make(
            w,
            (h + up + dn) as usize,
            l,
            wf / 2.0,
            hf / 2.0 + dn as f64,
            0.0,
            |x, y0, z| {
                let y = y0 - dn;
                let cx = (x as f64 - (wf - 1.0) / 2.0).abs();
                let cy = (y as f64 - (hf - 1.0) / 2.0).abs();
                if last && z >= 3 {
                    // cleaver tip
                    let r = (if z < 6 { z - 1 } else { 11 - z }) as f64;
                    if cx > 1.0 || cy > r + 0.5 {
                        return 0;
                    }
                    return if z > 3 && cx > 0.6 { M::SPINE } else { M::SKIN };
                }
                if y >= h {
                    let k = y - h;
                    return if cx < 0.6 && (2..=5).contains(&z) && k <= z - 2 {
                        M::SPINE
                    } else {
                        0
                    };
                }
                if y < 0 {
                    return 0;
                }
                if z == 0 {
                    return if cx <= wf / 2.0 - 1.5 && cy <= hf / 2.0 - 1.5 {
                        M::JOINT
                    } else {
                        0
                    };
                }
                if cx > wf / 2.0 - 1.0 && cy > hf / 2.0 - 1.0 {
                    return 0;
                }
                if y >= h - 2 && z >= 2 { M::SPINE } else { M::SKIN }
            },
            true,
        ));
    }
    let tail: Vec<Grid> = tail.iter().map(finer).collect();
    let big = |v: Vec<Grid>| v.iter().map(finer).collect::<Vec<_>>();
    let mut g = MonsterGrids {
        body: finer(&body),
        head: finer(&head),
        leg_r: big(vec![mirror(&leg0), mirror(&leg1), mirror(&foot)]),
        leg_l: big(vec![leg0, leg1, foot]),
        arm_r: big(vec![mirror(&arm0), mirror(&arm1)]),
        arm_l: big(vec![arm0, arm1]),
        wing_r: big(vec![mirror(&wing0), mirror(&wing1)]),
        wing_l: big(vec![wing0, wing1]),
        tail,
    };
    tag_giant(&mut g);
    g
}

/// Drawing only: name each of the giant's grids, so the mature look knows which body to draw over it (the game's
/// skins). A skin tag is "kind:role": here "giant:body", "giant:legL0", "giant:tail7".
fn tag_giant(o: &mut MonsterGrids) {
    o.body.skin = Some("giant:body".into());
    o.head.skin = Some("giant:head".into());
    for (k, list) in o.groups_mut() {
        for (i, g) in list.iter_mut().enumerate() {
            g.skin = Some(format!("giant:{k}{i}"));
        }
    }
}

// ---- Small robots: the fighter's frame, left out too long. Rusted through in places, the crest snapped off, one
// eye socket. robot_frame is every robot before the rot sets in; robot_grids adds each one's own rot.
pub fn robot_frame() -> FighterGrids {
    let mut g = fighter_grids();
    let recolor = |m: u8| match m {
        M::BONE => M::RUST,
        M::BONE_D => M::RUST_D,
        M::INK | M::INK_L | M::EYE => M::GRIME,
        _ => m,
    };
    for (_, a) in g.parts_mut() {
        for m in a.mat.iter_mut() {
            *m = recolor(*m);
        }
    }
    let h = &mut g.head;
    let mut crest = Vec::new();
    h.each(|x, y, z, _, _| {
        if y >= 5 {
            crest.push((x, y, z));
        }
    });
    for (x, y, z) in crest {
        h.set(x, y, z, 0);
    }
    h.set(3, 5, 2, M::WIRE);
    h.set(3, 6, 2, M::WIRE);
    h.set(4, 6, 2, M::WIRE); // a bent stub where the crest was
    for (k, a) in g.parts_mut() {
        a.skin = Some(format!("robot:{k}"));
    }
    g
}

/// The robot made `seed`-th (the JS counts from 1): the frame with its own rot.
pub fn robot_grids(seed: f64) -> FighterGrids {
    let mut r = seed * 9301.0 + 49297.0;
    let mut rnd = || {
        r = (r * 9301.0 + 49297.0) % 233280.0;
        r / 233280.0
    };
    let mut g = robot_frame();
    for k in [
        "torso", "pelvis", "head", "uarmL", "uarmR", "farmL", "farmR", "shinL", "shinR",
    ] {
        // rot: knock out a few outer cubes and show the wiring behind others, but never cut a piece in two
        let a = g.get_mut(k).unwrap();
        let mut outer = Vec::new();
        a.each(|x, y, z, m, _| {
            if a.on_surface(x as i64, y as i64, z as i64) {
                outer.push((x, y, z, m));
            }
        });
        for (x, y, z, m) in outer {
            let u = rnd();
            if u < 0.09 {
                a.set(x, y, z, 0);
                if a.components().sizes.len() > 1 {
                    a.set(x, y, z, m);
                }
            } else if u < 0.15 {
                let i = a.i(x, y, z);
                a.mat[i] = M::WIRE;
            }
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over the materials: the same hash the JS dump uses.
    fn fnv(a: &[u8]) -> u32 {
        let mut h: u32 = 0x811c9dc5;
        for &b in a {
            h ^= b as u32;
            h = h.wrapping_mul(0x01000193);
        }
        h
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
    /// One grid as the JS dump prints it (target/voxels/scratch/entry.mjs in the voxels agent's notes).
    fn line(set: &str, name: &str, g: &Grid) -> String {
        format!(
            "{set} {name} {}x{}x{} o={},{},{} s={} n={} h={:x} skin={} | {}",
            g.nx,
            g.ny,
            g.nz,
            g.ox,
            g.oy,
            g.oz,
            g.s.map(|s| s.to_string()).unwrap_or("-".into()),
            g.count,
            fnv(&g.mat),
            g.skin.as_deref().unwrap_or("-"),
            counts(g)
        )
    }
    fn dump() -> Vec<String> {
        let mut out = Vec::new();
        let mut fighter = |set: &str, f: &FighterGrids| {
            for (k, g) in f.parts() {
                out.push(line(set, k, g));
            }
        };
        fighter("fighter", &fighter_grids());
        fighter("mature", &mature_grids());
        let mut out2 = Vec::new();
        for (k, g) in monster_grids().parts() {
            out2.push(line("monster", &k, g));
        }
        out.extend(out2);
        let mut f = |set: &str, f: &FighterGrids| {
            for (k, g) in f.parts() {
                out.push(line(set, k, g));
            }
        };
        f("frame", &robot_frame());
        for s in [1, 2, 3, 7] {
            f(&format!("robot{s}"), &robot_grids(s as f64));
        }
        out
    }

    /// Every model grid matches the JS cube for cube: size, origin, count, materials and the hash of all of them.
    /// The expected lines come from running src/voxels.js under node.
    #[test]
    fn grids_match_the_js() {
        let got = dump();
        let want: Vec<&str> = JS.lines().filter(|l| !l.trim().is_empty()).collect();
        let mut bad = 0;
        for w in &want {
            let key: Vec<&str> = w.splitn(3, ' ').take(2).collect();
            match got.iter().find(|g| g.splitn(3, ' ').take(2).eq(key.iter().copied())) {
                Some(g) if g == w => {}
                Some(g) => {
                    bad += 1;
                    eprintln!("differs:\n  js:   {w}\n  rust: {g}");
                }
                None => {
                    bad += 1;
                    eprintln!("missing: {w}");
                }
            }
        }
        assert_eq!(got.len(), want.len());
        assert_eq!(bad, 0, "{bad} grids differ from the JS");
    }

    #[test]
    fn hypot_is_v8s() {
        assert_eq!(js_hypot(&[3.0, 4.0]), 5.0);
        assert_eq!(js_hypot(&[0.0, -0.0]), 0.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(2.5), 3.0);
    }

    const JS: &str = r#"
fighter pelvis 7x4x5 o=3.5,2,2.5 s=- n=61 h=f2b3c65e skin=- | 1:21 2:22 3:18
fighter torso 9x8x6 o=4.5,0,3 s=- n=247 h=e4ec95a9 skin=- | 1:183 2:35 3:29
fighter head 5x8x7 o=2.5,0,3 s=- n=104 h=c095f2ed skin=- | 1:67 2:23 3:9 6:5
fighter uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=95 h=f6337c22 skin=- | 1:59 2:12 3:24
fighter uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=95 h=f6337c22 skin=- | 1:59 2:12 3:24
fighter farmL 5x8x5 o=2.5,7.5,2.5 s=- n=120 h=2d1992d0 skin=- | 1:84 2:9 3:27
fighter farmR 5x8x5 o=2.5,7.5,2.5 s=- n=120 h=2d1992d0 skin=- | 1:84 2:9 3:27
fighter thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=73f79cd0 skin=- | 2:9 3:27
fighter thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=73f79cd0 skin=- | 2:9 3:27
fighter shinL 3x6x5 o=1.5,5.5,2.5 s=- n=48 h=c9231d6a skin=- | 1:42 2:3 3:3
fighter shinR 3x6x5 o=1.5,5.5,2.5 s=- n=48 h=c9231d6a skin=- | 1:42 2:3 3:3
fighter footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=59102e00 skin=- | 1:15 3:20
fighter footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=59102e00 skin=- | 1:15 3:20
mature pelvis 17x14x10 o=8.5,7,5 s=0.03 n=818 h=a41bd485 skin=- | 28:116 29:260 30:346 31:96
mature torso 23x27x13 o=11.5,1,6 s=0.03 n=2150 h=d62683ef skin=- | 28:872 29:910 30:266 31:84 32:18
mature head 7x15x11 o=3.5,2,5 s=0.03 n=321 h=d9ccec39 skin=- | 28:169 29:46 30:106
mature uarmL 9x21x9 o=4.5,17,4.500000000000001 s=0.03 n=423 h=4cd3a0e9 skin=- | 28:324 29:57 30:19 31:23
mature uarmR 9x21x9 o=4.5,17,4.500000000000001 s=0.03 n=423 h=f420b115 skin=- | 28:324 29:57 30:19 31:23
mature farmL 7x25x7 o=3.5,23,3.5 s=0.03 n=277 h=9681dbee skin=- | 28:64 29:66 30:23 31:109 32:15
mature farmR 7x25x7 o=3.5,23,3.5 s=0.03 n=277 h=ab76e132 skin=- | 28:64 29:66 30:23 31:109 32:15
mature thighL 7x19x8 o=3.5,17,4 s=0.03 n=542 h=5074cc47 skin=- | 28:441 29:6 30:73 31:22
mature thighR 7x19x8 o=3.5,17,4 s=0.03 n=542 h=1799a0b3 skin=- | 28:441 29:6 30:73 31:22
mature shinL 5x19x7 o=2.5,17,3.5 s=0.03 n=186 h=9258e627 skin=- | 28:33 29:100 30:44 32:9
mature shinR 5x19x7 o=2.5,17,3.5 s=0.03 n=186 h=637b4167 skin=- | 28:33 29:100 30:44 32:9
mature footL 5x6x14 o=2.5,4.500000000000001,4 s=0.03 n=122 h=ee39b1d2 skin=- | 28:67 29:9 30:36 31:10
mature footR 5x6x14 o=2.5,4.500000000000001,4 s=0.03 n=122 h=ee39b1d2 skin=- | 28:67 29:9 30:36 31:10
monster tail0 14x20x12 o=7,7,0 s=- n=2048 h=709a11e9 skin=giant:tail0 | 5:200 7:480 9:344 14:724 15:300
monster tail1 14x18x12 o=7,6,0 s=- n=1728 h=5cc9361 skin=giant:tail1 | 5:160 7:400 9:264 14:604 15:300
monster tail2 12x18x12 o=6,6,0 s=- n=1528 h=b862d521 skin=giant:tail2 | 5:128 7:336 9:224 14:532 15:308
monster tail3 12x16x12 o=6,5,0 s=- n=1256 h=e3f673f1 skin=giant:tail3 | 5:96 7:256 9:176 14:420 15:308
monster tail4 10x16x12 o=5,5,0 s=- n=960 h=66091c99 skin=giant:tail4 | 5:72 7:216 9:96 14:356 15:220
monster tail5 10x14x12 o=5,4,0 s=- n=736 h=cbc38661 skin=giant:tail5 | 5:48 7:152 9:64 14:252 15:220
monster tail6 8x14x12 o=4,4,0 s=- n=634 h=8d454e1b skin=giant:tail6 | 5:32 7:80 9:48 14:196 15:278
monster tail7 8x22x20 o=4,10,0 s=- n=1144 h=8998dd1d skin=giant:tail7 | 5:32 7:40 9:24 14:1004 15:44
monster body 22x38x42 o=11,6,20 s=- n=5936 h=9c6e3069 skin=giant:body | 7:1736 9:1192 11:1938 12:772 15:298
monster head 18x28x32 o=9,2,8 s=- n=3942 h=9b96af27 skin=giant:head | 7:680 8:32 9:448 11:1202 12:1348 13:80 15:152
monster legL0 14x16x20 o=7,8,0 s=- n=2198 h=77559139 skin=giant:legL0 | 5:64 7:512 9:328 11:1088 12:206
monster legL1 14x16x18 o=7,8,0 s=- n=928 h=a672b3c9 skin=giant:legL1 | 5:48 7:152 9:88 11:452 12:188
monster legL2 14x6x24 o=7,4,8 s=- n=908 h=60b2cd29 skin=giant:legL2 | 5:64 7:32 9:32 11:640 12:68 13:72
monster legR0 14x16x20 o=7,8,0 s=- n=2198 h=bbb87599 skin=giant:legR0 | 5:64 7:512 9:328 11:1088 12:206
monster legR1 14x16x18 o=7,8,0 s=- n=928 h=7466da69 skin=giant:legR1 | 5:48 7:152 9:88 11:452 12:188
monster legR2 14x6x24 o=7,4,8 s=- n=908 h=60b2cd29 skin=giant:legR2 | 5:64 7:32 9:32 11:640 12:68 13:72
monster armL0 10x10x18 o=5,5,0 s=- n=1100 h=bf7d25bd skin=giant:armL0 | 5:40 7:264 9:112 11:476 12:208
monster armL1 14x10x28 o=7,5,0 s=- n=1392 h=26506d41 skin=giant:armL1 | 5:40 7:160 9:96 11:496 12:312 13:288
monster armR0 10x10x18 o=5,5,0 s=- n=1100 h=d0d6d4dd skin=giant:armR0 | 5:40 7:264 9:112 11:476 12:208
monster armR1 14x10x28 o=7,5,0 s=- n=1392 h=454673a1 skin=giant:armR1 | 5:40 7:160 9:96 11:496 12:312 13:288
monster wingL0 22x6x26 o=3,3,0 s=- n=1091 h=3f87b14b skin=giant:wingL0 | 5:32 10:560 14:499
monster wingL1 22x6x36 o=3,3,0 s=- n=925 h=f0bbd1fb skin=giant:wingL1 | 5:32 10:352 13:16 14:525
monster wingR0 22x6x26 o=19,3,0 s=- n=1091 h=c23f09cb skin=giant:wingR0 | 5:32 10:560 14:499
monster wingR1 22x6x36 o=19,3,0 s=- n=925 h=aba6899b skin=giant:wingR1 | 5:32 10:352 13:16 14:525
frame pelvis 7x4x5 o=3.5,2,2.5 s=- n=61 h=b541b1e9 skin=robot:pelvis | 16:21 17:22 18:18
frame torso 9x8x6 o=4.5,0,3 s=- n=247 h=687f0944 skin=robot:torso | 16:183 17:35 18:29
frame head 5x8x7 o=2.5,0,3 s=- n=96 h=4bd5aad7 skin=robot:head | 16:56 17:23 18:14 19:3
frame uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=95 h=7873ca47 skin=robot:uarmL | 16:59 17:12 18:24
frame uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=95 h=7873ca47 skin=robot:uarmR | 16:59 17:12 18:24
frame farmL 5x8x5 o=2.5,7.5,2.5 s=- n=120 h=14d2480e skin=robot:farmL | 16:84 17:9 18:27
frame farmR 5x8x5 o=2.5,7.5,2.5 s=- n=120 h=14d2480e skin=robot:farmR | 16:84 17:9 18:27
frame thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighL | 17:9 18:27
frame thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighR | 17:9 18:27
frame shinL 3x6x5 o=1.5,5.5,2.5 s=- n=48 h=996bf3ca skin=robot:shinL | 16:42 17:3 18:3
frame shinR 3x6x5 o=1.5,5.5,2.5 s=- n=48 h=996bf3ca skin=robot:shinR | 16:42 17:3 18:3
frame footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footL | 16:15 18:20
frame footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footR | 16:15 18:20
robot1 pelvis 7x4x5 o=3.5,2,2.5 s=- n=57 h=c37547ac skin=robot:pelvis | 16:18 17:16 18:16 19:7
robot1 torso 9x8x6 o=4.5,0,3 s=- n=236 h=268abcbe skin=robot:torso | 16:170 17:31 18:25 19:10
robot1 head 5x8x7 o=2.5,0,3 s=- n=93 h=8f2b06a7 skin=robot:head | 16:54 17:22 18:13 19:4
robot1 uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=90 h=bd1bf05f skin=robot:uarmL | 16:49 17:11 18:23 19:7
robot1 uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=91 h=34c06c98 skin=robot:uarmR | 16:51 17:10 18:23 19:7
robot1 farmL 5x8x5 o=2.5,7.5,2.5 s=- n=112 h=66b36a8a skin=robot:farmL | 16:76 17:8 18:25 19:3
robot1 farmR 5x8x5 o=2.5,7.5,2.5 s=- n=114 h=3e0b9a0b skin=robot:farmR | 16:78 17:8 18:24 19:4
robot1 thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighL | 17:9 18:27
robot1 thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighR | 17:9 18:27
robot1 shinL 3x6x5 o=1.5,5.5,2.5 s=- n=47 h=9e6bb75c skin=robot:shinL | 16:39 17:3 18:3 19:2
robot1 shinR 3x6x5 o=1.5,5.5,2.5 s=- n=43 h=907b3e79 skin=robot:shinR | 16:34 17:2 18:3 19:4
robot1 footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footL | 16:15 18:20
robot1 footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footR | 16:15 18:20
robot2 pelvis 7x4x5 o=3.5,2,2.5 s=- n=55 h=d59f2eb5 skin=robot:pelvis | 16:16 17:18 18:15 19:6
robot2 torso 9x8x6 o=4.5,0,3 s=- n=227 h=e603ad43 skin=robot:torso | 16:165 17:29 18:24 19:9
robot2 head 5x8x7 o=2.5,0,3 s=- n=90 h=b0436572 skin=robot:head | 16:50 17:21 18:13 19:6
robot2 uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=91 h=1b09b518 skin=robot:uarmL | 16:56 17:12 18:22 19:1
robot2 uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=89 h=913996f4 skin=robot:uarmR | 16:52 17:11 18:22 19:4
robot2 farmL 5x8x5 o=2.5,7.5,2.5 s=- n=112 h=448e26fd skin=robot:farmL | 16:75 17:9 18:25 19:3
robot2 farmR 5x8x5 o=2.5,7.5,2.5 s=- n=110 h=4ce2b3dd skin=robot:farmR | 16:80 17:6 18:22 19:2
robot2 thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighL | 17:9 18:27
robot2 thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighR | 17:9 18:27
robot2 shinL 3x6x5 o=1.5,5.5,2.5 s=- n=45 h=672ff7da skin=robot:shinL | 16:36 17:2 18:2 19:5
robot2 shinR 3x6x5 o=1.5,5.5,2.5 s=- n=43 h=6f647bfb skin=robot:shinR | 16:36 17:2 18:3 19:2
robot2 footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footL | 16:15 18:20
robot2 footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footR | 16:15 18:20
robot3 pelvis 7x4x5 o=3.5,2,2.5 s=- n=52 h=a6bcb5d7 skin=robot:pelvis | 16:20 17:16 18:12 19:4
robot3 torso 9x8x6 o=4.5,0,3 s=- n=232 h=4570f2ad skin=robot:torso | 16:165 17:34 18:25 19:8
robot3 head 5x8x7 o=2.5,0,3 s=- n=86 h=55dca853 skin=robot:head | 16:49 17:21 18:11 19:5
robot3 uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=90 h=812df82f skin=robot:uarmL | 16:53 17:9 18:23 19:5
robot3 uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=87 h=58e083f0 skin=robot:uarmR | 16:53 17:11 18:21 19:2
robot3 farmL 5x8x5 o=2.5,7.5,2.5 s=- n=111 h=2de9fc30 skin=robot:farmL | 16:76 17:8 18:24 19:3
robot3 farmR 5x8x5 o=2.5,7.5,2.5 s=- n=109 h=b9f0ac21 skin=robot:farmR | 16:72 17:7 18:23 19:7
robot3 thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighL | 17:9 18:27
robot3 thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighR | 17:9 18:27
robot3 shinL 3x6x5 o=1.5,5.5,2.5 s=- n=43 h=8679d05b skin=robot:shinL | 16:34 17:3 18:1 19:5
robot3 shinR 3x6x5 o=1.5,5.5,2.5 s=- n=44 h=30bf0916 skin=robot:shinR | 16:39 17:2 18:2 19:1
robot3 footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footL | 16:15 18:20
robot3 footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footR | 16:15 18:20
robot7 pelvis 7x4x5 o=3.5,2,2.5 s=- n=56 h=8d78873c skin=robot:pelvis | 16:20 17:18 18:17 19:1
robot7 torso 9x8x6 o=4.5,0,3 s=- n=227 h=110a626f skin=robot:torso | 16:167 17:29 18:22 19:9
robot7 head 5x8x7 o=2.5,0,3 s=- n=90 h=983b977b skin=robot:head | 16:52 17:22 18:10 19:6
robot7 uarmL 5x7x5 o=2.5,5.5,2.5 s=- n=85 h=a4b68a45 skin=robot:uarmL | 16:53 17:8 18:20 19:4
robot7 uarmR 5x7x5 o=2.5,5.5,2.5 s=- n=86 h=6f961615 skin=robot:uarmR | 16:45 17:10 18:23 19:8
robot7 farmL 5x8x5 o=2.5,7.5,2.5 s=- n=112 h=a9dee58e skin=robot:farmL | 16:77 17:6 18:22 19:7
robot7 farmR 5x8x5 o=2.5,7.5,2.5 s=- n=114 h=15ea6bf2 skin=robot:farmR | 16:74 17:9 18:23 19:8
robot7 thighL 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighL | 17:9 18:27
robot7 thighR 3x6x3 o=1.5,5.5,1.5 s=- n=36 h=a9ea3984 skin=robot:thighR | 17:9 18:27
robot7 shinL 3x6x5 o=1.5,5.5,2.5 s=- n=45 h=35e15861 skin=robot:shinL | 16:33 17:2 18:2 19:8
robot7 shinR 3x6x5 o=1.5,5.5,2.5 s=- n=45 h=2f5495 skin=robot:shinR | 16:37 17:3 18:2 19:3
robot7 footL 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footL | 16:15 18:20
robot7 footR 3x3x6 o=1.5,1.5,2 s=- n=35 h=7b4b9aad skin=robot:footR | 16:15 18:20
"#;
}
