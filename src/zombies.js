// The small robots: character sized, slow, half awake, and many. Each is built like the fighter and is hurt by the same blows as the giant.
// Standing, a robot is one capsule that the physics pushes around, with cubes posed on top. Knocked over or dead, it is a real ragdoll.
import RAPIER from '@dimforge/rapier3d-compat';
import {
  V3,
  Q4,
  UP,
  Z,
  clamp,
  wrap,
  yawDir,
  yawOf,
  toV,
  yawQ,
  turnX,
  limit,
  frame,
  knee,
  follow,
  lerp,
} from './math.js';
import { V, robotGrids } from './voxels.js';
import { Gait } from './gait.js';
import { SKELETON, ease as loosely } from './ragdoll.js';
import { DT, GROUP, groups, Part } from './core.js';
import { HARM } from './arms.js';

export const ROBOT_KG = 80,
  ROBOT_LIFE = 9;
export const KNOCK = 2.4; // a change of speed (m/s) in one step that takes a robot's feet away
const H = 0.88,
  G = 28, // H: capsule middle when standing
  MOB_R = 0.45; // room a robot keeps from walls and door frames when finding its way
const LEGS = {
  stride: v => 0.75 + 0.45 * v,
  plant: v => clamp(0.68 - 0.05 * v, 0.5, 0.66),
  lift: v => 0.05 + 0.03 * v,
  width: 0.22,
  narrow: 0.15,
  start: 0.25,
  full: 1.3,
  reach: 0.7,
  loose: 0.25,
  quick: 0.32,
  toe: 0.45,
  heel: 0.2,
  ball: 0.24,
  back: 0.12,
  sole: 0.135,
};
const CHAIN = {
  uarmL: ['uarmL', 'farmL'],
  uarmR: ['uarmR', 'farmR'],
  farmL: ['farmL'],
  farmR: ['farmR'],
  thighL: ['thighL', 'shinL', 'footL'],
  thighR: ['thighR', 'shinR', 'footR'],
  shinL: ['shinL', 'footL'],
  shinR: ['shinR', 'footR'],
  footL: ['footL'],
  footR: ['footR'],
};
const LEG = /^(thigh|shin|foot)/,
  CORE = ['pelvis', 'torso', 'head'];
const turnZ = a => new Q4().setFromAxisAngle(Z, a);
let made = 0;

export const MobsMixin = {
  makeMobs() {
    this.mobs = [];
    this.corpses = [];
    this.mobWait = 1.5;
    for (let i = 0; i < this.cfg.mobs; i++) this.spawnMob(true);
    // guard posts in the ship (only when there are robots at all): dozing until a fighter comes near, never sent elsewhere
    if (this.map && this.cfg.mobs > 0)
      for (const g of this.map.guards)
        for (let k = 0; k < g.count; k++) {
          const a = (k / g.count) * 2 * Math.PI,
            z = this.spawnMob(true, this.map.free(new V3(g.x + Math.sin(a) * 1.3, 0, g.z + Math.cos(a) * 1.3), 0.4));
          if (z) z.guard = g.machine;
        }
  },
  // Asleep: scattered about the arena, slumped where they stand. Otherwise: shambling in from the edge.
  // In the ship both come from the map's robot spots (the cargo hold), a little apart, never close to a fighter.
  spawnMob(asleep, post = null) {
    const F = this.F,
      m = this.M;
    let at = post;
    const spots = this.map ? this.map.rooms.flatMap(r => r.robots) : null;
    for (let k = 0; k < 40 && !at && spots; k++) {
      const s = spots[(Math.random() * spots.length) | 0],
        p = new V3(s.x + (Math.random() - 0.5) * 2, 0, s.z + (Math.random() - 0.5) * 2);
      this.map.free(p, 0.4);
      if (
        this.crew.some(c => p.distanceTo(c.F.pos) < (asleep ? 6 : 9)) ||
        (m.alive && p.distanceTo(m.pos.clone().setY(0)) < 4.5) ||
        this.mobs.some(z => z.alive && z.pos.distanceTo(p) < 1.5)
      )
        continue;
      at = p;
    }
    for (let k = 0; k < 40 && !at && !spots; k++) {
      const a = Math.random() * 2 * Math.PI,
        r = asleep ? 6 + Math.random() * 9 : 15 + Math.random() * 3,
        p = new V3(Math.sin(a) * r, 0, Math.cos(a) * r);
      if (
        this.crew.some(c => p.distanceTo(c.F.pos) < (asleep ? 6 : 9)) ||
        (m.alive && p.distanceTo(m.pos.clone().setY(0)) < 4.5) ||
        this.mobs.some(z => z.alive && z.pos.distanceTo(p) < 1.5)
      )
        continue;
      at = p;
    }
    if (!at) return null;
    const w = this.world,
      g = robotGrids(++made),
      min = RAPIER.CoefficientCombineRule.Min,
      yaw = yawOf(F.pos.clone().sub(at)) + (Math.random() - 0.5) * (asleep ? 3 : 0.6);
    const z = {
      id: made,
      alive: true,
      pos: at.clone(),
      yaw,
      mode: asleep ? 'doze' : 'walk',
      t: Math.random() * 3,
      hp: ROBOT_LIFE,
      parts: {},
      jmap: {},
      from: {},
      limbs: {},
      rise: 1,
      rag: false,
      crawl: false,
      eye: asleep ? 0.1 : 1,
      nod: 0.7,
      tw: 0,
      ls: null,
      roll: (Math.random() - 0.5) * 0.7,
      pace: 0.8 + Math.random() * 0.45,
      limp: Math.random() < 0.5 ? 1 : -1,
      stall: 2 + Math.random() * 5,
      rest: 0,
      hitBy: -1,
      grab: 0,
      seed: Math.random() * 100,
      jerk: 0,
      was: new V3(),
    };
    z.root = w.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(at.x, H, at.z)
        .setCanSleep(false)
        .setGravityScale(G / 9.81)
        .lockRotations(),
    );
    z.col = w.createCollider(
      RAPIER.ColliderDesc.capsule(0.6, 0.28)
        .setMass(ROBOT_KG)
        .setFriction(0)
        .setFrictionCombineRule(min)
        .setRestitutionCombineRule(min)
        .setCollisionGroups(groups(GROUP.mob, GROUP.ground | GROUP.fighter | GROUP.limb | GROUP.monster | GROUP.mob)),
      z.root,
    );
    z.ref = { z, owner: 'Z', role: 'robot', attached: false, rb: z.root, mass: ROBOT_KG };
    this.byCol.set(z.col.handle, z.ref);
    for (const k in g) {
      const p = new Part(g[k], 'Z', k);
      p.z = z;
      p.dens = this.density(p);
      z.parts[k] = p;
      this.parts.add(p);
    }
    z.gait = new Gait(LEGS, at, yaw);
    this.poseMob(z);
    for (const k in z.parts) z.parts[k].save();
    this.mobs.push(z);
    this.emit('zarrive', { p: at.clone(), asleep });
    return z;
  },

  // ================================================================ each step, before the physics
  stepMobs() {
    const c = this.cfg;
    this.mobWait -= DT;
    let alive = 0;
    for (const k of this.crew) k.F.held = 0;
    for (const z of this.mobs)
      if (z.alive) {
        if (!z.guard) alive++; // guards are extra and are not replaced
        const foe = this.bind(this.foeOf(z)); // each robot goes for the nearest fighter
        this.thinkMob(z);
        if (z.alive && z.grab > 0 && !z.rag) foe.F.held++;
      }
    if (alive < c.mobs && this.mobWait <= 0 && !this.systems) {
      this.spawnMob(false);
      this.mobWait = 2.5 + Math.random() * 2.5;
    } // the fallen are replaced, one at a time (in the ship the fabricator makes them: see ship.js)
    for (const k of this.crew) {
      const F = k.F;
      if (F.held >= 3 && F.up) {
        this.bind(k);
        this.log.dragged = (this.log.dragged || 0) + 1;
        this.emit('dragged', { p: F.pos.clone() });
        this.fall();
      }
    } // a pack hanging on drags the fighter down
    this.mobs = this.mobs.filter(z => z.alive);
    for (const z of this.mobs)
      if (!z.rag) {
        const v = z.root.linvel();
        z.was.set(v.x, v.y, v.z);
      }
    // the dead stay a while, then sink into the floor
    const now = this.time;
    for (const c of this.corpses)
      if (!c.sink && (now - c.t > 14 || this.corpses.length - this.corpses.indexOf(c) > 7)) {
        c.sink = now;
        for (const p of c.parts)
          if (p.rb && p.col) {
            p.col.setCollisionGroups(0);
            p.rb.setLinearDamping(4);
          }
      }
    this.corpses = this.corpses.filter(c => {
      if (!c.sink || now - c.sink < 1.6) return true;
      for (const p of c.parts) this.dropPart(p);
      return false;
    });
    for (const c of this.corpses)
      if (!c.sink && now - c.t < 4 && c.P) this.limp(c.P, Math.min(1, (now - c.t) / 0.12), now - c.t < 0.7 ? 34 : 6);
  },
  dropPart(p) {
    if (p.rb) this.world.removeRigidBody(p.rb);
    if (p.col) this.byCol.delete(p.col.handle);
    p.rb = p.col = null;
    p.on = false;
    this.parts.delete(p);
  },
  limp(P, grip, tone) {
    for (const j of SKELETON) {
      const a = P[j.a],
        b = P[j.b];
      if (a && b && a.rb && b.rb && a.rb.isValid() && b.rb.isValid()) loosely(a, b, j.rest, j.lo, j.hi, tone, grip);
    }
  },

  thinkMob(z) {
    const F = this.F,
      m = this.M;
    z.t += DT;
    z.grab -= DT;
    z.rest -= DT;
    z.jerk *= Math.exp(-DT / 0.12);
    if (z.rag) return this.stepRagMob(z);
    const rp = z.root.translation(),
      v = toV(z.root.linvel());
    z.pos.set(rp.x, 0, rp.z);
    const to = F.pos.clone().sub(z.pos).setY(0),
      dist = to.length(),
      face = wrap(yawOf(to) - z.yaw);
    let speed = 0,
      goal = yawOf(to),
      turn = 1.5,
      lit = 1;
    const near = F.up && dist < 1.55 && Math.abs(face) < 0.5,
      set = mode => {
        z.mode = mode;
        z.t = 0;
      };
    switch (z.mode) {
      case 'doze':
        lit = 0.08 + (Math.random() < 0.012 ? 0.5 : 0);
        goal = z.yaw;
        if ((dist < 6.5 && F.up) || (dist < 10 && this.menacing()) || (z.t > 9 + (z.seed % 12) && !z.guard)) {
          set('wake');
          this.emit('zwake', { p: z.pos.clone().setY(1.7) });
        }
        break;
      case 'wake':
        lit = z.t < 0.5 ? (Math.random() < 0.5 ? 1 : 0.1) : 1;
        goal = z.yaw + face * Math.min(1, z.t);
        if (z.t > 0.25 && z.t < 0.3) z.jerk = 1;
        if (z.t > 0.8) set('walk');
        break;
      case 'stall':
        lit = Math.random() < 0.15 ? 0.1 : 0.85;
        turn = 0.3;
        if (Math.random() < 0.02) z.jerk = 1;
        if (z.t > 0.6 + (z.seed % 1)) {
          set('walk');
          z.stall = 3 + Math.random() * 5;
        }
        break; // the light flickers, it forgets what it was doing
      case 'reach':
        turn = 2.2;
        if (z.t > 0.7) {
          set('swipe');
          z.swung = false;
          this.emit('zswing', { p: z.pos.clone().setY(1.4) });
        }
        break; // a slow, plain tell
      case 'swipe':
        speed = 2.1;
        turn = 0.5;
        if (!z.swung && z.t > 0.13) {
          z.swung = true;
          if (F.up && F.mode !== 'dodge' && dist < 1.5 && Math.abs(face) < 1) this.mobHits(z);
        }
        if (z.t > 0.3 && z.mode === 'swipe') {
          set('recover');
          z.rest = 0.9 + Math.random() * 0.6;
        }
        break;
      case 'hold':
        speed = dist > 0.95 ? 2 : 0;
        turn = 4;
        if (z.grab <= 0 || !F.up || F.mode === 'dodge') {
          set('recover');
          z.grab = 0;
          z.rest = 0.8;
        }
        break;
      case 'recoil':
        speed = -1.3;
        turn = 0.5;
        if (z.t > 0.55) set('recover');
        break;
      case 'recover':
        speed = 0.4 * z.pace;
        if (z.t > 0.7) set('walk');
        break;
      case 'rise':
        speed = 0;
        if (z.rise >= 1) set('walk');
        break;
      default: {
        // walk: toward the fighter, never in a hurry, sometimes losing the thread
        if (!F.up && dist < 1.3) break;
        speed =
          (dist > 1.1 ? 1.05 : 0) *
          z.pace *
          (0.55 + 0.45 * Math.abs(Math.sin(this.time * 2.6 + z.seed))) *
          (z.crawl ? 0.55 : 1);
        // in the ship, the way to a fighter in another room goes through the doors
        const way = this.map ? this.map.route(z.pos, F.pos, z.keys ? { r: MOB_R, keys: z.keys } : MOB_R) : null,
          go = way && !way.direct ? way.p.clone().sub(z.pos).setY(0) : to;
        if (Math.abs(way && !way.direct ? wrap(yawOf(go) - z.yaw) : face) > 1.1) speed *= 0.2;
        const steer = go.clone().normalize();
        for (const o of this.mobs)
          if (o !== z && o.alive) {
            const d = z.pos.clone().sub(o.pos).setY(0),
              r = d.length();
            if (r < 1.2 && r > 0.01) steer.addScaledVector(d, ((1.2 - r) / r) * 1.2);
          }
        if (m.alive) {
          const d = z.pos.clone().sub(m.pos).setY(0),
            r = d.length();
          if (r < 4.5) steer.addScaledVector(d, ((4.5 - r) / r) * 0.8);
        }
        goal = yawOf(steer);
        if ((z.stall -= DT) <= 0 && dist > 2.5) set('stall');
        else if (near && z.rest <= 0 && !z.crawl) set('reach');
        else if (near && z.rest <= 0 && z.crawl && dist < 1.1) set('reach');
        break;
      }
    }
    z.eye += ((z.mode === 'doze' ? lit : Math.random() < 0.006 ? 0 : lit) - z.eye) * 0.3; // half awake: the light never quite holds steady
    z.yaw += clamp(wrap(goal - z.yaw), -turn * DT, turn * DT);
    if (z.rise < 1) speed = 0;
    const want = z.mode === 'hold' ? to.clone().normalize().multiplyScalar(speed) : yawDir(z.yaw).multiplyScalar(speed),
      grounded = z.root.translation().y < (z.crawl ? 0.35 : H + 0.05);
    if (grounded)
      z.root.applyImpulse(limit(want.sub(v).setY(0).multiplyScalar(12), 26).multiplyScalar(ROBOT_KG * DT), true);
  },

  // A swipe that reached the fighter. A shield or a held haft takes it; otherwise it shoves, and the robot hangs on.
  mobHits(z) {
    const F = this.F,
      sh = F.sh,
      from = yawOf(z.pos.clone().sub(F.pos)),
      away = yawDir(from + Math.PI),
      guard =
        (F.arm === 'sword' && sh.up && sh.broken <= 0 && Math.abs(wrap(from - sh.yaw)) < 1) ||
        (F.arm === 'mallet' && this.blocking() && Math.abs(wrap(from - F.aimYaw)) < 1);
    if (guard) {
      const P = this.guardPower(from);
      sh.hit = 0.3;
      this.log.shield.push('block robot');
      this.emit('block', {
        what: 'robot',
        p: F.pos
          .clone()
          .addScaledVector(yawDir(from), 0.85)
          .setY(1.2 + F.air),
        n: yawDir(from),
        s: 1.2,
        air: F.air > 0.2,
      });
      if (P > 0.62) this.knockMob(z, yawDir(from).multiplyScalar(4.2).setY(2.2));
      else {
        z.mode = 'recoil';
        z.t = 0;
        z.root.setLinvel(yawDir(from).multiplyScalar(2.2), true);
      }
      F.root.applyImpulse(away.clone().multiplyScalar(0.35 * F.kg), true);
      return;
    }
    const k = this.fighterGive(from),
      dv = away.clone().multiplyScalar(1.1);
    F.root.applyImpulse(dv.clone().multiplyScalar(k * F.kg), true);
    this.shocked(dv, 1.45 * k);
    z.grab = 1.1;
    z.mode = 'hold';
    z.t = 0;
    this.log.robotHits = (this.log.robotHits || 0) + 1;
    this.emit('zhit', { p: F.pos.clone().setY(1.3 + F.air), what: 'robot' });
  },

  // ================================================================ after the physics: what pushed it, then where its cubes go
  mobsAfter() {
    for (const z of this.mobs) {
      if (!z.alive) continue;
      const F = this.bind(this.foeOf(z)).F;
      if (z.rag) {
        this.poseMob(z);
        continue;
      }
      const v = toV(z.root.linvel()),
        dv = v.clone().sub(z.was).setY(0),
        hit = dv.length();
      if (hit > KNOCK) {
        // general: whatever moved it this hard, it goes over. The fighter's body only does harm in a move made to do harm.
        let byF = null,
          byM = false;
        this.world.contactPairsWith(z.col, o => {
          const c = this.crew.find(c => o.handle === c.F.col.handle || o.handle === c.F.sh.col.handle);
          if (c) byF = c.F;
          else {
            const p = this.byCol.get(o.handle),
              rb = o.parent();
            if ((p && p.owner === 'M') || (rb && this.M.alive && rb.handle === this.M.root.handle)) byM = true;
          }
        });
        const harm = (hit - KNOCK) * 1.1,
          at = z.pos.clone().setY(1.1),
          dir = dv.clone().normalize();
        this.knockMob(z, v.clone().setY(Math.max(v.y, 1.2 + hit * 0.18)));
        if ((byF && ['bash', 'thrust', 'leap'].includes(byF.mode)) || byM) {
          if (byF) this.bind(this.crew[byF.i]);
          if (byF && byF.mode === 'bash' && z.hitBy !== byF.stamp) {
            z.hitBy = byF.stamp;
            this.log.met.push('bash robot');
          }
          this.hurtMob(z, harm, { kind: 'blunt', at, dir, size: 0.6 });
          this.bind(this.crew[F.i]);
        }
      }
      this.poseMob(z);
    }
  },
  knockMob(z, v) {
    if (!z.alive || z.rag) return;
    z.rag = true;
    z.t = 0;
    z.grab = 0;
    z.mode = 'down';
    this.ragMob(z, v);
    this.log.robotsDown = (this.log.robotsDown || 0) + 1;
    this.emit('zfall', { p: z.pos.clone() });
  },
  ragMob(z, v, spin = new V3(v.z, 0, -v.x).multiplyScalar(0.5)) {
    const P = z.parts,
      c = z.pos.clone().setY(0.7);
    if (z.root.isEnabled()) z.root.setEnabled(false);
    for (const n of 'LR')
      if (P['farm' + n] && P['uarm' + n]) {
        const p = P['farm' + n];
        p.q.copy(frame(UP.clone().applyQuaternion(p.q), Z.clone().applyQuaternion(P['uarm' + n].q)));
      }
    for (const k in P) {
      const p = P[k];
      if (p.rb) continue;
      p.rb = this.bodyFor(
        p,
        GROUP.rag,
        GROUP.ground | GROUP.monster | GROUP.limb,
        v.clone().add(spin.clone().cross(p.p.clone().sub(c))),
        spin,
      );
      p.rb.setAngularDamping(0.8);
    }
    this.joinMob(z, P);
  },
  // the same joints as the fighter's body. pick(name, at): which piece of that part holds the joint at that spot
  joinMob(z, P, pick = n => P[n]) {
    const w = this.world,
      J = (a, b, lo, hi) => {
        const pa = pick(a, P[b] && P[b].p),
          pb = pick(b, P[b] && P[b].p);
        if (!pa || !pb || !pa.rb || !pb.rb) return;
        const at = pb.p.clone().sub(pa.p).applyQuaternion(pa.q.clone().invert());
        let j;
        if (lo === undefined)
          j = w.createImpulseJoint(RAPIER.JointData.spherical(at, { x: 0, y: 0, z: 0 }), pa.rb, pb.rb, true);
        else {
          j = w.createImpulseJoint(
            RAPIER.JointData.revolute(at, { x: 0, y: 0, z: 0 }, { x: 1, y: 0, z: 0 }),
            pa.rb,
            pb.rb,
            true,
          );
          j.setLimits(lo, hi);
        }
        z.jmap[b] = j;
      };
    J('pelvis', 'torso');
    J('torso', 'head');
    for (const s of 'LR') {
      J('torso', 'uarm' + s);
      J('uarm' + s, 'farm' + s);
      J('pelvis', 'thigh' + s);
      J('thigh' + s, 'shin' + s, 0.03, 2.2);
      J('shin' + s, 'foot' + s, -0.4, 0.85);
    }
  },
  stepRagMob(z) {
    // limp for a moment, then it pulls itself back together
    const P = z.parts,
      core = P.pelvis || P.torso || P.head;
    if (!core || !core.rb) return;
    this.limp(P, Math.min(1, z.t / 0.12), z.t < 0.7 ? 34 : 6);
    z.pos.set(core.p.x, 0, core.p.z);
    z.eye = Math.random() < 0.1 ? 0.6 : 0.1;
    if (z.t < 1.7 + (z.seed % 1) || (core.rb.linvel().y ** 2 > 0.2 && z.t < 4)) return;
    for (const k in P) {
      const p = P[k];
      z.from[k] = { p: p.p.clone(), q: p.q.clone() };
      this.world.removeRigidBody(p.rb);
      if (p.col) this.byCol.delete(p.col.handle);
      p.rb = p.col = null;
    }
    z.jmap = {};
    if (this.F.pos.distanceTo(z.pos) < 0.9)
      z.pos.addScaledVector(z.pos.clone().sub(this.F.pos).setY(0).normalize(), 0.9 - this.F.pos.distanceTo(z.pos));
    if (this.map) this.map.free(z.pos, 0.3); // never stand up inside a wall
    z.root.setEnabled(true);
    z.root.setTranslation({ x: z.pos.x, y: z.crawl ? 0.3 : H, z: z.pos.z }, true);
    z.root.setLinvel({ x: 0, y: 0, z: 0 }, true);
    z.rag = false;
    z.rise = 0;
    z.limbs = {};
    z.ls = null;
    z.mode = 'rise';
    z.t = 0;
    z.gait.place(z.pos, z.yaw);
  },

  // ================================================================ harm
  hurtMob(z, amount, how) {
    if (!z.alive) return;
    z.hp -= amount;
    z.grab = 0;
    if (z.mode === 'doze') {
      z.mode = 'wake';
      z.t = 0;
    }
    this.emit('zhurt', { p: how.at.clone(), amount });
    if (z.hp <= 0) return this.killMob(z, how);
    const k = how.part && how.part.z === z && z.parts[how.part.role] === how.part ? how.part.role : null;
    if (how.kind !== 'cut' || !k) return;
    if (k === 'head') return this.killMob(z, how); // off at the neck
    if (CHAIN[k] && Math.random() < (LEG.test(k) ? 0.55 : 0.75)) this.severMob(z, k, how.dir); // the blade takes what it went through
  },
  severMob(z, k, dir) {
    const P = z.parts,
      names = CHAIN[k].filter(n => P[n]),
      out = [];
    if (!names.length) return;
    const src = (P.pelvis && P.pelvis.rb) || (z.root && z.root.isEnabled() ? z.root : null),
      v = src ? toV(src.linvel()) : new V3();
    for (const n of names) {
      const p = P[n];
      delete P[n];
      if (z.jmap[n]) {
        try {
          this.world.removeImpulseJoint(z.jmap[n], true);
        } catch {}
        delete z.jmap[n];
      }
      p.role = 'chunk';
      p.gone = true;
      out.push(p);
      if (!p.rb) {
        p.rb = this.bodyFor(
          p,
          GROUP.debris,
          GROUP.ground | GROUP.fighter | GROUP.rag | GROUP.debris,
          v
            .clone()
            .addScaledVector(dir, 3)
            .add(new V3(0, 2, 0)),
          new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(8),
        );
        p.rb.setAngularDamping(0.6);
      } else {
        p.me = GROUP.debris;
        p.hits = GROUP.ground | GROUP.fighter | GROUP.rag | GROUP.debris;
        p.col.setCollisionGroups(groups(p.me, p.hits));
      }
    }
    for (let i = 0; i + 1 < out.length; i++) {
      const a = out[i],
        b = out[i + 1],
        at = b.p.clone().sub(a.p).applyQuaternion(a.q.clone().invert());
      this.world.createImpulseJoint(RAPIER.JointData.spherical(at, { x: 0, y: 0, z: 0 }), a.rb, b.rb, true);
    } // an arm comes off whole, elbow and all
    const g = out[0].grid;
    g.each((x, y, z2, m, i) => {
      if (y >= g.ny - 2) g.heat[i] = this.time;
    });
    out[0].version++; // the cut end glows
    this.corpses.push({ t: this.time, parts: out });
    this.log.severed.push('robot ' + k.replace(/[LR]$/, ''));
    this.emit('zsever', { p: out[0].p.clone(), what: LEG.test(k) ? 'leg' : 'arm', dir: dir.clone() });
    this.emit('melt', { pts: [out[0].p.clone(), out[0].p.clone()], v: new V3(), dir: dir.clone(), s: 5 });
    if (LEG.test(k)) this.crawlMob(z);
  },
  crawlMob(z) {
    // a leg gone: down on its front, pulling itself along
    if (z.crawl) return;
    z.crawl = true;
    const w = this.world,
      min = RAPIER.CoefficientCombineRule.Min;
    this.byCol.delete(z.col.handle);
    w.removeCollider(z.col, true);
    z.col = w.createCollider(
      RAPIER.ColliderDesc.ball(0.3)
        .setMass(ROBOT_KG)
        .setFriction(0)
        .setFrictionCombineRule(min)
        .setRestitutionCombineRule(min)
        .setCollisionGroups(groups(GROUP.mob, GROUP.ground | GROUP.fighter | GROUP.limb | GROUP.monster | GROUP.mob)),
      z.root,
    );
    this.byCol.set(z.col.handle, z.ref);
    if (!z.rag) {
      const t = z.root.translation();
      z.root.setTranslation({ x: t.x, y: 0.3, z: t.z }, true);
      z.from = {};
      for (const k in z.parts) z.from[k] = { p: z.parts[k].p.clone(), q: z.parts[k].q.clone() };
      z.rise = 0;
      z.limbs = {};
      z.mode = 'rise';
      z.t = 0;
    }
  },
  scorchMob(p, at, r) {
    const g = p.grid,
      w = new V3();
    g.each((x, y, z2, m, i) => {
      if (p.world(w.set(g.lx(x), g.ly(y), g.lz(z2))).distanceTo(at) < r + V) g.heat[i] = this.time - 0.1;
    });
    p.version++;
  }, // a bolt only scorches a living robot; the shot that ends it burns right through
  // Burn a channel into one part; whatever is no longer joined falls away. A limb burned mostly through comes off.
  woundMob(p, at, dir, r, deep = 0.45) {
    const z = p.z,
      g = p.grid,
      gone = [],
      w = new V3(),
      rel = new V3();
    g.each((x, y, z2, m, i) => {
      p.world(w.set(g.lx(x), g.ly(y), g.lz(z2)));
      rel.copy(w).sub(at);
      const a = rel.dot(dir);
      if (a < -0.1 || a > deep) return;
      const d = Math.sqrt(Math.max(0, rel.lengthSq() - a * a));
      if (d < r) gone.push([x, y, z2, w.clone()]);
      else if (d < r + V * 1.3) g.heat[i] = this.time - 0.2;
    });
    for (const [x, y, z2] of gone) g.set(x, y, z2, 0);
    if (gone.length) this.emit('melt', { pts: gone.map(x => x[3]), v: new V3(), dir: dir.clone(), s: 6 });
    const { label, sizes } = g.components();
    if (sizes.length > 1) {
      const keep = sizes.indexOf(Math.max(...sizes));
      g.each((x, y, z2, m, i) => {
        if (label[i] !== keep) g.set(x, y, z2, 0);
      });
    }
    p.version++;
    if (!z.alive || z.parts[p.role] !== p) return;
    if (g.count < p.start * 0.45) {
      if (CHAIN[p.role]) this.severMob(z, p.role, dir);
      else this.killMob(z, { kind: 'pierce', at, dir, size: 0.3 });
    }
  },

  // ================================================================ the end: cut in two, smashed, or holed, and then a ragdoll
  killMob(z, how) {
    if (!z.alive) return;
    z.alive = false;
    if (this.systems) this.wrecks = (this.wrecks || 0) + 1; // in the ship, haulers take its scrap back to the pile
    z.eye = 0;
    z.grab = 0;
    z.hp = 0;
    const P = z.parts,
      dir = (how.dir || new V3(0, 0, 1)).clone().setY(0).normalize(),
      base = toV((P.pelvis && P.pelvis.rb ? P.pelvis.rb : z.root).linvel()),
      free = [],
      extra = {};
    const shards = (p, ids, label) => {
      for (const id of ids) {
        const q = new Part(p.grid.extract(label, id), 'Z', p.role);
        q.z = z;
        q.dens = p.dens;
        q.p.copy(p.p);
        q.q.copy(p.q);
        q.pp.copy(p.pp);
        q.pq.copy(p.pq);
        q.refresh();
        this.parts.add(q);
        (extra[p.role] ||= []).push(q);
      }
    };
    if (how.kind === 'cut') {
      // one plane through everything: the layer it passed through melts, each side becomes its own pieces
      const n = (how.n || new V3().crossVectors(dir, UP)).clone().normalize(),
        o = how.at,
        w = new V3(),
        melt = [];
      for (const k in P) {
        const p = P[k],
          g = p.grid,
          label = new Int16Array(g.mat.length).fill(-1);
        let hi = 0;
        g.each((x, y, z2, m, i) => {
          p.world(w.set(g.lx(x), g.ly(y), g.lz(z2)));
          const d = w.clone().sub(o).dot(n);
          if (Math.abs(d) < 0.05) {
            g.set(x, y, z2, 0);
            if (melt.length < 60) melt.push(w.clone());
            for (const [a, b, c] of [
              [1, 0, 0],
              [-1, 0, 0],
              [0, 1, 0],
              [0, -1, 0],
              [0, 0, 1],
              [0, 0, -1],
            ])
              if (g.get(x + a, y + b, z2 + c)) g.heat[g.i(x + a, y + b, z2 + c)] = this.time;
          } else {
            label[i] = d > 0 ? 1 : 0;
            hi += d > 0;
          }
        });
        if (hi && hi < g.count) shards(p, [1], label);
      }
      if (melt.length) this.emit('melt', { pts: melt, v: base.clone(), dir: dir.clone(), s: 8 });
      z.cutN = n;
      z.cutO = o.clone();
    } else if (how.kind === 'blunt') {
      const r = Math.max(0.45, (how.size || 0.6) * 0.75),
        c = how.at.clone().addScaledVector(dir, r * 0.3),
        seeds = Array.from({ length: 16 }, () =>
          c.clone().add(new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(r * 1.6)),
        );
      const had = new Set(this.parts);
      for (const k in P) if (P[k].p.distanceTo(c) < P[k].rad + r) this.shatter(P[k], c, r, seeds, dir);
      for (const q of this.parts) if (!had.has(q)) (extra.shards ||= []).push(q);
    } else {
      const r = how.size || 0.24,
        w = new V3(),
        rel = new V3(),
        o = how.at.clone().addScaledVector(dir, -0.6),
        melt = [];
      for (const k in P) {
        const p = P[k],
          g = p.grid;
        g.each((x, y, z2, m, i) => {
          p.world(w.set(g.lx(x), g.ly(y), g.lz(z2)));
          rel.copy(w).sub(o);
          const a = rel.dot(dir),
            d = Math.sqrt(Math.max(0, rel.lengthSq() - a * a));
          if (a < 0) return;
          if (d < r) {
            g.set(x, y, z2, 0);
            if (melt.length < 50) melt.push(w.clone());
          } else if (d < r + V * 1.5) g.heat[i] = this.time;
        });
      }
      if (melt.length) this.emit('melt', { pts: melt, v: base.clone(), dir: dir.clone(), s: 9 });
    }
    for (const k in P) {
      const p = P[k];
      if (!this.parts.has(p) || !p.grid.count) {
        if (this.parts.has(p)) this.dropPart(p);
        delete P[k];
        continue;
      }
      const { label, sizes } = p.grid.components();
      if (sizes.length > 1) {
        const keep = sizes.indexOf(Math.max(...sizes)),
          ids = [];
        for (let i = 0; i < sizes.length; i++)
          if (i !== keep) {
            if (sizes[i] < 6)
              p.grid.each((x, y, z2, m, j) => {
                if (label[j] === i) p.grid.set(x, y, z2, 0);
              });
            else ids.push(i);
          }
        shards(p, ids, label);
      }
      p.refresh();
      p.version++;
    }
    // bodies for every piece; each joint goes to whichever piece of its part still holds that spot
    this.byCol.delete(z.col.handle);
    this.world.removeRigidBody(z.root);
    z.root = null;
    const push = how.kind === 'blunt' ? 5.5 : how.kind === 'pierce' ? 2.2 : 1.2,
      all = [];
    for (const k in P) {
      const p = P[k];
      all.push(p);
      if (p.rb) {
        const v = toV(p.rb.linvel()).addScaledVector(dir, push);
        p.rb.setLinvel(v, true);
        this.fitCollider(p);
      }
    }
    for (const k in extra) for (const q of extra[k]) all.push(q);
    const vel = p => {
      const v = base
        .clone()
        .addScaledVector(dir, push)
        .add(new V3(0, how.kind === 'blunt' ? 2.5 : 0.8, 0));
      if (z.cutN) {
        const s =
          Math.sign(
            p
              .world(new V3(...p.b.mid))
              .sub(z.cutO)
              .dot(z.cutN),
          ) || 1;
        v.addScaledVector(z.cutN, s * 1.4);
        if (s > 0) v.y += 1.2;
      }
      return v;
    };
    for (const p of all)
      if (!p.rb) {
        p.rb = this.bodyFor(
          p,
          GROUP.rag,
          GROUP.ground | GROUP.monster | GROUP.limb,
          vel(p),
          new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(
            how.kind === 'blunt' ? 9 : 3,
          ),
        );
        p.rb.setAngularDamping(0.8);
      }
    for (const j of Object.values(z.jmap))
      try {
        this.world.removeImpulseJoint(j, true);
      } catch {}
    z.jmap = {};
    const holds = (name, at) => {
      const opts = [P[name], ...(extra[name] || [])].filter(Boolean);
      if (!at || opts.length < 2) return P[name] && P[name].grid.count ? P[name] : opts[0];
      let best = null,
        bd = 0.22;
      for (const q of opts) {
        const l = at.clone().sub(q.p).applyQuaternion(q.q.clone().invert()),
          i = q.grid.nearest(l.x, l.y, l.z, bd);
        if (i >= 0) {
          const x = i % q.grid.nx,
            y = ((i / q.grid.nx) | 0) % q.grid.ny,
            zz = (i / (q.grid.nx * q.grid.ny)) | 0,
            d = Math.hypot(q.grid.lx(x) - l.x, q.grid.ly(y) - l.y, q.grid.lz(zz) - l.z);
          if (d < bd) {
            bd = d;
            best = q;
          }
        }
      }
      return best;
    };
    const map = {};
    for (const k in P) map[k] = P[k];
    this.joinMob(z, map, holds);
    for (const p of all) p.role = 'chunk';
    this.corpses.push({ t: this.time, parts: all, P: map });
    this.log.robots = (this.log.robots || 0) + 1;
    this.log.robotEnds = this.log.robotEnds || {};
    this.log.robotEnds[how.kind] = (this.log.robotEnds[how.kind] || 0) + 1;
    const F = this.F,
      e = yawDir(F.aimYaw),
      side = z.cutN ? new V3().crossVectors(z.cutN, e).normalize() : yawDir(F.aimYaw + Math.PI / 2);
    this.emit('zdie', {
      kind: how.kind,
      p: how.kind === 'cut' ? F.pos.clone().setY(how.at.y) : how.at.clone(),
      at: how.at.clone(),
      dir,
      e,
      side,
      R: 2.7,
      way: F.over ? -1 : F.dir || 1,
    });
  },

  // ================================================================ weapons meeting robots
  // The blade's sweep this step, checked against every cube of every robot near it. Each robot is struck once per stroke; the blade does not stop.
  bladeMobs(a0, a1, live) {
    const F = this.F;
    if (!live) return;
    const kind = F.mode === 'thrust' ? 'pierce' : 'cut',
      harm = HARM[F.mode] || 3;
    for (const z of this.mobs) {
      if (!z.alive || z.hitBy === F.stamp || z.pos.distanceTo(F.pos) > 3.6) continue;
      let hit = null;
      for (let s = 1; s <= 4 && !hit; s++) {
        const A = a0[0].clone().lerp(a1[0], s / 4),
          B = a0[1].clone().lerp(a1[1], s / 4),
          A0 = a0[0].clone().lerp(a1[0], (s - 1) / 4),
          B0 = a0[1].clone().lerp(a1[1], (s - 1) / 4);
        for (let i = 0; i <= 14 && !hit; i++) {
          const q = A.clone().lerp(B, i / 14);
          for (const k in z.parts) {
            const p = z.parts[k];
            if (p.p.distanceTo(q) > p.rad + 0.1 || !this.cellAt(p, q)) continue;
            const was = A0.clone().lerp(B0, i / 14),
              mv = q.clone().sub(was);
            hit = { p, q, mv, along: B.clone().sub(A).normalize() };
            break;
          }
        }
      }
      if (!hit) continue;
      z.hitBy = F.stamp;
      const dir =
          kind === 'pierce'
            ? hit.along.clone()
            : hit.mv.lengthSq() > 1e-6
              ? hit.mv.clone().normalize()
              : yawDir(F.aimYaw),
        n = new V3().crossVectors(hit.along, dir);
      if (n.lengthSq() < 1e-4) n.crossVectors(dir, UP);
      n.normalize();
      this.log.met.push(F.mode + ' robot');
      this.emit('slice', { p: hit.q.clone(), dir: dir.clone(), s: 9, J: 40, what: 'robot' });
      this.emit('melt', { pts: [hit.q.clone(), hit.q.clone(), hit.q.clone()], v: new V3(), dir: dir.clone(), s: 9 });
      if (kind === 'pierce') this.woundMob(hit.p, hit.q, dir, 0.1);
      this.hurtMob(z, harm, { kind, at: hit.q, dir, n, part: hit.p, size: 0.26 });
      if (z.alive && !z.rag) {
        z.mode = 'recoil';
        z.t = 0;
        z.root.applyImpulse(
          dir
            .clone()
            .setY(0)
            .multiplyScalar(ROBOT_KG * 1.6),
          true,
        );
      }
    }
  },
  cellAt(p, w) {
    const g = p.grid,
      l = w.clone().sub(p.p).applyQuaternion(p.q.clone().invert()).divideScalar(V),
      x = Math.floor(l.x + g.ox),
      y = Math.floor(l.y + g.oy),
      z = Math.floor(l.z + g.oz);
    for (let c = -1; c <= 1; c++)
      for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) if (g.seen(x + a, y + b, z + c)) return true;
    return false;
  },
  // The mallet head passing through: every robot it meets is struck in full, and the head keeps going.
  poundMobs(a, b, power) {
    const F = this.F,
      slam = F.mode === 'leap',
      mv = b.clone().sub(a),
      u = yawDir(F.aimYaw),
      dir =
        slam || F.over
          ? u.clone()
          : u
              .clone()
              .addScaledVector(yawDir(F.aimYaw + Math.PI / 2), (F.dir || 1) * 0.6)
              .normalize();
    for (const z of this.mobs) {
      if (!z.alive || z.hitBy === F.stamp || z.pos.distanceTo(b) > 2.2) continue;
      let at = null;
      for (let i = 1; i <= 3 && !at; i++) {
        const c = a.clone().addScaledVector(mv, i / 3);
        for (const k in z.parts) {
          const p = z.parts[k];
          if (p.p.distanceTo(c) > p.rad + 0.3) continue;
          at = this.touch(p, c, 0.3);
          if (at) break;
        }
      }
      if (!at) continue;
      z.hitBy = F.stamp;
      this.log.met.push(F.mode + ' robot');
      this.emit('pound', { p: at.clone(), dir, power: power * 0.6, what: 'robot' });
      this.hurtMob(z, (slam ? HARM.leap : HARM.mallet) * power, {
        kind: 'blunt',
        at,
        dir: dir.clone().setY(0.15),
        size: 0.7,
      });
      this.knockMob(
        z,
        dir
          .clone()
          .multiplyScalar(7 * power)
          .setY(2.5),
      );
    }
  },
  quakeMobs(at, scale) {
    for (const z of this.mobs) {
      if (!z.alive) continue;
      const d = z.pos.clone().sub(at).setY(0),
        r = d.length();
      if (r > 3.2) continue;
      this.knockMob(
        z,
        d
          .normalize()
          .multiplyScalar((3.2 - r) * 2 * scale + 1)
          .setY(3 * scale),
      );
      this.hurtMob(z, HARM.quake * scale * (1.4 - (r / 3.2) * 0.8), {
        kind: 'blunt',
        at: z.pos.clone().setY(0.8),
        dir: d.clone().setY(0.4),
        size: 0.6,
      });
    }
  },
  shotMob(p, at, dir, amount, r) {
    const z = p.z;
    if (!z.rag && z.root)
      z.root.applyImpulse(
        dir
          .clone()
          .setY(0)
          .multiplyScalar(Math.min(90, amount * 50)),
        true,
      );
    this.scorchMob(p, at, r);
    if (z.alive) this.hurtMob(z, amount, { kind: 'pierce', at: at.clone(), dir: dir.clone(), part: p, size: 0.26 });
  },
  // The giant's killing blow reaches anything else in its way.
  finishMobs(f, plane) {
    for (const z of [...this.mobs]) {
      if (!z.alive) continue;
      const c = z.pos.clone().setY(1.1);
      if (plane) {
        const d = c.clone().sub(plane.from),
          along = d.dot(plane.e),
          off = d.dot(plane.n);
        if (along > 0.3 && d.length() < plane.R && Math.abs(off) < 0.7)
          this.killMob(z, {
            kind: 'cut',
            at: c.addScaledVector(plane.n, -off),
            dir: plane.side.clone(),
            n: plane.n.clone(),
          });
      } else if (f.kind === 'blunt') {
        if (c.distanceTo(f.at) < (f.size || 1.6) + 1.8)
          this.killMob(z, { kind: 'blunt', at: c, dir: c.clone().sub(f.at).setY(0.3).normalize(), size: 0.8 });
      } else {
        const d = c.clone().sub(f.at),
          a = d.dot(f.dir);
        if (a > -0.5 && a < 14 && d.addScaledVector(f.dir, -a).length() < (f.size || 0.55) + 0.45)
          this.killMob(z, {
            kind: 'pierce',
            at: f.at.clone().addScaledVector(f.dir, a),
            dir: f.dir.clone(),
            size: 0.3,
          });
      }
    }
  },
  // A robot coming in to swipe, as the fighter would see it.
  mobThreat() {
    const F = this.F;
    let best = null;
    for (const z of this.mobs) {
      if (!z.alive || z.rag || (z.mode !== 'reach' && !(z.mode === 'swipe' && z.t < 0.13))) continue;
      const d = z.pos.clone().sub(F.pos).setY(0);
      if (d.length() > 2.3) continue;
      const t = z.mode === 'reach' ? Math.max(0, 0.7 - z.t) + 0.13 : 0.13 - z.t;
      if (!best || t < best.t) best = { t, yaw: yawOf(d), h: 1.3, seg: { rb: z.root }, name: 'robot', sg: 1 };
    }
    return best;
  },

  // ================================================================ pose: slumped, lopsided, arms out in front
  poseMob(z) {
    if (z.rag || !z.alive) return;
    const P = z.parts,
      F = this.F,
      rp = z.root.translation(),
      vel = toV(z.root.linvel()).setY(0),
      fwd = yawDir(z.yaw),
      left = yawDir(z.yaw + Math.PI / 2),
      T = this.time + z.seed;
    z.pos.set(rp.x, 0, rp.z);
    const set = (k, p, q) => {
      if (!P[k]) return;
      if (z.rise < 1 && z.from[k]) {
        const e = z.rise * z.rise * (3 - 2 * z.rise),
          o = z.from[k];
        p = o.p.clone().lerp(p, e);
        q = o.q.clone().slerp(q, e);
      }
      P[k].place(p, q);
    };
    const reach = z.mode === 'reach' ? Math.min(1, z.t / 0.5) : 0,
      swipe = z.mode === 'swipe' ? Math.min(1, z.t / 0.18) : 0,
      hold = z.mode === 'hold',
      doze = z.mode === 'doze' ? 1 : 0;
    if (z.crawl) return this.poseCrawl(z, set, fwd, left, T, vel);
    const gt = z.gait;
    gt.step(DT, z.pos, vel, z.yaw, 0.24, 0);
    const lean = fwd
      .clone()
      .multiplyScalar(0.3 + 0.12 * doze + 0.4 * swipe - 0.28 * reach + (hold ? 0.15 : 0))
      .addScaledVector(left, z.limp * 0.07 + Math.sin(T * 1.3) * 0.05 * (1 - doze * 0.5))
      .addScaledVector(vel, 0.04);
    z.ls = z.ls ? z.ls.lerp(lean, 0.2) : lean.clone();
    const L = z.ls,
      hip = z.pos.clone();
    hip.y = 0.98 - 0.05 * doze - (gt.going ? gt.mid * 0.06 + Math.max(0, gt.side * z.limp) * 0.05 : 0);
    z.tw += ((swipe ? -0.5 + swipe : reach * -0.25) + Math.sin(T * 0.7) * 0.1 - z.tw) * 0.15;
    const tilt = UP.clone().addScaledVector(L, 0.9).normalize(),
      pq = frame(UP.clone().addScaledVector(L, 0.3).normalize(), yawDir(z.yaw - z.tw * 0.3)),
      tq = frame(tilt, yawDir(z.yaw + z.tw));
    set('pelvis', hip, pq);
    const waist = hip.clone().addScaledVector(tilt, 0.16);
    set('torso', waist, tq);
    const neck = waist.clone().addScaledVector(tilt, 0.71);
    const awake = z.mode !== 'doze' && z.mode !== 'stall',
      look = F.pos
        .clone()
        .setY(1.4 + F.air)
        .sub(neck),
      ly = awake ? clamp(wrap(yawOf(look) - z.yaw - z.tw), -1, 1) : Math.sin(T * 0.4) * 0.3;
    z.nod += ((doze ? 0.85 : z.mode === 'stall' ? 0.6 : reach || swipe ? -0.15 : 0.32) + z.jerk * -0.5 - z.nod) * 0.08;
    set(
      'head',
      neck,
      tq
        .clone()
        .multiply(yawQ(ly))
        .multiply(turnX(z.nod))
        .multiply(turnZ(z.roll + Math.sin(T * 1.1) * 0.12 + z.jerk * 0.3)),
    );
    for (const s of [1, -1]) {
      const n = s > 0 ? 'L' : 'R',
        sh = waist.clone().add(new V3(s * 0.47, 0.56, 0).applyQuaternion(tq)),
        sway = Math.sin(T * 2 + s) * 0.07;
      let hand;
      if (doze || z.mode === 'stall')
        hand = sh.clone().add(new V3(s * 0.12 + sway, -0.95, 0.16).applyQuaternion(tq)); // hanging
      else if (hold)
        hand = F.pos
          .clone()
          .setY(1.25 + F.air)
          .addScaledVector(yawDir(yawOf(F.pos.clone().sub(z.pos)) + Math.PI / 2), s * 0.22); // hands on the fighter
      else {
        const out = sh
            .clone()
            .addScaledVector(fwd, 0.8)
            .addScaledVector(left, -s * 0.06 + sway * 0.5)
            .setY(sh.y - 0.12 + Math.sin(T * 2.6 + s) * 0.04),
          up = sh
            .clone()
            .addScaledVector(fwd, 0.45)
            .addScaledVector(left, s * 0.3)
            .setY(sh.y + 0.5),
          down = sh
            .clone()
            .addScaledVector(fwd, 0.85)
            .addScaledVector(left, -s * 0.2)
            .setY(sh.y - 0.55);
        hand = swipe ? up.lerp(down, swipe) : out.lerp(up, reach);
      }
      const mem = (z.limbs[n] ||= {}),
        k = knee(sh, hand, 0.47, 0.6, new V3(s * 0.9, -0.7, -0.5).applyQuaternion(tq), mem);
      mem.u = follow(mem.u, sh.clone().sub(k.mid).normalize(), fwd);
      mem.f = follow(mem.f, k.mid.clone().sub(k.end).normalize(), fwd);
      set('uarm' + n, sh, mem.u);
      set('farm' + n, k.mid, mem.f);
      const f = gt.feet[s > 0 ? 0 : 1],
        hj = hip.clone().add(new V3(s * 0.15, -0.06, 0).applyQuaternion(pq)),
        ank = gt.ankle(f),
        Lg = knee(hj, ank, 0.47, 0.5, fwd.clone().addScaledVector(left, s * 0.25));
      set('thigh' + n, hj, frame(hj.clone().sub(Lg.mid).normalize(), fwd));
      set('shin' + n, Lg.mid, frame(Lg.mid.clone().sub(Lg.end).normalize(), fwd));
      set('foot' + n, Lg.end, yawQ(f.yaw).multiply(turnX(f.pitch)));
    }
    if (z.rise < 1) z.rise += DT / 0.7;
  },
  poseCrawl(z, set, fwd, left, T, vel) {
    // face down, head up, dragging itself on its hands
    const F = this.F,
      ax = fwd.clone().setY(0.28).normalize(),
      down = new V3(0, -1, 0),
      hip = z.pos.clone().setY(0.24),
      pq = frame(fwd.clone().setY(0.12).normalize(), down),
      tq = frame(ax, down);
    set('pelvis', hip, pq);
    const waist = hip.clone().addScaledVector(ax, 0.16);
    set('torso', waist, tq);
    const neck = waist.clone().addScaledVector(ax, 0.71),
      look = F.pos.clone().setY(1).sub(neck);
    set(
      'head',
      neck,
      frame(UP.clone().addScaledVector(fwd, 0.5).normalize(), yawDir(yawOf(look))).multiply(turnZ(z.roll * 0.5)),
    );
    for (const s of [1, -1]) {
      const n = s > 0 ? 'L' : 'R',
        sh = waist.clone().add(new V3(s * 0.47, 0.56, 0).applyQuaternion(tq)),
        ph = T * 1.7 + (s > 0 ? 0 : Math.PI),
        hand = sh
          .clone()
          .addScaledVector(fwd, 0.3 + 0.3 * Math.sin(ph))
          .addScaledVector(left, s * 0.22)
          .setY(0.05 + Math.max(0, Math.cos(ph)) * 0.12);
      const mem = (z.limbs[n] ||= {}),
        k = knee(sh, hand, 0.47, 0.6, UP.clone().addScaledVector(left, s * 0.6), mem);
      mem.u = follow(mem.u, sh.clone().sub(k.mid).normalize(), fwd);
      mem.f = follow(mem.f, k.mid.clone().sub(k.end).normalize(), fwd);
      set('uarm' + n, sh, mem.u);
      set('farm' + n, k.mid, mem.f);
      const hj = hip.clone().add(new V3(s * 0.15, -0.06, 0).applyQuaternion(pq)),
        foot = hip
          .clone()
          .addScaledVector(fwd, -0.95)
          .addScaledVector(left, s * (0.22 + Math.sin(T + s) * 0.04))
          .setY(0.08),
        Lg = knee(hj, foot, 0.47, 0.5, UP.clone().negate());
      set('thigh' + n, hj, frame(hj.clone().sub(Lg.mid).normalize(), down));
      set('shin' + n, Lg.mid, frame(Lg.mid.clone().sub(Lg.end).normalize(), down));
      set('foot' + n, Lg.end, frame(fwd.clone().negate(), down));
    }
    if (z.rise < 1) z.rise += DT / 0.7;
  },
};
