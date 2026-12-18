// What the fighter carries, how each weapon does its harm, and what a killing blow does to a body.
import RAPIER from '@dimforge/rapier3d-compat';
import { V3, UP, Z, clamp, wrap, yawDir, yawOf, toV, limit, lerp, ease } from './math.js';
import { V } from './voxels.js';
import { DT, GROUP, groups, Part } from './core.js';

// grip: how far the rear hand sits behind the weapon's balance point. front: the second hand. ends: the stretch that can touch things.
export const ARMS = {
  // skills: what the buttons do with it. Q is the thrust with the sword and the leap slam with the mallet; the gun has neither, and no block.
  sword: {
    hands: 1,
    mass: 7,
    grip: 0.78,
    front: -0.8,
    ends: [-0.52, 0.98],
    draw: 1,
    gather: 1,
    skills: ['attack', 'block', 'thrust', 'bash', 'dodge', 'jump'],
  },
  mallet: {
    hands: 2,
    mass: 13,
    grip: 0.82,
    front: -0.4,
    ends: [-0.6, 0.85],
    head: 0.72,
    draw: 1.35,
    gather: 1.6,
    skills: ['attack', 'block', 'slam', 'bash', 'dodge', 'jump'],
  },
  gun: {
    hands: 2,
    mass: 9,
    grip: 0.42,
    front: 0.26,
    ends: [-0.4, 1.1],
    muzzle: 1.2,
    draw: 1,
    gather: 1,
    hip: true,
    skills: ['attack', 'bash', 'dodge', 'jump'],
  },
  // mines: a short launcher held at the hip like the gun. Left click lobs a sticky mine, E sets them all off (src/mines.js).
  mines: {
    hands: 2,
    mass: 8,
    grip: 0.4,
    front: 0.24,
    ends: [-0.35, 0.8],
    muzzle: 0.78,
    draw: 1,
    gather: 1,
    hip: true,
    skills: ['attack', 'bash', 'dodge', 'jump'],
  },
};
export const HARM = {
  swing: 6,
  chop: 3,
  thrust: 11,
  leap: 12,
  quake: 4,
  bash: 3,
  mallet: 9,
  bolt: 1.7,
  beam: 13,
  mine: 7,
}; // out of 200 (LIFE in monster.js)
const BOLT = 42,
  REACH = 9;

export const ArmsMixin = {
  equip(kind) {
    const F = this.F,
      S = this.S,
      A = ARMS[kind];
    if (!A || (F && F.arm === kind && S.kind === kind)) return false;
    if (F && (!F.up || !['guard', 'recover', 'windup', 'charge', 'brace', 'fire', 'draw'].includes(F.mode)))
      return false;
    this.arm = F.arm = kind;
    S.kind = kind;
    S.mass = kind === 'sword' ? this.cfg.swordMass : A.mass;
    S.I = S.mass * 0.26;
    S.rb.setAdditionalMassProperties(
      S.mass,
      { x: 0, y: 0, z: 0 },
      { x: S.I, y: S.I, z: S.I * 0.3 },
      { x: 0, y: 0, z: 0, w: 1 },
      true,
    );
    S.tp = S.td = null;
    F.mode = 'guard';
    F.t = 0;
    F.load = 0;
    F.beam = null;
    F.queued = null;
    F.plan = null;
    F.block = F.block && A.skills.includes('block');
    this.emit('equip', { kind, p: F.pos.clone().setY(1.2) });
    return true;
  },

  // ================================================================ health, and the blow that ends it
  // how: { kind: cut | blunt | pierce, at, dir, over, size }. The blow that empties the monster is carried out in full at the end of this step.
  hurt(amount, how) {
    const m = this.M;
    if (!m.alive || this.finish) return;
    const { k } = this.monsterGive(yawOf(this.F.pos.clone().sub(m.pos)));
    m.hp -= amount * k;
    this.log.harm = (this.log.harm || 0) + amount * k;
    this.emit('hurt', { p: how.at.clone(), amount: amount * k });
    if (m.hp <= 0) this.finish = { ...how, by: this.who, at: how.at.clone(), dir: how.dir.clone().normalize() };
  },
  finishNow() {
    const f = this.finish,
      F = this.F,
      m = this.M;
    this.finish = null;
    if (!m.alive) return;
    m.hp = 0;
    const aimed = F.mark && F.mark.limb && this.parts.has(F.mark) && F.mark.attached ? F.mark : null,
      mine = p => p.owner !== 'F' && !p.z;
    const heart = (aimed || m.body).world(new V3(...(aimed || m.body).b.mid));
    this.killMonster();
    this.log.finish = f.kind;
    if (f.kind === 'cut') {
      // one clean plane, far past the tip of the blade, through everything in it
      const u = yawDir(F.aimYaw),
        from = F.pos.clone().setY(1.25 + F.air),
        to = aimed ? heart : heart.clone().setY(Math.max(heart.y * 0.9, 1.2)),
        e = to.clone().sub(from);
      const flat = Math.hypot(e.x, e.z);
      e.set(u.x * flat, clamp(e.y, -flat * 0.8, flat * 1.3), u.z * flat).normalize();
      const side = yawDir(F.aimYaw + Math.PI / 2);
      if (f.over) {
        e.copy(u).setY(0.35).normalize();
        side.copy(UP).addScaledVector(side.clone(), 0.12).normalize();
      } else side.addScaledVector(UP, (F.dir || 1) * 0.16).normalize();
      const n = e.clone().cross(side).normalize();
      side.crossVectors(n, e).normalize();
      const keep = p => {
        const d = p.clone().sub(from),
          r = d.length();
        return r > REACH || d.dot(e) < 0.1 * r;
      };
      for (const p of [...this.parts])
        if (mine(p)) {
          const gone = [];
          p.grid.each((x, y, z, mat, i) => {
            const w = p.world(new V3(p.grid.lx(x), p.grid.ly(y), p.grid.lz(z)));
            if (Math.abs(w.clone().sub(from).dot(n)) < 0.075 && !keep(w)) gone.push([x, y, z, w]);
          });
          if (gone.length) this.carve(p, gone, f.dir, 'cut');
        }
      for (const p of this.parts)
        if (mine(p) && p.rb) {
          const c = p.world(new V3(...p.b.mid)),
            s = Math.sign(c.sub(from).dot(n)) || 1,
            v = toV(p.rb.linvel())
              .addScaledVector(n, s * 1.5)
              .addScaledVector(f.over ? u : side, (s > 0 ? 1.6 : 0.3) * (f.over ? 0.5 : F.dir || 1));
          p.rb.setLinvel(v, true);
        }
      this.finishMobs(f, { from, e, n, side, R: REACH });
      this.emit('finish', { kind: 'cut', p: from, e, side, R: REACH, dir: f.over ? -1 : F.dir || 1, at: f.at });
    } else if (f.kind === 'blunt') {
      // broken to pieces where it was hit, and the pieces leave on the far side
      const r = f.size || 1.6,
        c = f.at.clone().addScaledVector(f.dir, r * 0.45);
      if (!aimed && c.y < heart.y - 0.6) c.y = lerp(c.y, heart.y, 0.45);
      const seeds = [];
      for (let i = 0; i < 30; i++)
        seeds.push(
          c.clone().add(new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(r * 1.7)),
        );
      for (const p of [...this.parts])
        if (mine(p) && p.p.distanceTo(c) < p.rad + r) this.shatter(p, c, r, seeds, f.dir);
      for (const p of this.parts)
        if (mine(p) && p.rb && p.role !== 'shard') {
          const v = toV(p.rb.linvel());
          p.rb.setLinvel(v.addScaledVector(f.dir, 3).setY(v.y + 1), true);
        }
      this.finishMobs({ ...f, at: c, size: r });
      this.emit('finish', { kind: 'blunt', p: c, dir: f.dir, R: r });
    } else {
      // a hole straight through
      const r = f.size || 0.55;
      this.bore(f.at.clone().addScaledVector(f.dir, -0.8), f.dir, r, 14, true);
      for (const p of this.parts)
        if (mine(p) && p.rb) p.rb.setLinvel(toV(p.rb.linvel()).addScaledVector(f.dir, 1.1), true);
      this.hang = [];
      for (const p of this.parts)
        if (mine(p) && p.rb && p.grid.count > 200) {
          this.hang.push(p.rb);
          p.rb.setBodyType(RAPIER.RigidBodyType.Fixed, true);
        }
      this.hangAt = this.time + 0.5; // it stands there with a hole in it for a moment before it knows it is dead
      this.finishMobs(f);
      this.emit('finish', { kind: 'pierce', p: f.at, dir: f.dir, R: r });
    }
    for (const p of this.parts)
      if (mine(p) && p.rb) {
        p.hits = GROUP.ground | GROUP.rag;
        p.col.setCollisionGroups(groups(p.me, p.hits));
      }
    this.solidAt = this.time + 1.6; // halves start out inside each other's boxes: let them part first
  },
  settled() {
    if (this.hang && this.time > this.hangAt) {
      for (const rb of this.hang)
        if (rb.isValid()) {
          rb.setBodyType(RAPIER.RigidBodyType.Dynamic, true);
        }
      this.hang = null;
    }
    if (!this.solidAt || this.time < this.solidAt) return;
    this.solidAt = 0;
    for (const p of this.parts)
      if (p.owner !== 'F' && !p.z && p.rb && !p.attached && p.col) {
        p.hits |= GROUP.fighter;
        p.col.setCollisionGroups(groups(p.me, p.hits));
      }
  },

  // Take cubes out of a part for good, heat what is left around the edge, and let whatever hung on them go.
  carve(p, gone, dir, why) {
    const g = p.grid;
    for (const [x, y, z] of gone) g.set(x, y, z, 0);
    if (why !== 'chip')
      for (const [x, y, z] of gone)
        for (let a = -1; a <= 1; a++)
          for (let b = -1; b <= 1; b++)
            for (let c = -1; c <= 1; c++)
              if (g.get(x + a, y + b, z + c)) g.heat[g.i(x + a, y + b, z + c)] = this.time + Math.random() * 0.5;
    this.log.cut += gone.length;
    this.emit(why === 'chip' ? 'chips' : 'melt', {
      pts: gone.map(x => x[3]),
      v: dir.clone().multiplyScalar(3),
      dir,
      s: 9,
    });
    this.apart(p);
  },
  apart(p) {
    p.version++; // cubes are gone: draw it again (a robot's parts settle elsewhere, but must still be redrawn)
    if (p.z) return;
    if (p === this.M.body && p.rb) this.cleave();
    else if (this.parts.has(p)) this.settle(p, p.limb ? p.limb.name : p.role);
  },
  // The trunk is in pieces: each limb goes with the piece its root is in.
  cleave() {
    const m = this.M,
      p = m.body,
      g = p.grid,
      v = this.velOf(p),
      loose = L => {
        const s = L.all[0];
        return s.joint && !s.prev && s.rb ? s : null;
      },
      { label, sizes } = g.components(),
      keep = sizes.indexOf(Math.max(...sizes)),
      of = new Map(),
      root = new Map();
    for (const L of m.limbs)
      if (loose(L)) {
        const i = g.nearest(L.anchor.x, L.anchor.y, L.anchor.z, 1);
        root.set(L, i < 0 ? -1 : label[i]);
      }
    for (let id = 0; id < sizes.length; id++) if (id !== keep) of.set(id, this.breakOff(p, label, id, sizes[id], v));
    for (const [L, id] of root)
      if (id !== keep) {
        const s = loose(L),
          to = of.get(id);
        this.world.removeImpulseJoint(s.joint, true);
        s.joint = null;
        L.home = null;
        if (to && to.rb) {
          s.joint = this.world.createImpulseJoint(
            RAPIER.JointData.spherical(L.anchor, { x: 0, y: 0, z: 0 }),
            to.rb,
            s.rb,
            true,
          );
          L.home = to;
        } else L.adrift = true;
      }
    if (keep < 0) {
      this.world.removeRigidBody(p.rb);
      p.rb = null;
      if (p.col) this.byCol.delete(p.col.handle);
      p.col = null;
      p.on = false;
      this.parts.delete(p);
      return;
    }
    p.refresh();
    this.fitCollider(p);
  },
  // Break what lies within r of c into chunks, one per seed, thrown along dir.
  shatter(p, c, r, seeds, dir) {
    const g = p.grid,
      label = new Int16Array(g.mat.length).fill(-1),
      n = seeds.map(() => 0),
      chips = [];
    let any = false;
    g.each((x, y, z, mat, i) => {
      const w = p.world(new V3(g.lx(x), g.ly(y), g.lz(z))),
        d = w.distanceTo(c);
      if (d > r * (0.86 + (((x * 7) ^ (y * 13) ^ (z * 5)) % 9) * 0.03)) return;
      let a = 1e9,
        b = 1e9,
        k = 0;
      seeds.forEach((s, j) => {
        const q = s.distanceToSquared(w);
        if (q < a) {
          b = a;
          a = q;
          k = j;
        } else if (q < b) b = q;
      });
      any = true;
      if (Math.sqrt(b) - Math.sqrt(a) < 0.05) chips.push([x, y, z, w]);
      else {
        label[i] = k;
        n[k]++;
      }
    });
    if (!any) return;
    const v = this.velOf(p),
      out = [];
    for (let k = 0; k < n.length; k++)
      if (n[k]) {
        if (n[k] < 14 || this.parts.size > 130) {
          g.each((x, y, z, mat, i) => {
            if (label[i] === k) chips.push([x, y, z, p.world(new V3(g.lx(x), g.ly(y), g.lz(z)))]);
          });
          continue;
        }
        out.push([k, g.extract(label, k).crop()]);
      }
    for (const [, gr] of out) {
      const q = new Part(gr, 'D', 'shard');
      q.p.copy(p.p);
      q.q.copy(p.q);
      q.pp.copy(p.pp);
      q.pq.copy(p.pq);
      const mid = q.world(new V3(...q.b.mid)),
        off = mid.clone().sub(c),
        vel = v.l
          .clone()
          .addScaledVector(dir, 5 + Math.random() * 7)
          .addScaledVector(off.normalize(), 2 + Math.random() * 2)
          .add(new V3(0, 1 + Math.random() * 3, 0));
      q.rb = this.bodyFor(
        q,
        GROUP.debris,
        GROUP.ground | GROUP.rag,
        vel,
        new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(14),
      );
      q.rb.enableCcd(true);
      this.parts.add(q);
    }
    for (const [x, y, z] of chips) g.set(x, y, z, 0);
    if (chips.length) this.emit('chips', { pts: chips.map(x => x[3]), dir, s: 8, rust: !!p.z });
    if (g.count === 0 && p !== this.M.body) {
      if (p.limb) this.drop(p, p.limb.name);
      else {
        if (p.rb) this.world.removeRigidBody(p.rb);
        if (p.col) this.byCol.delete(p.col.handle);
        p.rb = p.col = null;
        p.on = false;
        this.parts.delete(p);
      }
    } else this.apart(p);
  },

  // ================================================================ a ray through cubes
  hitCell(p, w) {
    const g = p.grid,
      l = w.clone().sub(p.p).applyQuaternion(p.q.clone().invert()).divideScalar(V),
      x = Math.floor(l.x + g.ox),
      y = Math.floor(l.y + g.oy),
      z = Math.floor(l.z + g.oz);
    return g.seen(x, y, z) ? [x, y, z] : null;
  },
  cast(from, dir, len) {
    // the first solid cube along a line
    let best = null;
    for (const p of this.parts) {
      if (p.owner === 'F') continue;
      const c = p.p.clone().sub(from),
        along = c.dot(dir);
      if (along < -p.rad || along > len + p.rad || c.addScaledVector(dir, -along).length() > p.rad) continue;
      const iq = p.q.clone().invert(),
        o = from.clone().sub(p.p).applyQuaternion(iq),
        d = dir.clone().applyQuaternion(iq),
        { half, mid } = p.b;
      let t0 = 0,
        t1 = best ? best.t : len;
      for (const [k, i] of [
        ['x', 0],
        ['y', 1],
        ['z', 2],
      ]) {
        const a = mid[i] - half[i] - o[k],
          b = mid[i] + half[i] - o[k];
        if (Math.abs(d[k]) < 1e-6) {
          if (a > 0 || b < 0) t1 = -1;
          continue;
        }
        const u = a / d[k],
          w = b / d[k];
        t0 = Math.max(t0, Math.min(u, w));
        t1 = Math.min(t1, Math.max(u, w));
      }
      const g = p.grid;
      for (let t = t0; t <= t1; t += V * 0.5)
        if (
          g.seen(
            Math.floor((o.x + d.x * t) / V + g.ox),
            Math.floor((o.y + d.y * t) / V + g.oy),
            Math.floor((o.z + d.z * t) / V + g.oz),
          )
        ) {
          best = { part: p, t, p: from.clone().addScaledVector(dir, t) };
          break;
        }
    }
    return best;
  },
  // Burn out a round channel. In a living monster the cubes only give way for a moment; in dead matter, or when it is the killing shot, they are gone.
  bore(from, dir, r, len, forGood) {
    let n = 0;
    for (const p of [...this.parts]) {
      if (p.owner === 'F' || (p.z && p.z.alive && !p.gone)) continue;
      const c = p.p.clone().sub(from),
        along = clamp(c.dot(dir), 0, len);
      if (c.addScaledVector(dir, -along).length() > p.rad + r) continue;
      const g = p.grid,
        stay = !forGood && this.M.alive && p.owner === 'M' && (!p.limb || p.attached),
        gone = [],
        w = new V3(),
        rel = new V3();
      let any = false;
      g.each((x, y, z, mat, i) => {
        if (g.parted[i] && stay) return;
        w.set(g.lx(x), g.ly(y), g.lz(z));
        p.world(w);
        rel.copy(w).sub(from);
        const a = rel.dot(dir);
        if (a < 0 || a > len) return;
        const d = Math.sqrt(Math.max(0, rel.lengthSq() - a * a));
        if (d > r + V * 1.3) return;
        if (d > r) {
          g.heat[i] = this.time - 0.3 + Math.random() * 0.4;
          any = true;
          return;
        }
        n++;
        if (stay) {
          g.part(i, this.time + 0.35 + Math.random() * 0.5);
          any = true;
        } else gone.push([x, y, z, w.clone()]);
      });
      if (gone.length) this.carve(p, gone, dir, 'bore');
      else if (any) p.version++;
    }
    return n;
  },

  // ================================================================ the gun
  muzzle() {
    const S = this.S,
      d = Z.clone().applyQuaternion(S.q);
    return { p: S.p.clone().addScaledVector(d, ARMS[this.F.arm].muzzle || ARMS.gun.muzzle), d };
  },
  shoot() {
    const F = this.F,
      { p, d } = this.muzzle(),
      to = this.gunAim().sub(p).normalize();
    if (to.dot(d) > 0.9) d.copy(to);
    this.bolts.push({
      id: (this.boltN = (this.boltN || 0) + 1),
      p,
      v: d.clone().multiplyScalar(BOLT),
      t: 0,
      by: this.who,
    });
    this.emit('shot', { p, d });
    this.S.rb.applyImpulse(d.clone().multiplyScalar(-26), true);
    if (F.air < 0.06) F.root.applyImpulse(d.setY(0).multiplyScalar(-55), true);
  },
  gunAim() {
    const F = this.F;
    return F.point ? F.point.clone() : F.aim.clone().setY(Math.max(F.aim.y, 1.15));
  },
  stepBolts() {
    for (const b of this.bolts) {
      const dir = b.v.clone().normalize(),
        len = BOLT * DT,
        h = this.cast(b.p, dir, len);
      b.t += DT;
      b.pp = b.p.clone();
      const wall = this.solidRay(b.p, dir, len); // in the ship: walls, machines and shut doors stop a bolt; in the deep room its floors
      if (wall && (!h || wall.t < h.t)) {
        b.dead = true;
        this.emit('scorch', { p: wall.p, n: wall.n, ground: true });
        const id = this.ownerOf(wall.box); // a machine or a locked door takes the hit
        if (id) {
          if (this.crew[b.by]) this.bind(this.crew[b.by]);
          this.hitMachine(id, HARM.bolt, wall.p, 'bolt');
        }
        continue;
      }
      if (!h) {
        b.p.addScaledVector(dir, len);
        if (b.p.y < 0.03 && !this.deep) {
          b.dead = true;
          this.emit('scorch', { p: b.p.clone().setY(0.03), n: UP.clone(), ground: true });
        }
        if (b.t > 1.2) b.dead = true;
        continue;
      }
      b.dead = true;
      if (this.crew[b.by]) this.bind(this.crew[b.by]); // what the bolt does, its shooter did
      const p = h.part;
      if (p.z && p.z.alive && !p.gone) {
        this.emit('scorch', { p: h.p, n: dir.clone().negate() });
        this.shotMob(p, h.p, dir, HARM.bolt, 0.11);
        continue;
      }
      const live = this.M.alive && p.owner === 'M' && (!p.limb || p.attached);
      this.emit('scorch', { p: h.p, n: dir.clone().negate() });
      if (p.rb) p.rb.applyImpulseAtPoint(dir.clone().multiplyScalar(Math.min(70, p.mass * 3)), h.p, true);
      if (live) {
        this.struck(p, 60);
        this.hurt(HARM.bolt, { kind: 'pierce', at: h.p, dir, size: 0.55 });
        if (this.finish) {
          b.dead = false;
          b.p.copy(h.p);
          continue;
        }
      }
      this.bore(h.p.clone().addScaledVector(dir, -0.1), dir, 0.15, 0.4, false);
    }
    this.bolts = this.bolts.filter(b => !b.dead);
  },
  stepBeam() {
    // one unbroken line of light, drilling deeper the longer it stays on a spot
    const F = this.F;
    if (F.mode !== 'beam' || !F.up) {
      F.beam = null;
      return;
    }
    const { p, d } = this.muzzle(),
      r = 0.1 + 0.18 * F.load;
    if (!F.beam) F.beam = { n: 0 };
    const B = F.beam,
      h0 = this.cast(p, d, 40),
      wall = this.solidRay(p, d, h0 ? h0.t : 40), // in the ship the beam ends on a wall
      h = wall ? null : h0;
    B.a = p;
    B.d = d;
    B.r = r;
    B.n++;
    let end = h ? h.p : wall ? wall.p : p.clone().addScaledVector(d, 40);
    if (d.y < -0.01 && !this.deep) {
      const t = -p.y / d.y;
      if (t < p.distanceTo(end)) end = p.clone().addScaledVector(d, t);
    }
    B.b = end;
    B.hit = !!h || !!wall;
    F.root.applyImpulse(
      d
        .clone()
        .setY(0)
        .multiplyScalar(-420 * (0.5 + F.load) * DT),
      true,
    );
    if (!h) {
      if (wall && B.n % 4 === 0) this.emit('burn', { p: wall.p, n: wall.n });
      const id = wall && this.ownerOf(wall.box);
      if (id) this.beamMachine(id, HARM.beam * (0.6 + F.load) * DT, wall.p);
      return;
    }
    const q = h.part;
    if (q.z && q.z.alive && !q.gone) {
      q.z.root &&
        !q.z.rag &&
        q.z.root.applyImpulse(
          d
            .clone()
            .setY(0)
            .multiplyScalar(500 * (0.4 + F.load) * DT),
          true,
        );
      this.hurtMob(q.z, HARM.beam * (0.6 + F.load) * DT, {
        kind: 'pierce',
        at: h.p.clone(),
        dir: d.clone(),
        part: q,
        size: 0.3,
      });
      if (B.n % 4 === 0) {
        this.scorchMob(q, h.p, r * 1.4);
        this.emit('burn', { p: h.p, n: d.clone().negate() });
      }
      return;
    }
    const live = this.M.alive && q.owner === 'M' && (!q.limb || q.attached);
    if (q.rb) q.rb.applyImpulseAtPoint(d.clone().multiplyScalar(q.mass * 6 * DT), h.p, true);
    if (live) {
      this.M.root.applyImpulse(
        d
          .clone()
          .setY(0)
          .multiplyScalar(1500 * (0.4 + F.load) * DT),
        true,
      );
      this.struck(q, 14);
      this.hurt(HARM.beam * (0.6 + F.load) * DT, { kind: 'pierce', at: h.p, dir: d, size: 0.55 + 0.3 * F.load });
    }
    if (B.n % 4 === 0) {
      this.bore(h.p.clone().addScaledVector(d, -0.15), d, r * 1.15, 0.36, false);
      this.emit('burn', { p: h.p, n: d.clone().negate() });
    }
  },

  // ================================================================ the mallet
  malletPass() {
    const S = this.S,
      F = this.F,
      head = ARMS.mallet.head,
      a = S.pp.clone().addScaledVector(Z.clone().applyQuaternion(S.pq), head),
      b = S.p.clone().addScaledVector(Z.clone().applyQuaternion(S.q), head),
      mv = b.clone().sub(a),
      speed = mv.length() / DT;
    if (!this.striking()) {
      for (const p of this.parts)
        if (
          p.owner !== 'F' &&
          !(p.z && p.z.alive) &&
          p.p.distanceTo(S.p) < p.rad + 1 &&
          this.brushes(p, this.blade(S.p, S.q))
        ) {
          F.tuck = 0.3;
          break;
        }
      return;
    }
    if (speed < 3.5) return;
    this.poundMobs(a, b, 1 + 1.6 * F.load);
    if (F.met) return;
    const R = 0.27;
    for (let i = 1; i <= 3; i++) {
      const c = a.clone().addScaledVector(mv, i / 3);
      for (const p of this.parts) {
        if (p.owner === 'F' || (p.z && p.z.alive && !p.gone) || p.p.distanceTo(c) > p.rad + R) continue;
        const at = this.touch(p, c, R);
        if (at) return this.pound(p, at, speed);
      }
    }
    if (F.over && b.y < 0.3 && F.mode === 'swing') {
      F.met = true;
      this.emit('land', { p: b.clone().setY(0), hard: true });
      this.quake(b.clone().setY(0), 0.25 + F.load * 0.8);
      this.bounce();
    }
  },
  touch(p, c, R) {
    const g = p.grid,
      l = c.clone().sub(p.p).applyQuaternion(p.q.clone().invert()).divideScalar(V),
      k = Math.ceil(R / V),
      X = Math.floor(l.x + g.ox),
      Y = Math.floor(l.y + g.oy),
      W = Math.floor(l.z + g.oz),
      sum = new V3();
    let n = 0;
    for (let z = W - k; z <= W + k; z++)
      for (let y = Y - k; y <= Y + k; y++)
        for (let x = X - k; x <= X + k; x++)
          if (g.seen(x, y, z) && (x - X) ** 2 + (y - Y) ** 2 + (z - W) ** 2 <= k * k) {
            sum.add(new V3(g.lx(x), g.ly(y), g.lz(z)));
            n++;
          }
    return n ? p.world(sum.divideScalar(n)) : null;
  },
  bounce() {
    const F = this.F,
      S = this.S;
    F.struck = true;
    F.flat = !F.over && F.mode === 'swing';
    F.w *= -0.22;
    F.rest = Math.sign(wrap(F.phi - F.facing)) || F.rest;
    if (F.mode !== 'leap') {
      F.mode = 'recover';
      F.t = 0;
    }
    S.rb.setLinvel(toV(S.rb.linvel()).multiplyScalar(0.1), true);
    S.rb.setAngvel(toV(S.rb.angvel()).multiplyScalar(0.1), true);
  },
  pound(p, at, speed) {
    // all of it goes in at once: a crater that swells back out, and a shove that does not care what was in the way
    const F = this.F,
      c = this.cfg,
      live = this.M.alive && p.owner === 'M' && (!p.limb || p.attached),
      power = 1 + 1.6 * F.load,
      slam = F.mode === 'leap',
      u = yawDir(F.aimYaw),
      dir =
        slam || F.over
          ? u.clone()
          : u
              .clone()
              .addScaledVector(yawDir(F.aimYaw + Math.PI / 2), (F.dir || 1) * 0.6)
              .normalize();
    F.met = true;
    const what = live ? (p.limb ? p.limb.name : p.role) : 'debris';
    this.log.met.push(F.mode + ' ' + what);
    this.emit('pound', { p: at.clone(), dir, power, what });
    this.emit('meet', { what, mode: F.mode, p: at.clone() });
    if (!live) {
      const s = [];
      for (let i = 0; i < 9; i++)
        s.push(
          at.clone().add(new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).multiplyScalar(1.3)),
        );
      if (p.rb)
        p.rb.applyImpulseAtPoint(
          dir
            .clone()
            .setY(0.3)
            .multiplyScalar(Math.min(p.mass * 6, 1400)),
          at,
          true,
        );
      this.shatter(p, at, 0.75, s, dir);
      return this.bounce();
    }
    const r = 0.34 + 0.2 * F.load,
      g = p.grid;
    g.each((x, y, z, m, i) => {
      const w = p.world(new V3(g.lx(x), g.ly(y), g.lz(z)));
      if (!g.parted[i] && w.distanceTo(at) < r) g.part(i, this.time + 0.5 + Math.random() * 0.5);
    });
    p.version++;
    this.emit('chips', {
      pts: Array.from({ length: (10 + 14 * F.load) | 0 }, () => at.clone()),
      dir: dir.clone().negate(),
      s: 5,
    });
    if (p.limb) {
      p.limb.numb = Math.max(p.limb.numb, 0.35 + F.load * 0.5);
      p.rb.applyImpulseAtPoint(
        dir
          .clone()
          .setY(0.15)
          .multiplyScalar(p.mass * 7 * power),
        at,
        true,
      );
      if (this.M.act && this.M.act.limb === p.limb && this.M.act.phase !== 'cock') {
        this.M.act.phase = 'end';
        this.M.act.t = 0;
      }
    }
    this.drivenHome((slam ? 3600 : 1650) * (1 + 2.7 * F.load) * Math.sqrt(c.force), dir, at);
    this.hurt((slam ? HARM.leap * 1.2 : HARM.mallet) * power, {
      kind: 'blunt',
      at,
      dir: dir.clone().setY(0.12),
      size: 1.9 + 0.5 * F.load,
    });
    this.bounce();
  },
};
