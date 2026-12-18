// Sticky mines: lobbed from a launcher, stuck to whatever they touch first, and gone off after a short fuse (or all at once on E).
// The blast is a shockwave that runs outward. Whatever its front reaches is thrown straight away from the blast, harder the nearer it was:
// one rule for the giant, the robots, loose pieces, other mines and the fighter alike.
import { V3, UP, clamp, yawOf, toV } from './math.js';
import { DT } from './core.js';
import { HARM } from './arms.js';
import { ROBOT_KG, KNOCK } from './zombies.js';

export const MINE = {
  fuse: 1.4, // seconds from sticking to going off
  R: 3.4, // how far the shockwave carries (m)
  wave: 26, // how fast its front runs out (m/s)
  most: 6, // mines in the field at once; one more sets off the oldest
  kick: 9, // change of speed (m/s) for a fighter-sized body right at the blast; it falls away to nothing at R
  giant: 4200, // the giant's push right at the blast (N s), before facing
};
const G = 9.81;

export const MinesMixin = {
  // strength of the blast at distance d: full within a hand's width, nothing at R
  near(d) {
    return clamp(1 - Math.max(0, d - 0.12) / (MINE.R - 0.12), 0, 1) ** 1.3;
  },
  mineAim() {
    const F = this.F;
    return F.point ? F.point.clone() : F.aim.clone().setY(0);
  },
  lob() {
    const F = this.F,
      { p, d } = this.muzzle(),
      to = this.mineAim(),
      flat = Math.hypot(to.x - p.x, to.z - p.z),
      t = clamp(flat / 13, 0.28, 0.9),
      v = to.clone().sub(p).divideScalar(t);
    v.y += 0.5 * G * this.gNow * t;
    if (v.length() > 24) v.setLength(24);
    const live = this.mines.filter(m => !m.gone && m.by === this.who);
    if (live.length >= MINE.most) {
      const old = live.find(m => m.part || m.ground) || live[0];
      old.fuse = Math.min(old.fuse, 0);
    }
    this.mines.push({
      id: (this.mineN = (this.mineN || 0) + 1),
      by: this.who,
      p: p.clone(),
      pp: p.clone(),
      v,
      t: 0,
      fuse: MINE.fuse,
      part: null,
      l: null,
      n: null,
      ground: false,
      gone: false,
    });
    this.emit('lob', { p, d: v.clone().normalize() });
    this.S.rb.applyImpulse(d.clone().multiplyScalar(-14), true);
    if (F.air < 0.06) F.root.applyImpulse(v.clone().setY(0).normalize().multiplyScalar(-40), true);
  },
  detonate() {
    let i = 0;
    const mine = this.mines.filter(m => m.by === this.who);
    for (const m of mine) if (!m.gone) m.fuse = Math.min(m.fuse, 0.04 * i++);
    for (const m of mine) m.armed = true;
    if (i) this.emit('trigger', { p: this.F.pos.clone().setY(1.2), n: i });
  }, // in the air too

  stepMines() {
    for (const m of this.mines) {
      if (m.gone) continue;
      m.pp.copy(m.p);
      m.t += DT;
      if (m.part) {
        const p = m.part;
        if (!this.parts.has(p) || !p.grid.count) {
          m.part = null;
          m.v = new V3(0, 0, 0);
        } else {
          m.p.copy(p.world(m.l.clone()));
          m.n = m.ln.clone().applyQuaternion(p.q);
        }
      }
      if (!m.part && !m.ground) {
        // in flight: falls, and sticks to the first cube in its way
        m.v.y -= G * this.gNow * DT;
        const step = m.v.length() * DT,
          dir = m.v.clone().normalize(),
          h = this.cast(m.p, dir, step + 0.06),
          wall = this.solidRay(m.p, dir, step + 0.06);
        if (wall && (!h || wall.t < h.t)) {
          // in the ship a mine sticks to a wall, a machine or a shut door like it does to the floor
          m.ground = true;
          m.n = wall.n.clone();
          m.p.copy(wall.p).addScaledVector(wall.n, 0.05);
          this.emit('stick', { p: m.p.clone(), n: m.n.clone(), what: 'wall' });
        } else if (h) {
          const p = h.part,
            at = h.p.clone().addScaledVector(dir, -0.05);
          m.part = p;
          m.l = at.clone().sub(p.p).applyQuaternion(p.q.clone().invert());
          m.ln = dir.clone().negate().applyQuaternion(p.q.clone().invert());
          m.p.copy(at);
          m.n = dir.clone().negate();
          this.emit('stick', {
            p: at.clone(),
            n: m.n.clone(),
            what: p.z ? 'robot' : p.owner === 'M' ? 'giant' : 'debris',
          });
        } else {
          m.p.addScaledVector(dir, step);
          if (m.p.y <= 0.06 && !this.deep) {
            m.p.y = 0.06;
            m.ground = true;
            m.n = UP.clone();
            this.emit('stick', { p: m.p.clone(), n: UP.clone(), what: 'ground' });
          }
        }
        if (m.t > 4) m.fuse = 0;
        else if (!m.part && !m.ground && !m.armed) continue;
      }
      m.fuse -= DT;
      if (m.fuse <= 0) this.blast(m);
    }
    this.mines = this.mines.filter(m => !m.gone);
    this.stepWaves();
  },

  blast(m) {
    m.gone = true;
    const at = m.p.clone();
    this.log.blasts = (this.log.blasts || 0) + 1;
    this.waves.push({ at, by: m.by, t: 0, r: 0, done: new Set(), on: m.part, n: m.n ? m.n.clone() : UP.clone() });
    this.emit('blast', {
      p: at,
      n: m.n ? m.n.clone() : UP.clone(),
      R: MINE.R,
      on: m.part ? (m.part.z ? 'robot' : m.part.owner === 'M' ? 'giant' : 'debris') : 'ground',
    });
    if (this.systems) {
      if (this.crew[m.by]) this.bind(this.crew[m.by]);
      this.blastMachines(at);
    }
  },
  // how far the blast is from a part's nearest cubes, roughly; nothing if the mine was stuck on it
  reachOf(w, p) {
    if (w.on === p) return 0;
    const c = p.world(new V3(...p.b.mid));
    return Math.max(0, c.distanceTo(w.at) - p.rad * 0.7);
  },
  // in the ship, a wall between the blast and something shelters it
  walled(w, c) {
    if (!this.map && !this.deep) return false;
    const d = c.clone().sub(w.at),
      L = d.length();
    return L > 0.1 && !!this.solidRay(w.at, d.divideScalar(L), L);
  },
  away(w, c, lift = 0.3) {
    const d = c.clone().sub(w.at);
    if (d.lengthSq() < 1e-4) d.copy(w.n);
    d.normalize();
    d.y = Math.max(d.y, lift);
    return d.normalize();
  },

  stepWaves() {
    const M = this.M;
    for (const w of this.waves) {
      if (this.crew[w.by]) this.bind(this.crew[w.by]); // what the blast does, whoever threw the mine did
      const F = this.F;
      w.t += DT;
      const r0 = w.r;
      w.r = Math.min(MINE.R, w.t * MINE.wave);
      const reached = d => d <= w.r; // the front passes over each thing once
      // the giant: what the blast reaches first is hurt and kicked; its body is pushed by how near the blast came to what carries it, body and legs
      // (a mine on the tail tip whips the tail, it does not knock the whole giant over; one at its feet takes them away)
      if (M.alive && !w.done.has(M) && !this.walled(w, M.pos)) {
        let d = 1e9;
        for (const p of this.parts) if (p.owner === 'M' && (!p.limb || p.attached)) d = Math.min(d, this.reachOf(w, p));
        if (d < MINE.R && reached(d)) {
          w.done.add(M);
          const k = this.near(d),
            kb = this.near(
              Math.min(
                ...[...this.parts]
                  .filter(p => p.owner === 'M' && (p === M.body || (p.limb && p.attached && p.limb.kind === 'leg')))
                  .map(p => this.reachOf(w, p)),
                1e9,
              ),
            ),
            n = M.pos.clone().sub(w.at).setY(0);
          if (n.lengthSq() < 0.01) n.copy(M.pos).sub(F.pos).setY(0);
          n.normalize();
          const { k: give, where } = this.monsterGive(yawOf(n) + Math.PI),
            J = MINE.giant * kb * give;
          if (J > 150) {
            M.root.applyImpulseAtPoint(n.clone().setY(0.15).multiplyScalar(J), M.pos.clone().setY(M.pos.y + 0.7), true);
            M.daze += J / 2700;
            M.give = Math.max(M.give, give);
            this.log.shove.push('mine ' + where);
            this.emit('shove', { p: w.at.clone(), J, where, mine: true });
          }
          for (const p of this.parts)
            if (p.owner === 'M' && p.attached && p.rb) {
              const e = this.reachOf(w, p);
              if (e > MINE.R) continue;
              const q = this.near(e),
                c = p.world(new V3(...p.b.mid));
              p.rb.applyImpulseAtPoint(this.away(w, c, 0.1).multiplyScalar(p.mass * 7 * q), c, true);
              this.struck(p, p.mass * 7 * q);
            }
          this.hurt(HARM.mine * k, { kind: 'blunt', at: w.at.clone(), dir: n.clone().setY(0.15), size: 1.5 + 0.4 * k });
        }
      }
      // each robot: thrown off its feet if the change of speed is more than its feet can take, the same rule as any other hit
      for (const z of this.mobs) {
        if (!z.alive || w.done.has(z) || this.walled(w, z.pos.clone().setY(0.9))) continue;
        let d = 1e9;
        for (const k in z.parts) d = Math.min(d, this.reachOf(w, z.parts[k]));
        if (d >= MINE.R || !reached(d)) continue;
        w.done.add(z);
        const k = this.near(d),
          dir = this.away(w, z.pos.clone().setY(0.9), 0.25),
          dv = MINE.kick * k * 1.1;
        if (z.rag) {
          for (const n in z.parts) {
            const p = z.parts[n];
            if (p.rb) p.rb.setLinvel(toV(p.rb.linvel()).addScaledVector(dir, dv), true);
          }
        } else if (dv > KNOCK)
          this.knockMob(
            z,
            dir
              .clone()
              .multiplyScalar(dv)
              .setY(Math.max(1.2, dir.y * dv + 1)),
          );
        else
          z.root.applyImpulse(
            dir
              .clone()
              .setY(0)
              .multiplyScalar(ROBOT_KG * dv),
            true,
          );
        if (k > 0.04)
          this.hurtMob(z, 13 * k, {
            kind: 'blunt',
            at: d === 0 ? w.at.clone() : w.at.clone().lerp(z.pos.clone().setY(0.9), 0.5),
            dir,
            size: 0.45 + 0.5 * k,
          });
        for (const p of this.parts)
          if (p.z === z) {
            w.done.add(p);
            if (!z.alive && p.rb) {
              const c = p.world(new V3(...p.b.mid));
              p.rb.setLinvel(toV(p.rb.linvel()).addScaledVector(this.away(w, c, 0.2), dv * 0.5), true);
            }
          }
      }
      // each fighter: a shove like any other, and too much takes their feet
      for (const c of this.crew) {
        const F = this.bind(c).F;
        if (!F.up || w.done.has(F) || this.walled(w, F.pos.clone().setY(1))) continue;
        const d = Math.max(
          0,
          F.pos
            .clone()
            .setY(1 + F.air)
            .distanceTo(w.at) - 0.35,
        );
        if (d < MINE.R && reached(d)) {
          w.done.add(F);
          const k = this.near(d),
            dir = this.away(w, F.pos.clone().setY(1), 0).setY(0).normalize(),
            dv = MINE.kick * k * 0.8;
          F.root.applyImpulse(dir.clone().multiplyScalar(F.kg * dv * 0.6), true);
          this.shocked(dir.multiplyScalar(dv));
        }
      }
      if (this.crew[w.by]) this.bind(this.crew[w.by]);
      // everything loose: pieces, the dead, a fallen fighter
      for (const p of this.parts) {
        if (!p.rb || p.attached || w.done.has(p) || (p.z && p.z.alive) || this.walled(w, p.p)) continue;
        const d = this.reachOf(w, p);
        if (d >= MINE.R || !reached(d)) continue;
        w.done.add(p);
        const c = p.world(new V3(...p.b.mid));
        p.rb.applyImpulse(this.away(w, c, 0.35).multiplyScalar(p.mass * MINE.kick * 1.2 * this.near(d)), true);
      }
      // other mines nearby go off as the front reaches them
      for (const m of this.mines)
        if (!m.gone && !w.done.has(m)) {
          const d = m.p.distanceTo(w.at);
          if (d < MINE.R * 0.75 && reached(d)) {
            w.done.add(m);
            m.fuse = Math.min(m.fuse, 0.03);
          }
        }
      if (w.r >= MINE.R && r0 >= MINE.R) w.over = true;
    }
    this.waves = this.waves.filter(w => !w.over);
  },
};
