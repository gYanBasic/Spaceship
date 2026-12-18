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
}

/// How hard each material is to cut, by material index. 33 on are drawn only and never reach the simulation; the
/// values are those of the materials they stand in for.
pub const TOUGH: [f64; 47] = [
    0.0, 1.0, 1.0, 1.0, 1.0, 2.5, 0.5, 0.65, 0.5, 0.65, 0.3, 1.6, 4.0, 3.0, 1.0, 1.0, 0.8, 0.8, 0.8, 0.5, 4.0, 4.0, 4.0,
    4.0, 2.0, 4.0, 2.0, 4.0, 1.0, 1.0, 1.0, 1.0, 1.0, //
    0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 1.6, 4.0, 1.6, 3.0, 3.0, 4.0, 1.6, 2.5,
];

/// Colour of each material, by index (0xRRGGBB).
pub const COLOR: [u32; 47] = [
    0x000000, 0xf3e9d2, 0xcdbf9f, 0x20222e, 0x343848, 0x59606b, 0x0f1016, 0x8d94a0, 0xf3e9d2, 0xb9bec6, 0xa593dc,
    0x463a78, 0x6f5fb0, 0xe2d6b8, 0x54478c, 0xc3b4ef, 0x8c4c35, 0x5e3328, 0x2b2422, 0xb9a27a, 0x8f9a96, 0x4b5553,
    0x6b7773, 0xb49360, 0xf0e6c6, 0xbfa048, 0x2b3534, 0x667a6c, 0xd9d3c5, 0x9f998c, 0x2a2d34, 0x4a4f58, 0xfff2d8,
    // 33: robots, mature
    0x6e6558, 0x3a302b, 0x463a2c, 0xc8e04a, 0x141312, 0x8a8a7a,
    // 39: the giant, mature
    0x46435a, 0x605c78, 0x201f29, 0x8a8e9a, 0x555866, 0x6a56b8, 0xb8a0ff, 0x2c2b36,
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
        (x + 0.5 - self.ox) * V
    }
    pub fn ly(&self, y: f64) -> f64 {
        (y + 0.5 - self.oy) * V
    }
    pub fn lz(&self, z: f64) -> f64 {
        (z + 0.5 - self.oz) * V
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
            half[k] = ((b[k] - a[k] + 1) as f64 * V) / 2.0;
            mid[k] = ((a[k] + b[k] + 1) as f64 / 2.0 - o[k]) * V;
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
        g
    }
    /// Move one component out into its own grid (same frame, so transforms carry over).
    pub fn extract(&mut self, label: &[i16], id: i16) -> Grid {
        let mut g = Grid::new(self.nx, self.ny, self.nz, self.ox, self.oy, self.oz);
        g.skin = self.skin.clone();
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
