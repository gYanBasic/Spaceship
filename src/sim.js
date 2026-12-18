// The whole fight, with no rendering. Nothing here scripts an outcome: attacks are forces and intentions, and whatever meets, meets.
import RAPIER from '@dimforge/rapier3d-compat';
import { V3, UP, Z, clamp, yawDir, toV } from './math.js';
import { V, TOUGH } from './voxels.js';
import { DT, GROUP, groups, Part } from './core.js';
import { MonsterMixin, HULL_KG, HULL_I } from './monster.js';
import { FighterMixin } from './fighter.js';
import { ContactMixin } from './contact.js';
import { ArmsMixin, ARMS, HARM } from './arms.js';
import { MobsMixin } from './zombies.js';
import { MinesMixin } from './mines.js';
import { mapNamed } from './map.js';
import { ShipMixin } from './ship.js';
import { deepSolids, deepStart } from './deep.js';
import { hallSolids, hallStart } from './hall.js';

// Places with ground at any height, each its solids and where a fighter starts; the giant waits in a pen far off.
export const PLACES = {
  deep: { solids: deepSolids, start: deepStart, pen: 75 }, // a pit 24 m deep with a spiral ramp (src/deep.js)
  hall: { solids: hallSolids, start: hallStart, pen: 420 }, // the great hall, a look test after reference #49 (src/hall.js)
};
export { DT };

export const DEFAULTS = {
  reaction: 0.12, // seconds before the fighter notices a limb coming
  heat: 1.0, // plasma heat: how cheaply cubes melt
  swordMass: 7, // kg
  force: 1.0, // body weight behind the slam and the shield bash
  footing: 1.0, // grip and balance of the fighter
  limbMass: 1.0, // monster limb weight, multiplier
  toughness: 1.0, // monster armour, multiplier
  speed: 1.0, // how hard the monster swings
  poise: 1.0, // how hard the monster is to move or stagger
  life: 1.0, // monster health, multiplier
  stroke: 'auto', // auto | across | down: which way the sword swings
  mobs: 0, // how many small robots to keep in the arena (the page starts with 6)
  foe: 'any', // any | tail | claw | wing | leg | swat | none
  players: 1, // fighters in the arena; each is driven by its own player
  gravity: 1, // gravity as a multiple of normal (in the ship the engine throttle sets it instead)
  map: 'arena', // arena: the open disc of the first demo | ship: the rooms, doors and machines in data/rooms.json | deep: a pit 24 m deep with a spiral ramp (src/deep.js) | hall: the great hall (src/hall.js)
};
export const ready = () => RAPIER.init();

const DRAG = 1.5; // speed energy a blade loses per cube it pushes aside
const HEFT = { pelvis: 0.28, torso: 0.1, thigh: 0.32, shin: 0.07, foot: 0.03, uarm: 0.1, farm: 0.045, head: 0.05 }; // a limp body swings naturally when its limbs get lighter toward the ends

export class Sim {
  constructor(cfg = {}) {
    this.cfg = { ...DEFAULTS, ...cfg };
    this.events = [];
    this.reset();
  }
  reset() {
    if (this.world) this.world.free();
    const w = (this.world = new RAPIER.World({ x: 0, y: -9.81, z: 0 }));
    w.timestep = DT;
    w.numSolverIterations = 8;
    this.time = 0;
    this.lid = null;
    this.gNow = 1; // the gravity in force, as a multiple of normal: see pull()
    this.parts = new Set();
    this.byCol = new Map();
    this.events.length = 0;
    this.arm = this.arm || this.cfg.arm || 'sword';
    this.bolts = [];
    this.mines = [];
    this.waves = [];
    this.finish = null;
    this.solidAt = 0;
    this.hang = null;
    this.log = {
      cut: 0,
      severed: [],
      plan: [],
      met: [],
      shield: [],
      contest: [],
      shove: [],
      fell: false,
      shock: 0,
      disarmed: false,
      stagger: 0,
      toppled: 0,
      sprung: 0,
      pushed: 0,
      tilt: 0,
      down: false,
    };
    this.place = PLACES[this.cfg.map] || null; // a place with ground at any height (the deep room, the great hall)
    this.deep = !!this.place;
    const pen = this.place ? this.place.pen : 0;
    this.ground = w.createCollider(
      RAPIER.ColliderDesc.cuboid(80, 20, 80)
        .setTranslation(this.deep ? pen + 55 : 0, -20, 0) // such a place has its own floors; this one is the giant's pen
        .setFriction(0.9)
        .setCollisionGroups(groups(GROUP.ground, 0xffff)),
      w.createRigidBody(RAPIER.RigidBodyDesc.fixed()),
    );
    // the ship: walls and machines are fixed bodies in the ground group, so everything that meets the floor meets them too
    this.statics = new Set();
    this.machines = new Map();
    this.map = this.deep ? null : mapNamed(this.cfg.map);
    this.systems = null;
    if (this.deep) {
      this.buildDeep();
      this.makeMonster(new V3(pen, 0, 0), -Math.PI / 2);
    } else if (this.map) {
      this.buildMap();
      this.makeShip();
      const s = this.map.rooms.flatMap(r => r.giant)[0] || { x: 0, z: 0, yaw: 0 };
      this.makeMonster(new V3(s.x, 0, s.z), s.yaw);
    } else this.makeMonster();
    this.crew = [];
    const n = Math.max(1, this.cfg.players | 0);
    for (let i = 0; i < n; i++) {
      this.makeFighter(i, n);
      this.F.aim.set(0, 0, 0);
      this.crew.push({ i, F: this.F, S: this.S });
    }
    this.me = Math.min(this.me || 0, n - 1);
    this.bind(this.crew[0]);
    this.poseMonster();
    this.makeMobs();
    for (const p of this.parts) p.save();
    this.bind(this.crew[this.me]);
  }
  emit(type, o) {
    this.events.push({ type, who: this.who, ...o });
  }

  // ================================================================ the ship's rooms (only when cfg.map is not 'arena')
  // Walls and machines become fixed boxes. Machines are unbreakable placeholders for now, each kept by id in sim.machines.
  buildMap() {
    this.fixedBody = this.world.createRigidBody(RAPIER.RigidBodyDesc.fixed());
    this.doorCols = new Map();
    for (const b of this.map.walls) this.box(b);
    for (const m of this.map.machines.values()) this.machines.set(m.id, { ...m, col: this.box(m.box) });
    for (const m of this.map.props) this.box(m.box);
    for (const d of this.map.doors) if (d.locked) this.doorCols.set(d.id, this.box(d.box));
    // ceilings: never drawn (the camera looks in from above), but in weak gravity a jump or a loose piece meets them.
    // The giant passes through them: it is taller than some rooms, and its walking was made without roofs.
    const roof = 0xffff & ~(GROUP.monster | GROUP.limb);
    for (const r of this.map.rooms)
      this.box({ x0: r.x0, x1: r.x1, z0: r.z0, z1: r.z1, y0: r.height, y1: r.height + 1 }, roof);
    for (const d of this.map.doors) {
      const [a, b] = d.rooms,
        lo = Math.min(a.height, b.height);
      this.box(
        { x0: d.rect[0], z0: d.rect[1], x1: d.rect[2], z1: d.rect[3], y0: lo, y1: Math.max(a.height, b.height) + 1 },
        roof,
      );
    }
  }
  // The deep room (cfg.map 'deep'): every solid of src/deep.js as a fixed box, turned as it says; and a walled pen far
  // away for the giant, which has not learned heights yet.
  buildDeep() {
    const fixed = (this.fixedBody = this.world.createRigidBody(RAPIER.RigidBodyDesc.fixed()));
    this.deepSolids = this.place.solids();
    for (const b of this.deepSolids) {
      const [x, y, z, w] = b.q,
        c = this.world.createCollider(
          RAPIER.ColliderDesc.cuboid(...b.h)
            .setTranslation(...b.c)
            .setRotation({ x, y, z, w })
            .setFriction(0.3)
            .setCollisionGroups(groups(GROUP.ground, 0xffff)),
          fixed,
        );
      this.statics.add(c.handle);
    }
    const p = this.place.pen;
    for (const [x0, x1, z0, z1] of [
      [p - 20, p + 20, -21, -20],
      [p - 20, p + 20, 20, 21],
      [p - 21, p - 20, -21, 21],
      [p + 20, p + 21, -21, 21],
    ])
      this.box({ x0, x1, z0, z1, y0: 0, y1: 8 });
  }
  // The height of the ground under (x, z), looking down from y: the highest floor, ramp or stone below that point.
  // Off every floor (only possible in the deep room) it is far below.
  groundAt(x, z, y) {
    if (!this.deep) return 0;
    const ray = new RAPIER.Ray({ x, y, z }, { x: 0, y: -1, z: 0 }),
      hit = this.world.castRay(ray, 400, true, undefined, groups(0xffff, GROUP.ground));
    return hit ? y - hit.timeOfImpact : -400;
  }
  // The first solid along a line (a unit direction, up to len metres): the ship's walls, machines and shut doors, or the
  // deep room's floors, ramp and walls. { t, p, n, box } or null; nothing in the arena (its floor is handled apart).
  solidRay(from, dir, len) {
    if (this.map) return this.map.ray(from, dir, len);
    if (!this.deep) return null;
    const hit = this.world.castRayAndGetNormal(
      new RAPIER.Ray(from, dir),
      len,
      true,
      undefined,
      groups(0xffff, GROUP.ground),
    );
    if (!hit) return null;
    return {
      t: hit.timeOfImpact,
      p: from.clone().addScaledVector(dir, hit.timeOfImpact),
      n: toV(hit.normal),
      box: null,
    };
  }
  // one fixed box in the ground group: { x0, x1, y0, y1, z0, z1 }
  box(b, hits = 0xffff) {
    const c = this.world.createCollider(
      RAPIER.ColliderDesc.cuboid((b.x1 - b.x0) / 2, (b.y1 - b.y0) / 2, (b.z1 - b.z0) / 2)
        .setTranslation((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, (b.z0 + b.z1) / 2)
        .setFriction(0.3)
        .setCollisionGroups(groups(GROUP.ground, hits)),
      this.fixedBody,
    );
    this.statics.add(c.handle);
    return c;
  }
  // A locked door is a solid slab until opened. lock / unlock shut and open it; ship.js decides when (its lock machine stops working, or the door is forced).
  lock(id) {
    const d = this.map && this.map.doors.find(d => d.id === id);
    if (!d || !d.lock || d.locked) return false;
    this.map.setLocked(id, true);
    this.doorCols.set(id, this.box(d.box));
    this.emit('door', { id, locked: true, p: d.at.clone() });
    return true;
  }
  unlock(id) {
    const d = this.map && this.map.doors.find(d => d.id === id);
    if (!d || !d.locked) return false;
    this.map.setLocked(id, false);
    const c = this.doorCols.get(id);
    this.statics.delete(c.handle);
    this.world.removeCollider(c, true);
    this.doorCols.delete(id);
    this.emit('door', { id, locked: false, p: d.at.clone() });
    return true;
  }
  // Gravity: the engine throttle's strength in the ship, the gravity setting in the arena. Everything with a body falls by the
  // world's gravity; the giant's legs and the mines' flight read gNow.
  pull() {
    const g = this.systems ? this.systems.node('throttle').strength : this.cfg.gravity;
    if (g === this.gNow) return;
    this.gNow = g;
    this.world.gravity = { x: 0, y: -9.81 * g, z: 0 };
    if (!this.map && g < 1 && !this.lid) {
      this.lid = this.world.createCollider(
        RAPIER.ColliderDesc.cuboid(80, 1, 80).setTranslation(0, 13, 0).setCollisionGroups(groups(GROUP.ground, 0xffff)),
        this.ground.parent(),
      ); // the arena's roof, 12 m up, so nothing floats away for good
    }
  }
  // Asks for a gravity (multiple of normal): in the ship by setting the engine throttle, which the field follows at its own
  // rate (a broken throttle is stuck); in the arena at once.
  setGravity(g) {
    if (this.systems) this.systems.set('throttle', 'level', g);
    else this.cfg.gravity = Math.max(0, g);
  }
  gravityWanted() {
    return this.systems ? this.systems.node('throttle').level : this.cfg.gravity;
  }
  roomAt(x, z) {
    return this.map ? this.map.roomAt(x, z) : null;
  }
  // The next point to walk toward on the way from `from` to `to` (straight there in the arena).
  // o: the walker's radius, or { r, keys }: keys (door ids or lock nodes) let it be routed through those locked doors.
  route(from, to, o = 0.4) {
    return this.map ? this.map.route(from, to, o).p : to.clone().setY(0);
  }
  // Where a giant comes in: the map's first giant spot well away from every fighter, or else the farthest one.
  giantSpot() {
    const spots = this.map.rooms.flatMap(r => r.giant);
    let best = spots[0],
      bd = -1;
    for (const s of spots) {
      const d = Math.min(...this.crew.map(c => Math.hypot(c.F.pos.x - s.x, c.F.pos.z - s.z)));
      if (d > 9) return s;
      if (d > bd) {
        bd = d;
        best = s;
      }
    }
    return best;
  }

  // ================================================================ more than one fighter
  // Fighter code works on this.F and this.S. With several fighters, the one being handled is bound to those names first.
  bind(c) {
    this.F = c.F;
    this.S = c.S;
    this.arm = c.F.arm;
    this.who = c.i;
    return c;
  }
  // The standing fighter nearest to something that hunts (the giant, a robot). It keeps its quarry unless another is clearly nearer,
  // and never lets go of one it is holding.
  foeOf(o) {
    const cs = this.crew;
    if (cs.length === 1) return cs[0];
    const cur = cs[o.foe] || null,
      far = c => Math.hypot(c.F.pos.x - o.pos.x, c.F.pos.z - o.pos.z);
    if (cur && o.grab > 0) return cur;
    let best = null,
      bd = 1e9;
    for (const c of cs)
      if (c.F.up && far(c) < bd) {
        bd = far(c);
        best = c;
      }
    if (!best) return cur || cs[0];
    if (cur && cur !== best && cur.F.up && far(cur) < bd + 3) best = cur;
    o.foe = best.i;
    return best;
  }

  density(p) {
    if (p.dens) return p.dens;
    return (
      (p.owner === 'F' || p.owner === 'Z'
        ? (HEFT[p.role.replace(/[LR]$/, '')] || 0.085) * (p.owner === 'Z' ? 0.75 : 1)
        : 0.00825) * (p.limb || p.limbish ? this.cfg.limbMass : 1)
    );
  }
  bodyFor(p, me, hits, lin, ang) {
    const d = RAPIER.RigidBodyDesc.dynamic()
      .setTranslation(p.p.x, p.p.y, p.p.z)
      .setRotation(p.q)
      .setLinearDamping(0.15)
      .setAngularDamping(0.6);
    if (lin) d.setLinvel(lin.x, lin.y, lin.z);
    if (ang) d.setAngvel(ang);
    const rb = this.world.createRigidBody(d);
    p.me = me;
    p.hits = hits;
    this.fitCollider(p, rb);
    return rb;
  }
  fitCollider(p, rb = p.rb) {
    if (p.col) {
      this.byCol.delete(p.col.handle);
      this.world.removeCollider(p.col, true);
      p.col = null;
    }
    const { half, mid } = p.b,
      h = half.map(x => Math.max(0.04, x - 0.01));
    p.mass = Math.max(0.3, p.grid.count * this.density(p));
    p.inertia = p.mass * (half[0] ** 2 + half[1] ** 2 + half[2] ** 2) * 0.22 + 0.01;
    {
      const [x, y, z] = h.map(v => (v * v) / 3);
      p.about = [y + z, x + z, x + y].map(v => v * p.mass);
    } // how hard it is to turn, per axis
    p.col = this.world.createCollider(
      RAPIER.ColliderDesc.cuboid(h[0], h[1], h[2])
        .setTranslation(...mid)
        .setMass(p.mass)
        .setFriction(0.5)
        .setRestitution(0.15)
        .setCollisionGroups(groups(p.me, p.hits)),
      rb,
    );
    this.byCol.set(p.col.handle, p);
  }

  // ================================================================ where blade meets robot
  blade(p, q) {
    const d = Z.clone().applyQuaternion(q),
      [a, b] = ARMS[this.F.arm].ends;
    return [p.clone().addScaledVector(d, a), p.clone().addScaledVector(d, b)];
  }
  cutPass() {
    const S = this.S,
      F = this.F;
    if (F.grip < 0 || ARMS[F.arm].hip) return;
    if (F.arm === 'mallet') return this.malletPass();
    const a = this.blade(S.pp, S.pq),
      b = this.blade(S.p, S.q),
      live = this.striking();
    let touching = false;
    this.bladeMobs(a, b, live);
    for (const p of [...this.parts]) {
      if (p.owner === 'F' || !this.parts.has(p) || (p.z && p.z.alive && !p.gone)) continue;
      const r = p.rad + 1.1;
      if (p.p.distanceToSquared(S.p) > r * r) continue;
      if (live ? this.cutPart(p, a, b) : this.brushes(p, b)) touching = true;
    }
    if (touching) {
      if (live) F.contact = 0.12;
      else {
        F.brushed = (F.brushed || 0) + 1;
        F.tuck = 0.3;
      }
    }
  }
  // The blade only bites during a strike the player asked for. Otherwise it is carried, and tucked away from whatever it would touch.
  striking() {
    const F = this.F;
    return (
      F.up &&
      F.grip >= 1 &&
      (F.mode === 'swing' ||
        F.mode === 'chop' ||
        (F.mode === 'leap' && !!F.fell) ||
        (F.mode === 'thrust' && F.jab > 0.2) ||
        (F.mode === 'recover' && F.t < 0.05 && F.struck))
    );
  }
  brushes(part, [A, B]) {
    const g = part.grid,
      iq = part.q.clone().invert();
    for (let i = 0; i <= 8; i++) {
      const o = A.clone()
          .lerp(B, i / 8)
          .sub(part.p)
          .applyQuaternion(iq)
          .divideScalar(V),
        x = Math.floor(o.x + g.ox),
        y = Math.floor(o.y + g.oy),
        z = Math.floor(o.z + g.oz);
      for (let k = -1; k <= 1; k++) if (g.get(x + k, y, z) || g.get(x, y, z + k)) return true;
    }
    return false;
  }
  cutPart(part, w0, w1) {
    const g = part.grid,
      S = this.S,
      F = this.F,
      m0 = this.M,
      c = this.cfg,
      iq0 = part.pq.clone().invert(),
      iq1 = part.q.clone().invert(),
      loc = (v, p, q) => {
        const o = v.clone().sub(p).applyQuaternion(q).divideScalar(V);
        o.x += g.ox;
        o.y += g.oy;
        o.z += g.oz;
        return o;
      };
    const A0 = loc(w0[0], part.pp, iq0),
      B0 = loc(w0[1], part.pp, iq0),
      A1 = loc(w1[0], part.p, iq1),
      B1 = loc(w1[1], part.p, iq1),
      n = clamp(Math.ceil(Math.max(A0.distanceTo(A1), B0.distanceTo(B1)) / 0.6), 1, 14),
      R = 0.72,
      R2 = R * R;
    let st = null,
      used = 0,
      deep = 0;
    const melted = [],
      A = new V3(),
      D = new V3(),
      unit =
        (85 / (0.25 + 0.75 * Math.max(0.02, c.heat))) *
        c.toughness *
        (part.limb ? (part.limb.kind === 'leg' ? 3.6 : 1) : part.role === 'head' ? 2 : part.role === 'body' ? 2 : 1);
    for (let s = 1; s <= n; s++) {
      A.lerpVectors(A0, A1, s / n);
      D.lerpVectors(B0, B1, s / n).sub(A);
      const L2 = D.lengthSq(),
        lo = k => Math.max(0, Math.floor(Math.min(A[k], A[k] + D[k]) - R)),
        hi = (k, m) => Math.min(m - 1, Math.floor(Math.max(A[k], A[k] + D[k]) + R)),
        x0 = lo('x'),
        x1 = hi('x', g.nx),
        y0 = lo('y'),
        y1 = hi('y', g.ny),
        z0 = lo('z'),
        z1 = hi('z', g.nz);
      for (let z = z0; z <= z1; z++)
        for (let y = y0; y <= y1; y++)
          for (let x = x0; x <= x1; x++) {
            const i = g.i(x, y, z),
              m = g.mat[i];
            if (!m || g.parted[i]) continue;
            const px = x + 0.5 - A.x,
              py = y + 0.5 - A.y,
              pz = z + 0.5 - A.z,
              t = clamp((px * D.x + py * D.y + pz * D.z) / L2, 0, 1),
              ex = D.x * t - px,
              ey = D.y * t - py,
              ez = D.z * t - pz;
            if (ex * ex + ey * ey + ez * ez > R2) continue;
            if (!st) st = this.meeting(part, part.world(new V3(g.lx(x), g.ly(y), g.lz(z))));
            const cost = unit * TOUGH[m] - g.dmg[i],
              left = st.E - used;
            if (left >= cost) {
              used += cost;
              g.set(x, y, z, 0);
              melted.push([x, y, z]);
              continue;
            }
            // The armour gives way but is not destroyed: it closes again behind the blade. Every cube pushed aside costs the blade some speed.
            used += Math.min(Math.max(0, left), DRAG * Math.sqrt(TOUGH[m]));
            g.dmg[i] += st.E * 0.005;
            g.part(i, this.time + 0.45 + Math.random() * 0.5);
            deep++;
          }
    }
    if (!st) return false;
    const what = part.attached
        ? part.limb.kind === 'leg' && m0.act && m0.act.kind === 'leg' && m0.act.limb === part.limb
          ? 'raised leg'
          : part.limb.name
        : part.limb || part.role === 'chunk'
          ? 'debris'
          : part.role,
      slam = F.mode === 'thrust';
    if (!F.met && st.s > 4 && ['swing', 'chop', 'thrust'].includes(F.mode) && what !== 'debris') {
      F.met = true;
      this.log.met.push(F.mode + ' ' + what);
      this.emit('meet', { what, mode: F.mode, p: st.p });
      if (part.owner === 'M')
        this.hurt(
          (HARM[F.mode] || 3) * (slam ? Math.sqrt(c.force) : 1),
          slam
            ? { kind: 'pierce', at: st.p, dir: F.course.clone().setY(0).normalize(), size: 0.5 }
            : { kind: 'cut', at: st.p, dir: st.dir, over: F.over || F.mode !== 'swing' },
        );
    } // run through: a hole
    // Energy spent melting comes out of the meeting speed; both sides feel that same impulse.
    const after = Math.sqrt(Math.max(0, st.s * st.s - (2 * used) / st.m)),
      J = st.m * (st.s - after),
      j = st.dir.clone().multiplyScalar(J);
    const share = st.share / (S.mass + st.share);
    (part.rb || m0.root).applyImpulseAtPoint(j, st.p, true);
    this.struck(part, J);
    S.rb.applyImpulseAtPoint(j.clone().multiplyScalar(share - 1), st.p, true);
    if (share && F.up) {
      F.root.applyImpulse(j.clone().multiplyScalar(-share), true);
      const push = (J * share) / F.kg;
      F.jar += push;
      if (slam && what !== 'debris' && push > 0.05) {
        if (!F.clash) F.clash = { mode: 'thrust', what, J: 0 };
        F.clash.J += J * share;
        if (push > (F.clash.top || 0)) {
          F.clash.top = push;
          F.clash.what = what;
        }
        F.quiet = 0;
      }
    }
    if (melted.length) {
      this.log.cut += melted.length;
      for (const [x, y, z] of melted)
        for (let dz = -1; dz <= 1; dz++)
          for (let dy = -1; dy <= 1; dy++)
            for (let dx = -1; dx <= 1; dx++)
              if (g.get(x + dx, y + dy, z + dz)) {
                const i = g.i(x + dx, y + dy, z + dz);
                g.heat[i] = Math.max(g.heat[i], this.time - (dx * dx + dy * dy + dz * dz > 1 ? 0.5 : 0));
              }
      this.emit('melt', {
        pts: melted.map(([x, y, z]) => part.world(new V3(g.lx(x), g.ly(y), g.lz(z)))),
        v: st.v,
        dir: st.dir.clone(),
        s: st.s,
      });
      this.settle(part, what);
    } else if (deep) part.version++;
    if (deep) {
      if (st.s > 2.5)
        for (let k = 0; k < 3; k++) this.emit('melt', { pts: [st.p.clone()], v: st.v, dir: st.dir.clone(), s: st.s });
    }
    if (st.s > 4) this.emit(deep > 12 ? 'clang' : 'slice', { p: st.p, dir: st.dir.clone(), s: st.s, J, what });
    if (slam && deep && what !== 'debris') this.drivenHome(F.kg * Math.hypot(F.course.length(), 9), F.course, st.p);
    if (slam && deep && F.jar > 2.6 * Math.sqrt(this.cfg.force) && what !== 'debris') {
      this.log.contest.push('thrust stopped by ' + what);
      this.emit('stopped', { mode: 'thrust', what, p: st.p, J });
      F.root.setLinvel(toV(F.root.linvel()).multiplyScalar(0.2), true);
      F.mode = 'recover';
      F.t = 0;
      F.rest = -1;
      F.struck = true;
      F.flat = false;
    }
    return true; // buried in something too big to go through
  }
  meeting(part, p) {
    // relative motion and effective mass where the blade touches a part
    const S = this.S,
      F = this.F,
      d = Z.clone().applyQuaternion(S.q),
      rs = p.clone().sub(toV(S.rb.worldCom())),
      vs = toV(S.rb.angvel()).cross(rs).add(toV(S.rb.linvel())),
      rb = part.rb || this.M.root,
      rr = p.clone().sub(toV(rb.worldCom()));
    const vp = toV(rb.angvel()).cross(rr).add(toV(rb.linvel())),
      rel = vs.clone().sub(vp),
      perp = F.mode === 'thrust' ? rel.clone() : rel.clone().addScaledVector(d, -rel.dot(d)),
      s = perp.length(),
      dir = s > 1e-3 ? perp.divideScalar(s) : UP.clone();
    const share = F.mode === 'thrust' ? 26 * this.cfg.force : 0,
      k = 1 / (S.mass + share) + (rs.clone().cross(dir).lengthSq() / S.I) * (share ? 0.12 : 1); // in a slam the arms are locked and the body falls behind the blade
    const f = part.attached ? 2.2 : 1,
      M = part.rb ? part.mass * f : HULL_KG,
      I = part.rb ? part.inertia * f : HULL_I,
      m = 1 / (k + 1 / M + rr.clone().cross(dir).lengthSq() / I);
    return { p, rel, s, dir, m, share, E: (share ? 0.16 : F.mode === 'swing' ? 0.5 : 0.8) * m * s * s, v: vp }; // an attached segment drags its neighbours along
  }

  heal() {
    // the monster's body closes its own wounds; dead or severed parts stay open
    const m = this.M;
    for (const p of this.parts)
      if (p.grid.wounds.length && m.alive && p.owner === 'M' && (!p.limb || p.attached) && p.grid.mend(this.time))
        p.version++;
  }
  // After cubes are gone: what is still holding on to what?
  settle(part, what) {
    const g = part.grid,
      m = this.M;
    if (part.limb) {
      const n = new Array(g.nz).fill(0);
      g.each((x, y, z) => n[z]++);
      for (let z = 0; z < g.nz; z++)
        if (n[z] > 0 && n[z] < part.full[z] * clamp(0.3 * Math.sqrt(this.cfg.limbMass), 0.2, 0.6))
          for (let y = 0; y < g.ny; y++) for (let x = 0; x < g.nx; x++) if (g.get(x, y, z)) g.set(x, y, z, 0);
    } // a sliver cannot carry a swinging limb: it tears
    if (g.count === 0) return this.drop(part, what);
    const { label, sizes } = g.components(),
      v = this.velOf(part),
      biggest = sizes.indexOf(Math.max(...sizes)),
      near = (x, y, z, d) => {
        const i = g.nearest(x, y, z, d);
        return i < 0 ? -1 : label[i];
      };
    if (part.limb) {
      const next = part.next && part.next.joint ? part.next : null;
      let keep = near(0, 0, 0.04, 0.2);
      const far = next ? near(0, 0, part.len - 0.04, 0.2) : -1;
      if (next && (far !== keep || far < 0)) {
        this.unlink(next);
        this.sever(next, what);
      }
      const regrip = next && !next.joint && far >= 0;
      if (keep < 0) {
        if (part.joint) this.unlink(part);
        this.sever(part, what);
        keep = far >= 0 ? far : biggest;
      } else if (part.attached && !next && sizes.some((x, i) => i !== keep && x > 190)) {
        this.log.severed.push(what);
        this.emit('sever', { p: part.p.clone(), what });
      }
      for (let id = 0; id < sizes.length; id++)
        if (id !== keep) {
          const b = this.breakOff(part, label, id, sizes[id], v);
          if (b && id === far && regrip) {
            b.limb = part.limb;
            b.rest = part.rest;
            b.len = part.len;
            b.full = part.full;
            b.attached = false;
            this.link(b, next);
          }
        }
      if (regrip && keep === far) this.link(part, next);
      part.refresh();
      this.fitCollider(part);
      return;
    }
    const keep = part.rb || part.role === 'body' ? biggest : near(0, 0, 0.05, 0.6);
    for (let id = 0; id < sizes.length; id++) if (id !== keep) this.breakOff(part, label, id, sizes[id], v);
    if (keep < 0) {
      part.on = false;
      this.parts.delete(part);
      this.log.severed.push(part.role);
      this.emit('sever', { p: part.p.clone(), what: part.role });
      if (part.role === 'head') this.killMonster();
      return;
    } // came off its mount entirely
    part.refresh();
    if (part.rb) this.fitCollider(part);
    if (part === m.body && m.alive && g.count < part.start * 0.7) this.killMonster();
  }
  velOf(part) {
    const rb = part.rb || (part.z && part.z.root) || this.M.root;
    return { l: toV(rb.linvel()), a: toV(rb.angvel()), c: toV(rb.worldCom()) };
  }
  breakOff(part, label, id, size, v) {
    const g = part.grid.extract(label, id);
    if (size < 24) {
      const pts = [];
      g.each((x, y, z) => pts.push(part.world(new V3(g.lx(x), g.ly(y), g.lz(z)))));
      this.emit('melt', { pts, v: v.l.clone(), dir: UP.clone(), s: 3 });
      return null;
    }
    const n = new Part(g, 'D', 'chunk');
    n.p.copy(part.p);
    n.q.copy(part.q);
    n.pp.copy(part.pp);
    n.pq.copy(part.pq);
    n.limbish = !!part.limb || part.limbish;
    const mid = n.world(new V3(...n.b.mid));
    n.rb = this.bodyFor(
      n,
      GROUP.debris,
      GROUP.ground | GROUP.fighter | GROUP.rag | GROUP.debris,
      v.l.clone().add(v.a.clone().cross(mid.sub(v.c))),
      v.a,
    );
    this.parts.add(n);
    return n;
  }
  unlink(s) {
    if (s.joint) this.world.removeImpulseJoint(s.joint, true);
    s.joint = null;
    if (s.prev) s.prev.next = null;
    s.prev = null;
  }
  link(a, next) {
    next.joint = this.world.createImpulseJoint(
      RAPIER.JointData.spherical({ x: 0, y: 0, z: a.len }, { x: 0, y: 0, z: 0 }),
      a.rb,
      next.rb,
      true,
    );
    a.next = next;
    next.prev = a;
  }
  sever(first, what) {
    let any = false;
    for (let s = first; s; s = s.next)
      if (s.attached) {
        this.loosen(s);
        any = true;
      }
    if (any) {
      this.log.severed.push(what);
      this.emit('sever', { p: first.p.clone(), what });
    }
  } // past the cut nothing obeys the monster, but it keeps its speed
  drop(part, what) {
    if (part.next && part.next.joint) {
      const n = part.next;
      this.unlink(n);
      this.sever(n, what);
    }
    if (part.joint) this.unlink(part);
    if (part.rb) this.world.removeRigidBody(part.rb);
    part.rb = null;
    part.attached = false;
    part.on = false;
    this.parts.delete(part);
    if (part.limb) part.limb.segs = part.limb.segs.filter(s => s !== part);
  }

  // ================================================================ one tick
  step() {
    const crew = this.crew,
      each = fn => {
        for (const c of crew) {
          this.bind(c);
          fn(c.F, c.S, c.F.sh, c);
        }
      };
    this.time += DT;
    for (const c of crew) c.F.jar *= 0.985;
    for (const L of this.M.limbs) L.jolt = (L.jolt || 0) * 0.93;
    for (const p of this.parts) p.save();
    if ((this.tick = (this.tick || 0) + 1) % 8 === 0) this.heal();
    each((F, S, sh) => {
      S.pp.copy(S.p);
      S.pq.copy(S.q);
      sh.pp.copy(sh.p);
      sh.pq.copy(sh.q);
    });
    this.bind(this.foeOf(this.M));
    this.stepMonster();
    each(() => this.stepFighter());
    this.stepMobs();
    for (const p of this.parts)
      if (p.twitch > 0 && p.rb) {
        p.twitch -= DT;
        p.rb.applyTorqueImpulse({ x: 0, y: Math.sin(this.time * 31 + p.id) * p.inertia * p.twitch * 1.1, z: 0 }, true);
      } // cut wires keep firing for a moment
    for (const c of crew) c.before = toV(c.F.root.linvel());
    for (const p of this.parts)
      if (p.rb && p.attached) {
        const v = p.rb.linvel();
        (p.was ||= new V3()).set(v.x, v.y, v.z);
      }
    this.pull();
    const mv = this.M.root.linvel();
    (this.M.was ||= new V3()).set(mv.x, mv.y, mv.z); // how fast everything was going before it touched
    this.world.step();
    each((F, S, sh, c) => {
      if (F.up) this.contacts(c.before);
    });
    for (const p of this.parts)
      if (p.rb) {
        const t = p.rb.translation(),
          r = p.rb.rotation();
        p.p.set(t.x, t.y, t.z);
        p.q.set(r.x, r.y, r.z, r.w);
        if (!p.attached) {
          const v = toV(p.rb.linvel());
          if (v.length() > 16) p.rb.setLinvel(v.setLength(16), true);
        }
      }
    each((F, S, sh) => {
      S.p.copy(S.rb.translation());
      S.q.copy(S.rb.rotation());
      if (F.up) {
        const t = F.root.translation();
        F.pos.set(t.x, 0, t.z);
        F.air = this.deep ? t.y - 1.05 : Math.max(0, t.y - 1.05); // below 0 only in the deep room
        F.lift = F.air - F.gy;
        sh.p.copy(F.pos).addScaledVector(yawDir(sh.yaw), sh.dist);
        sh.p.y = sh.h + F.air;
      }
    });
    this.bind(this.foeOf(this.M));
    this.poseMonster();
    each(() => this.poseFighter());
    this.mobsAfter();
    each(() => this.cutPass());
    this.stepBolts();
    each(() => this.stepBeam());
    this.stepMines();
    each(() => this.strikeMachines());
    this.stepShip();
    if (this.finish) {
      this.bind(crew[this.finish.by] || crew[0]);
      this.finishNow();
    }
    this.settled();
    this.bind(crew[this.me] || crew[0]);
  }
}
Object.assign(Sim.prototype, MonsterMixin, FighterMixin, ContactMixin, ArmsMixin, MobsMixin, MinesMixin, ShipMixin);
