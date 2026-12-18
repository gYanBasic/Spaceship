// The ship's systems inside the fight (only when cfg.map is not 'arena'): the graph in systems.js stepped with the physics,
// weapon hits on machines and on locked doors, doors that open when what holds them shut stops working, and the
// fabricator's robots walking out into the bay. Everything here only reads and writes the Systems graph; numbers live in
// data/systems.json. Events: 'machine' for each hit on one, 'sys' for each thing the graph reports (what: its own type).
import { V3 } from './math.js';
import { DT } from './core.js';
import { Systems } from './systems.js';
import { ARMS, HARM } from './arms.js';
import { MINE } from './mines.js';

const BEAM_SUM = 0.25, // a beam's dose is summed over this long into one hit, so armour judges it as one blow
  HAUL = 4, // seconds between hauler runs from the scrap pile to the fabricator
  LOAD = 5, // scrap a hauler run carries
  WRECK = 4, // scrap a fallen robot gives back to the pile
  SHUT_ABOVE = 0.8, // a lock that came back past this much of its job shuts its door again (opens below 0.5)
  REACH = 0.12; // how far outside a box a weapon still counts as touching it

export const ShipMixin = {
  makeShip() {
    const s = (this.systems = new Systems()),
      ids = new Set(s.nodes().map(n => n.id));
    this.targets = []; // what a weapon can hit: { id, box, door }
    this.boxOwner = new Map(); // a solid box -> the systems id it belongs to
    for (const m of this.machines.values()) if (ids.has(m.id)) this.targets.push({ id: m.id, box: m.box });
    for (const d of this.map.doors) if (d.lock && ids.has(d.id)) this.targets.push({ id: d.id, box: d.box, door: d });
    for (const t of this.targets) this.boxOwner.set(t.box, t.id);
    this.dose = new Map();
    this.haulT = HAUL;
    this.wrecks = 0; // robots fallen since the haulers last ran
    this.built = 0; // robots finished at the fabricator and not yet walked out
    this.builtWait = 0;
  },

  // ================================================================ hits
  // One blow on a machine or a door. Shields soak it, armour may stop it; the event says which, for sparks and sound.
  hitMachine(id, amount, at, how = 'blow') {
    const s = this.systems;
    if (!s || s.node(id).broken) return;
    s.damage(id, amount);
    const h = s.lastHit;
    this.emit('machine', {
      id,
      at: at.clone(),
      how,
      sealed: !!h.sealed,
      shield: h.shield,
      armor: !!h.armor,
      dealt: h.dealt,
      broken: s.node(id).broken,
    });
  },
  // a solid box hit by a ray (bolt, beam): whose it is, if anyone's
  ownerOf(box) {
    return (this.boxOwner && this.boxOwner.get(box)) || null;
  },
  // a beam on a machine: summed per shooter and machine over BEAM_SUM, then dealt as one hit
  beamMachine(id, amount, at) {
    const k = this.who + ':' + id,
      e = this.dose.get(k);
    const d = e && this.time - e.last < 0.1 ? e : { sum: 0, t: 0 };
    d.sum += amount;
    d.t += DT;
    d.last = this.time;
    this.dose.set(k, d);
    if (d.t >= BEAM_SUM) {
      this.hitMachine(id, d.sum, at, 'beam');
      d.sum = d.t = 0;
    }
  },
  // a mine's blast: every machine within reach and not walled off, by how near it came
  blastMachines(at) {
    if (!this.systems) return;
    for (const t of this.targets) {
      const b = t.box,
        c = new V3(clampTo(at.x, b.x0, b.x1), clampTo(at.y, b.y0, b.y1), clampTo(at.z, b.z0, b.z1)),
        L = c.distanceTo(at);
      if (L >= MINE.R) continue;
      if (L > 0.1) {
        const w = this.map.ray(at, c.clone().sub(at).divideScalar(L), L + 0.05);
        if (w && w.box !== b && w.t < L - 0.05) continue;
      }
      const k = this.near(L);
      if (k > 0.02) this.hitMachine(t.id, HARM.mine * k, c, 'blast');
    }
  },
  // A melee strike that reaches a machine or a door: one hit per strike, the same HARM as it would do to the giant.
  strikeMachines() {
    const F = this.F,
      S = this.S;
    if (!this.systems || F.grip < 0 || ARMS[F.arm].hip) return;
    if (!this.striking()) {
      F.machStruck = false;
      return;
    }
    if (F.machStruck) return;
    const pts = [];
    if (F.arm === 'mallet')
      pts.push(S.p.clone().addScaledVector(new V3(0, 0, 1).applyQuaternion(S.q), ARMS.mallet.head));
    else {
      const [a, b] = this.blade(S.p, S.q);
      for (let i = 0; i <= 4; i++) pts.push(a.clone().lerp(b, 0.25 + (0.75 * i) / 4));
    }
    for (const t of this.targets) {
      const b = t.box,
        p = pts.find(
          p =>
            p.x > b.x0 - REACH &&
            p.x < b.x1 + REACH &&
            p.y > b.y0 - REACH &&
            p.y < b.y1 + REACH &&
            p.z > b.z0 - REACH &&
            p.z < b.z1 + REACH,
        );
      if (!p) continue;
      F.machStruck = true;
      const slam = F.mode === 'leap',
        amount =
          F.arm === 'mallet'
            ? (slam ? HARM.leap * 1.2 : HARM.mallet) * (1 + 0.6 * F.load)
            : HARM[F.mode === 'recover' ? 'swing' : F.mode] || 3;
      this.hitMachine(t.id, amount, p, F.arm === 'mallet' ? 'pound' : 'cut');
      return;
    }
  },

  // ================================================================ each step
  stepShip() {
    const s = this.systems;
    if (!s) return;
    s.step(DT);
    for (const e of s.events) {
      const { type, ...rest } = e;
      this.emit('sys', { what: type, ...rest });
      if (type === 'robot_ready') this.built = Math.min(3, this.built + 1);
    }
    s.events.length = 0;
    // haulers, while their charger keeps them running: scrap from the hold's pile to the fabricator, and the wrecks of
    // fallen robots back to the pile (so a dark hold slowly starves the fabricator)
    if ((this.haulT -= DT) <= 0) {
      this.haulT = HAUL;
      if (s.node('charger_hold').working > 0.5) {
        s.deliver('fabricator', s.take('scrap_hold', LOAD));
        if (this.wrecks) s.deliver('scrap_hold', WRECK * this.wrecks);
        this.wrecks = 0;
      }
    }
    // the fabricator's robots walk out when the bay is short of them
    this.builtWait -= DT;
    if (this.built > 0 && this.builtWait <= 0 && this.cfg.mobs > 0) {
      const alive = this.mobs.filter(z => z.alive && !z.guard).length;
      if (alive < this.cfg.mobs) {
        const f = this.machines.get('fabricator'),
          out = f.size[2] / 2 + 0.9,
          p = this.map.free(new V3(f.p.x + Math.sin(f.yaw) * out, 0, f.p.z + Math.cos(f.yaw) * out), 0.4);
        if (this.spawnMob(false, p)) {
          this.built--;
          this.emit('sys', { what: 'robot_out', id: 'fabricator', room: 'fab_bay', p: p.clone() });
        }
        this.builtWait = 1.5;
      }
    }
    // locked doors: open while what holds them shut is not working, or once the door itself is broken
    for (const d of this.map.doors) {
      if (!d.lock) continue;
      const open = this.doorShould(d);
      if (open === true && d.locked) this.unlock(d.id);
      else if (open === false && !d.locked && this.doorClear(d)) this.lock(d.id);
    }
  },
  // true: open it; false: shut it; null: leave it as it is
  doorShould(d) {
    const s = this.systems;
    if (this.targets.some(t => t.id === d.id) && s.node(d.id).broken) return true;
    if (d.lock.kind !== 'power' || !d.lock.node) return null;
    const n = s.node(d.lock.node),
      w = n.on === 0 ? 0 : n.working; // a switched-off breaker passes nothing, whatever its health
    return w < 0.5 ? true : w > SHUT_ABOVE ? false : null;
  },
  // nobody standing in the doorway
  doorClear(d) {
    const b = d.box,
      near = p => p.x > b.x0 - 0.7 && p.x < b.x1 + 0.7 && p.z > b.z0 - 0.7 && p.z < b.z1 + 0.7;
    if (this.crew.some(c => near(c.F.pos))) return false;
    if (this.mobs.some(z => z.alive && near(z.pos))) return false;
    if (this.M.alive && near(this.M.pos)) return false;
    return true;
  },
};

function clampTo(v, a, b) {
  return v < a ? a : v > b ? b : v;
}
