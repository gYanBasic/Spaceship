// The fighter. You give the intent (move, aim, attack); it works out how to carry that out when something gets in the way.
import RAPIER from '@dimforge/rapier3d-compat';
import {
  V3,
  Q4,
  UP,
  Z,
  X,
  clamp,
  wrap,
  yawDir,
  yawOf,
  toV,
  yawQ,
  turnX,
  approach,
  limit,
  frame,
  knee,
  follow,
} from './math.js';
import { fighterGrids } from './voxels.js';
import { Gait } from './gait.js';
import { SKELETON, ease as loosely } from './ragdoll.js';
import { DT, GROUP, groups, Part } from './core.js';
import { ARMS, HARM } from './arms.js';
import { deepStart } from './deep.js';

export const FIGHTER_KG = 105;
const STAND = 1.05,
  G = 28,
  REACH = 1.9,
  LEAP = 0.75,
  JUMP = 7.85, // m/s upward: about 1.1 m high at normal gravity, higher as gravity weakens
  DIVE = 6, // m/s downward from the booster, once a jump (Space again in the air)
  AIR = 9, // m/s² of steering in the air (suit thrusters): enough to aim a landing, not to fly
  RUN = 6.6;
const HITS = GROUP.limb | GROUP.monster | GROUP.debris | GROUP.mob;

const LEGS = {
  stride: v => 1.0 + 0.37 * v,
  plant: v => clamp(0.66 - 0.048 * v, 0.34, 0.62),
  lift: v => 0.12 + 0.04 * v,
  width: 0.27,
  narrow: 0.12,
  start: 0.6,
  full: 3,
  reach: 0.95,
  loose: 0.3,
  quick: 0.2,
  toe: 0.95,
  heel: 0.35,
  ball: 0.24,
  back: 0.12,
  sole: 0.135,
};

// The shape of a strike: draw back, gather for a beat, then speed builds all the way into the target and dies just past it.
const DRAW = 0.16,
  GATHER = 0.1,
  SLOW = 5,
  FAST = 24,
  BRAKE = 330,
  SETTLE = 0.13;
const ROOM = 1.35; // how much space a sword needs in front of the fighter to swing properly

export const FighterMixin = {
  makeFighter(i = 0, n = 1) {
    const w = this.world,
      g = fighterGrids(),
      starts = this.map ? this.map.rooms.flatMap(r => r.players) : this.deep ? [deepStart()] : [],
      at = starts.length ? starts[i % starts.length] : null, // in the ship: the map's start spots (all face north for now)
      z0 = at ? at.z : 8,
      x0 = at ? at.x + Math.floor(i / starts.length) * 0.8 : (i - (n - 1) / 2) * 2.4; // side by side, facing the giant
    const F = (this.F = {
      i,
      pos: new V3(x0, 0, z0),
      air: 0, // how high the body is carried above standing on y = 0 (below 0 only in the deep room)
      gy: 0, // the ground's height under the fighter
      lift: 0, // how high above that ground: in the air when more than a few cm,
      facing: Math.PI,
      faceV: 0,
      up: true,
      rest: -1,
      wish: new V3(),
      aim: new V3(),
      aimYaw: Math.PI,
      queued: null,
      hot: 0,
      mode: 'guard',
      t: 0,
      arm: this.arm,
      point: null,
      beam: null,
      shot: 0,
      gd: new V3(0, 0, -1),
      phi: Math.PI - 0.65,
      pitch: 0.85,
      h: 1.2,
      w: 0,
      dir: 1,
      end: 0,
      aimH: 1,
      leapId: 0,
      rolled: 0,
      kg: FIGHTER_KG,
      course: new V3(),
      clash: null,
      quiet: 1,
      load: 0,
      holding: false,
      spent: false,
      jar: 0,
      give: 1,
      after: 0,
      tuck: 0,
      tucked: 0,
      weight: 0,
      over: false,
      flat: true,
      mark: null,
      arc: 3,
      hum: false,
      eager: 0,
      shock: new V3(),
      lean: new V3(),
      contact: 0,
      coming: null,
      threat: null,
      plan: null,
      calm: 0,
      seen: 0,
      look: new V3(0, 1, 0),
      grip: 1,
      rise: 1,
      gait: new Gait(LEGS, new V3(x0, 0, z0), Math.PI),
      limbs: {},
      parts: {},
      joints: [],
      from: {},
      met: false,
      tw: 0,
      low: 0,
      sh: {
        yaw: Math.PI + 0.7,
        dist: 0.5,
        h: 1.0,
        p: new V3(),
        q: new Q4(),
        pp: new V3(),
        pq: new Q4(),
        hit: 0,
        hitAt: new V3(),
        up: false,
        strain: 0,
        broken: 0,
      },
    });
    F.root = w.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(x0, STAND, z0)
        .setCanSleep(false)
        .setGravityScale(G / 9.81)
        .lockRotations(),
    );
    const min = RAPIER.CoefficientCombineRule.Min;
    F.col = w.createCollider(
      RAPIER.ColliderDesc.capsule(0.75, 0.3)
        .setMass(FIGHTER_KG)
        .setFriction(0)
        .setFrictionCombineRule(min)
        .setRestitutionCombineRule(min)
        .setCollisionGroups(groups(GROUP.fighter, HITS | GROUP.ground)),
      F.root,
    );
    F.sh.col = w.createCollider(
      RAPIER.ColliderDesc.cuboid(0.42, 0.6, 0.05)
        .setDensity(0)
        .setFriction(0.1)
        .setFrictionCombineRule(min)
        .setRestitution(0.25)
        .setCollisionGroups(groups(GROUP.fighter, HITS)),
      F.root,
    );
    for (const k in g) {
      const p = new Part(g[k], 'F', k);
      p.fi = i;
      F.parts[k] = p;
      this.parts.add(p);
    }
    const m = F.arm === 'sword' ? this.cfg.swordMass : ARMS[F.arm].mass,
      S = (this.S = {
        kind: F.arm,
        mass: m,
        I: m * 0.26,
        p: new V3(),
        q: new Q4(),
        pp: new V3(),
        pq: new Q4(),
        tp: null,
        td: null,
      }),
      tgt = this.swordTarget();
    S.p.copy(tgt.com);
    S.q.setFromUnitVectors(Z, tgt.d);
    S.pp.copy(S.p);
    S.pq.copy(S.q);
    S.rb = w.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(S.p.x, S.p.y, S.p.z)
        .setRotation(S.q)
        .setGravityScale(0)
        .setCanSleep(false)
        .setAdditionalMassProperties(
          m,
          { x: 0, y: 0, z: 0 },
          { x: S.I, y: S.I, z: S.I * 0.3 },
          { x: 0, y: 0, z: 0, w: 1 },
        ),
    );
    S.col = w.createCollider(
      RAPIER.ColliderDesc.capsule(0.75, 0.05)
        .setRotation(turnX(Math.PI / 2))
        .setDensity(0)
        .setCollisionGroups(groups(GROUP.debris, 0)),
      S.rb,
    );
    this.moveShield(1);
    this.poseFighter();
    F.sh.pp.copy(F.sh.p);
    F.sh.pq.copy(F.sh.q);
  },
  // Player input: where to walk, where the mouse points, and which skill (attack | slam | bash | dodge).
  steer(wish, aim, block = false, holding = false, mark = null, point = null) {
    const F = this.F;
    F.mark = mark;
    F.point = point;
    F.holding = holding;
    F.wish.copy(wish);
    F.aim.copy(aim);
    F.block = block && ARMS[F.arm].skills.includes('block');
  },
  use(skill) {
    const F = this.F;
    if (F.arm === 'mines' && skill === 'bash') return this.detonate();
    if (F.up && ARMS[F.arm].skills.includes(skill)) F.queued = { skill, t: 0 };
  }, // E with mines sets them off at once, even from the ground // a weapon without that skill ignores the button

  // Across or down? Look at the thing being attacked: how much of it would each stroke pass through, and which stroke cuts across it instead of along it.
  // A tail lying on the ground, or an arm held out sideways: down. A leg, a body, anything standing: across.
  pickStroke() {
    const F = this.F,
      way = this.F.stroke || this.cfg.stroke; // each player can set their own
    if (way !== 'auto') return way === 'down';
    let p = F.mark;
    if (!p || !this.parts.has(p)) {
      let best = 1.5;
      p = null;
      for (const q of this.parts) {
        if (q.owner !== 'M' && !(q.z && q.z.alive)) continue;
        const c = q.world(new V3(...q.b.mid)),
          d = Math.hypot(c.x - F.aim.x, c.z - F.aim.z) + c.y * 0.05;
        if (d < best) {
          best = d;
          p = q;
        }
      }
    }
    if (!p) return false;
    if (p.z) return !!(p.z.crawl || p.z.rag); // a robot on its feet: across. One on the ground: down
    const g = p.grid,
      u = yawDir(F.aimYaw),
      side = yawDir(F.aimYaw + Math.PI / 2),
      step = Math.max(1, Math.round(Math.cbrt(g.mat.length / 500)));
    let across = 0,
      down = 0,
      low = 0,
      n = 0;
    for (let z = 0; z < g.nz; z += step)
      for (let y = 0; y < g.ny; y += step)
        for (let x = 0; x < g.nx; x += step) {
          if (!g.get(x, y, z)) continue;
          const w = p.world(new V3(g.lx(x), g.ly(y), g.lz(z))),
            d = w.clone().sub(F.pos).setY(0),
            r = d.length(),
            l = Math.abs(d.dot(side));
          n++;
          if (w.y < 0.75) low++;
          if (r > 2.9 || d.dot(u) < 0) continue;
          if (w.y > 0.8 && w.y < 1.5) across++;
          if (l < 0.35 && w.y < 2.4) down++;
        }
    if (!across && !down) return low > n * 0.6; // out of reach for now: judge by how it lies
    if (p.limb) {
      const a = Z.clone().applyQuaternion(p.q);
      across *= 1 - 0.8 * Math.abs(a.dot(side));
      down *= 1 - 0.8 * Math.abs(a.y);
    }
    return down > across * 1.6 + 1;
  },

  // Where to aim when told to hit a part: the nearest bit of it, a little inside its skin. Out of reach up there: the body standing below it.
  spotOn(p) {
    if (p.z) return (p.z.rag ? p.p.clone() : p.z.pos.clone()).setY(0);
    const F = this.F,
      m = this.M,
      low = p.world(new V3(...p.b.mid)).y < 3.4;
    if (!low || (p === m.body && m.down <= 0)) return m.pos.clone().setY(0);
    const g = p.grid,
      step = Math.max(1, Math.round(Math.cbrt(g.mat.length / 400))),
      all = [];
    let near = 1e9;
    for (let z = 0; z < g.nz; z += step)
      for (let y = 0; y < g.ny; y += step)
        for (let x = 0; x < g.nx; x += step)
          if (g.get(x, y, z)) {
            const w = p.world(new V3(g.lx(x), g.ly(y), g.lz(z)));
            if (w.y > 2.2) continue;
            const r = Math.hypot(w.x - F.pos.x, w.z - F.pos.z);
            all.push([w, r]);
            near = Math.min(near, r);
          }
    const c = new V3();
    let n = 0;
    for (const [w, r] of all)
      if (r < near + 0.45) {
        c.add(w);
        n++;
      }
    return n ? c.divideScalar(n).setY(0) : p.world(new V3(...p.b.mid)).setY(0);
  },

  swordTarget() {
    const A = ARMS[this.F.arm];
    if (A.hip && !this.blocking()) {
      // held at the hip, muzzle on whatever is being aimed at
      const F = this.F,
        on = F.hot > 0 || ['fire', 'charge', 'beam'].includes(F.mode),
        grip = F.pos.clone().addScaledVector(yawDir(F.facing - 0.8), 0.4);
      grip.y = 1.12 + F.air - F.low * 0.7;
      const d = on
          ? F.arm === 'mines'
            ? this.mineAim().sub(grip).setY(0).normalize().setY(0.3).normalize()
            : this.gunAim()
                .sub(grip.clone().setY(grip.y + 0.05))
                .normalize()
          : yawDir(F.facing + 0.95, 0.55).normalize(),
        off = wrap(yawOf(d) - F.facing);
      if (on && Math.abs(off) > 0.8)
        d.copy(
          yawDir(F.facing + clamp(off, -0.8, 0.8))
            .multiplyScalar(Math.hypot(d.x, d.z))
            .setY(d.y),
        );
      d.y = clamp(d.y, -0.75, 0.75);
      F.gd.lerp(d, F.mode === 'beam' ? 0.035 : 0.13).normalize();
      return { grip, d: F.gd.clone(), com: grip.clone().addScaledVector(F.gd, A.grip) };
    }
    const F = this.F;
    const th = clamp(wrap(F.phi - F.facing) * 0.6 - 0.12, -1.25, 1.1),
      grip = F.pos
        .clone()
        .addScaledVector(yawDir(F.facing + th + (-1.45 - th) * F.tucked), (A.hands > 1 ? 0.6 : 0.72) - F.tucked * 0.14),
      pitch = F.pitch + ((Math.cos(F.phi - F.facing) > 0 ? 1.85 : 1.3) - F.pitch) * F.tucked;
    grip.y = F.h + F.air; // carried upright by the right side, tip leaning back
    const d = yawDir(F.phi).multiplyScalar(Math.cos(pitch));
    d.y = Math.sin(pitch);
    const jab = F.mode === 'draw' ? -1 : F.mode === 'thrust' ? 1 : 0;
    F.jab = (F.jab || 0) + (jab - (F.jab || 0)) * (jab > 0 ? 0.4 : 0.25);
    F.jw = (F.jw || 0) + ((jab ? 1 : 0) - (F.jw || 0)) * 0.3; // a thrust: back by the right hip, then out at arm's length, point first
    if (F.jw > 0.01) {
      const u = yawDir(F.aimYaw),
        g = F.pos
          .clone()
          .addScaledVector(u, 0.5 + 0.5 * F.jab)
          .addScaledVector(yawDir(F.aimYaw - Math.PI / 2), 0.3 - 0.12 * Math.max(0, F.jab));
      const h = F.jabH || 1.2;
      g.y = clamp(h, 0.85, 1.45) + F.air - F.low * 0.3;
      grip.lerp(g, F.jw);
      d.lerp(u.setY(clamp((h - clamp(h, 0.85, 1.45)) / 1.8, -0.45, 0.35)).normalize(), F.jw).normalize();
    }
    return { grip, d, com: grip.clone().addScaledVector(d, A.grip) };
  },

  // Looking ahead. Any limb: where will it cross a spot I can reach, and when?
  foresee() {
    const F = this.F,
      m = this.M;
    let best = this.mobThreat();
    if (!m.alive) return best;
    const D = F.pos.clone().sub(m.pos).setY(0),
      dist = D.length(),
      aF = yawOf(D),
      spot = (sg, R) =>
        F.pos
          .clone()
          .addScaledVector(yawDir(aF + Math.PI), R * Math.cos(1.05))
          .addScaledVector(yawDir(aF + Math.PI / 2), -sg * R * Math.sin(1.05));
    for (const L of m.limbs) {
      const segs = L.all.filter(s => s.attached);
      if (!segs.length) continue;
      const info = segs.map(s => {
        const c = s.p.clone().addScaledVector(Z.clone().applyQuaternion(s.q), s.len * 0.5),
          v = toV(s.rb.linvel()),
          r = c.clone().sub(m.pos).setY(0);
        return { s, c, r: r.length(), a: yawOf(r), w: (r.z * v.x - r.x * v.z) / Math.max(0.3, r.lengthSq()) };
      });
      const w = info.reduce((t, i) => t + i.w, 0) / info.length;
      L.al = L.al * 0.85 + clamp((w - L.lw) / DT, -60, 60) * 0.15;
      L.lw = w;
      const a = m.act && m.act.limb === L ? m.act : null,
        last = info.at(-1);
      const sg = a ? a.dir : Math.sign(w) || 1;
      let T = null;
      if (a && a.eta > -0.12 && dist < 6.2) {
        // read the wind-up, the way a fighter reads shoulders
        const near = last.c.clone().sub(F.pos).setY(0);
        T = {
          t: Math.max(0, a.eta),
          yaw: near.length() < 2.2 && a.phase === 'go' ? yawOf(near) : yawOf(spot(sg, 1.2).sub(F.pos)),
          h: a.kind === 'swat' ? F.air + 1.2 : 1.35,
          seg: last.s,
        };
      } else if (
        a &&
        a.phase === 'go' &&
        L.kind !== 'arm' &&
        Math.abs(w) > 1.2 &&
        last.r + 1 + (L.kind === 'wing' ? 0.9 : 0) > dist - 0.45
      ) {
        // time the sweep
        const p = spot(sg, REACH),
          q = p.clone().sub(m.pos),
          aQ = yawOf(q),
          rQ = Math.hypot(q.x, q.z),
          near = info.reduce((x, i) => (Math.abs(i.r - rQ) < Math.abs(x.r - rQ) ? i : x));
        let gap = wrap((aQ - near.a) * sg);
        if (gap < -0.75) gap += 2 * Math.PI;
        if (gap <= 0) T = { t: 0, yaw: yawOf(near.c.clone().sub(F.pos)), h: near.c.y, seg: near.s };
        else {
          const al = clamp(L.al * sg, -15, 15);
          let t = 0,
            g = 0,
            sp = Math.abs(near.w);
          while (g < gap && t < 0.75) {
            t += 0.01;
            if (t < 0.2) sp = Math.max(0.5, sp + al * 0.01);
            g += sp * 0.01;
          }
          if (t < 0.75) T = { t, yaw: yawOf(p.sub(F.pos)), h: near.c.y, seg: near.s };
        }
      }
      if (!T)
        for (const i of info) {
          const x = this.crossing(i.s, i.c, i.r, i.a, i.w);
          if (x && (!T || x.t < T.t)) T = x;
        }
      if (T && (!best || T.t < best.t)) {
        T.limb = L;
        T.name = L.name;
        T.sg = sg;
        best = T;
      }
    }
    for (const p of this.parts)
      if (!p.attached && p.rb && p.owner !== 'F' && !p.z && p.mass > 3) {
        const x = this.crossing(p, toV(p.rb.worldCom()));
        if (x && (!best || x.t < best.t)) best = { ...x, name: 'debris', sg: 1 };
      }
    return best;
  },
  // Will this piece reach me soon, the way it is moving now? Limbs swing around the monster, loose pieces fly straight.
  crossing(s, c, r, a, w) {
    const F = this.F,
      m = this.M,
      v = toV(s.rb.linvel()),
      fv = toV(F.root.linvel());
    if (v.length() < (F.lift > 0.2 ? 1.6 : 2.8)) return null;
    const u = r ? yawDir(a) : null,
      vr = r ? v.clone().setY(0).dot(u) : 0,
      q = new V3();
    for (let t = 0; t <= 0.4; t += 0.04) {
      if (r)
        q.copy(yawDir(a + w * t))
          .multiplyScalar(r + vr * t)
          .add(m.pos)
          .setY(c.y + v.y * t);
      else
        q.copy(c)
          .addScaledVector(v, t)
          .setY(c.y + v.y * t - 4.9 * t * t);
      const y = F.air + fv.y * t,
        dx = q.x - F.pos.x - fv.x * t,
        dz = q.z - F.pos.z - fv.z * t;
      if (
        Math.hypot(dx, dz) < 0.45 + s.b.half[0] &&
        q.y > y + 0.3 - s.b.half[1] * 0.5 &&
        q.y < y + 2 + s.b.half[1] * 0.5
      )
        return { t, yaw: Math.atan2(dx, dz), h: q.y, seg: s };
    }
    return null;
  },

  stepFighter() {
    const F = this.F,
      c = this.cfg,
      m = this.M;
    F.t += DT;
    F.contact -= DT;
    F.hot -= DT;
    F.rolled -= DT;
    F.sh.hit -= DT;
    F.sh.broken -= DT;
    F.sh.strain *= Math.exp(-DT / 0.3);
    F.after -= DT;
    F.tuck -= DT;
    F.eager -= DT;
    F.tucked += ((F.tuck > 0 && !this.striking() && F.mode !== 'windup' ? 1 : 0) - F.tucked) * 0.12;
    F.give = 1 + (F.give - 1) * Math.exp(-DT / 0.3);
    F.shock.multiplyScalar(Math.exp(-DT / 0.22));
    if (!F.up) {
      F.coming = null;
      F.sh.col.setCollisionGroups(0);
      return this.stepFallen();
    }
    const rp = F.root.translation(),
      v = toV(F.root.linvel());
    F.pos.set(rp.x, 0, rp.z);
    if (this.deep) {
      F.gy = this.groundAt(rp.x, rp.z, rp.y - 0.6);
      F.gait.floor = F.gy;
      F.air = rp.y - STAND;
    } else F.air = Math.max(0, rp.y - STAND);
    F.lift = F.air - F.gy;
    if (F.jumped && F.lift <= 0.06 && v.y <= 0.5) {
      F.jumped = false;
      this.emit('land', { p: F.pos.clone(), hard: v.y < -9 });
    }
    const airborne = F.lift > 0.06,
      walking = F.wish.lengthSq() > 0.01,
      free = ['guard', 'windup', 'recover'].includes(F.mode);

    // --- judgement: notice first, decide second
    const T0 = (F.coming = this.foresee());
    F.seen = T0 ? F.seen + DT : Math.max(0, F.seen - DT * 4);
    const T = (F.threat = T0 && F.seen >= c.reaction && F.mode !== 'dodge' ? T0 : null);
    if (T) {
      F.calm = 0;
      if (!F.plan) {
        // Time to meet it with the blade? Otherwise get the shield to that side.
        F.plan = ARMS[F.arm].hip
          ? 'watch'
          : !F.block && free && !airborne && F.grip >= 1 && F.eager > 0 && T.t > 0.45
            ? 'chop'
            : 'shield';
        const side = wrap(T.yaw - F.facing) > 0 ? 'left' : 'right';
        this.log.plan.push(F.plan + ' ' + T.name + (airborne ? ' in air' : ''));
        this.emit('notice', { what: T.name, plan: F.plan, side, air: airborne, p: F.parts.head.p.clone() });
      }
    } else if ((F.calm += DT) > 0.18) F.plan = null;

    // --- intent
    const aimD = F.aim.clone().sub(F.pos).setY(0),
      q = F.queued;
    if (
      ['guard', 'recover', 'windup', 'brace', 'charge', 'fire', 'beam', 'draw'].includes(F.mode) &&
      aimD.length() > 0.2
    )
      F.aimYaw = yawOf(aimD);
    if (q) {
      q.t += DT;
      const ok = !airborne && F.rise >= 1,
        start = mode => {
          F.mode = mode;
          F.t = 0;
          F.w = 0;
          F.met = false;
          F.queued = null;
          F.shot = 0;
          F.hot = ARMS[F.arm].hip ? 1.4 : 0.7;
          F.load = 0;
        };
      if (q.skill === 'jump' && airborne && F.jumped && !F.dove) {
        F.root.setLinvel({ x: v.x, y: Math.min(v.y, -DIVE), z: v.z }, true); // a booster back down: weak gravity cannot strand you
        F.queued = null;
        F.dove = true;
        this.emit('dive', { p: F.pos.clone() });
      } else if (ok && q.skill === 'jump' && (free || ['raise', 'charge', 'fire', 'beam'].includes(F.mode))) {
        F.root.setLinvel({ x: v.x, y: JUMP, z: v.z }, true);
        F.queued = null;
        F.jumped = true;
        F.dove = false;
        this.emit('jump', { p: F.pos.clone() });
      } else if (
        ok &&
        q.skill === 'dodge' &&
        F.rolled <= 0 &&
        (free || ['raise', 'charge', 'fire', 'beam'].includes(F.mode) || (F.mode === 'swing' && F.t > 0.15))
      ) {
        F.dash = walking ? F.wish.clone().normalize() : yawDir(F.aimYaw + Math.PI);
        start('dodge');
        F.rolled = 0.65;
        F.plan = null;
        this.emit('dodge', { p: F.pos.clone() });
      } else if (
        ok &&
        F.grip >= 1 &&
        (F.mode === 'guard' || (F.mode === 'recover' && F.t > (F.struck ? SETTLE : 0.05)))
      ) {
        if (q.skill === 'attack') {
          F.eager = 1;
          F.over = this.pickStroke();
        }
        if (q.skill === 'attack') start(ARMS[F.arm].hip ? 'fire' : F.block && F.arm === 'sword' ? 'brace' : 'windup');
        else if (q.skill === 'slam') {
          start('crouch');
          F.land = F.aim.clone();
        } else if (q.skill === 'thrust') {
          F.spent = false;
          start('draw');
        } else if (q.skill === 'bash') {
          F.spent = false;
          start(F.arm === 'sword' ? 'brace' : 'charge');
        }
      }
      if (q.t > 0.45) F.queued = null;
    }

    // --- feet: on the ground they can push, but only so hard. In the air there is nothing to push on.
    const pace =
        {
          guard: 1,
          recover: 0.9,
          windup: 0.75,
          swing: 0.6,
          raise: 0.5,
          chop: 0.3,
          brace: 0.4,
          charge: 0.45,
          fire: 0.75,
          beam: 0.18,
          draw: 0.25,
        }[F.mode] || 0,
      want = F.wish
        .clone()
        .setY(0)
        .multiplyScalar((RUN * pace * (F.plan === 'shield' || F.block ? 0.65 : 1)) / (1 + 0.55 * (F.held || 0)));
    const room = F.mode === 'windup' || F.mode === 'swing' ? this.roomAhead() : 9,
      tight = room < (F.over ? 0.55 : ROOM);
    if (!walking && ((F.mode === 'windup' && F.t > 0.1) || (F.mode === 'swing' && F.t < 0.2))) {
      const to = F.aim.clone().sub(F.pos).setY(0).length() - 0.35,
        gap = (F.over && F.mark && F.mark.limb ? to : Math.min(room, to)) - (F.arm === 'mallet' ? 1.7 : 1.45);
      if (gap > 0.1 && gap < 2.6) want.addScaledVector(yawDir(F.aimYaw), Math.min(6.5, gap * 9));
      else if (gap < -0.15 && F.arm === 'mallet') want.addScaledVector(yawDir(F.aimYaw), Math.max(-5, gap * 9));
    } // step into the blow, or back to where the head will land
    if (tight) {
      const u = yawDir(F.aimYaw),
        k = want.dot(u);
      want.addScaledVector(u, -Math.max(0, k) - Math.min(7, (ROOM - room) * 14));
    } // too close to swing: the attack itself opens the distance, whatever the keys say
    if (F.mode === 'dodge')
      F.root.applyImpulse(
        limit(
          F.course
            .copy(F.dash)
            .multiplyScalar(12.6 * (1 - F.t * 1.1))
            .clone()
            .sub(v)
            .setY(0)
            .multiplyScalar(30),
          230,
        ).multiplyScalar(FIGHTER_KG * DT),
        true,
      );
    else if (!airborne && F.mode !== 'bash' && F.mode !== 'thrust') {
      const brace = this.blocking() ? 2 : F.plan === 'shield' ? 1.35 : T ? 1.25 : F.mode === 'beam' ? 2 : 1;
      F.root.applyImpulse(
        limit(
          want.clone().sub(v).setY(0).multiplyScalar(16),
          ((tight ? 95 : walking || F.mode === 'windup' || F.mode === 'swing' ? 48 : 30) *
            c.footing *
            brace *
            (F.shock.length() > 1.4 ? 0.4 : 1)) /
            F.give ** 2,
        ).multiplyScalar(FIGHTER_KG * DT),
        true,
      );
    } else if (airborne && F.jumped)
      F.root.applyImpulse(
        limit(want.clone().sub(v).setY(0).multiplyScalar(4), AIR).multiplyScalar(FIGHTER_KG * DT),
        true,
      ); // steering a jump
    else if (airborne && F.mode === 'guard' && Math.abs(v.y) < 0.4)
      F.root.applyImpulse(
        F.pos
          .clone()
          .sub(m.pos)
          .setY(0)
          .setLength(30 * FIGHTER_KG * DT),
        true,
      ); // slide off the monster

    // --- facing and gaze: look where you run, until there is something to fight
    let fy = F.aimYaw;
    const lookAt = F.aim.clone().setY(F.gy + 1.2),
      busy = ['charge', 'fire', 'beam'].includes(F.mode);
    if (busy) {
      if (F.point) lookAt.copy(F.point);
    } else if (T) {
      lookAt.copy(toV(T.seg.rb.worldCom()));
      fy = F.block ? F.aimYaw : F.facing + clamp(wrap(T.yaw - F.facing), -0.8, 0.8);
    } else if (walking && F.hot <= 0 && free && !F.block) {
      fy = yawOf(F.wish);
      lookAt
        .copy(F.pos)
        .addScaledVector(F.wish, 3)
        .setY(F.gy + 1.4);
    } else if (F.mode === 'dodge') fy = yawOf(F.dash);
    F.look.lerp(lookAt, T ? 0.22 : 0.08);
    F.faceV += (clamp(wrap(fy - F.facing) * 16, -13, 13) - F.faceV) * 0.16;
    F.facing += F.faceV * DT;
    const kg =
      FIGHTER_KG *
      (F.mode === 'leap'
        ? 1 + 2.3 * c.force
        : F.mode === 'bash'
          ? (0.6 + 0.6 * c.force) * (1 + 2.2 * F.load)
          : F.mode === 'thrust'
            ? 1 + 1.2 * c.force
            : 1);
    if (kg !== F.kg) {
      F.kg = kg;
      F.col.setMass(kg);
    } // in a leap slam the whole machine is thrusting
    if (F.mode === 'leap')
      F.root.applyImpulse(
        limit(F.course.clone().sub(v).setY(0).multiplyScalar(14), 34 * c.force).multiplyScalar(kg * DT),
        true,
      ); // hold course, as far as that thrust allows
    this.stepMoves(airborne, v);
    this.moveShield(DT);
    this.holdSword();
  },

  stepMoves(airborne, v) {
    const F = this.F,
      c = this.cfg,
      heft = this.S.mass,
      top = 16.5 * Math.sqrt(7 / heft),
      acc = (150 * 7) / heft,
      A = ARMS[F.arm],
      T = F.threat,
      chop = T && F.plan === 'chop',
      go = mode => {
        F.mode = mode;
        F.t = 0;
        F.w = 0;
        F.met = false;
        if (['swing', 'chop', 'thrust', 'leap', 'bash'].includes(mode)) F.stamp = (F.stamp || 0) + 1;
      }; // stamp: each blow strikes a robot once
    const ease = (phi, pitch, h, k) => {
        F.w = clamp(wrap(phi - F.phi) * k, -19, 19);
        F.phi += F.w * DT;
        F.pitch += (pitch - F.pitch) * Math.min(1, k * DT);
        F.h += (h - F.h) * Math.min(1, k * DT);
      },
      rest = () => {
        F.flat = F.mode === 'swing' && !F.over;
        F.struck = ['swing', 'chop', 'leap'].includes(F.mode);
        F.rest = Math.sign(wrap(F.phi - F.facing)) || F.rest;
        go('recover');
      };
    if (['guard', 'windup', 'swing', 'recover'].includes(F.mode)) {
      const bd = Z.clone().applyQuaternion(this.S.q),
        real = yawOf(bd);
      if (Math.abs(bd.y) < 0.85 && Math.cos(F.pitch) > 0.3 && !F.over) {
        const lead = F.contact > 0 ? 0.45 : 0.9,
          ahead = wrap(F.phi - real);
        F.phi += clamp(ahead, -lead, lead) - ahead;
      }
    } // wrists only lead the real blade so far
    if (F.block && F.mode === 'windup' && F.arm === 'sword') go('guard');
    const launch = () => {
      if (F.over) {
        go('swing');
        F.arc = F.pitch + 0.42;
        F.hum = false;
        return;
      }
      const a = wrap(F.aimYaw - F.phi),
        d = -F.rest;
      let turn = a;
      if (Math.sign(turn) !== d) turn += d * 2 * Math.PI;
      if (Math.abs(turn) > 4) turn = a;
      go('swing');
      F.spent = false;
      F.dir = Math.sign(turn) || 1;
      F.arc = Math.abs(turn) + 1.6;
      F.end = F.phi + F.dir * F.arc;
      F.hum = false;
    };
    if (chop && ['guard', 'windup', 'recover'].includes(F.mode)) {
      go('raise');
      F.load = 0;
      F.spent = false;
    } else if (F.mode === 'raise' && !chop) go('guard'); // the order was "attack the monster", and right now this limb is the part that matters
    switch (F.mode) {
      case 'guard': {
        F.load = 0;
        if (A.hands > 1 && this.blocking()) {
          ease(F.aimYaw + 1.3, 0.7, 1.12, 15);
          break;
        }
        const room = this.roomAhead();
        if (room < 1.2) F.tuck = 0.3;
        ease(F.facing + F.rest * 0.65, room < 1.9 ? 1.35 : 0.85, 1.2, 8);
        break;
      }
      case 'recover':
        if (F.struck && F.t < SETTLE) {
          F.w *= Math.exp(-DT / 0.03);
          if (F.flat) F.phi += F.w * DT;
          else F.pitch = Math.max(-0.5, F.pitch + F.w * DT);
          break;
        } // hold the finish, let the weight land
        ease(F.facing + F.rest * 0.9, 0.5, 1.25, 8);
        if (F.t > (F.struck ? 0.32 : 0.2)) go('guard');
        break;
      case 'dodge':
        ease(F.facing - 1.9, 0.3, 1.0, 12);
        F.beam = null;
        if (F.t > 0.38) {
          F.rest = -1;
          F.struck = false;
          go('recover');
        }
        break;
      case 'raise': {
        ease(T.yaw, 1.95, 1.6, 12);
        F.phi += wrap(T.yaw - F.phi) * 4 * DT;
        const g = Math.abs(F.pitch - 0.15),
          ramp = (top * top) / (2 * acc),
          time = (g < ramp ? Math.sqrt((2 * g) / acc) : top / acc + (g - ramp) / top) + 0.03;
        if (T.t <= time) {
          const dir = F.pitch > 0.5 ? -1 : 1;
          go('chop');
          F.dir = dir;
          F.aimH = T.h;
          this.emit('swing');
        }
        break;
      }
      case 'chop': // a flat cut would only split a sweeping limb lengthwise, so come down across it
        F.w = approach(F.w, F.dir * top, acc * DT);
        F.pitch += F.w * DT;
        if (T && F.contact <= 0) F.phi += clamp(wrap(T.yaw - F.phi), -0.1, 0.1) * 10 * DT;
        F.h += (clamp(F.aimH + (F.dir < 0 ? -0.1 : -0.5), 0.6, 1.5) - F.h) * 9 * DT;
        if (F.pitch < -0.55 || F.pitch > 1.9 || F.t > 0.7) rest();
        break;
      case 'windup': {
        const draw = DRAW * A.draw,
          soon = F.t < draw;
        F.spent = false;
        if (F.over) ease(F.aimYaw, soon ? 2.2 : 2.35, 1.8, soon ? 21 : 9);
        else ease(F.aimYaw + F.rest * (soon ? 2.0 : 2.12), 0.5, 1.55, soon ? 21 : 9);
        if (F.t > draw + GATHER * A.gather) launch();
        break;
      }
      case 'charge': {
        // hold it and it builds; let go and it goes
        if (F.arm === 'mallet') {
          F.over = c.stroke !== 'across';
          if (F.over) ease(F.aimYaw, 2.3 + F.load * 0.15, 1.8, 14);
          else ease(F.aimYaw + F.rest * 2.1, 0.5, 1.5, 14);
        }
        F.hot = 1;
        const l = clamp((F.t - 0.1) / 1.1, 0, 1);
        if (F.holding) {
          if (l >= 1 && F.load < 1) this.emit('loaded', { p: this.S.p.clone(), n: UP.clone() });
          F.load = l;
          break;
        }
        if (F.t < (F.arm === 'gun' ? 0.2 : 0.34)) break;
        F.spent = false;
        if (F.arm === 'gun') {
          go('beam');
          this.emit('beam', { p: this.S.p.clone(), load: F.load });
        } else launch();
        break;
      }
      case 'fire':
        F.hot = 1.4;
        if (F.arm === 'mines') {
          if (!F.shot && F.t > 0.12) {
            this.lob();
            F.shot = F.t;
          } else if (F.shot && F.t > F.shot + 0.5) {
            F.shot = 0;
            go('guard');
          }
          break;
        }
        if (!F.shot) {
          const { p, d } = this.muzzle();
          if ((F.t > 0.04 && this.gunAim().sub(p).normalize().dot(d) > 0.985) || F.t > 0.3) {
            this.shoot();
            F.shot = F.t;
          }
        } else if (F.t > F.shot + 0.18) {
          F.shot = 0;
          go('guard');
        }
        break;
      case 'beam':
        F.hot = 1;
        if (F.t > 0.45 + 1.2 * F.load) {
          F.struck = false;
          F.beam = null;
          go('recover');
        }
        break;
      case 'swing': {
        if (F.over) {
          // the same stroke stood on end: over the shoulder and down
          const left = Math.max(0, F.pitch + 0.42),
            done = clamp(1 - left / F.arc, 0, 1),
            k = Math.sqrt(7 / heft);
          F.w = approach(
            F.w,
            -k *
              Math.max(
                1.5,
                Math.min(SLOW + (FAST - SLOW) * Math.min(1, done * 1.5) ** 1.3, Math.sqrt(2 * BRAKE * 1.6 * left)),
              ),
            520 * DT,
          );
          F.pitch += F.w * DT;
          F.phi += wrap(F.aimYaw - F.phi) * 10 * DT;
          F.h += ((done > 0.25 ? 0.8 : 1.75) - F.h) * 10 * DT;
          if (!F.hum && done > 0.22) {
            F.hum = true;
            this.emit('swing');
          }
          if (left < 0.03 || F.t > 0.6) {
            const tip = this.S.p.clone().addScaledVector(Z.clone().applyQuaternion(this.S.q), 0.98);
            if (tip.y < 0.45) this.emit('thud', { p: tip, s: 3, air: false });
            rest();
          }
          break;
        }
        const before = (F.end - F.phi) * F.dir - 1.6,
          p = Math.atan2(1.15 - F.h, 1.2) + clamp(before, -0.8, 1.5) * 0.42;
        const left = Math.max(0, before + 1.6),
          done = clamp(1 - left / F.arc, 0, 1),
          k = Math.sqrt(7 / heft);
        F.w = approach(
          F.w,
          F.dir *
            k *
            Math.max(
              1.5,
              Math.min(SLOW + (FAST - SLOW) * Math.min(1, done * 1.45) ** 1.3, Math.sqrt(2 * BRAKE * left)),
            ),
          520 * DT,
        );
        if (!F.hum && done > 0.22) {
          F.hum = true;
          this.emit('swing');
        }
        F.phi += F.w * DT;
        F.pitch += (p - F.pitch) * 16 * DT;
        F.h += (clamp(1.25 + before * 0.25, 0.8, 1.7) - F.h) * 14 * DT;
        if (before <= -1.57 || wrap(F.phi - F.facing) * F.dir > 1.95 || F.t > 0.6) rest();
        break;
      }
      case 'crouch':
        ease(F.aimYaw - 0.3, 1.7, 1.2, 16);
        if (F.t > 0.1) {
          const d = F.land.clone().sub(F.pos).setY(0),
            L = clamp(
              d.length() - (this.M.alive && F.land.distanceTo(this.M.pos.clone().setY(0)) < 1.6 ? 2.3 : 1.6),
              0,
              6.5,
            ),
            u = yawDir(F.aimYaw).multiplyScalar(L / LEAP);
          F.course = u;
          F.root.setLinvel({ x: u.x, y: (G * LEAP) / 2, z: u.z }, true);
          go('leap');
          F.leapId++;
          F.jar = 0;
          F.clash = null;
          F.spent = false;
          this.emit('leap', { p: F.pos.clone() });
        }
        break;
      case 'leap': {
        // the whole body's weight, coming down on whatever is there
        const swingT = 2.3 / top + top / (2 * acc) + 0.03;
        if (F.t < LEAP - swingT) ease(F.aimYaw, 2.25, 1.75, 14);
        else {
          if (!F.fell) {
            F.fell = true;
            this.emit('swing');
          }
          F.phi += wrap(F.aimYaw - F.phi) * 12 * DT;
          F.w = approach(Math.min(0, F.w), -top, acc * DT);
          F.pitch = Math.max(-0.5, F.pitch + F.w * DT);
          F.h += (0.95 - F.h) * 8 * DT;
        }
        if (F.t > 0.2 && !airborne) {
          const at = F.pos.clone().addScaledVector(yawDir(F.aimYaw), 1.4);
          F.fell = false;
          this.emit('land', { p: at, hard: true });
          this.quake(at);
          rest();
          F.t = -0.1;
        }
        break;
      }
      case 'spring':
        F.fell = false;
        ease(F.aimYaw, 1.0, 1.2, 9);
        if (F.t > 0.15 && !airborne) {
          this.emit('land', { p: F.pos.clone() });
          rest();
        }
        break;
      case 'draw':
        ease(F.aimYaw, -0.04, 1.2, 18);
        if (F.t > 0.17) {
          const b = this.lineUp();
          F.jabH = b ? clamp(b.w.y, 0.55, 1.9) : 1.2;
          if (b) F.aimYaw = yawOf(b.w.clone().sub(F.pos));
          go('thrust');
          F.spent = false;
          F.course.copy(yawDir(F.aimYaw)).multiplyScalar(13);
          this.emit('dash', { p: F.pos.clone(), load: 0.5 });
          this.emit('swing');
        }
        break;
      case 'thrust': // straight ahead, as far as the legs carry it; whatever is on the line is run through
        ease(F.aimYaw, -0.04, 1.22, 22);
        F.course.copy(yawDir(F.aimYaw)).multiplyScalar(Math.min(13, v.length() + 2));
        if (F.t < 0.26)
          F.root.applyImpulse(
            limit(
              yawDir(F.aimYaw).multiplyScalar(13).sub(v).setY(0).multiplyScalar(30),
              150 * Math.max(0.6, c.force),
            ).multiplyScalar(F.kg * DT),
            true,
          );
        else
          F.root.applyImpulse(
            v
              .clone()
              .setY(0)
              .multiplyScalar(-F.kg * 0.18),
            true,
          );
        if (F.t > 0.36) {
          F.rest = -1;
          rest();
        }
        break;
      case 'brace':
        ease(F.facing - 1.9, 0.5, 1.15, 12);
        if (T && !F.holding) F.aimYaw = T.yaw;
        if (F.t < 0.1) F.load = 0; // hold to load: the longer, the more weight and speed behind it
        if (F.holding) {
          const l = clamp((F.t - 0.1) / 1.1, 0, 1);
          if (l >= 1 && F.load < 1) this.emit('loaded', { p: F.sh.p.clone(), n: yawDir(F.sh.yaw) });
          F.load = l;
          break;
        }
        if (F.t > 0.08) {
          go('bash');
          F.spent = false;
          F.rest = -1;
          this.emit('dash', { p: F.pos.clone(), load: F.load });
        }
        break;
      case 'bash': // a short charge behind the shield; if a limb is coming in, meet the limb
        ease(F.facing - 1.9, 0.5, 1.15, 12);
        if (T && T.t < 0.3) F.aimYaw += clamp(wrap(T.yaw - F.aimYaw), -12 * DT, 12 * DT);
        F.course.copy(yawDir(F.aimYaw)).multiplyScalar(Math.min(9.5 + 6 * F.load, v.length() + 1.5));
        F.root.applyImpulse(
          limit(
            yawDir(F.aimYaw)
              .multiplyScalar(9.5 + 6 * F.load)
              .sub(v)
              .setY(0)
              .multiplyScalar(30),
            (95 + 70 * F.load) * Math.max(0.6, c.force),
          ).multiplyScalar(F.kg * DT),
          true,
        );
        if (F.t > 0.3 + 0.14 * F.load) rest();
        break;
    }
  },
  // The thrust picks its line: the nearest solid thing ahead that a point could reach, and the height to strike it at.
  lineUp() {
    const F = this.F,
      u = yawDir(F.aimYaw),
      side = yawDir(F.aimYaw + Math.PI / 2),
      w = new V3();
    let best = null;
    for (const p of this.parts) {
      if (!(p.owner === 'M' && this.M.alive && (!p.limb || p.attached)) && !(p.z && p.z.alive)) continue;
      if (p.p.distanceTo(F.pos) > p.rad + 5.5) continue;
      const g = p.grid,
        step = Math.max(1, Math.round(Math.cbrt(g.mat.length / 400)));
      for (let z = 0; z < g.nz; z += step)
        for (let y = 0; y < g.ny; y += step)
          for (let x = 0; x < g.nx; x += step) {
            if (!g.get(x, y, z)) continue;
            p.world(w.set(g.lx(x), g.ly(y), g.lz(z)));
            if (w.y < 0.4 || w.y > 2) continue;
            const d = w.clone().sub(F.pos),
              f = d.dot(u),
              l = Math.abs(d.dot(side));
            if (f < 0.5 || f > 5 || l > 0.3 + f * 0.12) continue;
            const score = f + l * 2.5 + Math.abs(w.y - 1.2) * 0.4;
            if (!best || score < best.score) best = { w: w.clone(), f, score };
          }
    }
    return best;
  },
  roomAhead() {
    // clear distance from the fighter's middle to the nearest piece of monster in front or beside
    const F = this.F,
      u = yawDir(F.aimYaw);
    let best = 9;
    for (const p of this.parts) {
      if (p.z ? !p.z.alive || p.z.rag || p.z.crawl || p.gone : p.owner !== 'M' || (p.limb && !p.attached)) continue;
      if (p.p.distanceTo(F.pos) > p.rad + 4) continue;
      const inv = p.q.clone().invert();
      for (const h of [0.7, 1.4]) {
        const at = F.pos.clone().setY(F.air + h),
          l = at.clone().sub(p.p).applyQuaternion(inv),
          { half, mid } = p.b,
          near = new V3(
            clamp(l.x, mid[0] - half[0], mid[0] + half[0]),
            clamp(l.y, mid[1] - half[1], mid[1] + half[1]),
            clamp(l.z, mid[2] - half[2], mid[2] + half[2]),
          ),
          d = p.world(near).sub(at),
          high = Math.abs(d.y),
          dist = d.setY(0).length();
        if (high < 0.5 && (dist < 0.2 || d.dot(u) > dist * -0.05)) best = Math.min(best, dist);
      }
    }
    return best;
  },
  quake(at, scale = 1) {
    // the landing shoves everything near it, the monster included
    const F = this.F,
      m = this.M,
      out = m.pos.clone().sub(at).setY(0),
      near = clamp(1.5 - out.length() / 4.5, 0, 1);
    if (m.alive && near > 0) {
      if (this.drivenHome(F.kg * 13 * near * scale, out, at))
        this.hurt(HARM.quake * scale, {
          kind: 'blunt',
          at: at.clone().lerp(m.pos, 0.5).setY(1.6),
          dir: out.clone().setY(0.1),
          size: 1.3,
        });
    }
    this.quakeMobs(at, scale);
    for (const p of this.parts)
      if (p.rb && !p.attached && p.owner !== 'F' && !p.z) {
        const d = p.p.clone().sub(at),
          r = Math.hypot(d.x, d.z);
        if (r < 3) {
          const k = (3 - r) * p.mass * this.cfg.force;
          p.rb.applyImpulse({ x: d.x * k * 0.5, y: k * 1.3, z: d.z * k * 0.5 }, true);
        }
      }
  },

  // The shield is a solid plate of light fixed to the fighter's body: what hits it, hits them, but braced.
  // Holding block points the shield at the cursor; the fighter still nudges it to meet a hit, but only within that front arc.
  blocking() {
    const F = this.F;
    return F.block && F.up && ['guard', 'recover', 'windup', 'raise'].includes(F.mode);
  },
  moveShield(dt) {
    const F = this.F,
      sh = F.sh,
      T = F.threat,
      held = this.blocking(),
      covered = T && sh.broken <= 0,
      ward = (held || F.plan === 'shield') && sh.broken <= 0;
    let yaw = F.facing + 0.7,
      dist = 0.82,
      h = 1.02,
      k = 11;
    if (F.mode === 'draw' || F.mode === 'thrust') {
      yaw = F.facing + 1.25;
      dist = 0.62;
      h = 1.1;
      k = 18;
    } else if (F.mode === 'bash' || F.mode === 'brace') {
      yaw = F.aimYaw;
      dist = F.mode === 'bash' ? 1.15 : 0.6 - F.load * 0.18;
      h = 1.15;
      k = 26;
    } else if (covered && ward) {
      yaw = T.yaw;
      dist = 0.98;
      h = clamp(T.h - F.air, 0.95, 1.6);
      k = 26;
    } else if (held) {
      yaw = F.aimYaw;
      dist = 0.98;
      h = 1.2;
      k = 22;
    } else if (ward) k = 2;
    else if (F.mode === 'crouch' || F.mode === 'leap') {
      yaw = F.facing + 0.95;
      h = 1.2;
    }
    if (sh.broken > 0) {
      yaw = F.facing + 1.75;
      dist = 0.6;
      h = 0.9;
      k = 20;
    }
    if (F.arm !== 'sword') {
      dist = 0.6;
    }
    yaw = F.facing + clamp(wrap(yaw - F.facing), -1.5, 1.9);
    const e = Math.min(1, k * dt);
    sh.yaw += wrap(yaw - sh.yaw) * e;
    sh.dist += (dist - sh.dist) * e;
    sh.h += (h - sh.h) * e;
    sh.up = F.arm === 'sword' ? F.mode === 'bash' || F.mode === 'brace' || ward : held;
    const n = yawDir(sh.yaw);
    sh.q.copy(yawQ(sh.yaw)).multiply(turnX(-0.1));
    sh.p.copy(F.pos).addScaledVector(n, sh.dist);
    sh.p.y = sh.h + F.air;
    sh.col.setTranslationWrtParent({ x: n.x * sh.dist, y: sh.h - STAND, z: n.z * sh.dist });
    sh.col.setRotationWrtParent(sh.q);
    sh.col.setCollisionGroups(groups(GROUP.fighter, F.mode === 'dodge' || F.arm !== 'sword' ? 0 : HITS));
  },

  // The arm pulls the real sword toward where the fighter wants it, with limited strength.
  // While the blade is touching something, the same force pushes back on the fighter.
  holdSword() {
    const F = this.F,
      S = this.S,
      tgt = this.swordTarget(),
      tv = S.tp ? tgt.com.clone().sub(S.tp).divideScalar(DT) : new V3(),
      tw = S.td ? new V3().crossVectors(S.td, tgt.d).divideScalar(DT) : new V3();
    limit(tv, 45);
    limit(tw, 45);
    S.tp = tgt.com.clone();
    S.td = tgt.d.clone();
    const p = toV(S.rb.translation()),
      v = toV(S.rb.linvel()),
      w = toV(S.rb.angvel()),
      d = Z.clone().applyQuaternion(S.q),
      off = p.clone().addScaledVector(d, -ARMS[F.arm].grip).distanceTo(tgt.grip);
    F.torn = off > 1.35 && F.contact > -0.15 ? (F.torn || 0) + DT : 0;
    if (F.grip >= 1 && F.torn > 0.1) {
      this.log.disarmed = true;
      this.dropSword(-1.1);
      this.emit('disarm');
    } // torn out of the hand
    if (F.grip < 1) {
      F.grip = Math.min(0.9, F.grip + DT);
      if (F.grip < 0) return;
      S.rb.setGravityScale(0, true);
      S.col.setCollisionGroups(groups(GROUP.debris, 0));
      if (off < 0.3) F.grip = 1;
    } // a magnetic hand calls it back
    const weak = F.grip < 1 ? 0.3 : 1,
      f = limit(
        tgt.com
          .clone()
          .sub(p)
          .multiplyScalar(1500 * weak * weak)
          .add(tv.sub(v).multiplyScalar(72 * weak))
          .multiplyScalar(S.mass),
        4200 * weak,
      ),
      e = new V3().crossVectors(d, tgt.d);
    if (d.dot(tgt.d) < 0) e.normalize();
    const tq = limit(
      e
        .multiplyScalar(1500 * weak * weak)
        .add(tw.sub(w).multiplyScalar(72 * weak))
        .multiplyScalar(S.I),
      900 * weak,
    );
    S.rb.applyImpulse(f.clone().multiplyScalar(DT), true);
    S.rb.applyTorqueImpulse(tq.clone().multiplyScalar(DT), true);
    if (F.contact > 0 && weak === 1) {
      const j = f.multiplyScalar((-DT * 0.8) / FIGHTER_KG);
      if (F.lift < 0.06) j.y = 0;
      F.root.applyImpulse(j.clone().multiplyScalar(FIGHTER_KG), true);
      F.faceV = clamp(F.faceV - (tq.y * DT) / 130, -6, 6);
      this.shocked(j.setY(0));
    }
  },
  dropSword(wait) {
    this.F.grip = wait;
    this.S.rb.setGravityScale(1, true);
    this.S.col.setCollisionGroups(groups(GROUP.debris, GROUP.ground));
  },
  shocked(dv, k = 1) {
    const F = this.F;
    F.shock.addScaledVector(dv, k);
    F.lean.addScaledVector(dv, 0.5 * k);
    const s = F.shock.length();
    this.log.shock = Math.max(this.log.shock, s);
    if (s > 4 * this.cfg.footing * (F.lift > 0.2 ? 0.9 : 1)) this.fall();
  }, // a shove. Too much and they lose their feet
  springOff(p) {
    // the slam was stopped dead: kick away from it instead of sticking to it
    const F = this.F,
      m = this.M,
      away = F.pos.clone().sub(p).setY(0);
    if (away.lengthSq() < 0.01) away.copy(yawDir(F.aimYaw + Math.PI));
    const v = toV(F.root.linvel()),
      n = away.normalize().multiplyScalar(3.4).setY(5.2),
      k = n
        .clone()
        .sub(v)
        .multiplyScalar(FIGHTER_KG * -0.45);
    F.root.setLinvel(n, true);
    if (m.alive) {
      m.root.applyImpulseAtPoint(k, p, true);
      m.daze += k.length() / 2200;
    }
    F.mode = 'spring';
    F.clash = null;
    F.t = 0;
    F.w = 0;
    this.log.sprung++;
    this.emit('spring', { p });
  },

  fall() {
    const F = this.F;
    if (!F.up) return;
    const high = F.lift > 0.3,
      v = limit(toV(F.root.linvel()), 7),
      P = F.parts;
    F.up = false;
    F.t = 0;
    F.fell = false;
    this.log.fell = true;
    this.emit('fall', { p: F.pos.clone(), air: high });
    F.root.setEnabled(false);
    const spin = new V3(v.z, 0, -v.x).multiplyScalar(0.55);
    v.y = Math.max(v.y, 1.2);
    F.joints = [];
    for (const n of 'LR') {
      const p = P['farm' + n];
      p.q.copy(frame(UP.clone().applyQuaternion(p.q), Z.clone().applyQuaternion(P['uarm' + n].q)));
    } // forearms turn with the upper arm once nothing holds them
    for (const k in P) {
      const p = P[k],
        r = p.p.clone().sub(new V3(F.pos.x, 0.6 + F.air, F.pos.z));
      p.rb = this.bodyFor(
        p,
        GROUP.rag,
        GROUP.ground | GROUP.monster | GROUP.limb,
        v.clone().add(spin.clone().cross(r)),
        spin,
      );
      p.rb.setAngularDamping(0.8);
    }
    const J = (a, b) =>
      F.joints.push(
        this.world.createImpulseJoint(
          RAPIER.JointData.spherical(b.p.clone().sub(a.p).applyQuaternion(a.q.clone().invert()), { x: 0, y: 0, z: 0 }),
          a.rb,
          b.rb,
          true,
        ),
      );
    const hinge = (a, b, lo, hi) => {
      const at = b.p.clone().sub(a.p).applyQuaternion(a.q.clone().invert()),
        j = this.world.createImpulseJoint(
          RAPIER.JointData.revolute(at, { x: 0, y: 0, z: 0 }, { x: 1, y: 0, z: 0 }),
          a.rb,
          b.rb,
          true,
        );
      j.setLimits(lo, hi);
      F.joints.push(j);
    }; // knees and ankles only go one way
    J(P.pelvis, P.torso);
    J(P.torso, P.head);
    F.soften = 0;
    for (const s of 'LR') {
      J(P.torso, P['uarm' + s]);
      J(P['uarm' + s], P['farm' + s]);
      J(P.pelvis, P['thigh' + s]);
      hinge(P['thigh' + s], P['shin' + s], 0.03, 2.2);
      hinge(P['shin' + s], P['foot' + s], -0.4, 0.85);
    }
    this.dropSword(-1);
    F.mode = 'guard';
    F.threat = F.plan = F.queued = null;
    F.seen = 0;
  },
  stepFallen() {
    const F = this.F,
      c = F.parts.pelvis.p;
    F.soften = Math.min(1, F.soften + DT / 0.12);
    const tone = F.t < 0.7 ? 34 : 6;
    for (const j of [...SKELETON, ...SKELETON]) {
      const a = F.parts[j.a],
        b = F.parts[j.b];
      loosely(a, b, j.rest, j.lo, j.hi, tone, F.soften);
    }
    for (const k in F.parts) {
      const rb = F.parts[k].rb,
        w = toV(rb.angvel());
      if (w.length() > 16) rb.setAngvel(w.setLength(16), true);
    }
    F.pos.set(c.x, 0, c.z);
    if (this.deep) F.gy = this.groundAt(c.x, c.z, c.y + 0.3);
    F.air = F.gy;
    F.lift = 0;
    if (F.t < 1.2 || (F.parts.torso.rb.linvel().y ** 2 > 0.2 && F.t < 3)) return;
    for (const j of F.joints) this.world.removeImpulseJoint(j, true); // robots reassemble themselves
    for (const k in F.parts) {
      const p = F.parts[k];
      F.from[k] = { p: p.p.clone(), q: p.q.clone() };
      this.world.removeRigidBody(p.rb);
      p.rb = null;
      p.col = null;
    }
    const d = F.pos.clone().sub(this.M.pos).setY(0);
    if (this.M.alive && d.length() < 2.4) F.pos.addScaledVector(d.normalize(), 2.5 - d.length());
    if (this.map) this.map.free(F.pos, 0.35); // never stand up inside a wall
    F.root.setEnabled(true);
    F.root.setTranslation({ x: F.pos.x, y: STAND + F.gy, z: F.pos.z }, true);
    F.root.setLinvel({ x: 0, y: 0, z: 0 }, true);
    F.up = true;
    F.rise = 0;
    F.limbs = {};
    F.shock.set(0, 0, 0);
    F.lean.set(0, 0, 0);
    F.grip = -0.4;
    F.t = 0;
    this.S.tp = this.S.td = null;
    F.gait.place(F.pos, F.facing);
  },

  poseFighter() {
    const F = this.F;
    if (!F.up) return;
    const P = F.parts,
      S = this.S,
      fwd = yawDir(F.facing),
      left = yawDir(F.facing + Math.PI / 2),
      vel = toV(F.root.linvel()).setY(0),
      flying = F.lift > 0.06,
      pace = vel.length();
    F.lean.multiplyScalar(Math.exp(-DT / 0.18));
    const lean = limit(
      F.lean.clone().addScaledVector(vel, F.mode === 'bash' || F.mode === 'dodge' ? 0.07 : 0.055),
      0.6,
    );
    F.dive = (F.dive || 0) + ((F.mode === 'leap' ? (F.fell ? 0.5 : -0.15) : 0) - (F.dive || 0)) * 0.12;
    lean.addScaledVector(fwd, F.dive);
    const load =
      { windup: -1, swing: 1.15, draw: -0.8, thrust: 1.3, recover: F.struck && F.t < SETTLE + 0.06 ? 0.9 : 0 }[
        F.mode
      ] || 0;
    F.weight += (load - F.weight) * (F.mode === 'swing' ? 0.11 : 0.08);
    lean.addScaledVector(fwd, F.weight * (F.over ? 0.36 : 0.3));
    F.tilt = (F.tilt || 0.62) + ((F.mode === 'leap' ? 1.1 : 0.62) - (F.tilt || 0.62)) * 0.08;
    limit(lean, F.tilt);
    lean.copy((F.ls ||= lean.clone()).lerp(lean, 0.3)); // weight goes back with the arm, then through with the blade
    const tw = clamp(
      F.mode === 'draw'
        ? -0.75
        : F.mode === 'thrust'
          ? 0.8
          : ARMS[F.arm].hip
            ? -0.35
            : F.sh.up
              ? wrap(F.sh.yaw - F.facing) * 0.5 - 0.25
              : wrap(F.phi - F.facing) * (F.mode === 'windup' ? 0.5 : 0.42) +
                (F.mode === 'swing' && !F.over ? F.dir * 0.5 : 0),
      -1.1,
      1.1,
    );
    F.tw += (tw - F.tw) * 0.2;
    const guard = F.mode === 'guard',
      low =
        {
          crouch: 0.34,
          charge: 0.12 + F.load * 0.16,
          beam: 0.24,
          brace: 0.2 + F.load * 0.16,
          bash: 0.18,
          draw: 0.2,
          thrust: 0.26,
          dodge: 0.42,
          recover: 0.12,
          windup: 0.16,
          swing: 0.2,
          chop: 0.14,
          raise: 0.1,
        }[F.mode] || (F.sh.up ? 0.16 : 0.05) + Math.min(0.14, pace * 0.02);
    F.low += (low - F.low) * 0.12;
    const gt = F.gait;
    if (flying)
      for (const f of gt.feet) {
        const tuck = F.pos
          .clone()
          .addScaledVector(left, f.s * 0.2)
          .addScaledVector(fwd, f.s > 0 ? 0.34 : -0.5);
        tuck.y = F.air + (f.s > 0 ? 0.42 : 0.24);
        f.p.lerp(tuck, 0.2);
        f.p.y = Math.max(F.gy, f.p.y);
        f.yaw = F.facing;
        f.pitch += ((f.s > 0 ? 0.1 : 0.9) - f.pitch) * 0.15;
        f.down = false;
        f.tau = 0.5;
        f.from.copy(f.p);
        gt.flew = true;
      }
    else {
      if (gt.flew) {
        gt.flew = false;
        gt.place(F.pos, F.facing, 0.34, -F.rest * 0.34);
      }
      gt.step(DT, F.pos, vel, F.facing, guard ? 0.27 : 0.36, -F.rest * (guard ? 0.16 : 0.34), f =>
        this.emit('step', { p: f.p.clone(), v: pace }),
      );
    }
    const legs = gt.feet[0].p.clone().sub(gt.feet[1].p),
      reach = legs.dot(fwd),
      mid = gt.feet[0].p.clone().add(gt.feet[1].p).multiplyScalar(0.5),
      hip = flying || gt.going ? F.pos.clone() : F.pos.clone().lerp(mid, 0.25); // running: lowest over the planted foot, floating between steps
    hip.y =
      1.1 +
      F.air -
      F.low -
      (flying ? 0 : gt.going ? gt.mid * 0.055 : Math.min(0.14, legs.length() * 0.12)) +
      Math.sin(this.time * 2.4) * 0.008;
    const twist = flying ? 0 : clamp(reach, -1, 1) * 0.26 * gt.go;
    const tilt = UP.clone().addScaledVector(lean, 0.9).normalize(),
      pq = frame(UP.clone().addScaledVector(lean, 0.35).normalize(), yawDir(F.facing + F.tw * 0.35 - twist)),
      tq = frame(tilt, yawDir(F.facing + F.tw + twist * 0.8));
    const set = (k, p, q) => {
      if (F.rise < 1 && F.from[k]) {
        const e = F.rise * F.rise * (3 - 2 * F.rise),
          o = F.from[k];
        p = o.p.clone().lerp(p, e);
        q = o.q.clone().slerp(q, e);
        p.y += Math.sin(e * Math.PI) * 0.1;
      }
      P[k].place(p, q);
    };
    set('pelvis', hip, pq);
    const waist = hip.clone().addScaledVector(tilt, 0.16);
    set('torso', waist, tq);
    const neck = waist.clone().addScaledVector(tilt, 0.71),
      look = F.look.clone().sub(neck),
      ly = clamp(wrap(yawOf(look) - F.facing - F.tw), -1.3, 1.3),
      lp = clamp(Math.atan2(look.y, Math.hypot(look.x, look.z)), -0.5, 0.35);
    set(
      'head',
      neck,
      tq
        .clone()
        .multiply(yawQ(ly))
        .multiply(turnX(-lp * 0.6)),
    );
    const sd = Z.clone().applyQuaternion(S.q),
      held = F.grip >= 1,
      sn = yawDir(F.sh.yaw);
    for (const s of [1, -1]) {
      const n = s > 0 ? 'L' : 'R',
        sh = waist.clone().add(new V3(s * 0.47, 0.56, 0).applyQuaternion(tq)),
        idle = sh.clone().add(new V3(s * 0.15, -0.7, 0.35).applyQuaternion(tq)),
        both = ARMS[F.arm].hands > 1,
        hand =
          s > 0 && both && held
            ? S.p.clone().addScaledVector(sd, ARMS[F.arm].front)
            : s > 0 && both
              ? idle
              : s > 0
                ? F.sh.p.clone().addScaledVector(sn, -0.1)
                : held
                  ? S.p.clone().addScaledVector(sd, -ARMS[F.arm].grip - 0.02)
                  : idle,
        mem = (F.limbs[n] ||= {}),
        k = knee(sh, hand, 0.47, 0.6, new V3(s * 0.9, -0.7, -0.5).applyQuaternion(tq), mem);
      mem.u = follow(mem.u, sh.clone().sub(k.mid).normalize(), fwd);
      mem.f = follow(
        mem.f,
        k.mid.clone().sub(k.end).normalize(),
        s > 0 && !both ? UP : held ? (ARMS[F.arm].hip ? UP : sd) : fwd,
      );
      set('uarm' + n, sh, mem.u);
      set('farm' + n, k.mid, mem.f);
      const f = gt.feet[s > 0 ? 0 : 1],
        hj = hip.clone().add(new V3(s * 0.15, -0.06, 0).applyQuaternion(pq)),
        ank = gt.ankle(f),
        L = knee(hj, ank, 0.47, 0.5, fwd.clone().addScaledVector(left, s * 0.25));
      set('thigh' + n, hj, frame(hj.clone().sub(L.mid).normalize(), fwd));
      set('shin' + n, L.mid, frame(L.mid.clone().sub(L.end).normalize(), fwd));
      set('foot' + n, L.end, yawQ(f.yaw).multiply(turnX(f.pitch)));
    }
    if (F.rise < 1) F.rise += DT / 0.6;
  },
};
