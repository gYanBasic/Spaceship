// The mature look for the small robots and the giant (key L): drawing only. The simulation never sees these cubes.
// Each drawn body is tied cube by cube to the simulation's own cubes. A drawn cube shows only while the cube it stands on
// (its parent) is there and not pushed aside, and it glows when that cube was cut. So every cut, melt, hole and broken-off
// piece shows on the drawn body too, and pieces keep their look wherever they fly (a grid's `skin` tag goes with its cubes).
import { Grid, MAT, V, matureGrids, robotFrame, monsterGrids } from './voxels.js';

const M = MAT;

// A fixed scatter: the same cube always gets the same number. Never Math.random: the page's dice belong to the fight.
function hash(x, y, z, k = 0) {
  let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1274126177) + Math.imul(k, 1103515245)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// How deep each cube sits: 0 on the surface, 1 just under it, 2 further in (capped).
function depths(g) {
  const d = new Uint8Array(g.mat.length).fill(255);
  let edge = [];
  g.each((x, y, z, m, i) => {
    if (
      !g.get(x - 1, y, z) ||
      !g.get(x + 1, y, z) ||
      !g.get(x, y - 1, z) ||
      !g.get(x, y + 1, z) ||
      !g.get(x, y, z - 1) ||
      !g.get(x, y, z + 1)
    ) {
      d[i] = 0;
      edge.push([x, y, z]);
    }
  });
  for (let k = 1; k <= 2; k++) {
    const next = [];
    for (const [x, y, z] of edge)
      for (const [a, b, c] of [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
      ])
        if (g.get(x + a, y + b, z + c) && d[g.i(x + a, y + b, z + c)] === 255) {
          d[g.i(x + a, y + b, z + c)] = k;
          next.push([x + a, y + b, z + c]);
        }
    edge = next;
  }
  for (let i = 0; i < d.length; i++) if (d[i] === 255) d[i] = 2;
  return d;
}

// Ties a drawn body to the simulation's grid it is drawn over: each drawn cube to the cube it lies in, or the nearest one.
// paint(x, y, z, m, depth, px, py, pz) gives each drawn cube its material (0 leaves it out); p is its middle in metres in the
// part's frame, which both grids share.
function tie(look, sim, paint) {
  const s = look.s || V,
    dep = depths(look),
    simCubes = [];
  sim.each((x, y, z) => simCubes.push([x, y, z, sim.lx(x), sim.ly(y), sim.lz(z)]));
  const di = [],
    dm = [],
    dd = [],
    pp = [];
  look.each((x, y, z, m, i) => {
    const px = (x + 0.5 - look.ox) * s,
      py = (y + 0.5 - look.oy) * s,
      pz = (z + 0.5 - look.oz) * s;
    let sx = Math.floor(px / V + sim.ox),
      sy = Math.floor(py / V + sim.oy),
      sz = Math.floor(pz / V + sim.oz);
    if (!sim.get(sx, sy, sz)) {
      let bd = 1e9;
      for (const [cx, cy, cz, lx, ly, lz] of simCubes) {
        const d = (lx - px) ** 2 + (ly - py) ** 2 + (lz - pz) ** 2;
        if (d < bd) {
          bd = d;
          sx = cx;
          sy = cy;
          sz = cz;
        }
      }
    }
    const out = paint(x, y, z, m, dep[i], px, py, pz);
    if (!out) return;
    di.push(i);
    dm.push(out);
    dd.push(dep[i]);
    pp.push(sx, sy, sz);
  });
  return {
    nx: look.nx,
    ny: look.ny,
    nz: look.nz,
    ox: look.ox,
    oy: look.oy,
    oz: look.oz,
    s,
    o: [sim.ox, sim.oy, sim.oz],
    di: Int32Array.from(di),
    dm: Uint8Array.from(dm),
    dd: Uint8Array.from(dd),
    pp: Int16Array.from(pp),
  };
}

// The drawn body over a grid as it is now: only what still stands on a cube that is there.
export function dress(g, d) {
  const out = new Grid(d.nx, d.ny, d.nz, d.ox, d.oy, d.oz),
    dx = Math.round(g.ox - d.o[0]),
    dy = Math.round(g.oy - d.o[1]),
    dz = Math.round(g.oz - d.o[2]),
    { nx, ny, nz } = g;
  out.s = d.s;
  for (let k = 0; k < d.di.length; k++) {
    const x = d.pp[k * 3] + dx,
      y = d.pp[k * 3 + 1] + dy,
      z = d.pp[k * 3 + 2] + dz;
    if (x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz) continue;
    const j = x + nx * (y + ny * z),
      m = g.mat[j];
    if (!m || g.parted[j]) continue;
    let dm = d.dm[k];
    if (d.wire && m === M.WIRE) {
      // the simulation's rot: where its cube shows wiring, the drawn plate is gone and the wiring shows through
      if (d.dd[k] === 0) continue;
      if (d.dd[k] === 1) dm = (d.di[k] * 7) % 5 < 2 ? M.WIRE : M.GRIME;
    }
    out.mat[d.di[k]] = dm;
    out.heat[d.di[k]] = g.heat[j];
    out.count++;
  }
  return out;
}

// ---------------------------------------------------------------- the small robots: the fighter's mature frame, left to rot
// Same shapes as the fighter's mature body. Plates rusted (rust and grime stay theirs), some missing over the bare frame,
// seams dead or failing, the visor cracked and broken at one corner. Each robot's own rot (the simulation's missing cubes and
// wiring) shows through on top of this, so no two look alike.
const ROLE_K = {
  pelvis: 1,
  torso: 2,
  head: 3,
  uarmL: 4,
  uarmR: 4,
  farmL: 5,
  farmR: 5,
  thighL: 6,
  thighR: 6,
  shinL: 7,
  shinR: 7,
  footL: 8,
  footR: 8,
};
function robotLook(role, look, sim) {
  const k = ROLE_K[role],
    s = look.s;
  return tie(look, sim, (x, y, z, m, dep, px, py, pz) => {
    // inside: a dark corroded frame, a few wires
    if (dep > 0) return hash(x, y, z, k) < 0.08 ? M.WIRE : dep > 1 ? M.GRIME : M.R_FRAME;
    const cell = n => hash(Math.floor(x / n), Math.floor(y / n), Math.floor(z / n), k * 7 + n),
      low = role.startsWith('foot') || (role.startsWith('shin') && py < -0.3);
    if (role === 'head') {
      // the visor: dark, a crack across it, and a corner broken out
      if (m === M.FRAME && pz > 0.02 && py > 0.1) {
        const crack = Math.abs(py - 0.19 - (px + 0.03) * 0.9) < s * 0.6 && pz > 0.08;
        if (px < -0.035 && py < 0.16 && pz > 0.07) return 0; // the broken corner
        return crack ? M.R_CRACK : M.R_VISOR;
      }
    }
    if (m === M.SEAM) {
      // dead strips; on the chest and the right forearm a stretch still flickers
      if (role === 'torso' && py > 0.44) return M.R_LIGHT;
      if (role === 'farmR' && py > -0.3) return M.R_LIGHT;
      return M.R_SEAM;
    }
    if (m === M.FRAME) return M.GRIME;
    if (m === M.FRAME_L) return M.R_FRAME;
    // plates: a few are gone, showing the frame under them; the rest rusted through, a little old paint left, grime low down
    if (cell(4) < 0.1 && role !== 'head') return 0;
    if (low && cell(3) < 0.4) return M.GRIME;
    if (m === M.SHELL_D) return cell(3) < 0.25 ? M.GRIME : M.RUST_D;
    const c = cell(5);
    return c < 0.16 ? M.R_PAINT : c < 0.3 ? M.RUST_D : M.RUST;
  });
}

// ---------------------------------------------------------------- the giant: a heavy war machine on the same skeleton
// Dark armour plates over a darker chassis, steel rams down the backs of the limbs, steel fingers for claws, louvred vanes for
// wings, an armoured boom for a tail. Violet is still the giant's: its optics, the vents along its back and a few markings.
// The cubes are the simulation's own (same frame and size), so only the paint and a few small cuts in the shape differ.
function giantLook(role, sim) {
  const look = new Grid(sim.nx, sim.ny, sim.nz, sim.ox, sim.oy, sim.oz);
  sim.each((x, y, z, m) => look.set(x, y, z, m));
  look.s = V;
  const kind = role.replace(/[LR]?\d*$/, ''),
    seg = +(role.match(/\d+$/) || [0])[0],
    right = /R\d*$/.test(role);
  return tie(look, sim, (x, y, z, m, dep, px, py, pz) => {
    if (m === M.GUTS || m === M.GUTS_L) return dep < 2 && hash(x, y, z, 9) < 0.18 ? M.G_FRAME : m;
    const ax = Math.abs(px);
    if (kind === 'body') {
      if (m === M.SPINE) {
        // the blades down the back: heat-sink fins, glowing violet where they leave the hull
        const root = [1, 2, 3].some(k => {
          const q = look.get(x, y, z + k);
          return q && q !== M.SPINE;
        });
        return root && dep === 0 ? M.G_GLOW : y % 4 === 0 ? M.G_FRAME : M.G_STEEL_D;
      }
      if (dep > 0) return M.G_FRAME;
      const band = y % 6 === 0;
      if (m === M.PLATE) {
        // the banded front: armour plates, a narrow violet slit at the middle of the chest
        if (ax < 0.1 && py > 1.25 && py < 1.75) return M.G_GLOW;
        if (py > 1.5 && ax > 0.55) return z % 6 === 0 ? M.G_FRAME : M.G_VIOLET; // shoulder markings
        return band ? M.G_FRAME : M.G_ARMOR_L;
      }
      if (ax < 0.05 && pz > 0.1) return M.G_FRAME; // the centre seam down the front
      return band || x % 10 === 0 ? M.G_FRAME : M.G_ARMOR;
    }
    if (kind === 'head') {
      if (m === M.EYE_M) return M.G_GLOW;
      if (m === M.CLAW) return M.G_STEEL_D; // the old teeth: a grille
      if (m === M.SPINE) return pz < -0.05 && dep === 0 && y % 3 === 0 ? M.G_GLOW : M.G_STEEL_D; // the crest: an antenna fin
      if (dep > 0) return M.G_FRAME;
      // a visor slit along each side of the head at the height of the optics, framed in black
      const side = !look.get(x - 1, y, z) || !look.get(x + 1, y, z) || !look.get(x, y, z + 1),
        under = look.get(x, y + 1, z);
      if (side && under && y >= 18 && y <= 19 && pz > 0.55) return M.G_GLOW;
      if (side && under && y >= 17 && y <= 20 && pz > 0.5) return M.G_FRAME;
      if (y < 14) return y % 3 === 0 ? M.G_FRAME : M.G_ARMOR; // the jaw
      return m === M.PLATE ? (z % 7 === 0 ? M.G_FRAME : M.G_ARMOR_L) : M.G_ARMOR;
    }
    if (kind === 'leg' || kind === 'arm') {
      if (m === M.JOINT) return dep === 0 && hash(x, y, z, 3) < 0.5 ? M.G_STEEL_D : M.G_JOINT;
      if (m === M.CLAW) return z % 3 === 0 ? M.G_STEEL_D : M.G_STEEL; // fingers and toe clamps
      if (dep > 0) return M.G_FRAME;
      // a ram down the back (low y) of each long segment, and plates over the front
      const back = py < -0.12 && ax < 0.14 && seg < 2;
      if (back) return z % 5 === 0 ? M.G_FRAME : M.G_STEEL;
      if (z % 7 === 0) return M.G_FRAME;
      if (kind === 'arm' && seg === 1 && py > 0.15 && pz > 0.55 && pz < 0.75) return M.G_VIOLET; // a band on the forearm
      if (kind === 'leg' && seg === 0 && py > 0.2 && pz > 0.3 && pz < 0.45) return M.G_VIOLET; // and on the thigh
      return m === M.PLATE ? M.G_ARMOR_L : M.G_ARMOR;
    }
    if (kind === 'wing') {
      if (m === M.JOINT) return M.G_JOINT;
      if (m === M.CLAW) return M.G_STEEL;
      const out = right ? -1 : 1,
        edge = px * out < 0.135; // the leading spar
      if (m === M.SKIN) return edge ? (py > 0 ? M.G_ARMOR_L : M.G_STEEL_D) : M.G_STEEL_D; // the spar, and the struts
      // the membrane: louvred vanes with gaps between, the trailing edge painted violet
      if (z % 3 === 2) return 0;
      if (!look.get(x + out, y, z)) return M.G_VIOLET;
      return z % 3 === 0 ? M.G_ARMOR : M.G_FRAME;
    }
    if (kind === 'tail') {
      if (m === M.JOINT) return M.G_JOINT;
      if (dep > 0) return M.G_FRAME;
      if (m === M.SPINE) return seg === 7 ? M.G_STEEL : y % 2 ? M.G_STEEL_D : M.G_FRAME; // a cable run, the tip a ram's edge
      if (seg < 7 && z >= 10) return M.G_ARMOR_L; // a collar at the end of each section
      if (seg < 7 && z <= 2) return M.G_FRAME;
      return M.G_ARMOR;
    }
    return m;
  });
}

// ---------------------------------------------------------------- which body goes over which grid
const looks = new Map();
let fine = null,
  frame = null,
  giant = null;
function design(kind, role) {
  const key = kind + ':' + role;
  if (!looks.has(key)) {
    let d = null;
    if (kind === 'robot') {
      fine ||= matureGrids();
      frame ||= robotFrame();
      if (fine[role] && frame[role]) d = robotLook(role, fine[role], frame[role]);
    } else if (kind === 'giant') {
      if (!giant) {
        giant = {};
        const g = monsterGrids();
        for (const k in g) for (const x of Array.isArray(g[k]) ? g[k] : [g[k]]) giant[x.skin.role] = x;
      }
      if (giant[role]) d = giantLook(role, giant[role]);
    }
    if (d) d.wire = kind === 'robot';
    looks.set(key, d);
  }
  return looks.get(key);
}

// A shared game's page gets grids without their tag: know them by their frame (left and right share one; the part's name
// decides, else left), and a robot's from the giant's by their rust.
const RUSTY = new Set([M.RUST, M.RUST_D, M.GRIME, M.WIRE]);
let frames = null;
const frameKey = g => [g.nx, g.ny, g.nz, g.ox, g.oy, g.oz].join();
function guess(g, p) {
  if (p.owner === 'F') return null;
  if (!frames) {
    frames = { robot: new Map(), giant: new Map() };
    design('giant', 'body');
    frame ||= robotFrame();
    for (const r in giant) if (!frames.giant.has(frameKey(giant[r]))) frames.giant.set(frameKey(giant[r]), r);
    for (const r in frame) if (!frames.robot.has(frameKey(frame[r]))) frames.robot.set(frameKey(frame[r]), r);
  }
  let rusty = false;
  for (let i = 0; i < g.mat.length && !rusty; i++) rusty = RUSTY.has(g.mat[i]);
  const kind = rusty ? 'robot' : 'giant';
  let role = frames[kind].get(frameKey(g));
  if (!role) return null;
  if (kind === 'robot' && /R$/.test(p.role || '')) role = role.replace(/L$/, 'R');
  return { kind, role };
}
const guessed = new WeakMap();
// The drawn body for a part's grid, or null to draw its own cubes.
export function skinOf(p) {
  const g = p.grid;
  let t = g.skin;
  if (!t) {
    if (!guessed.has(g)) guessed.set(g, guess(g, p));
    t = guessed.get(g);
  }
  return t ? design(t.kind, t.role) : null;
}
