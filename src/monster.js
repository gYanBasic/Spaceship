// The monster: one heavy body held up by two legs, and limbs that are chains of real bodies moved by muscles.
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
  toQ,
  yawQ,
  turnX,
  approach,
  limit,
  lerp,
  ease,
  aimQ,
  knee,
} from './math.js';
import { V, monsterGrids } from './voxels.js';
import { Gait } from './gait.js';
import { ease as loosely, rangeOf } from './ragdoll.js';
import { DT, GROUP, groups, Part } from './core.js';
export const LIFE = 200;

export const K = 2,
  HIP = 1.72 * K,
  HULL_KG = 1440,
  HULL_I = 3120; // K: the cube shapes are drawn at half this size
const LEGS = {
  stride: v => 3.0 + 0.62 * v,
  plant: v => clamp(0.64 - 0.025 * v, 0.5, 0.62),
  lift: v => 0.4 + 0.12 * v,
  width: 0.46 * K,
  narrow: 0.3 * K,
  start: 0.7,
  full: 2.6,
  reach: 2.4,
  loose: 0.75,
  quick: 0.36,
  toe: 0.75,
  heel: 0.3,
  ball: 0.85,
  back: 0.5,
  sole: 0.36,
};
const CLAW_GO = 0.28,
  TURN = 0.85; // TURN: how fast it can shuffle round to face something. A runner close by is quicker
export const GIANT_R = 1.6; // room the giant keeps around its middle when finding its way: doors under 2 * GIANT_R + 1 m (4.2) are too narrow for it

export const MonsterMixin = {
  respawnMonster() {
    this.hang = null;
    this.finish = null;
    this.bolts.length = 0; // sweep away the old one, whole or in pieces, and stand a fresh one up at a fair distance
    const w = this.world,
      F = this.F;
    for (const p of [...this.parts])
      if (p.owner !== 'F' && !p.z) {
        if (p.col) this.byCol.delete(p.col.handle);
        if (p.rb) w.removeRigidBody(p.rb);
        p.rb = p.col = null;
        this.parts.delete(p);
      }
    w.removeRigidBody(this.M.root);
    for (const { F } of this.crew) {
      F.mark = F.coming = F.threat = F.plan = F.clash = null;
      F.seen = 0;
      F.contact = 0;
    }
    const at = new V3(),
      d = F.pos.clone().setY(0);
    if (this.map) {
      const s = this.giantSpot(); // in the ship it comes in from one of its own spots, never through a wall
      at.set(s.x, 0, s.z);
    } else {
      if (d.length() < 7) at.copy(F.pos).setY(0).addScaledVector(yawDir(F.facing), 8);
      if (at.length() > 14) at.copy(F.pos).setY(0).addScaledVector(d.normalize(), -8);
    }
    this.makeMonster(at, yawOf(d.copy(F.pos).sub(at)));
    this.poseMonster();
    for (const p of this.parts) if (p.owner === 'M') p.save();
    Object.assign(this.log, { down: false, severed: [] });
    this.emit('arrive', { p: at });
  },
  makeMonster(spot = new V3(), yaw = 0) {
    const w = this.world,
      g = monsterGrids();
    const m = (this.M = {
      alive: true,
      yaw,
      act: null,
      rest: 1,
      daze: 0,
      stun: 0,
      down: 0,
      soft: 1,
      look: 0,
      lean: 0,
      speed: 0,
      legs: 2,
      pos: new V3(spot.x, HIP, spot.z),
      q: yawQ(yaw),
      move: new V3(),
      limbs: [],
      feet: {},
      lastFoe: null,
      answered: -1,
      hp: LIFE * this.cfg.life,
      full: LIFE * this.cfg.life,
      give: 1,
      rise: 0,
      behind: 0,
      weighed: false,
    });
    m.root = w.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(spot.x, HIP, spot.z)
        .setRotation(m.q)
        .setCanSleep(false)
        .setAdditionalMassProperties(
          HULL_KG,
          { x: 0, y: 0.3, z: 0 },
          { x: HULL_I, y: HULL_I * 0.6, z: HULL_I },
          { x: 0, y: 0, z: 0, w: 1 },
        ),
    );
    const hits = GROUP.ground | GROUP.fighter | GROUP.debris | GROUP.rag | GROUP.mob,
      box = (hx, hy, hz, y, z) =>
        w.createCollider(
          RAPIER.ColliderDesc.cuboid(hx * K, hy * K, hz * K)
            .setTranslation(0, y * K, z * K)
            .setDensity(0)
            .setFriction(0.4)
            .setCollisionGroups(groups(GROUP.monster, hits)),
          m.root,
        );
    box(0.32, 0.4, 0.28, 0.12, 0.02);
    box(0.42, 0.35, 0.28, 0.85, 0.2);
    box(0.28, 0.4, 0.42, 1.75, 0.55);
    const add = (grid, role) => {
      const p = new Part(grid, 'M', role);
      this.parts.add(p);
      return p;
    };
    m.body = add(g.body, 'body');
    m.head = add(g.head, 'head');
    const limb = (kind, side, grids, anchor) => {
      const L = {
        kind,
        side,
        anchor,
        segs: [],
        numb: 0,
        spread: 0,
        name: kind === 'arm' ? 'claw' : kind,
        al: 0,
        lw: 0,
      };
      let prev = null;
      for (const grid of grids) {
        const p = add(grid, 'limb');
        p.limb = L;
        p.len = grid.nz * V;
        p.attached = true;
        p.full = new Array(grid.nz).fill(0);
        grid.each((x, y, z) => p.full[z]++);
        if (prev) prev.next = p;
        p.prev = prev;
        prev = p;
        L.segs.push(p);
      }
      L.all = L.segs.slice();
      m.limbs.push(L);
      return L;
    };
    const pair = (kind, l, r, x, y, z) => ({
      1: limb(kind, 1, l, new V3(x, y, z).multiplyScalar(K)),
      '-1': limb(kind, -1, r, new V3(-x, y, z).multiplyScalar(K)),
    });
    m.tail = limb('tail', 0, g.tail, new V3(0, -0.02, -0.3).multiplyScalar(K));
    m.leg = pair('leg', g.legL, g.legR, 0.36, -0.06, 0);
    m.arm = pair('arm', g.armL, g.armR, 0.52, 0.86, 0.24);
    m.wing = pair('wing', g.wingL, g.wingR, 0.24, 0.92, -0.12);
    m.gait = new Gait(LEGS, m.pos, yaw);
    m.feet = { 1: m.gait.feet[0], '-1': m.gait.feet[1] };
    for (const L of m.limbs) {
      let at = L.anchor.clone().applyQuaternion(m.q).add(m.pos),
        prev = null;
      this.limbPose(L).forEach(({ dir, up }, i) => {
        const p = L.segs[i];
        p.place(at, aimQ(dir, up));
        p.rest = (prev ? prev.q : m.q).clone().invert().multiply(p.q);
        p.rb = this.bodyFor(
          p,
          GROUP.limb,
          GROUP.fighter | GROUP.rag | GROUP.mob | (L.kind === 'tail' ? GROUP.ground : 0),
        );
        p.rb.setGravityScale(0, true);
        p.rb.setAngularDamping(1.5);
        p.joint = w.createImpulseJoint(
          RAPIER.JointData.spherical(prev ? { x: 0, y: 0, z: prev.len } : L.anchor, { x: 0, y: 0, z: 0 }),
          prev ? prev.rb : m.root,
          p.rb,
          true,
        );
        at = at.clone().addScaledVector(dir, p.len);
        prev = p;
      });
    }
  },

  // kind: tail | claw | wing | leg | swat. Returns false if that limb is gone.
  strike(kind, side) {
    const m = this.M,
      F = this.F;
    if (!m.alive || m.stun > 0 || m.down > 0 || m.act) return false;
    const has = L => L.segs[0] && L.segs[0].attached && L.all[1].attached;
    side = side || (Math.random() < 0.5 ? 1 : -1);
    let limb = m.tail;
    if (kind !== 'tail') {
      const set = kind === 'wing' || kind === 'guard' ? m.wing : kind === 'leg' ? m.leg : m.arm;
      limb = set[side];
      if (!has(limb)) {
        if (kind === 'guard') return false;
        side = -side;
        limb = set[side];
      }
    }
    if (!has(limb) || (kind === 'leg' && m.legs < 2)) return false;
    m.act = { kind, side, limb, dir: kind === 'tail' ? side : -side, phase: 'cock', t: 0, spun: 0, eta: -1 };
    return true; // dir: which way the limb travels around the body
  },

  stepMonster() {
    this.slack();
    const m = this.M,
      F = this.F,
      c = this.cfg,
      t = m.root.translation(),
      r = m.root.rotation(),
      log = this.log;
    m.pos.set(t.x, t.y, t.z);
    m.q.set(r.x, r.y, r.z, r.w);
    if (!m.alive) return;
    const up = UP.clone().applyQuaternion(m.q),
      v = toV(m.root.linvel()),
      w = toV(m.root.angvel()),
      fl = Z.clone().applyQuaternion(m.q);
    if (Math.hypot(fl.x, fl.z) > 0.2) m.yaw = yawOf(fl);
    m.speed = Math.hypot(v.x, v.z);
    log.pushed = Math.max(log.pushed, Math.hypot(m.pos.x, m.pos.z));
    log.tilt = Math.max(log.tilt, up.angleTo(UP));
    const to = F.pos.clone().sub(m.pos).setY(0),
      dist = to.length(),
      face = wrap(yawOf(to) - m.yaw),
      toward = to.clone().normalize(),
      hasLeg = s => m.leg[s].all[0].attached && m.leg[s].all[1].attached;
    const legs = hasLeg(1) + hasLeg(-1);
    if (legs < m.legs) {
      m.legs = legs;
      m.daze += 2;
    }
    if (!legs) return this.killMonster();
    m.daze *= Math.exp(-DT / 0.55);
    m.give = 1 + (m.give - 1) * Math.exp(-DT / 0.45);
    m.behind = Math.abs(face) > 2.1 && dist < 6.5 ? m.behind + DT : 0;
    m.stun -= DT;
    m.rest -= DT;
    let want = 0,
      acc = 10,
      push = 14,
      lean = 0.04;
    m.move.set(0, 0, 0);
    // Enough force in a short time staggers it. A lot more knocks it over.
    if (m.down <= 0 && m.rise <= 0 && (m.daze > 1.9 * c.poise || up.y < 0.55)) {
      m.down = 2.6;
      m.act = null;
      m.daze = 0;
      log.toppled++;
      this.emit('topple', { p: m.pos.clone() });
      this.limbGround(true);
    } else if (m.daze > 0.8 * c.poise && m.stun <= 0 && m.down <= 0) {
      m.stun = 0.85;
      m.act = null;
      log.stagger++;
      this.emit('stagger', { p: m.pos.clone() });
    }
    m.rise -= DT;
    if (m.rise > 0 && up.y > 0.9) m.rise = Math.min(m.rise, 0.6);
    if (m.down > 0) {
      m.down -= DT;
      if (m.down <= 0) {
        this.limbGround(false);
        m.rise = 2;
        m.give = 1;
        m.rest = 1.4;
        m.daze = 0;
        m.gait.place(m.pos, m.yaw);
      }
    }
    const softGoal = m.down > 0 ? 0 : m.stun > 0 ? 0.4 : 1;
    m.soft = m.soft > softGoal ? softGoal : approach(m.soft, softGoal, DT * 1.3);
    const a = m.act;
    if (m.down > 0 || m.stun > 0) acc = 4;
    else if (!a) {
      // in the ship, a fighter out of straight reach is walked to through the doors, and not attacked through a wall
      const way = this.map && c.foe !== 'none' ? this.map.route(m.pos, F.pos, GIANT_R) : null;
      if (way && !way.direct) {
        const go = way.p.clone().sub(m.pos).setY(0),
          turn = wrap(yawOf(go) - m.yaw);
        want = clamp(turn * 3.2, -TURN, TURN) * c.speed;
        if (go.length() > 1 && Math.abs(turn) < 0.8) m.move.copy(go.normalize()).multiplyScalar(3.9 * c.speed);
        m.weighed = false;
      } else {
        want = clamp(face * 3.2, -TURN, TURN) * c.speed * (m.weighed ? 0.35 : 1);
        if (dist > 4.4 && c.foe !== 'none' && Math.abs(face) < 0.8) m.move.copy(toward).multiplyScalar(3.9 * c.speed);
        this.choose(dist, face);
        m.weighed = Math.abs(face) > 0.75 && this.menacing() && dist < 7.5; // caught flat-footed: it will not get round in time
      }
    } else {
      a.t += DT;
      const next = p => {
        a.phase = p;
        a.t = 0;
      };
      if (a.kind === 'tail') {
        lean = 0.3;
        if (a.phase === 'cock') {
          want = -a.dir * 1.8;
          acc = 30;
          if (a.t > (a.quick ? 0.04 : 0.22)) next('go');
        } // the tell: a small turn the other way
        else if (a.phase === 'go') {
          want = a.dir * (a.quick ? 5.4 : 4.3) * c.speed;
          acc = (a.quick ? 42 : 23) * c.speed;
          a.spun += w.y * DT * a.dir;
          if (a.spun > 3.7 || a.t > 2.4) next('end');
        } else {
          acc = 16;
          if (a.t > 0.55) m.act = null;
        }
      } else if (a.kind === 'wing') {
        lean = a.phase === 'end' ? 0.1 : 0.55;
        a.limb.spread = approach(a.limb.spread, a.phase === 'end' ? 0 : 1, DT * 5);
        if (a.phase === 'cock') {
          want = -a.dir * 1.9;
          acc = 24;
          if (a.t > (a.quick ? 0.1 : 0.3)) next('go');
        } else if (a.phase === 'go') {
          want = a.dir * 4.7 * c.speed;
          acc = 32 * c.speed;
          if (dist > 3.2) m.move.copy(toward).multiplyScalar(3);
          push = 30;
          a.spun += w.y * DT * a.dir;
          if (a.spun > 2.5 || a.t > 1.5) next('end');
        } else {
          acc = 18;
          if (a.t > 0.6) m.act = null;
        }
        a.eta = a.phase === 'cock' ? 0.3 - a.t + 0.3 : -1;
      } else if (a.kind === 'guard') {
        // an arm and a wing held out as a wall on the side something is coming from, feet set against it
        lean = 0.12;
        want = clamp(face * 3, -0.7, 0.7);
        a.limb.spread = approach(a.limb.spread, a.phase === 'end' ? 0 : 1, DT * 6);
        if (a.phase === 'cock') {
          if (a.t > 1.6 || face * a.side < -0.1 || Math.abs(face) > 2.5 || (a.t > 0.7 && !this.menacing())) next('end');
        } else if (a.t > 0.3) m.act = null;
      } else if (a.kind === 'leg') {
        // lift a leg into the way of what is coming down
        lean = -0.42;
        want = clamp(face * 4, -1.5, 1.5);
        acc = 20;
        if (a.phase === 'cock') {
          if ((a.t > 0.55 && F.air < 0.1) || a.t > 1.3 || a.limb.numb > 0) next('end');
        } else if (a.t > 0.35) m.act = null;
      } else {
        // claw, swat
        const cock = a.kind === 'swat' ? 0.2 : 0.42 / c.speed,
          go = CLAW_GO / c.speed;
        want = clamp(face * 5, -1.1, 1.1) * c.speed;
        acc = 24;
        lean = a.kind === 'swat' ? 0.1 : a.phase === 'cock' ? -0.12 : 0.72;
        if (a.phase === 'cock') {
          if (a.t > cock) next('go');
        } else if (a.phase === 'go') {
          want = a.dir * 1.2;
          if (dist > 3) {
            m.move.copy(toward).multiplyScalar(5);
            push = 45;
          }
          if (a.t > go || a.limb.numb > 0) next('end');
        } else if (a.t > 0.4) m.act = null;
        a.eta = a.phase === 'cock' ? cock - a.t + go * 0.55 : a.phase === 'go' ? go * 0.55 - a.t : -1;
      }
      if (!m.act) m.rest = 0.45 + Math.random() * 0.7;
    }
    for (const L of m.limbs) {
      L.numb -= DT;
      if (L.kind === 'wing' && (!m.act || m.act.limb !== L)) L.spread = approach(L.spread, 0, DT * 3);
    }

    // Legs hold the body up and level, with limited strength: a heavy enough blow wins.
    const k = m.soft * c.poise,
      h =
        HIP -
        (2 - legs) * 0.62 * K -
        (m.stun > 0 ? 0.16 * K : 0) -
        Math.max(0, m.lean) * 0.5 * K -
        m.gait.go * (0.22 - m.gait.mid * 0.12) +
        Math.sin(this.time * 1.5) * 0.012 * K;
    m.lean += (lean - m.lean) * 0.09;
    if (m.soft > 0.02) {
      const fy = clamp(
          9.81 * this.gNow * Math.min(1, m.soft * 2.2) + (100 * (h - m.pos.y) - 14 * v.y) * k,
          0,
          9.81 * this.gNow + 24 * k,
        ),
        grip = Math.max(0.12, 1 - m.daze * 0.9) / m.give ** 2; // reeling feet do not grip
      m.root.applyImpulse(
        limit(
          m.move
            .clone()
            .sub(v)
            .setY(0)
            .multiplyScalar((9 * m.soft) / m.give ** 2),
          push * k * grip,
        )
          .setY(fy)
          .multiplyScalar(HULL_KG * DT),
        true,
      );
      const side = legs === 2 ? 0 : hasLeg(1) ? 0.22 : -0.22,
        goal = UP.clone()
          .addScaledVector(yawDir(m.yaw), Math.tan(m.lean))
          .addScaledVector(yawDir(m.yaw + Math.PI / 2), -side + m.gait.side * 0.055)
          .normalize();
      const tq = limit(
        up
          .clone()
          .cross(goal)
          .multiplyScalar(95 * k)
          .sub(
            w
              .clone()
              .setY(0)
              .multiplyScalar(13 * Math.sqrt(m.soft)),
          ),
        (62 * k) / m.give,
      );
      tq.y = ((approach(w.y, want, acc * DT) - w.y) / DT) * 0.6;
      m.root.applyTorqueImpulse(tq.multiplyScalar(HULL_I * DT), true);
    }
    m.gait.step(DT, m.pos, v, m.yaw, 0.46 * K, 0.06, f => this.emit('stomp', { p: f.p.clone() }));
    for (const L of m.limbs) this.moveLimb(L);
  },

  acting(L) {
    const a = this.M.act;
    return !!a && (a.limb === L || (a.kind === 'guard' && a.side === L.side));
  }, // is there a move behind this limb, or is it just hanging there?
  menacing() {
    const F = this.F;
    return ['windup', 'swing', 'crouch', 'leap', 'brace', 'bash', 'charge', 'beam', 'draw', 'thrust'].includes(F.mode);
  },
  choose(dist, face) {
    // pick an answer to whatever the fighter is doing
    const m = this.M,
      F = this.F,
      foe = this.cfg.foe;
    if (foe === 'none' || !F.up) return;
    // It answers with what it has on that side. In front: anything. Beside it: an arm and a wing as a wall, if it notices in time. Behind it: only the tail.
    const off = Math.abs(face),
      beside = off > 0.75 && off < 2.3,
      behind = off >= 2.3;
    if (beside && !m.weighed && this.menacing() && dist < 7.5 && (foe === 'any' || foe === 'guard')) {
      if (foe === 'guard' || Math.random() < 0.5) {
        if (this.strike('guard', Math.sign(face))) {
          m.answered = F.leapId;
          this.emit('guarded', { p: m.pos.clone() });
          return;
        }
      }
    }
    if (foe === 'guard') return;
    if (behind && m.behind > 0.9 && m.rest <= 0 && F.air < 0.2 && (foe === 'any' || foe === 'tail')) {
      m.behind = 0;
      this.strike('tail', Math.sign(face));
      return;
    }
    if (F.mode === 'leap' && F.t < 0.2 && m.answered !== F.leapId && dist < 9.5) {
      // something is coming down on it: answer with a limb, quickly
      if (!F.answer)
        F.answer =
          foe === 'any'
            ? (behind
                ? ['tail', 'none', 'none']
                : beside
                  ? ['tail', 'wing', 'none', 'none']
                  : ['leg', 'swat', 'tail', 'wing', 'none'])[(Math.random() * (behind ? 3 : beside ? 4 : 5)) | 0]
            : foe === 'claw'
              ? 'swat'
              : foe;
      const fast = F.answer === 'tail' || F.answer === 'wing';
      if (!fast && F.t < 0.07) return;
      m.answered = F.leapId;
      if (this.strike(F.answer) && fast) m.act.quick = true;
      F.answer = null;
      return;
    }
    if (F.mode === 'leap' || F.air > 0.2 || foe === 'leg' || foe === 'swat' || m.rest > 0 || Math.abs(face) > 0.6)
      return;
    let k = foe;
    if (k === 'any') {
      const bag = ['tail', 'claw', 'wing', 'claw'].filter(x => x !== m.lastFoe);
      k = bag[(Math.random() * bag.length) | 0];
    }
    if (dist < { tail: 7, claw: 4.9, wing: 5 }[k] && this.strike(k)) m.lastFoe = k;
  },

  // Where each limb wants to be, as world directions for its segments.
  limbPose(L) {
    const m = this.M,
      F = this.F || { air: 0, pos: new V3(0, 0, 5) },
      a = m.act && m.act.limb === L ? m.act : null,
      yq = yawQ(m.yaw),
      D = (x, y, z) => new V3(x, y, z).normalize().applyQuaternion(yq),
      base = L.anchor.clone().applyQuaternion(m.q).add(m.pos),
      s = L.side;
    if (L.kind === 'tail') {
      let yaw = m.yaw + Math.PI,
        y = base.y;
      const lead = a ? (a.phase === 'cock' ? -a.dir * 0.16 : a.phase === 'go' ? a.dir * 0.05 : 0) : 0;
      return L.all.map((seg, i) => {
        yaw += Math.sin(this.time * 1.3 - i * 0.7) * 0.13 + lead;
        const goal =
            a && a.phase !== 'end'
              ? 1.12 + F.air * 0.7
              : Math.max(0.8, 2.7 - i * 0.4) + Math.sin(this.time * 0.9 - i * 0.5) * 0.04,
          dir = yawDir(yaw, clamp((goal - y) / seg.len, -0.9, 0.9)).normalize();
        y += dir.y * seg.len;
        return { dir, up: UP };
      });
    }
    if (L.kind === 'wing') {
      const u = ease(L.spread),
        flap = Math.sin(this.time * 1.7) * 0.04,
        mix = (p, q) => D(lerp(p[0], q[0], u), lerp(p[1], q[1], u), lerp(p[2], q[2], u));
      return [
        { dir: mix([s * 0.42, 0.62 + flap, -0.62], [s, -0.5, 0.1]), up: D(0, 0.75 + u * 0.25, 0.6 * (1 - u)) },
        { dir: mix([s * 0.1, -0.95, -0.34], [s * 0.6, -0.9, 0.35]), up: D(s * 0.5 * (1 - u), 0.6 + u, -0.6 * (1 - u)) },
      ];
    }
    const at = (th, R, y) =>
        yawDir(m.yaw + th)
          .multiplyScalar(R)
          .add(m.pos)
          .setY(y),
      to = F ? clamp(wrap(yawOf(F.pos.clone().sub(m.pos)) - m.yaw), -0.7, 0.7) : 0,
      fwd = D(0, 0, 1);
    let tip, pole, up1;
    if (L.kind === 'leg') {
      pole = D(s * 0.16, 0.1, 1);
      up1 = fwd;
      tip = a && a.phase === 'cock' ? at(to * 0.9, 3.0, 2.6) : m.gait.ankle(m.feet[s]);
    } else {
      const swing = m.feet[-s].p.clone().sub(m.pos).dot(yawDir(m.yaw)) * 0.5;
      tip = at(
        s * 0.62,
        0.95 * K + clamp(swing, -0.7, 0.9),
        m.pos.y + 0.18 * K + clamp(swing, -0.4, 0.6) * 0.5 + Math.sin(this.time * 1.9 + s) * 0.03,
      );
      pole = D(s * 0.6, -0.4, -0.7);
      if (m.act && m.act.kind === 'guard' && m.act.side === s && m.act.phase === 'cock') {
        tip = at(s * 1.25, 1.45 * K, m.pos.y + 0.75 * K);
        pole = D(s * 0.3, -1, -0.3);
      }
      if (a && a.phase !== 'end') {
        const low = a.kind === 'swat' ? F.air + 1.2 : 1.15,
          high = a.kind === 'swat' ? low + 1.2 : 5.4;
        if (a.phase === 'cock') tip = at(s * 1.5, 1.35 * K, high);
        else {
          const e = ease((a.t * this.cfg.speed) / CLAW_GO);
          tip = at(
            lerp(s * 1.5, -s * 0.95 + to, e),
            lerp(1.5 * K, 4.7, Math.min(1, e * 2)),
            lerp(high, low, Math.min(1, e * 1.9)),
          );
        }
        pole = D(s, 0.1, -0.5);
      }
    }
    const k = knee(base, tip, L.all[0].len, L.all[1].len, pole),
      d0 = k.mid.clone().sub(base).normalize(),
      d1 = k.end.clone().sub(k.mid).normalize();
    const out = [
      { dir: d0, up: L.kind === 'leg' ? fwd : pole },
      { dir: d1, up: up1 || pole.clone().negate() },
    ];
    if (L.kind === 'leg') {
      const f = m.feet[s],
        kick = a && a.phase === 'cock',
        yw = yawDir(kick ? m.yaw + to : f.yaw),
        p = kick ? -0.7 : f.pitch;
      out.push({
        dir: yw.clone().multiplyScalar(Math.cos(p)).setY(-Math.sin(p)),
        up: yw.multiplyScalar(Math.sin(p)).setY(Math.cos(p)),
      });
    }
    return out;
  },

  moveLimb(L) {
    // muscles: pull each attached piece toward its place with limited force
    const m = this.M,
      c = this.cfg,
      pose = this.limbPose(L),
      at = L.anchor.clone().applyQuaternion(m.q).add(m.pos),
      wy = m.root.angvel().y,
      rv = toV(m.root.linvel()),
      tail = L.kind === 'tail',
      leg = L.kind === 'leg';
    const weak = (L.numb > 0 ? 0.06 : 1) * Math.max(0.004, m.soft * m.soft),
      kp = (tail ? 70 : 520) * weak,
      kd = (tail ? 9 : 34) * Math.sqrt(weak),
      lim = (tail ? 110 : 420) * c.speed * Math.sqrt(weak);
    for (let i = 0; i < L.all.length; i++) {
      const s = L.all[i],
        { dir, up } = pose[i];
      if (!s.attached || !s.rb) break;
      s.rb.setGravityScale(m.down > 0 ? 1 : 0, true);
      const com = toV(s.rb.worldCom()),
        vel = toV(s.rb.linvel()),
        half = s.len * 0.5,
        mid = at.clone().addScaledVector(dir, half),
        vt = new V3();
      if (tail) {
        const r = mid.clone().sub(m.pos);
        vt.set(wy * r.z, 0, -wy * r.x).add(rv);
      } else {
        if (s.want) vt.copy(mid).sub(s.want).divideScalar(DT);
        limit(vt, 30);
        s.want = mid.clone();
      }
      const seen = tail ? com : s.p.clone().addScaledVector(Z.clone().applyQuaternion(s.q), half),
        f = limit(mid.sub(seen).multiplyScalar(kp).add(vt.sub(vel).multiplyScalar(kd)), lim).multiplyScalar(
          s.mass * DT,
        );
      s.rb.applyImpulse(f, true);
      if (!tail && !leg) m.root.applyImpulseAtPoint(f.clone().multiplyScalar(-0.5), at, true);
      if (tail) {
        if (m.down <= 0) {
          const u = UP.clone().applyQuaternion(s.q),
            tq = u.cross(UP).multiplyScalar(60).sub(toV(s.rb.angvel()).multiplyScalar(5));
          s.rb.applyTorqueImpulse(tq.multiplyScalar(s.inertia * DT), true);
        }
      } else if (weak > 0.5) {
        // turn the piece to its pose
        const e = aimQ(dir, up).multiply(s.q.clone().invert());
        if (e.w < 0) e.set(-e.x, -e.y, -e.z, -e.w);
        const ang = 2 * Math.acos(clamp(e.w, -1, 1)),
          ax = new V3(e.x, e.y, e.z);
        if (ax.lengthSq() > 1e-9) ax.normalize();
        const now = toV(s.rb.angvel());
        s.rb.setAngvel(
          now.add(
            limit(ax.multiplyScalar(ang * 22), 28)
              .sub(now)
              .multiplyScalar(0.12),
          ),
          true,
        );
      }
      at.addScaledVector(dir, s.len);
    }
  },
  slack() {
    // wherever muscle is not in charge, joints still bend only the way they are built to
    const m = this.M,
      home = m.alive ? m.root : m.body.rb,
      limp = !m.alive || m.soft < 0.75;
    for (const L of m.limbs)
      if (limp || L.numb > 0 || L.all.some(s => !s.attached))
        L.all.forEach((s, i) => {
          if (!s.joint || !s.rb) return;
          const up = s.prev && s.prev.rb ? s.prev : L.adrift ? null : L.home || home;
          if (!up || (up.grid && !up.rb)) return;
          const [lo, hi] = rangeOf(L.kind, i);
          loosely(up, s, s.rest, lo, hi, m.alive && s.attached ? 14 : 2);
        });
  },
  limbGround(on) {
    for (const L of this.M.limbs)
      for (const s of L.all)
        if (s.attached && s.col) {
          s.hits = GROUP.fighter | GROUP.rag | GROUP.mob | (on || L.kind === 'tail' ? GROUP.ground : 0);
          s.col.setCollisionGroups(groups(s.me, s.hits));
        }
  },

  poseMonster() {
    const m = this.M;
    if (!m.alive) return;
    const p = toV(m.root.translation()),
      q = toQ(m.root.rotation());
    if (m.body.on) m.body.place(p, q);
    if (!m.head.on) return;
    const a = m.act,
      face = clamp(wrap(yawOf(this.F.pos.clone().sub(p)) - m.yaw), -0.7, 0.7);
    m.look += ((m.down > 0 ? 0 : a && (a.kind === 'tail' || a.kind === 'wing') ? a.dir * 0.6 : face) - m.look) * 0.06;
    const nod = m.stun > 0 ? 0.5 : 0.22 - m.lean * 0.5;
    m.nod = (m.nod || 0) + (nod - (m.nod || 0)) * 0.08;
    m.head.place(
      new V3(0, 1.12 * K, 0.3 * K).applyQuaternion(q).add(p),
      q.clone().multiply(yawQ(m.look)).multiply(turnX(m.nod)),
    );
  },

  killMonster() {
    const m = this.M;
    if (!m.alive) return;
    m.alive = false;
    m.act = null;
    m.hp = 0;
    this.log.down = true;
    const lv = toV(m.root.linvel()),
      av = toV(m.root.angvel());
    this.emit('down', { p: m.pos.clone() });
    for (const p of [m.body, m.head])
      if (p.on) p.rb = this.bodyFor(p, GROUP.debris, GROUP.ground | GROUP.fighter | GROUP.debris | GROUP.rag, lv, av);
    for (const L of m.limbs) {
      const s = L.all[0];
      if (s.attached && s.joint && !s.prev) {
        this.world.removeImpulseJoint(s.joint, true);
        s.joint = this.world.createImpulseJoint(
          RAPIER.JointData.spherical(L.anchor, { x: 0, y: 0, z: 0 }),
          m.body.rb,
          s.rb,
          true,
        );
      }
      for (const x of L.all) if (x.attached) this.loosen(x);
    }
    m.root.setEnabled(false);
  },
  loosen(s) {
    s.attached = false;
    s.rb.setGravityScale(1, true);
    s.rb.setAngularDamping(0.8);
    s.me = GROUP.debris;
    s.hits = GROUP.ground | GROUP.fighter | GROUP.rag | GROUP.debris;
    s.col.setCollisionGroups(groups(s.me, s.hits));
    s.twitch = 1.6;
  },
};
