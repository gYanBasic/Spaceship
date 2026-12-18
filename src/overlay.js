// The ship's systems drawn over the rooms, for the page only (the simulation never sees this file).
//   Flow overlay (on when asked): every link of the systems graph as a conduit along the floors, through the doors, with pulses
//   that move in the flow's direction. More flow: more and faster pulses. A dead link is a dim dashed track.
//   Machine markers (always): a health bar over any machine in trouble (over every machine while the overlay is on),
//   sparks from broken ones and from hits, a striped clamp on a patched one, a lock over the sealed reactor, and a
//   hex lattice around every machine a shield covers, as strong as the shield's charge, flickering when hit.
// Colour AND pattern tell the flows apart, so it reads without colour too. Colours keep clear of the game's owned ones:
// red with white is heat, cyan the player's shield, violet the giant, rust the robots.
// Reads sim.systems (nodes, links, data), sim.machines (or sim.map.machines) and sim.map (doors, rooms, grid). Draws nothing
// without all of them (the arena).
import * as THREE from 'three';

// One look per kind of flow. pattern: the pulse shape in the shader. gap: metres between pulses. speed: metres a second at full.
export const FLOWS = {
  power: {
    name: 'Power',
    color: '#f2c12e',
    pattern: 0,
    width: 0.4,
    gap: 1.3,
    speed: 3.2,
    look: 'arrows on a thin line',
  },
  coolant: {
    name: 'Coolant',
    color: '#3f6fd8',
    pattern: 1,
    width: 0.38,
    gap: 0.9,
    speed: 1.6,
    look: 'round beads with a trail',
  },
  matter: { name: 'Scrap', color: '#8ea83c', pattern: 2, width: 0.38, gap: 1.3, speed: 1.0, look: 'square chunks' },
  gravity: { name: 'Gravity', color: '#aeb9c6', pattern: 3, width: 0.38, gap: 0.6, speed: 1.2, look: 'chevrons' },
  shield: {
    name: 'Shield',
    color: '#f1d9a4',
    pattern: 4,
    width: 0.26,
    gap: 0.6,
    speed: 0.5,
    look: 'double rail, diamonds',
  },
  hold: { name: 'Lock hold', color: '#d9d6cc', pattern: 5, width: 0.16, gap: 0.5, speed: 0, look: 'thin dotted line' },
};
export const SHIELD_COLOR = '#f1d9a4'; // a machine's shield: pale amber, never the player's cyan
const IVORY = '#ece4cc',
  SPARK = [new THREE.Color('#f4ecd2'), new THREE.Color('#f2d36a'), new THREE.Color('#e9dcae')],
  SHIELD_SPARK = new THREE.Color(SHIELD_COLOR),
  STRIPE = [0xd9b13b, 0x2b2e2d],
  LIFT = 0.06, // conduits sit this far above the floor
  OUT = 0, // cell kinds of the map's grid (src/map.js)
  WALL = 3,
  MACHINE = 4;

const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v)),
  toward = (v, to, step) => (v < to ? Math.min(to, v + step) : Math.max(to, v - step));

// ================================================================ finding the conduits' way
// Every link becomes a path of straight runs along the floor grid: around machines, through doors, keeping close to walls,
// with few bends, beside the conduits already laid rather than on top of them. Walls can be crossed, but dearly
// (the glass reactor core has no door). Endpoints are machine boxes or doorways.
export function layPaths(map, spots, links) {
  const { nx, nz, gx, gz, cell: g, kind } = map,
    N = nx * nz,
    block = new Uint8Array(N),
    wd = new Uint8Array(N).fill(255), // cells to the nearest wall
    used = new Uint8Array(N),
    queue = [];
  for (let k = 0; k < N; k++) {
    block[k] = kind[k] === OUT || kind[k] === MACHINE ? 1 : 0;
    if (kind[k] === WALL || kind[k] === OUT) {
      wd[k] = 0;
      queue.push(k);
    }
  }
  for (let q = 0; q < queue.length; q++) {
    const k = queue[q],
      i = k % nx,
      j = (k / nx) | 0;
    for (const [a, b] of [
      [1, 0],
      [-1, 0],
      [0, 1],
      [0, -1],
    ]) {
      const u = i + a,
        w = j + b;
      if (u < 0 || w < 0 || u >= nx || w >= nz) continue;
      const n = u + w * nx;
      if (wd[n] > wd[k] + 1) {
        wd[n] = wd[k] + 1;
        queue.push(n);
      }
    }
  }
  const HUG = [0, 0.4, 0, 0.3, 1.1],
    centre = k => ({ x: gx + ((k % nx) + 0.5) * g, z: gz + (((k / nx) | 0) + 0.5) * g }),
    // free cells right beside a box (not at its corners), within reach of it
    beside = b => {
      const out = [];
      for (let k = 0; k < N; k++) {
        if (block[k] || kind[k] === WALL) continue;
        const c = centre(k),
          inX = c.x > b.x0 && c.x < b.x1,
          inZ = c.z > b.z0 && c.z < b.z1,
          dx = Math.max(b.x0 - c.x, c.x - b.x1),
          dz = Math.max(b.z0 - c.z, c.z - b.z1);
        if ((inX && dz > 0 && dz < 0.8) || (inZ && dx > 0 && dx < 0.8)) out.push(k);
      }
      return out;
    },
    DX = [1, -1, 0, 0],
    DZ = [0, 0, 1, -1],
    BACK = [1, 0, 3, 2];
  const one = (A, B) => {
    const starts = beside(A.box),
      goal = new Set(beside(B.box));
    if (!starts.length || !goal.size) return null;
    const S = N * 5,
      cost = new Float64Array(S).fill(Infinity),
      prev = new Int32Array(S).fill(-1),
      heap = [],
      b = B.box,
      h = k => {
        const c = centre(k);
        return Math.max(0, (Math.max(0, b.x0 - c.x, c.x - b.x1) + Math.max(0, b.z0 - c.z, c.z - b.z1)) / g - 1.6);
      },
      push = (f, s) => {
        heap.push([f, s]);
        let i = heap.length - 1;
        while (i > 0) {
          const p = (i - 1) >> 1;
          if (heap[p][0] <= heap[i][0]) break;
          [heap[p], heap[i]] = [heap[i], heap[p]];
          i = p;
        }
      },
      pop = () => {
        const top = heap[0],
          last = heap.pop();
        if (heap.length) {
          heap[0] = last;
          let i = 0;
          for (;;) {
            const l = i * 2 + 1,
              r = l + 1;
            let m = i;
            if (l < heap.length && heap[l][0] < heap[m][0]) m = l;
            if (r < heap.length && heap[r][0] < heap[m][0]) m = r;
            if (m === i) break;
            [heap[m], heap[i]] = [heap[i], heap[m]];
            i = m;
          }
        }
        return top;
      };
    for (const k of starts) {
      cost[k * 5 + 4] = 0;
      push(h(k), k * 5 + 4);
    }
    let end = -1;
    while (heap.length) {
      const [f, s] = pop(),
        k = (s / 5) | 0,
        dir = s % 5,
        c = cost[s];
      if (f - h(k) > c + 1e-6) continue;
      if (goal.has(k)) {
        end = s;
        break;
      }
      const i = k % nx,
        j = (k / nx) | 0;
      for (let d = 0; d < 4; d++) {
        if (dir < 4 && d === BACK[dir]) continue;
        if (dir < 4 && d !== dir && kind[k] === WALL) continue; // straight through a wall, never along inside it
        const u = i + DX[d],
          w = j + DZ[d];
        if (u < 0 || w < 0 || u >= nx || w >= nz) continue;
        const n = u + w * nx;
        if (block[n]) continue;
        const step =
            1 + (kind[n] === WALL ? 40 : 0) + (dir < 4 && d !== dir ? 3 : 0) + HUG[Math.min(4, wd[n])] + used[n] * 3,
          t = n * 5 + d;
        if (c + step < cost[t]) {
          cost[t] = c + step;
          prev[t] = s;
          push(c + step + h(n), t);
        }
      }
    }
    if (end < 0) return null;
    const cells = [];
    for (let s = end; s >= 0; s = prev[s]) cells.unshift((s / 5) | 0);
    for (const k of cells) used[k] = Math.min(4, used[k] + 1);
    // corners only, plus a short stub into each end's box
    const pts = [],
      near = (box, p) => ({ x: clamp(p.x, box.x0, box.x1), z: clamp(p.z, box.z0, box.z1) });
    const first = centre(cells[0]),
      last = centre(cells[cells.length - 1]);
    pts.push(near(A.box, first));
    for (let q = 0; q < cells.length; q++) {
      const p = centre(cells[q]);
      if (q === 0 || q === cells.length - 1) {
        pts.push(p);
        continue;
      }
      const a = centre(cells[q - 1]),
        c = centre(cells[q + 1]);
      if ((a.x === p.x && p.x === c.x) || (a.z === p.z && p.z === c.z)) continue;
      pts.push(p);
    }
    pts.push(near(B.box, last));
    // drop points that sit on top of each other
    return pts.filter((p, q) => q === 0 || Math.hypot(p.x - pts[q - 1].x, p.z - pts[q - 1].z) > 0.01);
  };
  // power first, so the breaker's bundle is laid together; then the rest
  const order = [...links].sort((a, b) => (a.flow === 'power' ? 0 : 1) - (b.flow === 'power' ? 0 : 1));
  const out = new Map();
  for (const l of order) {
    const A = spots.get(l.from),
      B = spots.get(l.to);
    if (A && B) out.set(l.key, one(A, B));
  }
  return out;
}

// A flat strip along a path: along (metres) and across (-1 left .. 1 right) for the shader. Square joints at the bends.
function ribbon(pts, hw) {
  const pos = [],
    along = [],
    across = [],
    idx = [];
  let u = 0;
  for (let i = 0; i < pts.length; i++) {
    const p = pts[i],
      a = pts[i - 1],
      b = pts[i + 1],
      norm = (s, e) => {
        const dx = e.x - s.x,
          dz = e.z - s.z,
          L = Math.hypot(dx, dz) || 1;
        return { x: -dz / L, z: dx / L };
      },
      n0 = a ? norm(a, p) : null,
      n1 = b ? norm(p, b) : null;
    let m = n0 && n1 ? { x: n0.x + n1.x, z: n0.z + n1.z } : n0 || n1,
      k = 1;
    const ml = Math.hypot(m.x, m.z) || 1;
    m = { x: m.x / ml, z: m.z / ml };
    if (n0 && n1) k = 1 / Math.max(0.3, m.x * n0.x + m.z * n0.z);
    if (a) u += Math.hypot(p.x - a.x, p.z - a.z);
    pos.push(p.x + m.x * hw * k, LIFT, p.z + m.z * hw * k, p.x - m.x * hw * k, LIFT, p.z - m.z * hw * k);
    along.push(u, u);
    across.push(1, -1);
    if (b) {
      const v = i * 2;
      idx.push(v, v + 1, v + 2, v + 1, v + 3, v + 2);
    }
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  geo.setAttribute('along', new THREE.Float32BufferAttribute(along, 1));
  geo.setAttribute('across', new THREE.Float32BufferAttribute(across, 1));
  geo.setIndex(idx);
  return geo;
}

const LINK_VERT = `
attribute float along; attribute float across;
varying float vU; varying float vV;
void main() { vU = along; vV = across; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
// The conduit: a dark tinted floor strip with two rails, dashed when dead; pulses on top, each with its head forward.
const LINK_FRAG = `
uniform vec3 uColor; uniform float uAmt, uLive, uPhase, uGap, uHW, uSeed, uFade, uPat, uDen;
varying float vU; varying float vV;
float hash(float n) { return fract(sin(n * 12.9898 + uSeed * 78.233) * 43758.5453); }
void main() {
  float av = abs(vV), w = av * uHW;
  // the track: a thin core line with a dark edge (shield: two thin rails; lock hold: the whole strip, dotted)
  float core, edge;
  if (uPat > 4.5) { core = step(0.5, fract(vU / 0.3)); edge = 0.0; }
  else if (uPat > 3.5) { core = step(0.5, av) * (1.0 - step(0.7, av)); edge = step(0.7, av) * (1.0 - step(0.85, av)); }
  else { core = 1.0 - step(0.22, av); edge = step(0.22, av) * (1.0 - step(0.36, av)); }
  float dash = step(0.45, fract(vU / 0.5));
  vec3 c = mix(vec3(0.05), uColor * mix(0.5, 0.78, uLive), core);
  float a = core * mix(0.5 * dash, 0.8, uLive) + edge * 0.3 * mix(dash, 1.0, uLive);
  // pulses, each with its head forward
  float x = vU - uPhase, k = floor(x / uGap), s = x - k * uGap;
  float on = step(hash(k), uDen) * step(0.5, uLive);
  float P = 0.0;
  if (uPat < 0.5) {
    // an arrow: a short shaft, a wide head
    float t = s / 0.6;
    P = t < 0.5 ? step(w, uHW * 0.28) : step(w, uHW * (1.0 - t) / 0.5);
    P *= step(t, 1.0);
  } else if (uPat < 1.5) {
    // a bead with a short trail
    float r = uHW * 0.62, cx = 0.45, d = length(vec2(s - cx, w));
    P = step(d, r);
    if (s < cx && w < r * 0.35) { P = max(P, s / cx * 0.75); }
  } else if (uPat < 2.5) {
    // a square chunk
    float side = uHW * 1.3;
    P = step(s, side) * step(w, side * 0.5);
  } else if (uPat < 3.5) {
    // a chevron
    float d = 0.4 - s - w * 0.85;
    P = step(0.0, d) * step(d, 0.11) * step(w, uHW * 0.9);
  } else if (uPat < 4.5) {
    // a diamond between the rails
    float d = abs(s - 0.25) / 0.16 + w / (uHW * 0.42);
    P = step(d, 1.0);
  }
  P *= on;
  c = mix(c, uColor, step(0.01, P));
  a = max(a, P * 0.95);
  gl_FragColor = vec4(c, a * uFade);
  #include <colorspace_fragment>
}`;

// The lattice round a shielded machine: hexes on whichever plane faces out most, cells missing as the charge drops.
const DOME_VERT = `
varying vec3 vW; varying vec3 vN;
void main() {
  vec4 w = modelMatrix * vec4(position, 1.0); vW = w.xyz; vN = normalize(mat3(modelMatrix) * normal);
  gl_Position = projectionMatrix * viewMatrix * w;
}`;
const DOME_FRAG = `
uniform vec3 uColor; uniform vec3 uCentre; uniform float uCharge, uHit, uGone, uTime, uFade;
varying vec3 vW; varying vec3 vN;
float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec3 hex(vec2 p) {
  vec2 q = vec2(p.x * 1.1547005, p.y + p.x * 0.5773503);
  vec2 pi = floor(q), pf = fract(q);
  float v = mod(pi.x + pi.y, 3.0), ca = step(1.0, v), cb = step(2.0, v);
  vec2 ma = step(pf.xy, pf.yx);
  float e = dot(ma, 1.0 - pf.yx + ca * (pf.x + pf.y - 1.0) + cb * (pf.yx - 2.0 * pf.xy));
  return vec3(pi + ca - cb * ma, e);
}
void main() {
  vec3 q = (vW - uCentre) / 0.3, n = abs(vN);
  vec2 p = n.x > n.y && n.x > n.z ? q.zy + 17.0 * sign(vN.x) : n.y > n.z ? q.xz + 41.0 : q.xy + 29.0 * sign(vN.z);
  vec3 h = hex(p);
  float r = hash2(h.xy), alive = step(r, 0.2 + 0.8 * uCharge) * step(uGone, r);
  float line = 1.0 - smoothstep(0.06, 0.13, h.z);
  vec3 V = normalize(cameraPosition - vW);
  float rim = pow(1.0 - abs(dot(normalize(vN), V)), 2.0);
  float flash = uHit * step(0.55, fract(r * 7.0 + uTime * 11.0));
  float a = (line * (0.32 + 0.5 * flash) + 0.035 + rim * 0.22) * alive;
  a *= gl_FrontFacing ? 1.0 : 0.4;
  gl_FragColor = vec4(uColor * (1.0 + 0.35 * flash), a * clamp(uCharge * 3.0, 0.0, 1.0) * uFade);
  #include <colorspace_fragment>
}`;

// ================================================================ health and status sprites
// Drawn on a small canvas and redrawn only when what it shows changes.
function paint(ctx, st) {
  const W = 256,
    H = 64;
  ctx.clearRect(0, 0, W, H);
  const round = (x, y, w, h, r) => {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, r);
  };
  if (st.sealed && !st.full) {
    // only the lock, on a dark disc
    ctx.fillStyle = 'rgba(18,22,24,0.78)';
    ctx.beginPath();
    ctx.arc(128, 32, 28, 0, Math.PI * 2);
    ctx.fill();
    lock(ctx, 128, 34, 1);
    return;
  }
  round(2, 2, W - 4, H - 4, 10);
  ctx.fillStyle = 'rgba(18,22,24,0.78)';
  ctx.fill();
  // left: the lock for a sealed machine, else the power pip (lit, or hollow and struck through)
  if (st.sealed) lock(ctx, 28, 33, 0.75);
  else if (st.power !== undefined) {
    ctx.beginPath();
    ctx.arc(28, 24, 11, 0, Math.PI * 2);
    if (st.power >= 0.5) {
      ctx.fillStyle = FLOWS.power.color;
      ctx.fill();
    } else {
      ctx.strokeStyle = '#7d8584';
      ctx.lineWidth = 3;
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(20, 32);
      ctx.lineTo(36, 16);
      ctx.stroke();
    }
  }
  const x0 = 52,
    x1 = W - 12,
    gap = 5,
    n = 5,
    sw = (x1 - x0 - gap * (n - 1)) / n;
  if (st.sealed) {
    // a sealed reactor has no health to lose; its bar is its heat (real heat: red with a white core)
    round(x0, 14, x1 - x0, 20, 4);
    ctx.fillStyle = 'rgba(236,228,204,0.12)';
    ctx.fill();
    const w = (x1 - x0) * clamp(st.heat);
    if (w > 1) {
      round(x0, 14, w, 20, 4);
      ctx.fillStyle = '#ff2a1a';
      ctx.fill();
      ctx.fillStyle = '#fffaf2';
      ctx.fillRect(x0 + 2, 22, Math.max(0, w - 4), 4);
    }
  } else
    for (let i = 0; i < n; i++) {
      const x = x0 + i * (sw + gap),
        f = clamp(st.health * n - i);
      round(x, 12, sw, 22, 3);
      ctx.fillStyle = 'rgba(236,228,204,0.13)';
      ctx.fill();
      if (f > 0 && !st.broken) {
        round(x, 12, sw * f, 22, 3);
        ctx.fillStyle = IVORY;
        ctx.fill();
      }
    }
  if (st.broken) {
    // broken: an amber cross over the empty bar
    ctx.strokeStyle = '#e0a33a';
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(x0 + 60, 8);
    ctx.lineTo(x1 - 60, 38);
    ctx.moveTo(x0 + 60, 38);
    ctx.lineTo(x1 - 60, 8);
    ctx.stroke();
  }
  // second row: a patch's time left (hazard stripes), or a shield's charge
  if (st.patch > 0) {
    const w = (x1 - x0) * clamp(st.patch);
    ctx.save();
    ctx.beginPath();
    ctx.rect(x0, 42, w, 10);
    ctx.clip();
    for (let x = x0 - 12; x < x0 + w + 12; x += 12) {
      ctx.fillStyle = (x - x0) % 24 === 0 ? '#d9b13b' : '#2b2e2d';
      ctx.beginPath();
      ctx.moveTo(x, 52);
      ctx.lineTo(x + 12, 42);
      ctx.lineTo(x + 24, 42);
      ctx.lineTo(x + 12, 52);
      ctx.fill();
    }
    ctx.restore();
  } else if (st.charge !== undefined) {
    round(x0, 43, x1 - x0, 8, 3);
    ctx.fillStyle = 'rgba(241,217,164,0.15)';
    ctx.fill();
    if (st.charge > 0.01) {
      round(x0, 43, (x1 - x0) * st.charge, 8, 3);
      ctx.fillStyle = SHIELD_COLOR;
      ctx.fill();
    }
  }
}
// a padlock: ivory body and shackle
function lock(ctx, x, y, k) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(k, k);
  ctx.strokeStyle = IVORY;
  ctx.lineWidth = 5;
  ctx.beginPath();
  ctx.arc(0, -6, 9, Math.PI, 0);
  ctx.lineTo(9, 2);
  ctx.moveTo(-9, -6);
  ctx.lineTo(-9, 2);
  ctx.stroke();
  ctx.fillStyle = IVORY;
  ctx.fillRect(-14, 0, 28, 20);
  ctx.fillStyle = '#20262a';
  ctx.fillRect(-2, 6, 4, 8);
  ctx.restore();
}

// ================================================================ the overlay
export class Overlay {
  constructor(scene, cam = null) {
    this.scene = scene;
    this.cam = cam;
    this.group = new THREE.Group();
    this.flowGroup = new THREE.Group();
    this.group.add(this.flowGroup);
    scene.add(this.group);
    this.fade = 0;
    this.time = 0;
    this.paths = new Map(); // map name -> laid paths, kept across resets (the rooms never move)
    this.links = [];
    this.marks = new Map(); // node id -> its markers
    this.sparkList = [];
    const N = 256;
    this.sparks = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial(), N);
    this.sparks.frustumCulled = false;
    this.sparks.count = 0;
    for (let i = 0; i < N; i++) this.sparks.setColorAt(i, SPARK[0]);
    this.group.add(this.sparks);
    this.stripeGeo = new THREE.BoxGeometry(1, 1, 1);
    this.stripeMats = STRIPE.map(c => new THREE.MeshBasicMaterial({ color: c }));
  }

  // Everything off and forgotten, for the arena or a new map.
  clear() {
    for (const l of this.links) {
      this.flowGroup.remove(l.mesh);
      l.mesh.geometry.dispose();
      l.mesh.material.dispose();
    }
    this.links = [];
    for (const m of this.marks.values()) {
      for (const o of [m.sprite, m.dome, m.ring, m.band]) if (o) this.group.remove(o);
      if (m.tex) m.tex.dispose();
      if (m.dome) m.dome.material.dispose();
    }
    this.marks.clear();
    this.sparkList = [];
    this.sparks.count = 0;
    this.sys = null;
    this.map = null;
  }
  dispose() {
    this.clear();
    this.scene.remove(this.group);
  }

  // Where a node stands: its machine's box, or its doorway. null if it has no place in the rooms.
  spot(sim, map, id) {
    const m = (sim.machines && sim.machines.get(id)) || map.machines.get(id);
    if (m) return { id, box: m.box, h: m.size[1], x: m.p.x, z: m.p.z };
    const d = map.doors.find(d => d.id === id);
    if (d) {
      const [x0, z0, x1, z1] = d.rect;
      return { id, box: { x0, z0, x1, z1 }, h: 3.9, x: d.at.x, z: d.at.z, door: d };
    }
    return null;
  }

  build(sim, sys, map) {
    this.clear();
    this.sys = sys;
    this.map = map;
    const spots = new Map();
    for (const n of sys.nodes()) {
      const s = this.spot(sim, map, n.id);
      if (s) spots.set(n.id, s);
    }
    for (const d of map.doors) if (!spots.has(d.id)) spots.set(d.id, this.spot(sim, map, d.id));
    this.spots = spots;
    // the links, plus a thin line from each power-held lock to its door
    const list = sys.links().map((l, i) => ({ ...l, key: `${i}:${l.from}>${l.to}` }));
    for (const d of map.doors)
      if (d.lock && d.lock.node) list.push({ from: d.lock.node, to: d.id, flow: 'hold', key: `hold:${d.id}` });
    const tag = map.name + '|' + list.map(l => l.key).join(','),
      paths = this.paths.get(tag) || layPaths(map, spots, list);
    this.paths.set(tag, paths);
    list.forEach((l, i) => {
      const pts = paths.get(l.key),
        f = FLOWS[l.flow];
      if (!pts || !f || pts.length < 2) return;
      const mat = new THREE.ShaderMaterial({
        vertexShader: LINK_VERT,
        fragmentShader: LINK_FRAG,
        transparent: true,
        depthTest: false,
        depthWrite: false,
        side: THREE.DoubleSide,
        uniforms: {
          uColor: { value: new THREE.Color(f.color) },
          uAmt: { value: 0 },
          uLive: { value: 0 },
          uPhase: { value: 0 },
          uGap: { value: f.gap },
          uHW: { value: f.width / 2 },
          uSeed: { value: i * 1.37 },
          uFade: { value: 0 },
          uPat: { value: f.pattern },
          uDen: { value: 0 },
        },
      });
      const mesh = new THREE.Mesh(ribbon(pts, f.width / 2), mat);
      mesh.renderOrder = 20 + f.pattern;
      mesh.frustumCulled = false;
      this.flowGroup.add(mesh);
      this.links.push({ ...l, index: i, mesh, mat, f, shown: 0, phase: 0 });
    });
    // markers for every node that stands somewhere
    for (const n of sys.nodes()) {
      const s = spots.get(n.id);
      if (!s || n.kind === 'scrap') continue;
      const canvas = document.createElement('canvas');
      canvas.width = 256;
      canvas.height = 64;
      const tex = new THREE.CanvasTexture(canvas);
      tex.colorSpace = THREE.SRGBColorSpace;
      const sprite = new THREE.Sprite(
        new THREE.SpriteMaterial({ map: tex, depthTest: false, depthWrite: false, transparent: true }),
      );
      sprite.renderOrder = 40;
      sprite.position.set(s.x, s.h + 0.7, s.z);
      sprite.scale.set(2, 0.5, 1);
      this.group.add(sprite);
      this.marks.set(n.id, {
        id: n.id,
        s,
        sprite,
        tex,
        ctx: canvas.getContext('2d'),
        key: '',
        health: n.health,
        charge: n.shieldCharge,
        hit: 0,
        gone: 0,
        wasUp: n.shieldCharge > 0,
        next: Math.random(),
      });
    }
  }

  // Each frame. on: the flow overlay wanted. Markers are drawn either way.
  draw(sim, dt, on) {
    const sys = sim && sim.systems,
      map = sim && sim.map;
    if (!sys || !map) {
      if (this.sys) this.clear();
      return;
    }
    // a new systems or another ship: build again (paths are kept by map name); a reset's fresh map of the same ship: keep
    if (sys !== this.sys || !this.map || map.name !== this.map.name) this.build(sim, sys, map);
    this.map = map;
    this.time += dt;
    this.fade = toward(this.fade, on ? 1 : 0, dt * 5);
    this.flowGroup.visible = this.fade > 0;
    const now = sys.links(),
      byKey = new Map(now.map((l, i) => [`${i}:${l.from}>${l.to}`, l]));
    const nodes = new Map(sys.nodes().map(n => [n.id, n]));
    for (const l of this.links) {
      let amt;
      if (l.flow === 'hold') {
        const n = nodes.get(l.from),
          d = map.doors.find(d => d.id === l.to);
        amt = n && d && d.locked ? clamp(n.working) : 0;
      } else amt = byKey.get(l.key) ? byKey.get(l.key).amount : 0;
      l.shown += (amt - l.shown) * Math.min(1, dt * 4);
      const live = l.shown > 0.02 ? 1 : 0;
      l.phase += l.f.speed * (0.25 + 0.75 * l.shown) * live * dt;
      const u = l.mat.uniforms;
      u.uAmt.value = l.shown;
      u.uLive.value += (live - u.uLive.value) * Math.min(1, dt * 6);
      u.uPhase.value = l.phase % 1000;
      u.uDen.value = l.flow === 'shield' ? 1 : 0.22 + 0.78 * l.shown;
      u.uFade.value = this.fade;
    }
    for (const m of this.marks.values()) this.mark(m, nodes.get(m.id), nodes, dt, on);
    this.stepSparks(dt);
  }

  // One node's markers.
  mark(m, n, nodes, dt, on) {
    if (!n) return;
    const s = m.s;
    // hits: sparks when its health drops
    if (n.health < m.health - 1e-4) this.burst(s, 10, null);
    m.health = n.health;
    // broken: a few sparks every so often
    if (n.broken) {
      m.next -= dt;
      if (m.next <= 0) {
        m.next = 0.25 + Math.random() * 0.8;
        this.burst(s, 4 + ((Math.random() * 5) | 0), null);
      }
    }
    // the status sprite
    const patchTime = (this.sys.data && this.sys.data.patch && this.sys.data.patch.time) || 30,
      trouble = n.health < 0.999 || n.broken || n.patch > 0 || (n.power !== undefined && n.power < 0.5) || !n.on,
      st = {
        full: on,
        sealed: !!n.sealed,
        health: n.health,
        broken: n.broken,
        power: n.power,
        patch: n.patch > 0 ? n.patch / patchTime : 0,
        charge: n.kind === 'shield' ? n.charge : undefined,
        heat: n.heat,
      };
    m.sprite.visible = st.sealed || on || trouble;
    if (st.sealed && !on) m.sprite.scale.set(0.75, 0.75, 1);
    else m.sprite.scale.set(2, 0.5, 1);
    if (m.sprite.visible) {
      const key = [
        on,
        st.sealed,
        Math.round(st.health * 40),
        st.broken,
        st.power === undefined ? '-' : st.power >= 0.5,
        Math.round(st.patch * 30),
        st.charge === undefined ? '-' : Math.round(st.charge * 30),
        st.sealed && on ? Math.round(st.heat * 40) : 0,
      ].join();
      if (key !== m.key) {
        m.key = key;
        // a lone lock is drawn square
        if (st.sealed && !on) {
          m.ctx.canvas.width = 64;
          m.ctx.canvas.height = 64;
          m.ctx.clearRect(0, 0, 64, 64);
          m.ctx.save();
          m.ctx.translate(-96, 0);
          paint(m.ctx, st);
          m.ctx.restore();
        } else {
          m.ctx.canvas.width = 256;
          m.ctx.canvas.height = 64;
          paint(m.ctx, st);
        }
        m.tex.dispose();
        m.tex = new THREE.CanvasTexture(m.ctx.canvas);
        m.tex.colorSpace = THREE.SRGBColorSpace;
        m.sprite.material.map = m.tex;
        m.sprite.material.needsUpdate = true;
      }
    }
    // a patch: a striped clamp round the machine's middle
    if (n.patch > 0 && !m.band) m.band = this.clamp(s);
    if (m.band) m.band.visible = n.patch > 0;
    // the shield over a covered machine
    if (n.shield !== undefined) this.dome(m, n, nodes, dt);
  }

  // The lattice: built on first use, its strength the charge, a flicker on a hit, a collapse when it goes down.
  dome(m, n, nodes, dt) {
    const s = m.s,
      b = s.box,
      c = n.shieldCharge;
    if (!m.dome) {
      const mat = new THREE.ShaderMaterial({
        vertexShader: DOME_VERT,
        fragmentShader: DOME_FRAG,
        transparent: true,
        depthWrite: false,
        side: THREE.DoubleSide,
        uniforms: {
          uColor: { value: new THREE.Color(SHIELD_COLOR) },
          uCentre: { value: new THREE.Vector3((b.x0 + b.x1) / 2, s.h * 0.4, (b.z0 + b.z1) / 2) },
          uCharge: { value: c },
          uHit: { value: 0 },
          uGone: { value: 0 },
          uTime: { value: 0 },
          uFade: { value: 1 },
        },
      });
      m.dome = new THREE.Mesh(new THREE.SphereGeometry(1, 40, 24), mat);
      m.dome.renderOrder = 15;
      m.size = new THREE.Vector3((b.x1 - b.x0) / 2 + 0.55, s.h * 0.75 + 0.35, (b.z1 - b.z0) / 2 + 0.55);
      m.dome.position.copy(mat.uniforms.uCentre.value);
      m.dome.scale.copy(m.size);
      this.group.add(m.dome);
      m.ring = this.ring(s, Math.max(m.size.x, m.size.z));
    }
    const u = m.dome.material.uniforms;
    if (c < m.charge - 0.003) {
      m.hit = 1;
      if (Math.random() < 0.7) this.burst(s, 3, SHIELD_SPARK, m.size);
    }
    // it went down: the lattice breaks away and shrinks
    if (m.wasUp && c <= 0.001) {
      m.gone = 0.001;
      m.hit = 1;
      this.burst(s, 14, SHIELD_SPARK, m.size);
    }
    if (c > 0.02) m.gone = 0;
    m.wasUp = c > 0.001;
    m.charge = c;
    m.hit *= Math.exp(-dt * 5);
    if (m.gone > 0) m.gone = Math.min(1, m.gone + dt * 2.2);
    const shrink = m.gone > 0 ? 1 - 0.12 * m.gone : 1;
    m.dome.scale.copy(m.size).multiplyScalar(shrink);
    u.uCharge.value = m.gone > 0 ? Math.max(c, 0.3 * (1 - m.gone)) : c;
    u.uGone.value = m.gone;
    u.uHit.value = m.hit;
    u.uTime.value = this.time;
    m.dome.visible = c > 0.001 || (m.gone > 0 && m.gone < 1);
    // down: a dim dashed ring on the floor, where the lattice was
    m.ring.visible = c <= 0.001 && (m.gone === 0 || m.gone >= 1);
  }

  // A dashed ring on the floor round a spot.
  ring(s, r) {
    const pos = [],
      idx = [],
      K = 28;
    for (let k = 0; k < K; k += 2) {
      const a0 = (k / K) * Math.PI * 2,
        a1 = ((k + 1) / K) * Math.PI * 2,
        v = pos.length / 3;
      for (const a of [a0, a1])
        pos.push(
          Math.cos(a) * (r - 0.06),
          0,
          Math.sin(a) * (r - 0.06),
          Math.cos(a) * (r + 0.06),
          0,
          Math.sin(a) * (r + 0.06),
        );
      idx.push(v, v + 1, v + 2, v + 1, v + 3, v + 2);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setIndex(idx);
    const ring = new THREE.Mesh(
      g,
      new THREE.MeshBasicMaterial({
        color: SHIELD_COLOR,
        transparent: true,
        opacity: 0.45,
        depthWrite: false,
        side: THREE.DoubleSide,
      }),
    );
    ring.position.set((s.box.x0 + s.box.x1) / 2, 0.035, (s.box.z0 + s.box.z1) / 2);
    ring.visible = false;
    this.group.add(ring);
    return ring;
  }

  // The stopgap: hazard-striped blocks clamped round the machine at waist height.
  clamp(s) {
    const g = new THREE.Group(),
      b = s.box,
      o = 0.07,
      y = Math.min(s.h * 0.5, 1.3),
      H = 0.28,
      T = 0.08,
      seg = 0.3;
    const side = (x0, z0, x1, z1) => {
      const L = Math.hypot(x1 - x0, z1 - z0),
        n = Math.max(1, Math.round(L / seg)),
        alongX = Math.abs(x1 - x0) > Math.abs(z1 - z0);
      for (let k = 0; k < n; k++) {
        const t = (k + 0.5) / n,
          box = new THREE.Mesh(this.stripeGeo, this.stripeMats[k % 2]);
        box.position.set(x0 + (x1 - x0) * t, y, z0 + (z1 - z0) * t);
        box.scale.set(alongX ? L / n : T, H, alongX ? T : L / n);
        g.add(box);
      }
    };
    side(b.x0 - o, b.z0 - o, b.x1 + o, b.z0 - o);
    side(b.x0 - o, b.z1 + o, b.x1 + o, b.z1 + o);
    side(b.x0 - o, b.z0 - o, b.x0 - o, b.z1 + o);
    side(b.x1 + o, b.z0 - o, b.x1 + o, b.z1 + o);
    this.group.add(g);
    return g;
  }

  // Sparks from a spot: from its top (or from a lattice's surface when size is given). Ivory and pale yellow, never heat.
  burst(s, count, color, size = null) {
    const b = s.box,
      cx = (b.x0 + b.x1) / 2,
      cz = (b.z0 + b.z1) / 2;
    for (let i = 0; i < count && this.sparkList.length < 256; i++) {
      const a = Math.random() * Math.PI * 2,
        p = size
          ? new THREE.Vector3(
              cx + Math.cos(a) * size.x * 0.9,
              s.h * 0.4 + Math.random() * size.y * 0.6,
              cz + Math.sin(a) * size.z * 0.9,
            )
          : new THREE.Vector3(
              b.x0 + Math.random() * (b.x1 - b.x0),
              s.h * (0.55 + Math.random() * 0.45),
              b.z0 + Math.random() * (b.z1 - b.z0),
            ),
        v = new THREE.Vector3(Math.cos(a) * 2.2, 2.5 + Math.random() * 3, Math.sin(a) * 2.2).multiplyScalar(
          0.4 + Math.random() * 0.8,
        ),
        life = 0.35 + Math.random() * 0.45;
      this.sparkList.push({ p, v, life, max: life, color: color || SPARK[(Math.random() * 3) | 0] });
    }
  }
  stepSparks(dt) {
    const M = new THREE.Matrix4(),
      Q = new THREE.Quaternion(),
      S = new THREE.Vector3(),
      Z = new THREE.Vector3(0, 0, 1),
      D = new THREE.Vector3();
    this.sparkList = this.sparkList.filter(k => (k.life -= dt) > 0);
    this.sparkList.forEach((k, i) => {
      k.v.y -= 9.8 * dt;
      k.p.addScaledVector(k.v, dt);
      if (k.p.y < 0.02) {
        k.p.y = 0.02;
        k.v.y *= -0.3;
        k.v.x *= 0.6;
        k.v.z *= 0.6;
      }
      const sp = k.v.length(),
        f = k.life / k.max;
      Q.setFromUnitVectors(Z, D.copy(k.v).divideScalar(sp || 1));
      S.set(0.06 * f + 0.015, 0.06 * f + 0.015, 0.07 + sp * 0.045);
      this.sparks.setMatrixAt(i, M.compose(k.p, Q, S));
      this.sparks.setColorAt(i, k.color);
    });
    this.sparks.count = this.sparkList.length;
    this.sparks.instanceMatrix.needsUpdate = true;
    if (this.sparks.instanceColor) this.sparks.instanceColor.needsUpdate = true;
  }
}
