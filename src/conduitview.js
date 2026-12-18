// Drawing the ship's conduits (laid by src/conduits.js) as real things in the rooms, in the machines' cube style:
// coolant pipes on brackets with flanges, cables in trays with a small light on each cable, the scrap conveyor in a floor slot,
// covered floor channels where they cross open floor or a doorway, collars where they pass through a wall or meet a machine.
// Tidy in engineering and production (even brackets, flanges, cable ties, a coolant band by each flange); rough in maintenance
// and storage (uneven brackets, some missing, patched and taped, lips broken off). Every look is in LOOK below.
// The flow shows on the thing itself, quietly: a pipe with coolant moving is frosted and a pale glint runs along it; a live
// cable's lights are lit, a dead one's dark; the belt moves while scrap is delivered. The O overlay is the loud view.
// Each box follows its room's light (dark and cool when the room is shed), like the walls.
import * as THREE from 'three';

// One table for every look, by area style. finish: 'tidy' or 'rough'. Gaps in metres. rates: chance per place.
export const LOOK = {
  engineering: {
    finish: 'tidy',
    pipe: '#7d8986',
    fitting: '#3a4140',
    tray: '#5b6461',
    cable: '#262b2c',
    cover: '#3d4442',
    rail: '#2c3231',
    tie: '#8d8a7c',
    belt: '#24282a',
  },
  production: {
    finish: 'tidy',
    pipe: '#a6afab',
    fitting: '#6c7672',
    tray: '#8c9591',
    cable: '#2b3031',
    cover: '#6f7975',
    rail: '#59625f',
    tie: '#d9d2bd',
    belt: '#2a2e30',
  },
  maintenance: {
    finish: 'rough',
    pipe: '#6b7370',
    fitting: '#33393b',
    tray: '#4c5456',
    cable: '#24282a',
    cover: '#30363a',
    rail: '#272c2e',
    tie: '#6b6655',
    belt: '#222628',
  },
  storage: {
    finish: 'rough',
    pipe: '#74716a',
    fitting: '#3e3c37',
    tray: '#5a5852',
    cable: '#27292a',
    cover: '#45433d',
    rail: '#34332f',
    tie: '#6b6655',
    belt: '#25272a',
  },
};
export const FINISH = {
  tidy: { bracket: 1, flange: 2, jitter: 0, missing: 0, patch: 0, lipGap: 0, tie: 0.5, tone: 0 },
  rough: { bracket: 1.2, flange: 3, jitter: 0.35, missing: 0.25, patch: 0.3, lipGap: 0.2, tie: 0, tone: 0.07 },
};
// Marks of the flow on the real thing: the overlay's hues (src/overlay.js FLOWS), kept quiet. Never heat red, shield cyan,
// the giant's violet or the robots' rust.
export const MARK = {
  coolant: '#3b5a9c', // the band by each flange on a coolant pipe
  frost: '#d3dfe6', // a live pipe's sheen and its glint: pale and cold, not cyan
  power: '#dcb44c', // a live power cable's lights
  gravity: '#b9c4cf', // the gravity line's lights
  dead: '#2a2f30', // a light gone out
  cleat: '#5f6838', // the belt's cleats: dark olive, the scrap flow's hue
  scrap: ['#4a4a44', '#5c5a52', '#3d3f3c'], // pieces riding the belt
  patch: ['#7d6f4c', '#4b463c', '#5e584c'], // tape, wraps and clamps on rough runs
  caution: '#b8913f',
};
const PIPE = 0.26, // a pipe's thickness
  CH = 0.36, // a floor channel's width
  GLINT_GAP = 3.2, // metres between glints on a live pipe
  GLINT_SPEED = 0.7, // metres a second at full flow
  LIGHT_GAP = 2.4, // metres between a cable's lights on a tray (twice that in a floor channel's cover)
  CLEAT_GAP = 0.45,
  BELT_SPEED = 0.8; // metres a second at full delivery

const dice = seed => {
  let s = (seed * 9301 + 49297) % 233280;
  return () => {
    s = (s * 9301 + 49297) % 233280;
    return s / 233280;
  };
};

export class ConduitView {
  // parent: the group to add to. C: conduitsFor(map, links). solid: the rooms' toon material (vertex colours).
  constructor(parent, map, C, solid) {
    this.map = map;
    this.C = C;
    this.group = new THREE.Group();
    parent.add(this.group);
    this.boxes = []; // { x0..z1, color, room, frost: conduit id }
    this.lights = []; // { box, conduit, flow }
    this.byId = new Map(C.list.map(c => [c.id, c]));
    this.state = new Map(C.list.map(c => [c.id, { shown: 0, glow: 0 }]));
    C.runs.forEach((r, i) => this.build(r, i));
    // one unit cube, lit all over (the material takes vertex colours)
    const unit = new THREE.BoxGeometry(1, 1, 1);
    unit.setAttribute(
      'color',
      new THREE.Float32BufferAttribute(new Array(unit.attributes.position.count * 3).fill(1), 3),
    );
    this.unit = unit;
    this.mesh = this.instanced(unit, solid, this.boxes);
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.basic = new THREE.MeshBasicMaterial();
    this.lightMesh = this.instanced(
      new THREE.BoxGeometry(1, 1, 1),
      this.basic,
      this.lights.map(l => l.box),
    );
    // moving things: glints on live pipes, cleats and scrap on the belt
    this.pipes = C.list.filter(c => c.carrier === 'pipe').map(c => this.path(c));
    this.belts = C.list.filter(c => c.carrier === 'belt').map(c => ({ ...this.path(c), phase: 0 }));
    const glints = this.pipes.reduce((s, p) => s + Math.ceil(p.len / GLINT_GAP), 0),
      cleats = this.belts.reduce((s, p) => s + Math.ceil(p.len / CLEAT_GAP) + Math.ceil(p.len / 2), 0);
    this.glints = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), this.basic, Math.max(1, glints));
    this.cleats = new THREE.InstancedMesh(unit, solid, Math.max(1, cleats));
    for (const m of [this.glints, this.cleats]) {
      m.frustumCulled = false;
      m.count = 0;
      this.group.add(m);
    }
    this.cleats.receiveShadow = true;
    const fr = new THREE.Color(MARK.frost);
    for (let i = 0; i < glints; i++) this.glints.setColorAt(i, fr);
    this.key = '';
  }
  dispose() {
    this.group.parent && this.group.parent.remove(this.group);
    for (const m of [this.mesh, this.lightMesh, this.glints, this.cleats]) m.geometry.dispose();
    this.basic.dispose();
  }
  instanced(geo, mat, list) {
    const mesh = new THREE.InstancedMesh(geo, mat, Math.max(1, list.length)),
      M = new THREE.Matrix4(),
      Q = new THREE.Quaternion(),
      P = new THREE.Vector3(),
      S = new THREE.Vector3();
    list.forEach((b, i) => {
      P.set((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, (b.z0 + b.z1) / 2);
      S.set(b.x1 - b.x0, b.y1 - b.y0, b.z1 - b.z0);
      mesh.setMatrixAt(i, M.compose(P, Q, S));
      mesh.setColorAt(i, b.color);
    });
    mesh.count = list.length;
    mesh.frustumCulled = false;
    this.group.add(mesh);
    return mesh;
  }
  // A conduit's middle line as a walkable path: points, the length up to each, the whole length.
  path(c) {
    const at = [0];
    for (let i = 1; i < c.pts.length; i++) {
      const a = c.pts[i - 1],
        b = c.pts[i];
      at.push(at[i - 1] + Math.hypot(b.x - a.x, b.y - a.y, b.z - a.z));
    }
    return { c, pts: c.pts, at, len: at[at.length - 1] };
  }
  // the point s metres along a path, and the way it runs there
  walk(p, s, out) {
    let i = 1;
    while (i < p.at.length - 1 && p.at[i] < s) i++;
    const a = p.pts[i - 1],
      b = p.pts[i],
      L = p.at[i] - p.at[i - 1] || 1,
      t = Math.min(1, Math.max(0, (s - p.at[i - 1]) / L));
    out.set(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
    return Math.abs(b.y - a.y) > 1e-6 ? 'y' : Math.abs(b.x - a.x) > 1e-6 ? 'x' : 'z';
  }

  // ---------------------------------------------------------------- building one run
  build(r, index) {
    const room = r.room >= 0 ? this.map.rooms[r.room] : null,
      style = (room && room.style && room.style.id) || 'engineering',
      L = LOOK[style] || LOOK.engineering,
      F = FINISH[L.finish],
      rnd = dice(index * 7 + 3),
      ax = r.axis,
      lat = ax === 'x' ? 'z' : 'x',
      lo = Math.min(r.a[ax], r.b[ax]),
      hi = Math.max(r.a[ax], r.b[ax]),
      c = { x: r.a.x, y: r.a.y, z: r.a.z },
      ri = r.room,
      col = (hex, k = 0) => {
        const C = new THREE.Color(hex);
        return k ? C.multiplyScalar(1 + (rnd() - 0.5) * 2 * k) : C;
      };
    if (ax !== 'y') c[lat] += r.off;
    // a box along the run: [s0, s1] along it, across it centred at c (+ side), from y0 to y1
    const box = (s0, s1, across, y0, y1, color, side = 0, extra = {}) => {
      const b = { y0, y1, color, room: ri, ...extra };
      if (ax === 'y') {
        b.x0 = c.x - across / 2;
        b.x1 = c.x + across / 2;
        b.z0 = c.z - across / 2;
        b.z1 = c.z + across / 2;
        b.y0 = s0;
        b.y1 = s1;
      } else {
        b[ax + '0'] = s0;
        b[ax + '1'] = s1;
        b[lat + '0'] = c[lat] + side - across / 2;
        b[lat + '1'] = c[lat] + side + across / 2;
      }
      this.boxes.push(b);
      return b;
    };
    // places at a steady gap along the run (jittered and some left out on rough runs)
    const every = (gap, fn, from = 0) => {
      for (let s = Math.ceil((lo - from) / gap) * gap + from; s < hi - 0.05; s += gap) {
        const j = s + (rnd() - 0.5) * F.jitter * gap;
        if (j <= lo + 0.05 || j >= hi - 0.05) continue;
        if (rnd() < F.missing) continue;
        fn(j);
      }
    };
    const toWall = r.n ? (lat === 'z' ? -r.n.z : -r.n.x) : 0, // which way the wall is, across the run
      flowOf = id => this.byId.get(id).flow;
    // ---- pipes
    if (r.carrier === 'pipe') {
      const id = r.members[0],
        y = c.y,
        tone = col(L.pipe, F.tone);
      if (r.mount === 'floor' || r.mount === 'door') {
        // a covered channel: the pipe seen through a slot down the middle of the cover, a frame each side, a strap now and then
        const e0 = lo - CH / 2,
          e1 = hi + CH / 2,
          plate = (CH - 0.1) / 2;
        box(e0, e1, CH, 0.0, 0.016, col('#1d2122'));
        box(e0, e1, 0.2, 0.0, 0.021, tone.clone().multiplyScalar(0.7), 0, { frost: id });
        for (const sd of [-1, 1]) {
          box(e0, e1, plate, 0, 0.026, col(L.cover, F.tone), sd * (0.05 + plate / 2));
          box(e0, e1, 0.03, 0, 0.03, col(L.rail), sd * (CH / 2 - 0.015));
        }
        every(0.8, s => box(s - 0.03, s + 0.03, CH, 0, 0.03, col(L.rail)));
        return;
      }
      if (ax === 'y') {
        const y0 = lo,
          y1 = hi;
        box(y0, y1 + PIPE / 2, PIPE, 0, 0, tone, 0, { frost: id });
        if (y0 < 0.01) box(0, 0.04, 0.36, 0, 0, col(L.fitting)); // a collar where it goes into the floor
        return;
      }
      box(lo - PIPE / 2, hi + PIPE / 2, PIPE, y - PIPE / 2, y + PIPE / 2, tone, 0, { frost: id });
      if (r.mount === 'through') {
        // collars on both faces of the wall
        for (const f of [lo + 0.25, hi - 0.25]) box(f - 0.04, f + 0.04, 0.34, y - 0.17, y + 0.17, col(L.fitting));
        return;
      }
      if (r.mount === 'port') {
        const f = r.face && Math.abs(r.face[ax] - lo) < Math.abs(r.face[ax] - hi) ? lo : hi;
        box(f - 0.05, f + 0.05, 0.34, y - 0.17, y + 0.17, col(L.fitting));
        return;
      }
      // on a wall: brackets (a foot to the floor, a clamp, a plate to the wall), flanges, coolant bands, patches
      every(F.bracket, s => {
        box(s - 0.03, s + 0.03, 0.07, 0, y - PIPE / 2, col(L.fitting));
        box(s - 0.035, s + 0.035, PIPE + 0.05, y - PIPE / 2 - 0.02, y + PIPE / 2 + 0.02, col(L.fitting));
        if (toWall) box(s - 0.03, s + 0.03, 0.17, y - 0.03, y + 0.03, col(L.fitting), toWall * 0.085);
      });
      every(
        F.flange,
        s => {
          box(s - 0.035, s + 0.035, 0.3, y - 0.15, y + 0.15, col(L.fitting));
          if (L.finish === 'tidy')
            box(s + 0.06, s + 0.2, PIPE + 0.012, y - PIPE / 2 - 0.006, y + PIPE / 2 + 0.006, col(MARK.coolant));
        },
        F.flange / 2,
      );
      if (F.patch)
        every(0.9, s => {
          if (rnd() < F.patch) {
            const w = 0.2 + rnd() * 0.3,
              p = MARK.patch[(rnd() * MARK.patch.length) | 0];
            box(s, s + w, PIPE + 0.03, y - PIPE / 2 - 0.015, y + PIPE / 2 + 0.015, col(p));
          }
        });
      return;
    }
    // ---- cable trays
    if (r.carrier === 'tray') {
      const n = r.members.length,
        heavy = id => flowOf(id) === 'gravity',
        W = Math.min(0.36, 0.17 + 0.035 * n + r.members.filter(heavy).length * 0.04),
        y = c.y,
        tone = col(L.tray, F.tone),
        // each cable's place across the tray
        slot = j => (n === 1 ? 0 : (j / (n - 1) - 0.5) * (W - 0.09)),
        // each cable's lights: farther apart in a full tray, so a bundle never turns into a string of fairy lights
        lights = (s0, s1, yTop, gap = LIGHT_GAP * Math.max(1, n / 2)) => {
          r.members.forEach((id, j) => {
            const phase = ((+id.slice(1) * 0.37) % 1) * gap;
            for (let s = Math.ceil((s0 - phase) / gap) * gap + phase; s < s1; s += gap) {
              const b = {
                y0: yTop,
                y1: yTop + 0.03,
                room: ri,
                color: new THREE.Color(MARK.dead),
              };
              b[ax + '0'] = s - 0.03;
              b[ax + '1'] = s + 0.03;
              b[lat + '0'] = c[lat] + slot(j) - 0.024;
              b[lat + '1'] = c[lat] + slot(j) + 0.024;
              this.lights.push({ box: b, conduit: id, flow: flowOf(id) });
            }
          });
        };
      if (r.mount === 'floor' || r.mount === 'door') {
        // a closed channel: a cover plate with the cables' lights set into it, a frame each side
        box(lo - W / 2 - 0.04, hi + W / 2 + 0.04, W + 0.08, 0, 0.02, col(L.cover, F.tone));
        for (const sd of [-1, 1])
          box(lo - W / 2 - 0.04, hi + W / 2 + 0.04, 0.035, 0, 0.026, col(L.rail), sd * (W / 2 + 0.03));
        if (ax !== 'y') lights(lo + 0.2, hi - 0.2, 0.02, LIGHT_GAP * 2 * Math.max(1, n / 2));
        return;
      }
      if (ax === 'y') {
        box(lo, hi + 0.04, W * 0.7, 0, 0, tone);
        if (lo < 0.01) box(0, 0.04, W * 0.7 + 0.12, 0, 0, col(L.fitting));
        return;
      }
      if (r.mount === 'through' || r.mount === 'port') {
        box(lo - W / 2, hi + W / 2, W, y - 0.07, y + 0.05, tone);
        const faces =
          r.mount === 'through'
            ? [lo + 0.25, hi - 0.25]
            : [r.face && Math.abs(r.face[ax] - lo) < Math.abs(r.face[ax] - hi) ? lo : hi];
        for (const f of faces) box(f - 0.04, f + 0.04, W + 0.1, y - 0.12, y + 0.1, col(L.fitting));
        return;
      }
      // on a wall: the tray (a floor plate and two lips), cables in it, feet, ties or broken lips, the lights
      const e0 = lo - W / 2,
        e1 = hi + W / 2;
      box(e0, e1, W, y - 0.07, y - 0.045, tone);
      for (const sd of [-1, 1]) {
        if (F.lipGap) {
          // rough: lips in short pieces, a few missing
          for (let s = e0; s < e1; s += 0.6)
            if (rnd() > F.lipGap) box(s, Math.min(e1, s + 0.6), 0.025, y - 0.07, y + 0.04, tone, sd * (W / 2 - 0.012));
        } else box(e0, e1, 0.025, y - 0.07, y + 0.04, tone, sd * (W / 2 - 0.012));
      }
      r.members.forEach((id, j) => {
        const t = heavy(id) ? 0.08 : 0.045;
        box(e0 + 0.02, e1 - 0.02, t, y - 0.045, y - 0.045 + t * 0.8, col(L.cable, F.tone * 0.5), slot(j));
      });
      every(F.bracket, s => box(s - 0.03, s + 0.03, W, 0, y - 0.07, col(L.fitting)));
      if (F.tie) every(F.tie, s => box(s - 0.012, s + 0.012, W - 0.03, y - 0.05, y + 0.012, col(L.tie)), F.tie / 2);
      if (F.patch)
        every(1.1, s => {
          if (rnd() < F.patch) {
            const j = (rnd() * n) | 0;
            box(s, s + 0.14, 0.07, y - 0.05, y + 0.03, col(MARK.patch[0]), slot(j));
          }
        });
      lights(lo, hi, y - 0.045 + 0.045 * 0.8);
      return;
    }
    // ---- the conveyor: a slot in the floor with the belt in it, a hopper at the pile, an intake at the fabricator
    if (r.carrier === 'belt') {
      if (r.mount === 'port') {
        // at the machine's face, never out in the walkway: a chute on the fabricator, a pickup at the pile
        const atFace = r.face && Math.abs(r.face[ax] - lo) < Math.abs(r.face[ax] - hi) ? lo : hi,
          out = atFace === lo ? 1 : -1,
          intake = this.byId.get(r.members[0]).to === this.machineAt(r.face),
          d = 0.24,
          s0 = Math.min(atFace, atFace + out * d),
          s1 = Math.max(atFace, atFace + out * d),
          h = intake ? 0.7 : 0.4;
        box(s0, s1, 0.62, 0, h, col(L.fitting));
        box(s0, s1, 0.66, h - 0.1, h - 0.04, col(MARK.caution));
        box(Math.min(lo, hi), Math.max(lo, hi), 0.46, 0, 0.016, col(L.belt));
        return;
      }
      const B = 0.46;
      box(lo - B / 2, hi + B / 2, B, 0, 0.016, col(L.belt));
      for (const sd of [-1, 1])
        box(lo - B / 2 - 0.03, hi + B / 2 + 0.03, 0.05, 0, 0.034, col(L.rail), sd * (B / 2 + 0.025));
      if (r.mount === 'door')
        for (const sd of [-1, 1]) box(lo - B / 2, hi + B / 2, 0.03, 0, 0.036, col(MARK.caution), sd * (B / 2 + 0.06));
    }
  }
  machineAt(p) {
    if (!p) return null;
    for (const m of this.map.machines.values()) {
      const b = m.box;
      if (p.x >= b.x0 - 0.01 && p.x <= b.x1 + 0.01 && p.z >= b.z0 - 0.01 && p.z <= b.z1 + 0.01) return m.id;
    }
    return null;
  }

  // ---------------------------------------------------------------- each frame
  // sys: the ship's systems. tint(roomIndex): [r, g, b] of that room's light. dim: did any room's light change?
  update(sys, dt, tint, dim) {
    const links = sys.links(),
      k = Math.min(1, dt * 3);
    let key = '';
    for (const c of this.C.list) {
      if (c.link === null || !c.carrier) continue;
      const st = this.state.get(c.id),
        l = links[c.link],
        amt = l ? l.amount : 0;
      st.shown += (amt - st.shown) * k;
      if (Math.abs(st.shown - amt) < 0.003) st.shown = amt;
      st.glow = st.shown > 0.02 ? Math.min(1, 0.4 + st.shown) : 0;
      key += Math.round(st.glow * 20) + ',';
    }
    // the static boxes: base colour, frost on live pipes, dimmed with the room
    if (dim || key !== this.key) {
      const C = new THREE.Color(),
        frost = new THREE.Color(MARK.frost);
      this.boxes.forEach((b, i) => {
        C.copy(b.color);
        if (b.frost) C.lerp(frost, 0.3 * this.state.get(b.frost).glow);
        const t = tint(b.room);
        C.setRGB(C.r * t[0], C.g * t[1], C.b * t[2]);
        this.mesh.setColorAt(i, C);
      });
      this.mesh.instanceColor.needsUpdate = true;
      const lit = { power: new THREE.Color(MARK.power), gravity: new THREE.Color(MARK.gravity) },
        dead = new THREE.Color(MARK.dead);
      this.lights.forEach((l, i) => {
        const g = this.state.get(l.conduit).glow;
        C.copy(dead).lerp(lit[l.flow] || lit.power, g > 0 ? 0.55 + 0.45 * g : 0);
        this.lightMesh.setColorAt(i, C);
      });
      if (this.lightMesh.instanceColor) this.lightMesh.instanceColor.needsUpdate = true;
      this.key = key;
    }
    this.move(dt);
  }
  // glints along live pipes, cleats and riding scrap on a running belt
  move(dt) {
    const M = new THREE.Matrix4(),
      Q = new THREE.Quaternion(),
      P = new THREE.Vector3(),
      S = new THREE.Vector3();
    this.time = (this.time || 0) + dt;
    let n = 0;
    for (const p of this.pipes) {
      const st = this.state.get(p.c.id);
      if (st.glow <= 0) continue;
      const shift = (this.time * GLINT_SPEED * (0.3 + 0.7 * st.shown)) % GLINT_GAP;
      for (let s = shift; s < p.len; s += GLINT_GAP) {
        const ax = this.walk(p, s, P),
          len = 0.3 * st.glow;
        if (ax === 'y') continue;
        P.y += P.y > 0.01 ? PIPE / 2 + 0.006 : 0.024;
        S.set(ax === 'x' ? len : 0.05, 0.012, ax === 'z' ? len : 0.05);
        this.glints.setMatrixAt(n++, M.compose(P, Q, S));
      }
    }
    this.glints.count = n;
    this.glints.instanceMatrix.needsUpdate = true;
    n = 0;
    const C = new THREE.Color();
    for (const b of this.belts) {
      const st = this.state.get(b.c.id);
      b.phase = (b.phase + dt * BELT_SPEED * st.shown) % 1000;
      const sh = b.phase % CLEAT_GAP;
      for (let s = sh + 0.6; s < b.len - 0.6; s += CLEAT_GAP) {
        const ax = this.walk(b, s, P);
        P.y = 0.022;
        S.set(ax === 'x' ? 0.05 : 0.4, 0.014, ax === 'x' ? 0.4 : 0.05);
        this.cleats.setMatrixAt(n, M.compose(P, Q, S));
        this.cleats.setColorAt(n++, C.set(MARK.cleat));
      }
      // scrap riding on it, now and then, while it runs
      if (st.shown > 0.05) {
        const sp = b.phase % 2;
        for (let s = sp + 0.6, k = 0; s < b.len - 0.6; s += 2, k++) {
          const slot = Math.floor((b.phase - sp) / 2) - k; // the same piece keeps its look as it travels
          if (((slot * 2654435761) >>> 0) % 3 === 0) continue;
          this.walk(b, s, P);
          const z = 0.1 + (((slot * 40503) >>> 0) % 5) * 0.015;
          P.y = 0.03 + z / 2;
          S.set(z, z, z);
          this.cleats.setMatrixAt(n, M.compose(P, Q, S));
          this.cleats.setColorAt(n++, C.set(MARK.scrap[((slot >>> 0) * 7) % 3]));
        }
      }
    }
    this.cleats.count = n;
    this.cleats.instanceMatrix.needsUpdate = true;
    if (this.cleats.instanceColor) this.cleats.instanceColor.needsUpdate = true;
  }
}
