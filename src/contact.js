// One rule for every meeting. It never asks which move or which limb: only how much momentum changed hands.
//   1. The solver works out the push between whatever touched whatever.
//   2. Each side takes that push divided by its own weight: a limb goes slack and is thrown, a body reels, a fighter loses footing.
//   3. A committed move (leap, bash, dodge, run) has a course and a limited thrust holding it. Still near the course after the hit:
//      it carries on through. Pushed too far off it: the move breaks, and the machine goes where the hit sent it.
import { V3, UP, clamp, ease, lerp, wrap, toV, yawDir, yawOf } from './math.js';
import { DT } from './core.js';
import { HARM } from './arms.js';

// How easily a standing machine is moved by a push, by where it comes from: 0 is straight ahead, PI is behind.
// It is braced for what is in front of it, less so beside it, and not at all behind its back.
export const GIVE = { front: 1, side: 1.3, back: 1.9 };
export const giveAt = angle => {
  const a = Math.abs(wrap(angle));
  return a < Math.PI / 2
    ? lerp(GIVE.front, GIVE.side, ease((a - 0.6) / 0.8))
    : lerp(GIVE.side, GIVE.back, ease((a - 1.75) / 0.85));
};

export const ContactMixin = {
  // The same question for both: a push arrives from this compass direction, is this machine set against it? A guard makes that side a front.
  monsterGive(from) {
    const m = this.M,
      rel = wrap(from - m.yaw),
      a = m.act,
      held = a && a.kind === 'guard' && a.phase === 'cock' && a.t > 0.1 && rel * a.side > 0.2 && rel * a.side < 2.3;
    return {
      k: held ? GIVE.front : giveAt(rel),
      where: held ? 'guard' : Math.abs(rel) > 2.2 ? 'back' : Math.abs(rel) > 1 ? 'side' : 'front',
    };
  },
  fighterGive(from) {
    const F = this.F;
    return F.sh.up && Math.abs(wrap(from - F.sh.yaw)) < 0.9
      ? lerp(giveAt(from - F.facing), GIVE.front, this.blocking() ? 1 : 0.5)
      : giveAt(from - F.facing);
  },
  // How much a block is worth. A shield that only came up by reflex stops grazes. One held on purpose stops more, and one pointed right at the blow stops nearly everything.
  guardPower(from) {
    const F = this.F,
      shield = F.arm === 'sword';
    if (!this.blocking()) return shield ? 0.3 : 0.12;
    const p = lerp(0.34, 1, 1 - ease((Math.abs(wrap(from - F.aimYaw)) - 0.35) / 0.75));
    return shield ? p : p * 0.7;
  },

  // Anything on the monster takes a push J (N s), from a blade, a shield or a body.
  struck(part, J) {
    const m = this.M;
    if (part && part.attached) {
      const L = part.limb;
      L.jolt = (L.jolt || 0) + J / (part.mass * 2.2);
      if (L.jolt > 1.6) {
        L.numb = Math.max(L.numb, clamp(L.jolt * 0.08, 0.12, 0.75));
        if (L.jolt > 3.5 && m.act && m.act.limb === L && m.act.phase !== 'cock') {
          m.act.phase = 'end';
          m.act.t = 0;
        }
      }
    }
    if (m.alive && (!part || part.attached || !part.rb))
      m.daze +=
        (Math.max(0, J - 8) * this.monsterGive(yawOf(this.F.pos.clone().sub(m.pos))).k) /
        (1000 * (part && part.attached ? 2.4 : 2.1)); // what a limb takes, the body behind it takes softened
  },

  // A committed body arriving: all its momentum goes through whatever it struck and into the monster behind it, once per move.
  drivenHome(J, dir, at) {
    const F = this.F,
      m = this.M;
    if (F.spent || !m.alive) return false;
    F.spent = true;
    const n = dir.clone().setY(0);
    if (n.lengthSq() < 0.01) n.copy(m.pos).sub(at).setY(0);
    n.normalize();
    const { k, where } = this.monsterGive(yawOf(n) + Math.PI);
    J *= k;
    m.give = Math.max(m.give, k);
    m.root.applyImpulseAtPoint(n.setY(0.12).multiplyScalar(J), m.pos.clone().setY(m.pos.y + 0.7), true);
    m.daze += J / (F.mode === 'leap' ? 3400 : 2700);
    this.log.shove.push(where);
    this.emit('shove', { p: at.clone(), J, where });
    return true;
  },

  // After every physics step: everything that touched the fighter, and how hard.
  contacts(before) {
    const F = this.F,
      sh = F.sh;
    F.quiet += DT;
    const dv = toV(F.root.linvel()).sub(before).setY(0),
      hit = dv.length(),
      J = hit * F.kg;
    if (hit < 0.04) return this.throughCheck();
    const list = [];
    let sum = 0,
      shield = 0,
      best = 0,
      spot = null;
    for (const col of [F.col, sh.col])
      this.world.contactPairsWith(col, o => {
        if (o.handle === this.ground.handle || this.statics.has(o.handle)) return; // floor, walls and machines are not blows
        let w = 0;
        this.world.contactPair(col, o, mf => {
          for (let i = 0; i < mf.numContacts(); i++) w += mf.contactImpulse(i);
          if (w > best && mf.numSolverContacts()) {
            best = w;
            spot = mf.solverContactPoint(0);
          }
        });
        if (w <= 0) return;
        sum += w;
        if (col === sh.col) shield += w;
        list.push({ part: this.byCol.get(o.handle) || null, w });
      });
    if (!sum) return;
    list.sort((a, b) => b.w - a.w);
    for (const x of list) this.struck(x.part, (J * x.w) / sum);
    if (list[0].part && list[0].part.z) {
      if (F.mode === 'bash' && shield > sum * 0.5 && sh.hit <= 0 && hit > 0.3) {
        const n = yawDir(sh.yaw);
        this.emit('bash', { what: 'robot', p: sh.p.clone().addScaledVector(n, 0.1), n, s: hit, air: F.air > 0.2 });
        sh.hit = 0.3;
      }
      return;
    } // a robot is light: running or charging into one moves it, not the fighter. Its blows come through mobHits
    const top = list[0].part,
      what = !top ? 'body' : top.attached ? top.limb.name : 'debris',
      push = yawOf(dv) + Math.PI,
      to = v => Math.atan2(v.x - F.pos.x, v.z - F.pos.z),
      ways = [push, spot && to(spot), top && top.attached && top.rb && to(top.rb.worldCom())],
      from = ways.reduce(
        (a, b) =>
          typeof b === 'number' &&
          Math.abs(wrap(b - push)) < 1.6 &&
          Math.abs(wrap(b - F.aimYaw)) < Math.abs(wrap(a - F.aimYaw))
            ? b
            : a,
        push,
      ), // a swipe shoves them sideways even when it comes from dead ahead: what counts is whether the guard faces the thing that hit
      onShield = sh.up && (F.arm === 'sword' ? shield > sum * 0.5 : Math.abs(wrap(from - F.aimYaw)) < 1.15),
      fresh = sh.hit <= 0;
    if (hit > 0.3 && onShield) {
      if (sh.hit <= 0) {
        const n = yawDir(sh.yaw),
          p = sh.p.clone().addScaledVector(n, 0.1),
          bash = F.mode === 'bash';
        this.log.shield.push((bash ? 'bash ' : 'block ') + what);
        this.emit(bash ? 'bash' : 'block', { what, p, n, s: hit, air: F.air > 0.2 });
        sh.hitAt.copy(p);
      }
      sh.hit = 0.3;
    } else if (hit > 0.5) this.emit('thud', { p: F.pos.clone().setY(1.1 + F.air), s: hit, air: F.air > 0.2 });
    const limb = top && top.attached && top.limb,
      idle = limb && limb.kind !== 'leg' && !this.acting(limb),
      far = F.pos.distanceTo(this.M.pos.clone().setY(0)) > 3; // brushing past a slack limb on the way in spends nothing
    if (F.mode === 'bash' && what !== 'debris' && !(idle && far)) {
      if (this.drivenHome(F.kg * before.clone().setY(0).length(), F.course, F.pos.clone().setY(1.2)))
        this.hurt(HARM.bash + 7 * F.load, {
          kind: 'blunt',
          at: F.pos.clone().addScaledVector(yawDir(F.aimYaw), 1.2).setY(1.5),
          dir: F.course.clone().setY(0.1),
          size: 1 + 0.5 * F.load,
        });
      if (top && top.attached) top.limb.numb = Math.max(top.limb.numb, 0.35 + F.load * 0.6);
    }
    const near = ((top && top.was) || this.M.was || new V3()).dot(yawDir(push)); // minus: it is coming at them
    if (!this.drive() && what !== 'debris' && near > -0.9 && !(limb && this.acting(limb))) {
      F.leant = (F.leant || 0) + 1;
      return;
    } // they walked into it or are leaning on it. That is no blow: it only stops them
    const own = this.drive() && dv.dot(F.course) < -hit * 0.6; // ran into it: braced for that. Struck from the side: not
    if (idle && hit > 0.2) limb.numb = Math.max(limb.numb, 0.15); // a limb with no move behind it just gets pushed aside
    if (F.mode === 'bash') F.after = 0.6; // still leaning into it for a moment
    this.contest(what, hit, J, idle);
    if (!F.up) return;
    const braced = own || F.after > 0 || idle,
      k = braced || onShield || F.mode === 'dodge' || F.air > 0.2 || what === 'debris' ? 1 : this.fighterGive(from);
    if (k > 1.05 && hit > 0.3) {
      F.give = Math.max(F.give, k);
      const v = toV(F.root.linvel()).addScaledVector(dv, k - 1);
      F.root.setLinvel(v, true);
    } // nothing set against it: they go further
    if (braced || !onShield || what === 'debris') return this.shocked(dv, braced ? 0.2 : onShield ? 0.35 : k);
    // A guard soaks up so much push within a short time. What comes on top of that gets through.
    const P = this.guardPower(from),
      held = this.blocking(),
      soak = lerp(0.8, 7.5, clamp((P - 0.3) / 0.7, 0, 1)),
      was = Math.max(0, sh.strain - soak);
    sh.strain += hit;
    const over = Math.max(0, sh.strain - soak) - was;
    if (held && P > 0.62) {
      F.root.setLinvel(toV(F.root.linvel()).addScaledVector(dv, -0.75 * P), true);
      if (top && top.attached) {
        this.struck(top, J * 2);
        if (top.limb.kind !== 'leg') {
          top.limb.numb = Math.max(top.limb.numb, 0.5 * P);
          const a = this.M.act;
          if (a && a.limb === top.limb && a.phase === 'go') {
            a.phase = 'end';
            a.t = 0;
          }
        }
      }
      if (fresh && hit > 0.25) {
        this.M.rest = Math.max(this.M.rest, 1.1);
        this.log.shield.push('solid');
        this.emit('solid', {
          p: F.pos
            .clone()
            .addScaledVector(yawDir(from), 0.9)
            .setY(1.2 + F.air),
          n: yawDir(from),
          what,
        });
      }
    } else if (over > 0.1 && sh.broken <= 0) {
      sh.broken = held ? 0.3 : 0.55;
      this.log.shield.push(held ? 'slipped' : 'broken');
      this.emit('broken', { p: sh.p.clone(), held });
      F.root.setLinvel(toV(F.root.linvel()).addScaledVector(dv, 0.5), true);
    } // knocked out of the way
    this.shocked(dv, ((hit - over) * lerp(0.3, 0.08, P) + over * 0.95 * k) / hit);
  },

  // The course the fighter is committed to right now, if any.
  drive() {
    const F = this.F;
    return ['leap', 'bash', 'dodge', 'thrust'].includes(F.mode) ? F.course : null;
  },
  contest(what, hit, J, slack) {
    const F = this.F,
      course = this.drive();
    if (!course) return;
    F.quiet = 0;
    if (!F.clash || F.clash.mode !== F.mode) F.clash = { mode: F.mode, what, J: 0 };
    const c = F.clash;
    c.J += J;
    if (hit > (c.top || 0)) {
      c.top = hit;
      c.what = what;
    }
    const v = toV(F.root.linvel()).setY(0);
    if (slack && F.mode !== 'leap') return;
    if (F.mode === 'leap' && what === 'body' && hit < 3.5) {
      course.copy(v);
      return;
    } // arrived on the target: drop onto it
    const sp = course.length(),
      off = v.distanceTo(course);
    if (off < (F.mode === 'leap' ? 1.3 + 0.28 * sp : 0.9 + 0.25 * sp)) return;
    const along = sp > 0.1 ? v.dot(course) / sp : 0,
      how = along < sp * 0.3 && v.length() < sp * 0.45 ? 'stopped' : 'deflected',
      mode = F.mode;
    F.clash = null;
    this.log.contest.push(`${mode} ${how} by ${c.what}`);
    this.emit(how, { mode, what: c.what, p: F.pos.clone().setY(F.air + 1.1), J: c.J });
    F.fell = false;
    F.t = 0;
    if (mode === 'leap') {
      if (how === 'stopped')
        this.springOff(
          F.pos
            .clone()
            .add(course.clone().setLength(0.8))
            .setY(F.air + 1),
        );
      else F.mode = 'guard';
    } else {
      F.mode = 'recover';
      F.rest = -1;
    }
  },
  throughCheck() {
    // the touch is over and the move is still going: it won
    const F = this.F,
      c = F.clash;
    if (!c || F.quiet < 0.05) return;
    F.clash = null;
    if (c.J < 60 || c.what === 'debris') return;
    this.log.contest.push(`${c.mode} through ${c.what}`);
    this.emit('through', { mode: c.mode, what: c.what, p: F.pos.clone().setY(F.air + 1.1), J: c.J });
  },
};
