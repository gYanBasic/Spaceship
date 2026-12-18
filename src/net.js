// A shared game: the host runs the one real simulation and sends its state; each player's page keeps a mirror of it to draw.
// A state message is binary: [u32 length][JSON head][part transforms][part shapes]
//   head:       time, which fighter is yours, the fighters, the giant, the robots, bolts, mines, new parts, and what happened
//   transforms: the parts that moved since this player last heard: id, attached/on flags, position, rotation; then the parts gone
//   shapes:     only the parts this player has not seen in their current shape: the cubes, cubes pushed aside, and hot cubes
// The host keeps a Seen for each player: what that player already has.
import * as THREE from 'three';
import { Grid } from './voxels.js';
import { Part } from './core.js';
import { ARMS } from './arms.js';
import { mapNamed } from './map.js';
import { Systems } from './systems.js';

const V3 = THREE.Vector3,
  Q4 = THREE.Quaternion,
  Z = new V3(0, 0, 1),
  GLOW = 4; // seconds a cube stays visibly hot

const vec = v => [v.x, v.y, v.z],
  quat = q => [q.x, q.y, q.z, q.w],
  // numbers to 4 decimals; anything that is not plain data or a vector (a part, a physics body) is left out
  round = (k, v) =>
    typeof v === 'number'
      ? Math.round(v * 1e4) / 1e4
      : v && typeof v === 'object' && !Array.isArray(v) && !v.isVector3 && Object.getPrototypeOf(v) !== Object.prototype
        ? undefined
        : v;

// ================================================================ host side
// What one player already has, so each message carries only what changed for them.
export class Seen {
  constructor() {
    this.shape = new Map(); // part id -> shape version
    this.pose = new Map(); // part id -> [flags, x, y, z, qx, qy, qz, qw] as sent
    this.mobs = new Map(); // robot id -> its parts as sent
  }
}
const POS = 400, // positions travel in steps of 1/400 m (2.5 mm), up to 81 m from the middle
  qi = v => Math.round(Math.max(-1, Math.min(1, v)) * 32767),
  pi = v => Math.round(Math.max(-32767, Math.min(32767, v * POS)));

// events: what happened since the last message to this player.
export function encodeState(sim, me, seen, events) {
  const parts = [...sim.parts],
    fresh = parts.filter(p => seen.shape.get(p.id) !== p.version),
    was = sim.F;
  const crew = sim.crew.map(c => {
    const F = c.F,
      S = c.S,
      sh = F.sh;
    sim.bind(c);
    return {
      i: c.i,
      pos: vec(F.pos),
      air: F.air,
      facing: F.facing,
      arm: F.arm,
      mode: F.mode,
      t: F.t,
      load: F.load,
      over: F.over,
      up: F.up,
      rise: F.rise,
      threat: !!F.threat,
      queued: !!F.queued,
      held: F.held || 0,
      stroke: F.stroke || null,
      striking: sim.striking(),
      beam: F.beam && F.beam.b ? { b: vec(F.beam.b), r: F.beam.r } : null,
      sh: { p: vec(sh.p), q: quat(sh.q), up: sh.up },
      S: { p: vec(S.p), q: quat(S.q) },
    };
  });
  sim.bind(sim.crew[was.i] || sim.crew[0]);
  const M = sim.M,
    head = {
      t: sim.time,
      me,
      cfg: { heat: sim.cfg.heat, stroke: sim.cfg.stroke, map: sim.cfg.map || 'arena' },
      // the ship's walls are never sent: the page builds them from the same file. Only which locked doors are shut travels.
      shut: sim.map ? sim.map.doors.filter(d => d.locked).map(d => d.id) : [],
      // the ship's systems as one small snapshot (about 150 bytes); the page only loads it, it never steps them
      sys: sim.systems ? sim.systems.snapshot() : null,
      crew,
      M: { alive: M.alive, pos: vec(M.pos), body: M.body ? M.body.id : 0, hp: M.hp, full: M.full },
      // a robot's list of parts only when it changed since this player last heard
      mobs: sim.mobs.map(z => {
        const list = Object.entries(z.parts).map(([k, p]) => [k, p.id]),
          key = JSON.stringify(list),
          o = { id: z.id, alive: z.alive, eye: z.eye, pos: vec(z.pos) };
        if (seen.mobs.get(z.id) !== key) {
          o.parts = list;
          seen.mobs.set(z.id, key);
        }
        return o;
      }),
      bolts: sim.bolts.map(b => [b.id || 0, b.by || 0, ...vec(b.p), ...vec(b.v), b.t]),
      mines: sim.mines.map(m => [
        m.id,
        m.by || 0,
        ...vec(m.p),
        m.t,
        m.fuse,
        m.part || m.ground ? 1 : 0,
        ...(m.n ? vec(m.n) : []),
      ]),
      meta: fresh.map(p => [p.id, p.owner, p.role, p.fi ?? -1, p.z ? p.z.id : 0, p.limb ? 1 : 0]),
      ev: events,
    };
  if (seen.mobs.size > sim.mobs.length * 2) {
    const live = new Set(sim.mobs.map(z => z.id));
    for (const id of seen.mobs.keys()) if (!live.has(id)) seen.mobs.delete(id);
  }
  const json = new TextEncoder().encode(JSON.stringify(head, round));
  // parts that moved (or are new) since this player last heard, and parts that are gone
  const moved = [],
    live = new Set();
  for (const p of parts) {
    live.add(p.id);
    const now = [
        (p.attached ? 1 : 0) | (p.on ? 2 : 0),
        pi(p.p.x),
        pi(p.p.y),
        pi(p.p.z),
        qi(p.q.x),
        qi(p.q.y),
        qi(p.q.z),
        qi(p.q.w),
      ],
      was = seen.pose.get(p.id);
    if (was && was.every((v, k) => v === now[k])) continue;
    seen.pose.set(p.id, now);
    moved.push([p.id, now]);
  }
  const gone = [];
  for (const id of seen.pose.keys())
    if (!live.has(id)) {
      gone.push(id);
      seen.pose.delete(id);
      seen.shape.delete(id);
    }
  // size everything first
  let size = 4 + json.length + 2 + moved.length * 19 + 2 + gone.length * 4 + 2;
  const shapes = fresh.map(p => {
    const g = p.grid,
      runs = [],
      parted = [],
      hot = [];
    let cur = g.mat[0],
      len = 0;
    for (let i = 0; i < g.mat.length; i++) {
      const m = g.mat[i];
      if (m === cur && len < 65535) len++;
      else {
        runs.push(cur, len);
        cur = m;
        len = 1;
      }
      if (m && g.parted[i]) parted.push(i);
      if (m && g.heat[i] > sim.time - GLOW) hot.push(i);
    }
    runs.push(cur, len);
    size += 4 + 2 + 6 + 12 + 4 + (runs.length / 2) * 3 + 4 + parted.length * 4 + 4 + hot.length * 8;
    return { p, runs, parted, hot };
  });
  const buf = new ArrayBuffer(size),
    d = new DataView(buf);
  let o = 0;
  const u8 = v => d.setUint8(o++, v),
    u16 = v => {
      d.setUint16(o, v, true);
      o += 2;
    },
    i16 = v => {
      d.setInt16(o, v, true);
      o += 2;
    },
    u32 = v => {
      d.setUint32(o, v, true);
      o += 4;
    },
    f32 = v => {
      d.setFloat32(o, v, true);
      o += 4;
    };
  u32(json.length);
  new Uint8Array(buf, o, json.length).set(json);
  o += json.length;
  u16(moved.length);
  for (const [id, [fl, ...v]] of moved) {
    u32(id);
    u8(fl);
    for (const x of v) i16(x);
  }
  u16(gone.length);
  for (const id of gone) u32(id);
  u16(shapes.length);
  for (const { p, runs, parted, hot } of shapes) {
    const g = p.grid;
    u32(p.id);
    u16(p.version & 0xffff);
    u16(g.nx);
    u16(g.ny);
    u16(g.nz);
    f32(g.ox);
    f32(g.oy);
    f32(g.oz);
    u32(runs.length / 2);
    for (let k = 0; k < runs.length; k += 2) {
      u8(runs[k]);
      u16(runs[k + 1]);
    }
    u32(parted.length);
    for (const i of parted) u32(i);
    u32(hot.length);
    for (const i of hot) {
      u32(i);
      f32(g.heat[i]);
    }
    seen.shape.set(p.id, p.version);
  }
  return buf;
}

// A player's input, as sent: vectors as arrays, parts as ids. The host turns it back into what Driver.steer takes.
export function readIntent(o, byId) {
  const v = a => (a ? new V3(a[0], a[1], a[2]) : null),
    part = id => (id ? byId.get(id) || null : null);
  return {
    wish: v(o.wish),
    aim: v(o.aim),
    at: v(o.at),
    on: part(o.on),
    mark: part(o.mark),
    hover: part(o.hover),
    rmb: !!o.rmb,
    lmb: !!o.lmb,
    held: !!o.held,
  };
}

// ================================================================ player side
// Looks enough like the simulation for the view, the sound and the page to draw it and read it.
export class Mirror {
  constructor() {
    this.parts = new Set();
    this.byId = new Map();
    this.mobMap = new Map();
    this.mobs = [];
    this.crew = [];
    this.bolts = [];
    this.mines = [];
    this.events = [];
    this.time = 0;
    this.t0 = 0;
    this.t1 = 0;
    this.cfg = { heat: 1, stroke: 'auto', map: 'arena' };
    this.map = null; // the ship's rooms, built here from data/rooms.json when the host says which map it plays
    this.mapName = 'arena';
    this.machines = new Map();
    this.M = { alive: true, pos: new V3(), body: null, hp: 1, full: 1 };
    this.me = 0;
    this.ready = false;
  }
  bind(c) {
    this.F = c.F;
    this.S = c.S;
    this.arm = c.F.arm;
    return c;
  }
  blade(p, q) {
    const d = Z.clone().applyQuaternion(q),
      [a, b] = ARMS[this.F.arm].ends;
    return [p.clone().addScaledVector(d, a), p.clone().addScaledVector(d, b)];
  }
  striking() {
    return this.F.striking;
  }
  spotOn(p) {
    return p.world(new V3(...p.b.mid));
  }
  mob(id) {
    let z = this.mobMap.get(id);
    if (!z) this.mobMap.set(id, (z = { id, alive: false, eye: 0, pos: new V3(), parts: {} }));
    return z;
  }
  // Where things are between the last two messages: a = 0 at the older one, 1 at the newer.
  at(a) {
    this.time = this.t0 + (this.t1 - this.t0) * a;
  }

  apply(buf) {
    const d = new DataView(buf);
    let o = 0;
    const u8 = () => d.getUint8(o++),
      u16 = () => {
        o += 2;
        return d.getUint16(o - 2, true);
      },
      u32 = () => {
        o += 4;
        return d.getUint32(o - 4, true);
      },
      f32 = () => {
        o += 4;
        return d.getFloat32(o - 4, true);
      },
      i16 = () => {
        o += 2;
        return d.getInt16(o - 2, true);
      };
    const n = u32(),
      head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n)));
    o += n;
    const meta = new Map(head.meta.map(m => [m[0], m]));
    // transforms: only parts that moved; then the parts that are gone
    const moves = [];
    for (let k = u16(); k > 0; k--) {
      const id = u32(),
        fl = u8(),
        p = new V3(i16() / POS, i16() / POS, i16() / POS),
        q = new Q4(i16() / 32767, i16() / 32767, i16() / 32767, i16() / 32767).normalize();
      moves.push([id, fl, p, q]);
    }
    for (let k = u16(); k > 0; k--) {
      const p = this.byId.get(u32());
      if (p) {
        this.byId.delete(p.id);
        this.parts.delete(p);
      }
    }
    // shapes: new parts, and parts whose cubes changed
    for (let k = u16(); k > 0; k--) {
      const id = u32(),
        version = u16(),
        g = new Grid(u16(), u16(), u16(), f32(), f32(), f32());
      let i = 0;
      for (let r = u32(); r > 0; r--) {
        const m = u8(),
          len = u16();
        if (m) g.mat.fill(m, i, i + len);
        i += len;
      }
      g.count = g.mat.reduce((s, m) => s + (m ? 1 : 0), 0);
      for (let r = u32(); r > 0; r--) g.parted[u32()] = 1;
      for (let r = u32(); r > 0; r--) {
        const at = u32();
        g.heat[at] = f32();
      }
      let p = this.byId.get(id);
      const m = meta.get(id);
      if (!p) {
        p = new Part(g, m ? m[1] : 'D', m ? m[2] : 'chunk');
        p.id = id;
        p.fresh = true;
        this.byId.set(id, p);
      } else {
        p.grid = g;
        p.b = g.bounds();
        p.rad = Math.hypot(...p.b.half) + Math.hypot(...p.b.mid);
      }
      if (m) {
        p.owner = m[1];
        p.role = m[2];
        p.fi = m[3] >= 0 ? m[3] : undefined;
        p.z = m[4] ? this.mob(m[4]) : null;
        p.limb = m[5] ? p.limb || {} : null;
      }
      p.version = version;
    }
    // what did not move stays put; what moved slides from where it was
    for (const p of this.parts) {
      p.pp.copy(p.p);
      p.pq.copy(p.q);
    }
    for (const [id, fl, pos, q] of moves) {
      const p = this.byId.get(id);
      if (!p) continue;
      p.p.copy(pos);
      p.q.copy(q);
      if (p.fresh) {
        p.pp.copy(pos);
        p.pq.copy(q);
        p.fresh = false;
        this.parts.add(p);
      }
      p.attached = !!(fl & 1);
      p.on = !!(fl & 2);
    }
    // the fighters
    head.crew.forEach(h => {
      let c = this.crew[h.i];
      if (!c) {
        const sh = { p: new V3(...h.sh.p), q: new Q4(...h.sh.q) },
          S = { p: new V3(...h.S.p), q: new Q4(...h.S.q) };
        Object.assign(sh, { pp: sh.p.clone(), pq: sh.q.clone() });
        Object.assign(S, { pp: S.p.clone(), pq: S.q.clone() });
        c = this.crew[h.i] = { i: h.i, F: { i: h.i, pos: new V3(), sh, parts: {} }, S };
      }
      const F = c.F,
        S = c.S;
      Object.assign(F, h, {
        pos: F.pos.set(...h.pos),
        sh: F.sh,
        S: undefined,
        beam: h.beam && { b: new V3(...h.beam.b), r: h.beam.r },
      });
      F.sh.pp.copy(F.sh.p);
      F.sh.pq.copy(F.sh.q);
      F.sh.p.set(...h.sh.p);
      F.sh.q.set(...h.sh.q);
      F.sh.up = h.sh.up;
      S.pp.copy(S.p);
      S.pq.copy(S.q);
      S.p.set(...h.S.p);
      S.q.set(...h.S.q);
      F.parts = {};
    });
    this.crew.length = head.crew.length;
    for (const p of this.parts) if (p.owner === 'F' && this.crew[p.fi]) this.crew[p.fi].F.parts[p.role] = p;
    // the giant
    Object.assign(this.M, {
      alive: head.M.alive,
      hp: head.M.hp,
      full: head.M.full,
      body: this.byId.get(head.M.body) || this.M.body,
    });
    this.M.pos.set(...head.M.pos);
    // the robots: the living are listed; the rest are corpses or gone
    for (const z of this.mobMap.values()) z.alive = false;
    this.mobs = head.mobs.map(h => {
      const z = this.mob(h.id);
      z.alive = h.alive;
      z.eye = h.eye;
      z.pos.set(...h.pos);
      if (h.parts) z.list = h.parts;
      z.parts = {};
      for (const [k, id] of z.list || []) if (this.byId.get(id)) z.parts[k] = this.byId.get(id);
      return z;
    });
    // bolts and mines keep their place from the last message, so they can be drawn moving between the two
    const lastBolt = new Map(this.bolts.map(b => [b.id, b])),
      lastMine = new Map(this.mines.map(m => [m.id, m])),
      gap = head.t - this.t1;
    this.bolts = head.bolts.map(([id, by, x, y, z, vx, vy, vz, t]) => {
      const p = new V3(x, y, z),
        v = new V3(vx, vy, vz),
        old = lastBolt.get(id);
      return { id, by, p, v, t, pp: old && id ? old.p : p.clone().addScaledVector(v, -Math.max(0, Math.min(gap, t))) };
    });
    this.mines = head.mines.map(([id, by, x, y, z, t, fuse, stuck, nx, ny, nz]) => {
      const p = new V3(x, y, z),
        old = lastMine.get(id);
      return {
        id,
        by,
        p,
        pp: old ? old.p : p.clone(),
        t,
        fuse,
        ground: !!stuck,
        part: null,
        n: nx === undefined ? null : new V3(nx, ny, nz),
      };
    });
    this.cfg = head.cfg;
    if (head.cfg.map !== this.mapName) {
      this.mapName = head.cfg.map;
      this.map = mapNamed(head.cfg.map);
      this.machines = this.map ? this.map.machines : new Map();
    }
    if (this.map)
      for (const d of this.map.doors) if (d.lock) this.map.setLocked(d.id, (head.shut || []).includes(d.id));
    if (head.sys) {
      (this.systems ||= new Systems()).load(head.sys);
      this.systems.events.length = 0; // what happened arrives as the host's 'sys' events instead
    } else this.systems = null;
    this.me = head.me;
    this.t0 = this.ready ? this.t1 : head.t;
    this.t1 = head.t;
    this.time = this.t0;
    if (this.crew[this.me]) this.bind(this.crew[this.me]);
    for (const e of head.ev) this.events.push(revive(e));
    this.ready = true;
  }
}

// Events travel as JSON: turn {x, y, z} back into vectors.
function revive(v) {
  if (Array.isArray(v)) return v.map(revive);
  if (v && typeof v === 'object') {
    const k = Object.keys(v);
    if (k.length === 3 && 'x' in v && 'y' in v && 'z' in v) return new V3(v.x, v.y, v.z);
    for (const key of k) v[key] = revive(v[key]);
  }
  return v;
}
