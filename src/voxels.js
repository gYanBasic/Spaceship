// Voxel parts: grid storage, robot shapes, splitting a part into loose pieces.
export const V = 0.09; // cube edge in metres

// Few colours, each with one owner: bone and ink for the fighter, violet for the monster, rust for the small robots, green for the ground.
// Red with a white core belongs to heat (fire, plasma, laser), cyan to the laser shield.
export const MAT = {
  BONE: 1,
  BONE_D: 2,
  INK: 3,
  INK_L: 4,
  JOINT: 5,
  EYE: 6,
  GUTS: 7,
  EYE_M: 8,
  GUTS_L: 9,
  WEB: 10,
  HULL: 11,
  PLATE: 12,
  CLAW: 13,
  SKIN: 14,
  SPINE: 15,
  RUST: 16,
  RUST_D: 17,
  GRIME: 18,
  WIRE: 19,
  // the ship's machines: muted hull tones, brass, a pale warm light, a dull caution yellow
  STEEL: 20,
  STEEL_D: 21,
  PANEL: 22,
  BRASS: 23,
  LAMP: 24,
  CAUTION: 25,
  SCREEN: 26,
  PIPE: 27,
  // the fighter's finer, drawing-only body: plates, the frame under them, joints, and thin lines of light
  SHELL: 28,
  SHELL_D: 29,
  FRAME: 30,
  FRAME_L: 31,
  SEAM: 32,
  // the small robots' drawing-only body (mature look): old paint, a corroded frame, dead seams, a failing light, a cracked visor
  R_PAINT: 33,
  R_FRAME: 34,
  R_SEAM: 35,
  R_LIGHT: 36,
  R_VISOR: 37,
  R_CRACK: 38,
  // the giant's drawing-only body (mature look): dark armour over a darker chassis, steel rams and fingers, violet markings and lights
  G_ARMOR: 39,
  G_ARMOR_L: 40,
  G_FRAME: 41,
  G_STEEL: 42,
  G_STEEL_D: 43,
  G_VIOLET: 44,
  G_GLOW: 45,
  G_JOINT: 46,
};
export const TOUGH = [
  0, 1, 1, 1, 1, 2.5, 0.5, 0.65, 0.5, 0.65, 0.3, 1.6, 4, 3, 1, 1, 0.8, 0.8, 0.8, 0.5, 4, 4, 4, 4, 2, 4, 2, 4, 1, 1, 1,
  1, 1,
  // 33 on are drawn only and never reach the simulation; the values are those of the materials they stand in for
  0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 1.6, 4, 1.6, 3, 3, 4, 1.6, 2.5,
];
export const COLOR = [
  // index = material
  0x000000, 0xf3e9d2, 0xcdbf9f, 0x20222e, 0x343848, 0x59606b, 0x0f1016, 0x8d94a0, 0xf3e9d2, 0xb9bec6, 0xa593dc,
  0x463a78, 0x6f5fb0, 0xe2d6b8, 0x54478c, 0xc3b4ef, 0x8c4c35, 0x5e3328, 0x2b2422, 0xb9a27a, 0x8f9a96, 0x4b5553,
  0x6b7773, 0xb49360, 0xf0e6c6, 0xbfa048, 0x2b3534, 0x667a6c, 0xd9d3c5, 0x9f998c, 0x2a2d34, 0x4a4f58, 0xfff2d8,
  // 33: robots, mature
  0x6e6558, 0x3a302b, 0x463a2c, 0xc8e04a, 0x141312, 0x8a8a7a,
  // 39: the giant, mature
  0x46435a, 0x605c78, 0x201f29, 0x8a8e9a, 0x555866, 0x6a56b8, 0xb8a0ff, 0x2c2b36,
];

export class Grid {
  constructor(nx, ny, nz, ox, oy, oz) {
    Object.assign(this, { nx, ny, nz, ox, oy, oz });
    this.mat = new Uint8Array(nx * ny * nz);
    this.heat = new Float32Array(nx * ny * nz).fill(-1e3); // time this cube was last heated
    this.dmg = new Float32Array(nx * ny * nz);
    this.parted = new Uint8Array(nx * ny * nz);
    this.wounds = []; // cubes a blade has pushed aside for a moment: still there, still holding, but not in the way
    this.count = 0;
    this.skin = null; // drawing only: which body the mature look draws over these cubes (see skins.js); pieces cut off keep it
  }
  i(x, y, z) {
    return x + this.nx * (y + this.ny * z);
  }
  get(x, y, z) {
    if (x < 0 || y < 0 || z < 0 || x >= this.nx || y >= this.ny || z >= this.nz) return 0;
    return this.mat[x + this.nx * (y + this.ny * z)];
  }
  seen(x, y, z) {
    const m = this.get(x, y, z);
    return m && !this.parted[this.i(x, y, z)] ? m : 0;
  }
  part(i, until) {
    if (!this.parted[i]) {
      this.parted[i] = 1;
      this.wounds.push({ i, until });
    }
  }
  mend(now) {
    // close what is due; the new surface comes back white hot and cools
    let any = false;
    this.wounds = this.wounds.filter(w => {
      if (w.until > now) return true;
      this.parted[w.i] = 0;
      this.heat[w.i] = now;
      this.dmg[w.i] *= 0.6;
      any = true;
      return false;
    });
    return any;
  }
  set(x, y, z, m) {
    const i = this.i(x, y, z);
    if (!this.mat[i] && m) this.count++;
    if (this.mat[i] && !m) this.count--;
    this.mat[i] = m;
  }
  lx(x) {
    return (x + 0.5 - this.ox) * V;
  }
  ly(y) {
    return (y + 0.5 - this.oy) * V;
  }
  lz(z) {
    return (z + 0.5 - this.oz) * V;
  }
  each(fn) {
    let i = 0;
    for (let z = 0; z < this.nz; z++)
      for (let y = 0; y < this.ny; y++)
        for (let x = 0; x < this.nx; x++, i++) if (this.mat[i]) fn(x, y, z, this.mat[i], i);
  }
  bounds() {
    const a = [1e9, 1e9, 1e9],
      b = [-1, -1, -1];
    this.each((x, y, z) => {
      if (x < a[0]) a[0] = x;
      if (y < a[1]) a[1] = y;
      if (z < a[2]) a[2] = z;
      if (x > b[0]) b[0] = x;
      if (y > b[1]) b[1] = y;
      if (z > b[2]) b[2] = z;
    });
    const half = [0, 1, 2].map(k => ((b[k] - a[k] + 1) * V) / 2);
    const o = [this.ox, this.oy, this.oz];
    const mid = [0, 1, 2].map(k => ((a[k] + b[k] + 1) / 2 - o[k]) * V);
    return { half, mid };
  }
  // Nearest solid cube to a local point, or -1 if none is within maxDist.
  nearest(px, py, pz, maxDist) {
    let best = -1,
      bd = maxDist * maxDist;
    this.each((x, y, z, m, i) => {
      const d = (this.lx(x) - px) ** 2 + (this.ly(y) - py) ** 2 + (this.lz(z) - pz) ** 2;
      if (d < bd) {
        bd = d;
        best = i;
      }
    });
    return best;
  }
  // Connected groups of cubes. Returns { label, sizes }.
  components() {
    const { nx, ny, nz, mat } = this,
      label = new Int16Array(mat.length).fill(-1),
      sizes = [],
      st = [];
    for (let s = 0; s < mat.length; s++) {
      if (!mat[s] || label[s] >= 0) continue;
      const id = sizes.length;
      let n = 0;
      st.push(s);
      label[s] = id;
      while (st.length) {
        const i = st.pop();
        n++;
        const x = i % nx,
          y = ((i / nx) | 0) % ny,
          z = (i / (nx * ny)) | 0;
        const go = j => {
          if (mat[j] && label[j] < 0) {
            label[j] = id;
            st.push(j);
          }
        };
        if (x > 0) go(i - 1);
        if (x < nx - 1) go(i + 1);
        if (y > 0) go(i - nx);
        if (y < ny - 1) go(i + nx);
        if (z > 0) go(i - nx * ny);
        if (z < nz - 1) go(i + nx * ny);
      }
      sizes.push(n);
    }
    return { label, sizes };
  }
  crop() {
    // the same cubes in the smallest grid that holds them
    const a = [1e9, 1e9, 1e9],
      b = [-1, -1, -1];
    this.each((x, y, z) => {
      [x, y, z].forEach((v, k) => {
        if (v < a[k]) a[k] = v;
        if (v > b[k]) b[k] = v;
      });
    });
    const g = new Grid(
      b[0] - a[0] + 1,
      b[1] - a[1] + 1,
      b[2] - a[2] + 1,
      this.ox - a[0],
      this.oy - a[1],
      this.oz - a[2],
    );
    this.each((x, y, z, m, i) => {
      g.set(x - a[0], y - a[1], z - a[2], m);
      g.heat[g.i(x - a[0], y - a[1], z - a[2])] = this.heat[i];
    });
    g.skin = this.skin;
    return g;
  }
  // Move one component out into its own grid (same frame, so transforms carry over).
  extract(label, id) {
    const g = new Grid(this.nx, this.ny, this.nz, this.ox, this.oy, this.oz);
    g.skin = this.skin;
    for (let i = 0; i < label.length; i++)
      if (label[i] === id) {
        g.mat[i] = this.mat[i];
        g.heat[i] = this.heat[i];
        g.dmg[i] = this.dmg[i];
        g.count++;
        this.mat[i] = 0;
        this.count--;
      }
    return g;
  }
}

function make(nx, ny, nz, ox, oy, oz, fn, guts) {
  const g = new Grid(nx, ny, nz, ox, oy, oz);
  for (let z = 0; z < nz; z++)
    for (let y = 0; y < ny; y++)
      for (let x = 0; x < nx; x++) {
        const m = fn(x, y, z);
        if (m) g.set(x, y, z, m);
      }
  if (guts) {
    // anything fully buried becomes pale machinery, so a cut face reads clearly
    const inner = [];
    g.each((x, y, z, m, i) => {
      if (
        g.get(x - 1, y, z) &&
        g.get(x + 1, y, z) &&
        g.get(x, y - 1, z) &&
        g.get(x, y + 1, z) &&
        g.get(x, y, z - 1) &&
        g.get(x, y, z + 1)
      )
        inner.push(i);
    });
    for (const i of inner) g.mat[i] = (i * 7) % 5 < 2 ? MAT.GUTS_L : MAT.GUTS;
  }
  return g;
}
const M = MAT;
const mirror = g => {
  // left/right copy
  const r = new Grid(g.nx, g.ny, g.nz, g.nx - g.ox, g.oy, g.oz);
  r.s = g.s;
  g.each((x, y, z, m) => r.set(g.nx - 1 - x, y, z, m));
  return r;
};

// ---- Fighter: narrow wedge, thin legs, tiny head, oversized forearms. +z is forward, +x is its left.
export function fighterGrids() {
  const pelvis = make(7, 4, 5, 3.5, 2, 2.5, (x, y, z) => {
    const c = Math.abs(x - 3);
    if (y === 3) return c <= 1 && z > 0 && z < 4 ? M.INK : 0;
    if (y === 2) return c <= 3 && z > 0 && z < 4 ? M.BONE : 0;
    if (y === 1) return c <= 2 && (z === 0 || z === 4 || c === 2) ? M.BONE_D : c <= 1 ? M.INK : 0;
    return c <= 1 && (z === 0 || z === 4) ? M.BONE_D : 0;
  });
  const torso = make(9, 8, 6, 4.5, 0, 3, (x, y, z) => {
    const c = Math.abs(x - 4),
      w = [1, 1, 2, 3, 3, 4, 4, 3][y];
    if (c > w) return 0;
    const front = y >= 3 && y <= 6 ? 5 : 4;
    if (z < 1 || z > front) return z === 0 && y >= 4 && y <= 6 && c <= 2 ? M.BONE_D : 0;
    if (y < 2) return M.INK;
    if (z === front && c === 0 && y > 2) return M.INK;
    return y === 2 ? M.BONE_D : M.BONE;
  });
  const head = make(5, 8, 7, 2.5, 0, 3, (x, y, z) => {
    const c = Math.abs(x - 2);
    if (y === 0) return c <= 1 && z >= 2 && z <= 4 ? M.INK : 0;
    if (y <= 4) {
      if (c > (y === 4 ? 1 : 2) || z < 1 || z > 5) return 0;
      if (z === 5 && c === 2) return 0;
      if (y === 3 && (z === 5 || (z === 4 && c === 2))) return M.EYE;
      return y === 1 ? M.BONE_D : M.BONE;
    }
    // crest: a tall swept blade on the skull
    return c === 0 && z <= 5 - (y - 4) * 1 && z >= 1 - (y - 5) ? M.BONE : 0;
  });
  const uarm = make(5, 7, 5, 2.5, 5.5, 2.5, (x, y, z) => {
    const c = Math.abs(x - 2),
      d = Math.abs(z - 2);
    if (y >= 4) return c <= 2 && d <= (y === 6 ? 1 : 2) && !(y === 6 && c === 2) ? M.BONE : 0;
    if (y === 3) return (c === 2 || d === 2) && c + d < 4 ? M.BONE_D : c <= 1 && d <= 1 ? M.INK : 0;
    return c <= 1 && d <= 1 && c + d < 2 ? M.INK : 0;
  });
  const farm = make(5, 8, 5, 2.5, 7.5, 2.5, (x, y, z) => {
    const c = Math.abs(x - 2),
      d = Math.abs(z - 2);
    if (y === 7) return c <= 1 && d <= 1 ? M.INK : 0;
    if (y <= 1) return c <= 1 && d <= 1 ? M.INK : 0;
    const w = y >= 3 ? 2 : 1;
    if (c > w || d > w || (c === 2 && d === 2)) return 0;
    return y === 2 ? M.BONE_D : M.BONE;
  });
  const thigh = make(3, 6, 3, 1.5, 5.5, 1.5, (x, y, z) => {
    const c = Math.abs(x - 1),
      d = Math.abs(z - 1);
    if (y >= 3 && z === 2) return M.BONE_D;
    return c + d < 2 ? M.INK : 0;
  });
  const shin = make(3, 6, 5, 1.5, 5.5, 2.5, (x, y, z) => {
    if (y === 0) return x === 1 && z >= 1 && z <= 3 ? M.INK : 0;
    if (y === 5) return z >= 2 ? M.BONE : 0;
    return z >= 1 && z <= 3 ? (y < 2 && z === 1 ? M.BONE_D : M.BONE) : 0;
  });
  const foot = make(3, 3, 6, 1.5, 1.5, 2, (x, y, z) =>
    y === 0 ? M.INK : y === 1 ? (z <= 4 ? M.BONE : 0) : x === 1 && z >= 1 && z <= 2 ? M.INK : 0,
  );
  return {
    pelvis,
    torso,
    head,
    uarmL: uarm,
    uarmR: mirror(uarm),
    farmL: farm,
    farmR: mirror(farm),
    thighL: thigh,
    thighR: mirror(thigh),
    shinL: shin,
    shinR: mirror(shin),
    footL: foot,
    footR: mirror(foot),
  };
}

// ---- The fighter's mature look: the same parts drawn finer, with adult proportions. Drawing only: the simulation keeps fighterGrids.
// Each part is carved from cubes a third the usual size, measured in metres in the part's own frame (joint at 0, limbs hang along -y).
export const FINE = V / 3;
export const SHOULDER = 0.29; // where the mature look draws each shoulder, out from the middle (the simulation's joint is at 0.47)
const mix = (a, b, t) => a + (b - a) * Math.min(1, Math.max(0, t));
// inside a rounded box (p 2 is a ball, higher is squarer)
const blob = (x, y, z, hx, hy, hz, p = 2.6) =>
  Math.abs(x / hx) ** p + Math.abs(y / hy) ** p + Math.abs(z / hz) ** p <= 1;
// inside a rounded cross-section
const ring = (x, z, hx, hz, p = 2.6) => Math.abs(x / hx) ** p + Math.abs(z / hz) ** p <= 1;
function carve(hx, y0, y1, z0, z1, fn) {
  // hx is half the width; keep it an odd number of half cubes so a column sits on the middle line
  const s = FINE,
    nx = Math.round((2 * hx) / s),
    ny = Math.round((y1 - y0) / s),
    nz = Math.round((z1 - z0) / s),
    g = new Grid(nx, ny, nz, nx / 2, -y0 / s, -z0 / s);
  g.s = s;
  for (let z = 0; z < nz; z++)
    for (let y = 0; y < ny; y++)
      for (let x = 0; x < nx; x++) {
        const m = fn((x + 0.5 - nx / 2) * s, y0 + (y + 0.5) * s, z0 + (z + 0.5) * s);
        if (m) g.set(x, y, z, m);
      }
  return g;
}

export function matureGrids() {
  const s = FINE;
  // hips: narrow where the waist sits, widest across the hip joints, a belt, plates over the sides
  const pelvis = carve(0.255, -0.21, 0.21, -0.15, 0.15, (x, y, z) => {
    const ax = Math.abs(x);
    if (Math.hypot(ax - 0.15, y + 0.06, z) < 0.07) return M.FRAME_L;
    if (y > 0.19 || y < -0.17) return 0;
    const w = y > 0.06 ? mix(0.16, 0.13, (y - 0.06) / 0.13) : y > -0.07 ? 0.19 : mix(0.19, 0.09, (-0.07 - y) / 0.1),
      d = y > -0.07 ? 0.11 : mix(0.11, 0.08, (-0.07 - y) / 0.1);
    if (!ring(x, z, w, d)) return 0;
    if (y > 0.07 && y < 0.1) return M.SHELL_D;
    if (ax > w - 0.055 && y < 0.07 && y > -0.12) return M.SHELL;
    if (ax < 0.075 && y < -0.03) return M.FRAME;
    return y > 0.1 ? M.FRAME : z < -0.05 ? M.SHELL : M.SHELL_D;
  });
  // chest: a slim waist widening to the ribs, a plated chest, shoulders sloping up to a neck.
  // The arms are drawn from SHOULDER, not from the joints the simulation uses (see bendArm in view.js).
  const torso = carve(0.345, -0.03, 0.78, -0.18, 0.21, (x, y, z) => {
    const ax = Math.abs(x);
    if (Math.hypot(ax - SHOULDER, y - 0.56, z) < 0.065) return M.FRAME_L;
    if (y > 0.6 && y < 0.78 && Math.hypot(x, z + 0.01) < 0.046) return M.FRAME;
    if (y > 0.71) return 0;
    const w =
        y < 0.08
          ? 0.14
          : y < 0.3
            ? mix(0.14, 0.2, (y - 0.08) / 0.22)
            : y < 0.5
              ? mix(0.2, 0.222, (y - 0.3) / 0.2)
              : y < 0.6
                ? mix(0.222, 0.27, (y - 0.5) / 0.1)
                : mix(0.27, 0.08, (y - 0.6) / 0.11),
      d =
        y < 0.08
          ? 0.1
          : y < 0.32
            ? mix(0.1, 0.13, (y - 0.08) / 0.24)
            : y < 0.5
              ? 0.135
              : mix(0.135, 0.075, (y - 0.5) / 0.21),
      zc = y > 0.25 ? 0.015 : 0,
      f = (z - zc) / d;
    if (!ring(x, z - zc, w, d)) return 0;
    // the slope from the neck to the shoulders: a plate on top
    if (y > 0.6) return ax > 0.07 ? M.SHELL : M.SHELL_D;
    // chest plate, split down the middle by a thin line of light
    if (f > 0.3 && y > 0.31 && y < 0.58) return ax < s / 2 && y > 0.36 && y < 0.54 ? M.SEAM : M.SHELL;
    if (f > 0.3 && y > 0.29 && y < 0.31 + s) return M.SHELL_D;
    // stomach: plates in bands over the dark frame
    if (f > 0.45 && y < 0.29 && ax < 0.11) return ((y + 0.02) / 0.075) % 1 < 0.68 ? M.SHELL : M.FRAME;
    // back plate with a spine line
    if (f < -0.35 && y > 0.22) return ax < s / 2 ? M.SHELL_D : M.SHELL;
    if (y > 0.18) return M.SHELL_D;
    return f < -0.3 ? M.SHELL_D : M.FRAME;
  });
  // head: small, a rounded skull over a narrower jaw, a dark visor band where the eye line shows
  const head = carve(0.105, -0.06, 0.39, -0.15, 0.18, (x, y, z) => {
    const ax = Math.abs(x);
    if (y < 0.09) return Math.hypot(x, z + 0.01) < 0.048 ? M.FRAME : 0;
    const skull = blob(x, y - 0.225, z + 0.005, 0.092, 0.13, 0.118),
      jaw = y < 0.2 && blob(x, y - 0.15, z - 0.012, mix(0.058, 0.085, (y - 0.08) / 0.11), 0.075, 0.095);
    if (!skull && !jaw) return 0;
    // the face is one dark visor plate, framed by the helmet; the sensor line (the eye, drawn by the view) sits in it
    if (z > 0.02 && y > 0.115 && y < 0.268 && ax < 0.066) return M.FRAME;
    if (y < 0.13) return M.SHELL_D;
    if (z < -0.07 && y < 0.25) return M.SHELL_D;
    return M.SHELL;
  });
  // upper arm (left; +x is outward): a shoulder cap over the joint, an arm that thins to the elbow
  const uarm = carve(0.135, -0.51, 0.12, -0.135, 0.135, (x, y, z) => {
    if (Math.hypot(x, y + 0.47, z) < 0.05) return M.FRAME_L;
    if (blob(x - 0.015, y + 0.03, z, 0.105, 0.115, 0.1)) return y > -0.08 || x > 0.02 ? M.SHELL : M.FRAME;
    if (y > 0 || y < -0.47) return 0;
    const t = -y / 0.47;
    if (!ring(x, z, mix(0.076, 0.056, t), mix(0.08, 0.058, t))) return 0;
    return x > -0.015 || z > 0.03 ? M.SHELL : M.SHELL_D;
  });
  // forearm (left): thicker below the elbow, a plate along the back, a closed hand around the grip
  const farm = carve(0.105, -0.69, 0.06, -0.105, 0.105, (x, y, z) => {
    if (y < -0.525) {
      if (!blob(x, y + 0.6, z - 0.005, 0.048, 0.075, 0.062, 3.2)) return 0;
      if (x > 0.025) return M.SHELL_D;
      return z > 0.02 && Math.floor((y + 0.6) / s) % 2 ? M.FRAME_L : M.FRAME;
    }
    if (y < -0.49) return Math.hypot(x, z) < 0.038 ? M.FRAME_L : 0;
    if (y > 0.035) return 0;
    const t = Math.max(0, -y / 0.49),
      bulge = Math.sin(Math.PI * Math.min(1, t * 2.2 + 0.1)) * 0.014;
    if (!ring(x, z, mix(0.058, 0.042, t) + bulge, mix(0.064, 0.045, t) + bulge)) return 0;
    if (x > 0.02) return Math.abs(z) < s / 2 && t > 0.15 && t < 0.85 ? M.SEAM : M.SHELL;
    return z > 0.03 ? M.SHELL_D : M.FRAME_L;
  });
  // thigh: strong at the hip, slimmer at the knee, a plate over the front
  const thigh = carve(0.105, -0.51, 0.06, -0.12, 0.12, (x, y, z) => {
    if (Math.hypot(x, y + 0.47, z) < 0.052) return M.FRAME_L;
    if (y > 0.05 || y < -0.47) return 0;
    const t = Math.max(0, -y / 0.47),
      zc = mix(0.012, 0, t);
    if (!ring(x, z - zc, mix(0.1, 0.066, t), mix(0.106, 0.07, t))) return 0;
    // plated outside and front; the inner side, toward the other leg, is bare frame
    if (x < -0.035 && z - zc < 0.03) return M.FRAME;
    return x > 0.075 && t > 0.1 && t < 0.8 ? M.SHELL_D : M.SHELL;
  });
  // shin: a guard down the front, the calf fuller behind, narrowing to the ankle
  const shin = carve(0.075, -0.51, 0.06, -0.105, 0.105, (x, y, z) => {
    if (y > 0.03 || y < -0.49) return 0;
    const t = Math.max(0, -y / 0.49),
      back = 0.048 + 0.034 * Math.sin(Math.PI * Math.min(1, t * 1.6)),
      front = mix(0.062, 0.046, t);
    if (!ring(x, z < 0 ? z * (front / back) : z, mix(0.064, 0.045, t), front)) return 0;
    if (z > 0.01) return t < 0.12 ? M.SHELL_D : Math.abs(x) < s / 2 && t > 0.25 && t < 0.8 ? M.SEAM : M.SHELL;
    return x < -0.02 ? M.FRAME : M.SHELL_D;
  });
  // foot: low and long enough to stand on, a dark sole, a toe cap; the ankle joint above
  const foot = carve(0.075, -0.135, 0.045, -0.12, 0.3, (x, y, z) => {
    if (Math.hypot(x, y, z) < 0.042) return M.FRAME_L;
    if (z < -0.09 || z > 0.27) return 0;
    const top = z < 0.04 ? -0.015 : mix(-0.015, -0.09, (z - 0.04) / 0.23),
      w = z < 0 ? 0.045 : z < 0.17 ? mix(0.045, 0.058, z / 0.17) : mix(0.058, 0.044, (z - 0.17) / 0.1);
    if (y > top || Math.abs(x) > w) return 0;
    if (z < -0.06 && y > -0.05) return 0;
    if (y < -0.11) return M.FRAME;
    return z > 0.18 ? M.SHELL_D : M.SHELL;
  });
  return {
    pelvis,
    torso,
    head,
    uarmL: uarm,
    uarmR: mirror(uarm),
    farmL: farm,
    farmR: mirror(farm),
    thighL: thigh,
    thighR: mirror(thigh),
    shinL: shin,
    shinR: mirror(shin),
    footL: foot,
    footR: mirror(foot),
  };
}

// The same shape at twice the size, from cubes of the same size: eight for each one, with the outer corners knocked off.
export function finer(a) {
  const g = new Grid(a.nx * 2, a.ny * 2, a.nz * 2, a.ox * 2, a.oy * 2, a.oz * 2);
  a.each((x, y, z, m) => {
    for (let k = 0; k < 8; k++) {
      const i = k & 1,
        j = (k >> 1) & 1,
        l = k >> 2;
      if (
        m !== MAT.WEB &&
        m !== MAT.JOINT &&
        m !== MAT.CLAW &&
        !a.get(x + i * 2 - 1, y, z) &&
        !a.get(x, y + j * 2 - 1, z) &&
        !a.get(x, y, z + l * 2 - 1)
      )
        continue;
      g.set(x * 2 + i, y * 2 + j, z * 2 + l, m);
    }
  });
  return g;
}
const big = (o, tail) => {
  const r = { tail };
  for (const k in o) r[k] = Array.isArray(o[k]) ? o[k].map(finer) : finer(o[k]);
  return r;
};

// ---- Monster: upright on two legs, narrow hips, deep chest, spine of blades running down into the tail.
// Limb grids run along +z from the joint; +y is their outer/front side.
export function monsterGrids() {
  const sq = (a, b) => Math.abs(a) ** 2.6 + Math.abs(b) ** 2.6 < 1,
    lerp = (a, b, t) => a + (b - a) * Math.min(1, Math.max(0, t));
  const body = make(
    11,
    19,
    21,
    5.5,
    3,
    10,
    (x, y, z) => {
      const c = x - 5,
        u = y / 15;
      if (y > 15) return 0;
      const w =
          y < 3
            ? 3.7
            : y < 8
              ? lerp(3.7, 3.2, (y - 3) / 3)
              : lerp(3.2, 5.2, (y - 8) / 4) - (y > 13 ? (y - 13) * 0.9 : 0),
        d = y < 4 ? 3.5 : y < 9 ? 3.3 : 3.5 - (y > 13 ? (y - 13) * 0.6 : 0),
        zc = 9.6 + u * u * 4.2;
      const back = zc - d;
      if (c === 0 && z < back + 0.6) {
        const k = y % 5,
          r = 2 + 3.2 * Math.sin(Math.PI * Math.min(1, u * 0.9 + 0.12));
        return z > back - r + k * 1.1 && k < 4 ? M.SPINE : 0;
      } // spine blades
      if (!sq(c / w, (z - zc) / d)) return 0;
      if (z > zc + d * 0.45 && Math.abs(c) <= w * 0.62) return y % 3 === 0 ? M.HULL : M.PLATE; // banded front
      return y >= 11 && Math.abs(c) > w - 1.6 ? M.PLATE : M.HULL;
    },
    true,
  );
  const head = make(
    9,
    14,
    16,
    4.5,
    1,
    4,
    (x, y, z) => {
      const c = Math.abs(x - 4);
      if (y <= 5) {
        const zc = 4 + y * 0.45;
        if (sq(c / 2.6, (z - zc) / 2.6)) return y % 2 ? M.HULL : M.PLATE;
        if (y < 5) return c === 0 && z === Math.round(zc - 3) && y % 4 !== 3 ? M.SPINE : 0;
      }
      const t = (z - 4) / 11,
        w = lerp(3.6, 1.9, t),
        top = Math.round(lerp(11, 8.4, t));
      if (z < 3) return c <= 1 && y > 8 && y < 13 && z >= 12 - y ? M.SPINE : 0; // swept crest
      if (c > w || y > top || y < 5) return 0;
      if (y === 7 && z > 6) return c > w - 1 && z % 2 ? M.CLAW : 0; // open jaw with a few teeth
      if (y < 7) return z < 14 && c <= w - 0.6 ? M.HULL : 0;
      if (y === 9 && z >= 8 && z <= 9 && c > w - 1.1) return M.EYE_M;
      return y >= top - 0.5 || c > w - 1 ? M.PLATE : M.HULL;
    },
    true,
  );
  const leg0 = make(
    7,
    8,
    10,
    3.5,
    4,
    0,
    (x, y, z) => {
      const r = lerp(3.5, 2.1, z / 9);
      if (z === 0) return Math.hypot(x - 3, y - 3.5) < 1.6 ? M.JOINT : 0;
      return sq((x - 3) / r, (y - 3.5 + z * 0.06) / (r + 0.4)) ? (y > 5 ? M.PLATE : M.HULL) : 0;
    },
    true,
  );
  const leg1 = make(
    7,
    8,
    9,
    3.5,
    4,
    0,
    (x, y, z) => {
      const c = Math.abs(x - 3);
      if (z === 0) return Math.hypot(c, y - 3.5) < 1.4 ? M.JOINT : 0;
      const r = lerp(2.4, 1.7, z / 8);
      return sq(c / r, (y - 3.5) / r) ? (y > 4 ? M.PLATE : M.HULL) : 0;
    },
    true,
  );
  const foot = make(
    7,
    3,
    12,
    3.5,
    2,
    4,
    (x, y, z) => {
      // long flat foot on its own ankle, three claws in front
      const c = Math.abs(x - 3);
      if (y === 2) return Math.hypot(c, z - 3.5) < 1.7 ? M.JOINT : 0;
      if (z < 1) return 0;
      if (z > 9) return c === 0 || c === 3 ? (y === 0 || z === 10 ? M.CLAW : 0) : 0;
      return y === 1 && z > 6
        ? c < 3 && c !== 1
          ? M.PLATE
          : 0
        : z > 7 && c === 1
          ? 0
          : y === 1 && c === 3
            ? 0
            : M.HULL;
    },
    true,
  );
  const arm0 = make(
    5,
    5,
    9,
    2.5,
    2.5,
    0,
    (x, y, z) => {
      const cx = x - 2,
        cy = y - 2;
      if (z === 0) return Math.abs(cx) + Math.abs(cy) < 2 ? M.JOINT : 0;
      const r = lerp(2.6, 1.9, z / 8);
      return sq(cx / r, cy / r) ? (y > 2 && z < 6 ? M.PLATE : M.HULL) : 0;
    },
    true,
  );
  const arm1 = make(
    7,
    5,
    14,
    3.5,
    2.5,
    0,
    (x, y, z) => {
      const c = Math.abs(x - 3),
        cy = Math.abs(y - 2);
      if (z === 0) return c + cy < 2 ? M.JOINT : 0;
      if (z >= 10)
        return c % 2 === 1 || c === 3
          ? y <= 3 - (z - 10) * 0.5 && y >= 1 - (z - 10) * 0.5 && !(c === 3 && z === 13)
            ? M.CLAW
            : 0
          : 0;
      const r = z < 7 ? 1.9 : 3.4;
      return sq(c / r, cy / (z < 7 ? 1.9 : 2.2)) ? (y > 2 ? M.PLATE : M.HULL) : 0;
    },
    true,
  );
  // wings: a bone leading edge with a thin web that tears and melts easily
  const wing = (L, deep, tipClaw) =>
    make(11, 3, L, 1.5, 1.5, 0, (x, y, z) => {
      if (x < 2)
        return z > L - 3 && tipClaw ? (x === 0 && y === 1 ? M.CLAW : 0) : y < 2 ? (z === 0 ? M.JOINT : M.SKIN) : 0;
      return y === 1 && z > 0 && x <= deep(z) - (z % 6 < 2 ? 0 : 1) ? (z % 6 === 5 ? M.SKIN : M.WEB) : 0;
    });
  const wing0 = wing(13, z => 4 + Math.min(6, z), false),
    wing1 = wing(18, z => 10 - z * 0.58, true);
  const tail = [],
    W = [7, 7, 6, 6, 5, 5, 4, 4],
    H = [7, 6, 6, 5, 5, 4, 4, 4];
  for (let s = 0; s < 8; s++) {
    const w = W[s],
      h = H[s],
      last = s === 7,
      L = last ? 10 : 6,
      up = last ? 4 : 3,
      dn = last ? 3 : 0;
    tail.push(
      make(
        w,
        h + up + dn,
        L,
        w / 2,
        h / 2 + dn,
        0,
        (x, y0, z) => {
          const y = y0 - dn,
            cx = Math.abs(x - (w - 1) / 2),
            cy = Math.abs(y - (h - 1) / 2);
          if (last && z >= 3) {
            const r = z < 6 ? z - 1 : 11 - z;
            return cx <= 1 && cy <= r + 0.5 ? (z > 3 && cx > 0.6 ? M.SPINE : M.SKIN) : 0;
          } // cleaver tip
          if (y >= h) {
            const k = y - h;
            return cx < 0.6 && z >= 2 && z <= 5 && k <= z - 2 ? M.SPINE : 0;
          }
          if (y < 0) return 0;
          if (z === 0) return cx <= w / 2 - 1.5 && cy <= h / 2 - 1.5 ? M.JOINT : 0;
          if (cx > w / 2 - 1 && cy > h / 2 - 1) return 0;
          return y >= h - 2 && z >= 2 ? M.SPINE : M.SKIN;
        },
        true,
      ),
    );
  }
  const G = g => finer(g);
  for (let i = 0; i < tail.length; i++) tail[i] = G(tail[i]);
  return tagGiant(
    big(
      {
        body,
        head,
        legL: [leg0, leg1, foot],
        legR: [mirror(leg0), mirror(leg1), mirror(foot)],
        armL: [arm0, arm1],
        armR: [mirror(arm0), mirror(arm1)],
        wingL: [wing0, wing1],
        wingR: [mirror(wing0), mirror(wing1)],
      },
      tail,
    ),
  );
}
// Drawing only: name each of the giant's grids, so the mature look knows which body to draw over it (skins.js).
function tagGiant(o) {
  for (const k in o)
    (Array.isArray(o[k]) ? o[k] : [o[k]]).forEach((g, i, all) => {
      g.skin = { kind: 'giant', role: all.length > 1 || k === 'tail' ? k + i : k, ox: g.ox, oy: g.oy, oz: g.oz };
    });
  return o;
}

// ---- Small robots: the fighter's frame, left out too long. Rusted through in places, the crest snapped off, one eye socket.
// robotFrame is every robot before the rot sets in; robotGrids adds each one's own rot.
export function robotFrame() {
  const g = fighterGrids(),
    RECOLOR = { [M.BONE]: M.RUST, [M.BONE_D]: M.RUST_D, [M.INK]: M.GRIME, [M.INK_L]: M.GRIME, [M.EYE]: M.GRIME };
  for (const k in g) {
    const a = g[k];
    a.each((x, y, z, m, i) => {
      a.mat[i] = RECOLOR[m] || m;
    });
  }
  const h = g.head;
  h.each((x, y, z, m, i) => {
    if (y >= 5) h.set(x, y, z, 0);
  });
  h.set(3, 5, 2, M.WIRE);
  h.set(3, 6, 2, M.WIRE);
  h.set(4, 6, 2, M.WIRE); // a bent stub where the crest was
  for (const k in g) g[k].skin = { kind: 'robot', role: k, ox: g[k].ox, oy: g[k].oy, oz: g[k].oz };
  return g;
}
export function robotGrids(seed) {
  let r = seed * 9301 + 49297;
  const rnd = () => (r = (r * 9301 + 49297) % 233280) / 233280,
    g = robotFrame();
  for (const k of ['torso', 'pelvis', 'head', 'uarmL', 'uarmR', 'farmL', 'farmR', 'shinL', 'shinR']) {
    // rot: knock out a few outer cubes and show the wiring behind others, but never cut a piece in two
    const a = g[k],
      outer = [];
    a.each((x, y, z, m, i) => {
      if (
        !a.get(x - 1, y, z) ||
        !a.get(x + 1, y, z) ||
        !a.get(x, y - 1, z) ||
        !a.get(x, y + 1, z) ||
        !a.get(x, y, z - 1) ||
        !a.get(x, y, z + 1)
      )
        outer.push([x, y, z, m]);
    });
    for (const [x, y, z, m] of outer) {
      const u = rnd();
      if (u < 0.09) {
        a.set(x, y, z, 0);
        if (a.components().sizes.length > 1) a.set(x, y, z, m);
      } else if (u < 0.15) a.mat[a.i(x, y, z)] = M.WIRE;
    }
  }
  return g;
}
