// The ship's machines as cube shapes. Each kind is a few plain solids painted into a grid, read from the outside in:
// a reactor is a banded vessel with a lit slot, a pump a finned motor and a round housing, and so on.
// The cubes are coarser than a robot's (CUBE, not V): machines are big and seen from far up. Local frame: the footprint's
// middle on the floor, y up, +z is the front (the way the machine faces).
import { Grid, MAT, V } from './voxels.js';

export const CUBE = 0.18; // edge of one machine cube in metres
export const CUBE_SCALE = CUBE / V; // the view draws grids in V units, so a machine mesh is scaled by this

const M = MAT,
  hash = (a, b, c = 0) => {
    let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  },
  stripe = (x, z) => ((Math.floor((x + z) / 0.36) % 2) + 2) % 2;

// x, y, z: a cube's middle in metres; returns a material or 0. Later rules paint over earlier ones.
const SHAPES = {
  reactor(x, y, z, [w, h, d]) {
    const r = Math.hypot(x, z),
      edge = Math.max(Math.abs(x) / (w / 2), Math.abs(z) / (d / 2));
    let m = 0;
    if (edge < 0.96 && y < 0.4) m = edge > 0.86 ? (stripe(x, z) ? M.CAUTION : M.STEEL_D) : M.STEEL_D;
    if (edge < 0.84 && y < 0.6) m = M.STEEL;
    if (r < 1.8 && y >= 0.6 && y < 5) m = M.STEEL;
    if (r < 1.92 && y >= 0.6 && y < 5 && (y - 0.6) % 1.1 < 0.2) m = M.STEEL_D;
    if (z > 0 && Math.abs(x) < 0.45 && y > 1.4 && y < 4.3 && r > 1.45 && r < 1.8) m = M.LAMP;
    if (r < 1.35 && y >= 5 && y < 5.55) m = M.STEEL_D;
    if (r < 0.6 && y >= 5.55 && y < 6) m = M.BRASS;
    for (const s of [-1, 1]) {
      if (Math.hypot(x - s * 1.95, z + 1.95) < 0.24 && y >= 0.6 && y < 4.6) m = M.PIPE;
      if (Math.hypot(y - 4.4, z + 1.95) < 0.2 && s * x > 1 && s * x < 2) m = M.PIPE;
    }
    return m;
  },
  pump(x, y, z, [w]) {
    let m = 0;
    if (Math.abs(x) < w / 2 - 0.05 && Math.abs(z) < 0.85 && y < 0.2) m = M.STEEL_D;
    const ry = Math.hypot(y - 0.78, z);
    if (x > -1.3 && x < 0.2 && ry < 0.55) m = M.PIPE;
    if (x > -1.3 && x < 0.2 && ry < 0.64 && (x + 1.3) % 0.27 < 0.09) m = M.STEEL_D;
    if (x >= 0.2 && x < 0.95 && Math.hypot(y - 0.85, z) < 0.75) m = M.STEEL;
    if (x >= 0.45 && x < 0.7 && Math.hypot(y - 0.85, z) < 0.8) m = M.STEEL_D;
    if (Math.hypot(x - 0.6, z) < 0.22 && y >= 0.85 && y < 1.8) m = M.PIPE;
    if (Math.hypot(x - 0.6, z) < 0.32 && y >= 1.55 && y < 1.68) m = M.BRASS;
    if (Math.hypot(x - 0.6, y - 0.6) < 0.2 && z >= 0 && z < 1) m = M.PIPE;
    if (Math.hypot(x + 1.4, y - 0.78) < 0.3 && Math.abs(z) < 0.3) m = M.STEEL_D;
    return m;
  },
  breaker(x, y, z, [w, h]) {
    let m = 0;
    if (Math.abs(x) < w / 2 && y < h && z < 0.25) m = M.STEEL;
    if (Math.abs(x) < w / 2 - 0.15 && y > 0.3 && y < h - 0.2 && z >= 0.2 && z < 0.3) m = M.PANEL;
    if (y > h - 0.2 && Math.abs(x) < w / 2) m = M.STEEL_D;
    for (const row of [0.75, 1.25, 1.75, 2.15]) {
      const col = Math.round((x + 0.9) / 0.36);
      if (col >= 0 && col <= 5 && Math.abs(x + 0.9 - col * 0.36) < 0.09 && Math.abs(y - row) < 0.12 && z >= 0.2)
        m = hash(col, row * 10) < 0.25 ? M.SCREEN : M.CAUTION;
    }
    if (Math.abs(x) < 0.15 && y > 0.3 && y < 0.5 && z >= 0.2) m = M.LAMP;
    return m;
  },
  throttle(x, y, z, [w, , d]) {
    let m = 0;
    const top = 0.85 + (d / 2 - z) * 0.3;
    if (Math.abs(x) < w / 2 && Math.abs(z) < d / 2 && y < top) m = y > top - 0.12 ? M.PANEL : M.STEEL;
    if (Math.abs(x) < w / 2 && Math.abs(z) < d / 2 && y < 0.18) m = M.STEEL_D;
    for (const [lx, tall] of [
      [0.25, 1.35],
      [0.6, 1.15],
    ]) {
      if (Math.abs(x - lx) < 0.07 && Math.abs(z) < 0.07 && y < tall) m = M.STEEL_D;
      if (Math.abs(x - lx) < 0.12 && Math.abs(z) < 0.12 && y >= tall - 0.12 && y < tall + 0.05) m = M.BRASS;
    }
    if (x < -0.3 && x > -1.05 && z < -0.3 && z > -0.55 && y < 1.4) m = y > 1.0 && y < 1.32 ? M.SCREEN : M.STEEL_D;
    if (x < -0.45 && x > -0.9 && z <= -0.45 && z > -0.55 && Math.abs(y - 1.16) < 0.05) m = M.LAMP;
    return m;
  },
  fabricator(x, y, z, [w, h, d]) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z);
    if (ax > w / 2 - 0.25 && az > d / 2 - 0.25) m = M.STEEL_D;
    if (y > h - 0.45 && ax < w / 2 && az < d / 2) m = M.STEEL;
    if (y > h - 0.45 && y < h - 0.3 && ax < w / 2 && az < d / 2 && z > d / 2 - 0.2) m = M.CAUTION;
    if (z < -d / 2 + 0.3 && ax < w / 2) m = M.PANEL;
    if (y < 0.5 && ax < w / 2 - 0.1 && az < d / 2 - 0.1)
      m = z > d / 2 - 0.3 ? (stripe(x, y) ? M.CAUTION : M.STEEL_D) : M.STEEL_D;
    if (Math.abs(z) < 0.15 && y > h - 0.75 && y <= h - 0.45 && ax < w / 2) m = M.BRASS;
    if (Math.abs(x - 0.4) < 0.3 && az < 0.3 && y > h - 1.35 && y <= h - 0.75) m = M.STEEL;
    if (Math.abs(x - 0.4) < 0.1 && az < 0.1 && y > h - 1.5 && y <= h - 1.35) m = M.LAMP;
    if (Math.abs(x - 0.3) < 0.55 && Math.abs(z + 0.1) < 0.45 && y >= 0.5 && y < 0.5 + 0.18 + (x > 0.3 ? 0.18 : 0))
      m = M.PANEL;
    return m;
  },
  charger(x, y, z) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z);
    if (ax < 0.68 && az < 0.68 && y < 0.25) m = M.STEEL_D;
    if (ax < 0.45 && az < 0.45 && y < 2) m = M.STEEL;
    if (z > 0.3 && ax < 0.12 && y > 0.45 && y < 1.8) m = M.LAMP;
    if (ax < 0.55 && az < 0.55 && y >= 2) m = M.STEEL_D;
    if (Math.abs(x - 0.3) < 0.09 && Math.abs(y - 1.25) < 0.09 && z > 0.4) m = M.PIPE;
    if (Math.abs(x - 0.3) < 0.14 && Math.abs(y - 1.25) < 0.14 && z > 0.58) m = M.BRASS;
    return m;
  },
  station(x, y, z, [w, , d]) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z);
    if (ax < w / 2 && az < d / 2 && y > 0.72 && y < 0.88) m = M.STEEL;
    if (ax > w / 2 - 0.2 && az > d / 2 - 0.2 && y <= 0.72) m = M.STEEL_D;
    if (ax < w / 2 - 0.2 && z < -d / 2 + 0.2 && y <= 0.72 && y > 0.2) m = M.PANEL;
    if (ax < 0.85 && z > -0.45 && z < -0.25 && y >= 0.88 && y < 1.2) m = M.SCREEN;
    if (
      ax < 0.7 &&
      z >= -0.25 &&
      z < -0.15 &&
      y >= 0.88 &&
      y < 1.2 &&
      (Math.abs(y - 1.0) < 0.04 || Math.abs(y - 1.1) < 0.04)
    )
      m = M.LAMP;
    if (ax < 0.6 && z > 0.05 && z < 0.4 && y >= 0.88 && y < 0.95) m = M.PANEL;
    return m;
  },
  gravity(x, y, z, [w, h]) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z),
      cy = h - 2.05,
      r = Math.hypot(x, y - cy);
    if (ax < w / 2 - 0.3 && az < 0.75 && y < 0.45)
      m = ax > w / 2 - 0.55 ? (stripe(x, z) ? M.CAUTION : M.STEEL_D) : M.STEEL_D;
    if (ax > 1.3 && ax < 1.75 && az < 0.5 && y < cy - 1.2) m = M.STEEL;
    if (r > 1.55 && r < 1.98 && az < 0.34) m = Math.floor(Math.atan2(y - cy, x) / 0.35) % 2 ? M.BRASS : M.PIPE;
    if (az < 0.12 && r < 1.6 && (Math.abs(y - cy) < 0.08 || ax < 0.08)) m = M.STEEL_D;
    if (Math.hypot(x, y - cy, z) < 0.55) m = M.STEEL_D;
    if (Math.hypot(x, y - cy) < 0.26 && z > 0.3 && z < 0.6) m = M.LAMP;
    return m;
  },
  scrap(x, y, z, [w, h, d]) {
    const bx = Math.floor(x / 0.36),
      bz = Math.floor(z / 0.36),
      e = (x / (w / 2)) ** 2 + (z / (d / 2)) ** 2;
    if (e >= 1) return 0;
    const top = h * (1 - e) ** 0.7 * (0.55 + 0.45 * hash(bx, bz));
    if (y > top) return 0;
    const by = Math.floor(y / 0.36),
      k = hash(bx, by, bz);
    return [M.RUST, M.RUST_D, M.GRIME, M.STEEL_D, M.PANEL, M.RUST][Math.floor(k * 6)];
  },
  valve(x, y, z, [w]) {
    let m = 0;
    const pz = -0.2;
    if (Math.hypot(y - 0.7, z - pz) < 0.28 && Math.abs(x) < w / 2) m = M.PIPE;
    if (Math.hypot(y - 0.7, z - pz) < 0.38 && Math.abs(Math.abs(x) - 0.95) < 0.08) m = M.STEEL_D;
    if (Math.abs(x) < 0.4 && y > 0.3 && y < 1.1 && z > -0.58 && z < 0.18) m = M.STEEL;
    if (Math.abs(x) < 0.06 && Math.abs(z - pz) < 0.06 && y >= 1.1 && y < 1.55) m = M.STEEL_D;
    const rw = Math.hypot(x, z - pz);
    if (
      y >= 1.5 &&
      y < 1.64 &&
      ((rw > 0.38 && rw < 0.5) || (rw <= 0.38 && (Math.abs(x) < 0.05 || Math.abs(z - pz) < 0.05)))
    )
      m = M.CAUTION;
    if (Math.abs(x) < 1.1 && Math.abs(z - pz) < 0.35 && y < 0.15) m = M.STEEL_D;
    return m;
  },
  // a shield emitter: a squat base, a column wound with brass coils, a lit cap that throws the field
  shield(x, y, z, [w, h]) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z),
      r = Math.hypot(x, z);
    if (ax < w / 2 - 0.05 && az < w / 2 - 0.05 && y < 0.3)
      m = stripe(x, z) && (ax > w / 2 - 0.25 || az > w / 2 - 0.25) ? M.CAUTION : M.STEEL_D;
    if (r < 0.32 && y >= 0.3 && y < h - 0.5) m = M.STEEL;
    if (r < 0.44 && y >= 0.5 && y < h - 0.6 && (y - 0.5) % 0.36 < 0.18) m = M.BRASS;
    if (r < 0.52 && y >= h - 0.5 && y < h - 0.32) m = M.STEEL_D;
    if (r < 0.34 && y >= h - 0.32) m = M.LAMP;
    return m;
  },
  // a door lock: a box on the wall by the door, a screen, and the heavy bolt it throws through the frame
  lock(x, y, z, [w, h, d]) {
    let m = 0;
    const ax = Math.abs(x);
    if (ax < w / 2 && y > 0.3 && y < h && z < d / 2 - 0.2) m = M.PANEL;
    if (ax < w / 2 && y > 0.3 && y < h && z < d / 2 - 0.2 && (y < 0.45 || y > h - 0.15)) m = M.STEEL_D;
    if (ax < w / 2 - 0.15 && y > h - 0.65 && y < h - 0.3 && z >= d / 2 - 0.2) m = M.SCREEN;
    if (ax < w / 2 - 0.1 && y > 0.55 && y < 0.8 && z >= d / 2 - 0.2) m = stripe(x, y) ? M.CAUTION : M.STEEL_D;
    if (Math.hypot(x, y - 1.0) < 0.12 && z >= d / 2 - 0.2) m = M.LAMP;
    if (y <= 0.3 && ax < w / 2 - 0.1 && Math.abs(z) < d / 2 - 0.3) m = M.PIPE;
    return m;
  },
};

// props: plain clutter, not machines
Object.assign(SHAPES, {
  // a stack of crates: a grid of boxes, some missing on the upper layers, each with a dark rim
  crates(x, y, z, [w, h, d]) {
    const s = 0.8,
      bx = Math.floor((x + w / 2) / s),
      by = Math.floor(y / s),
      bz = Math.floor((z + d / 2) / s),
      lx = (x + w / 2) % s,
      ly = y % s,
      lz = (z + d / 2) % s;
    if (by > 0 && hash(bx, by, bz) < 0.25 + by * 0.18) return 0;
    if (by > 0 && hash(bx, by - 1, bz) < 0.25 + (by - 1) * 0.18 && by > 1) return 0;
    const rim = lx < 0.1 || lx > s - 0.1 || ly > s - 0.1 || ly < 0.06 || lz < 0.1 || lz > s - 0.1,
      tone = hash(bx, by, bz + 7);
    return rim ? M.GRIME : tone < 0.4 ? M.RUST_D : tone < 0.75 ? M.PANEL : M.WIRE;
  },
  // spare parts on a rack: shelves with boxes and a cable drum
  spares(x, y, z, [w, h, d]) {
    let m = 0;
    const ax = Math.abs(x),
      az = Math.abs(z);
    if (ax > w / 2 - 0.12 && az > d / 2 - 0.12) m = M.STEEL_D;
    for (const sy of [0.1, 0.65, 1.2]) if (y > sy && y < sy + 0.08 && ax < w / 2 && az < d / 2) m = M.STEEL;
    if (y > 0.18 && y < 0.55 && ax < w / 2 - 0.15 && Math.hypot(z, y - 0.37) < 0.3)
      m = Math.floor(x / 0.2) % 2 ? M.PIPE : M.GRIME;
    if (y > 0.73 && y < 1.0 && ax < w / 2 - 0.2 && az < d / 2 - 0.25)
      m = hash(Math.floor(x / 0.3), 3, Math.floor(z / 0.3)) < 0.5 ? M.CAUTION : M.PANEL;
    return m;
  },
});

// The cube shape of one machine: kind and size [width, height, depth] in metres, as in data/rooms.json.
export function machineGrid(kind, size) {
  const shape = SHAPES[kind] || SHAPES.station,
    [w, h, d] = size,
    nx = Math.max(1, Math.round(w / CUBE)),
    ny = Math.max(1, Math.round(h / CUBE)),
    nz = Math.max(1, Math.round(d / CUBE)),
    g = new Grid(nx, ny, nz, nx / 2, 0, nz / 2);
  for (let k = 0; k < nz; k++)
    for (let j = 0; j < ny; j++)
      for (let i = 0; i < nx; i++) {
        const m = shape((i + 0.5 - nx / 2) * CUBE, (j + 0.5) * CUBE, (k + 0.5 - nz / 2) * CUBE, size);
        if (m) g.set(i, j, k, m);
      }
  return g;
}
