// The ship's systems as one graph: machines (nodes) joined by lines (links) that carry power, coolant, scrap or gravity.
// Pure logic: no drawing, no physics, no randomness. The simulation calls step(dt) and drains events;
// the host sends snapshot() to the other player, whose page calls load() to mirror it.
// Everything tunable lives in data/systems.json; how it all works is written in its notes fields.
import DATA from '../data/systems.json';

const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v)),
  toward = (v, to, step) => (v < to ? Math.min(to, v + step) : Math.max(to, v - step)),
  r1 = v => Math.round(v * 10) / 10,
  r2 = v => Math.round(v * 100) / 100,
  r3 = v => Math.round(v * 1000) / 1000,
  BANDS = [0.75, 0.5, 0.25], // health levels that make a "damaged" event when crossed on the way down
  OFF_BELOW = 0.5, // a node or room counts as having lost power below this fraction
  ON_ABOVE = 0.95, // and as having it back above this one (the gap stops flicker)
  NEEDS_POWER = { pump: 1, charger: 1, station: 1, fabricator: 1, gravity: 1, shield: 1, lock: 1 };

export class Systems {
  #nodes = new Map(); // id -> node: its data (d) and its live state
  #list = []; // nodes in data order (the snapshot relies on this order)
  #rooms = new Map(); // id -> room: priority and power flags
  #links = []; // every link, with its current amount in flow units
  #acc = 0; // time not yet spent on a tick

  constructor(data = DATA) {
    this.data = data;
    this.tick = data.tick ?? 0.1;
    this.time = 0;
    this.events = []; // what a player should notice; the caller drains it
    this.down = data.down ?? [0, -1, 0];
    for (const r of data.rooms) this.#rooms.set(r.id, { id: r.id, priority: r.priority ?? 0, lit: true });
    for (const d of data.nodes) {
      const n = {
        id: d.id,
        kind: d.kind,
        room: d.room,
        d,
        max: d.hp ?? 0, // 0: cannot be damaged
        hp: d.hp ?? 0,
        priority: d.priority ?? 0,
        need: d.need ?? 0, // power it wants
        on: 1,
        patch: 0, // seconds of stopgap left
        patchLevel: 0,
        got: 0, // power it received this tick
        outs: [],
        ins: [],
        lit: true, // has power, as far as events are concerned
        armor: d.armor ?? 0, // a hit no stronger than this does nothing; a stronger one loses this much
        sealed: !!d.sealed, // cannot be damaged at all
        shield: null, // the shield machine that covers it, if any
      };
      if (d.kind === 'reactor') Object.assign(n, { heat: 0, coolant: 1, made: d.power, band: 10, hot: false });
      if (d.kind === 'throttle') Object.assign(n, { level: d.level ?? 1, strength: d.level ?? 1, moving: false });
      if (d.kind === 'gravity') Object.assign(n, { field: 1, side: d.side ?? [1, 0, 0], held: true });
      if (d.kind === 'valve') n.open = d.open ?? 0;
      if (d.kind === 'fabricator') Object.assign(n, { progress: 0, building: false, starved: false });
      if (d.kind === 'fabricator' || d.kind === 'scrap') n.scrap = d.scrap ?? 0;
      if (d.kind === 'shield') Object.assign(n, { charge: d.strength, calm: 0, up: true });
      this.#nodes.set(n.id, n);
      this.#list.push(n);
    }
    // a shield covers the machines it lists: their hits go to its charge first
    for (const n of this.#list) if (n.kind === 'shield') for (const id of n.d.covers ?? []) this.#get(id).shield = n;
    for (const l of data.links) {
      const link = { from: this.#nodes.get(l.from), to: this.#nodes.get(l.to), flow: l.flow, capacity: l.capacity };
      link.amount = 0;
      link.recent = 0; // matter only: scrap delivered lately, fading over matterWindow seconds
      link.from.outs.push(link);
      link.to.ins.push(link);
      this.#links.push(link);
    }
    this.#quietly(() => this.#run(0));
  }

  // ================================================================ stepping
  // Advance by dt seconds. The graph itself moves in fixed ticks (data.tick, 0.1 s), so 120 calls a second cost little.
  step(dt) {
    this.#acc += dt;
    while (this.#acc >= this.tick - 1e-9) {
      this.#acc -= this.tick;
      this.time += this.tick;
      this.#run(this.tick);
    }
  }

  // One tick: heat from the coolant that came last tick, power from the heat, power out through the breaker, coolant back,
  // then gravity and building. Everything after the heat follows from the state alone, so a loaded snapshot gives the same picture.
  #run(dt) {
    const reactors = this.#list.filter(n => n.kind === 'reactor');
    for (const r of reactors) {
      const goal = (1 - r.coolant) * this.#health(r);
      r.heat = toward(r.heat, goal, (goal > r.heat ? r.d.heatUp : r.d.coolDown) * dt);
    }
    for (const n of this.#list) n.got = 0;
    for (const l of this.#links) if (l.flow === 'power' || l.flow === 'coolant') l.amount = 0;
    for (const r of reactors) {
      r.made = r.d.power * this.#health(r) * this.#throttled(r);
      this.#feed(r, r.made);
    }
    for (const l of this.#links) if (l.flow === 'coolant') l.amount = l.capacity * this.#working(l.from);
    for (const r of reactors) {
      const got = r.ins.filter(l => l.flow === 'coolant').reduce((s, l) => s + l.amount, 0);
      r.coolant = clamp(got / (r.d.coolantNeed ?? 1));
    }
    for (const n of this.#list) {
      if (n.kind === 'throttle') {
        const before = n.strength;
        n.strength = toward(n.strength, n.level, n.d.rate * this.#health(n) * dt);
        n.moving = n.moving || n.strength !== before;
      }
      if (n.kind === 'gravity') n.field = toward(n.field, this.#working(n), n.d.fade * dt);
      if (n.kind === 'fabricator' && dt > 0) this.#build(n, dt);
      if (n.kind === 'shield' && dt > 0) this.#recharge(n, dt);
      if (n.patch > 0) {
        n.patch = Math.max(0, n.patch - dt);
        if (n.patch === 0) this.#emit('patch_expired', n);
      }
    }
    const window = this.data.matterWindow ?? 3;
    for (const l of this.#links) {
      if (l.flow === 'matter') l.recent *= Math.exp(-dt / window); // scrap delivered lately fades away
      if (l.flow === 'gravity') l.amount = this.#strength();
      if (l.flow === 'shield') l.amount = l.capacity * (l.from.charge / l.from.d.strength);
    }
    this.#notice();
  }

  // Hand out power along a node's power links, most important first. A router passes on what it gets, up to what its health allows.
  #feed(n, avail) {
    const out = n.outs.filter(l => l.flow === 'power').sort((a, b) => this.#rank(b.to) - this.#rank(a.to));
    for (const l of out) {
      const give = Math.min(avail, l.capacity, this.#demand(l.to));
      l.amount = give;
      avail -= give;
      l.to.got += give;
      if (l.to.kind === 'router') this.#feed(l.to, give);
    }
  }
  // Room priority first, then the node's own.
  #rank(n) {
    return (this.#rooms.get(n.room)?.priority ?? 0) * 1000 + n.priority;
  }
  // Power a node would take right now: its need, or none when switched off (a broken machine's line stays live).
  // A router: what it can pass on to those behind it.
  #demand(n) {
    if (n.kind === 'router') {
      const behind = n.outs
        .filter(l => l.flow === 'power')
        .reduce((s, l) => s + Math.min(l.capacity, this.#demand(l.to)), 0);
      return Math.min(behind, (n.d.capacity ?? Infinity) * this.#health(n));
    }
    return n.on ? n.need : 0;
  }
  // How whole a node is: its health, raised to the stopgap's level while a patch holds, and 0 when switched off.
  #health(n) {
    const h = n.max ? n.hp / n.max : 1;
    return n.on * (n.patch > 0 ? Math.max(h, n.patchLevel) : h);
  }
  // Reactor output as a fraction, from its heat: full up to warm, then down to floor at full heat.
  #throttled(r) {
    return 1 - (1 - r.d.floor) * clamp((r.heat - r.d.warm) / (1 - r.d.warm));
  }
  #power(n) {
    return n.need ? n.got / n.need : 1;
  }
  // How much of its job a node is doing, 0..1.
  #working(n) {
    if (n.kind === 'reactor') return n.made / n.d.power;
    if (n.kind === 'valve') return this.#health(n) * n.open;
    if (NEEDS_POWER[n.kind]) return this.#health(n) * this.#power(n);
    return this.#health(n);
  }
  #strength() {
    return this.#list.find(n => n.kind === 'throttle')?.strength ?? 1;
  }

  // The fabricator takes scrap when it starts a robot, then builds as fast as its health and power allow.
  #build(n, dt) {
    if (!n.building && n.on) {
      if (n.scrap >= n.d.cost) {
        n.scrap -= n.d.cost;
        n.building = true;
        if (n.starved) this.#emit('supplied', n, { scrap: r1(n.scrap) });
        n.starved = false;
      } else if (!n.starved) {
        n.starved = true;
        this.#emit('starved', n, { scrap: r1(n.scrap) });
      }
    }
    if (!n.building) return;
    n.progress += this.#working(n) * dt;
    if (n.progress >= n.d.buildTime - 1e-9) {
      n.progress = 0;
      n.building = false;
      this.#emit('robot_ready', n);
    }
  }

  // A shield holds as much charge as its health and power allow. Without power it fades fast;
  // after a hit it waits a moment (delay), then charges back up (regen a second).
  #recharge(n, dt) {
    n.calm += dt;
    const cap = n.d.strength * this.#working(n);
    if (n.charge > cap) n.charge = toward(n.charge, cap, n.d.strength * (n.d.fade ?? 1) * dt);
    else if (n.calm >= n.d.delay) n.charge = toward(n.charge, cap, n.d.regen * dt);
  }

  // ================================================================ events
  #emit(type, n, more) {
    this.events.push({ type, id: n.id, room: n.room, t: r1(this.time), ...more });
  }
  #quietly(f) {
    const was = this.events.length;
    f();
    this.events.length = was;
  }
  // Compare this tick with the flags from earlier ones and report what changed.
  #notice() {
    for (const n of this.#list) {
      if (n.kind === 'reactor') {
        if (!n.hot && n.heat >= n.d.warm) {
          n.hot = true;
          this.#emit('overheating', n, { heat: r2(n.heat) });
        }
        const band = Math.ceil(this.#throttled(n) * 10 - 1e-6); // output in tens of percent
        if (band < n.band) this.#emit('throttled', n, { output: r2(this.#throttled(n)) });
        n.band = Math.min(n.band, band);
        if (n.hot && n.heat < n.d.warm * 0.67) {
          n.hot = false;
          n.band = 10;
          this.#emit('cooled', n, { heat: r2(n.heat) });
        }
      }
      if (n.need && this.#demand(n) > 0) {
        const p = this.#power(n);
        if (n.lit && p < OFF_BELOW) this.#emit('unpowered', n);
        if (!n.lit && p >= ON_ABOVE) this.#emit('powered', n);
        n.lit = n.lit ? p >= OFF_BELOW : p >= ON_ABOVE;
      }
      if (n.kind === 'gravity') {
        if (n.held && n.field < OFF_BELOW) this.#emit('gravity_lost', n);
        if (!n.held && n.field >= ON_ABOVE) this.#emit('gravity_restored', n);
        n.held = n.held ? n.field >= OFF_BELOW : n.field >= ON_ABOVE;
      }
      if (n.kind === 'shield') {
        if (n.up && n.charge <= 0) this.#emit('shield_down', n, { covers: n.d.covers });
        if (!n.up && n.charge >= n.d.strength * OFF_BELOW) this.#emit('shield_up', n, { covers: n.d.covers });
        n.up = n.up ? n.charge > 0 : n.charge >= n.d.strength * OFF_BELOW;
      }
      if (n.kind === 'throttle' && n.moving && n.strength === n.level) {
        n.moving = false;
        this.#emit('gravity', n, { strength: r2(n.strength) });
      }
    }
    for (const r of this.#rooms.values()) {
      const p = this.#roomPower(r.id);
      if (p === null) continue;
      if (r.lit && p < OFF_BELOW) this.events.push({ type: 'shed', id: r.id, room: r.id, t: r1(this.time) });
      if (!r.lit && p >= ON_ABOVE) this.events.push({ type: 'restored', id: r.id, room: r.id, t: r1(this.time) });
      r.lit = r.lit ? p >= OFF_BELOW : p >= ON_ABOVE;
    }
  }
  // Power a room gets against what its machines ask for. Switched off machines do not count;
  // null when nothing in the room is asking.
  #roomPower(id) {
    let need = 0,
      got = 0;
    for (const n of this.#list)
      if (n.room === id && n.need && this.#demand(n) > 0) {
        need += n.need;
        got += n.got;
      }
    return need ? got / need : null;
  }

  // ================================================================ acting on the ship
  #get(id) {
    const n = this.#nodes.get(id);
    if (!n) throw new Error('no system called ' + id);
    return n;
  }
  // A hit on a node. Important machines are hard to hurt: a sealed one takes nothing; a shield over it soaks the hit
  // until its charge runs out (the rest goes through); then armour stops weak hits and blunts strong ones.
  // Returns its health 0..1 after; lastHit says what happened: { id, sealed, shield (soaked), armor (stopped), dealt }.
  damage(id, amount) {
    const n = this.#get(id),
      hit = (this.lastHit = { id, sealed: n.sealed, shield: 0, armor: false, dealt: 0 });
    if (!n.max || n.sealed || n.hp <= 0 || !(amount > 0)) return n.max ? n.hp / n.max : 1;
    const s = n.shield;
    if (s && s.charge > 0) {
      hit.shield = Math.min(s.charge, amount);
      s.charge -= hit.shield;
      s.calm = 0;
      amount -= hit.shield;
    }
    if (amount <= 0) return n.hp / n.max;
    if (amount <= n.armor) {
      hit.armor = amount > 0;
      return n.hp / n.max;
    }
    amount -= n.armor;
    hit.dealt = Math.min(amount, n.hp);
    const was = n.hp / n.max;
    n.hp = Math.max(0, n.hp - amount);
    const now = n.hp / n.max;
    if (now === 0) this.#emit('broken', n);
    else if (BANDS.some(b => was > b && now <= b)) this.#emit('damaged', n, { health: r2(now) });
    return now;
  }
  // Give hp back. A node works as well as its health, so a half repaired pump pumps half. Returns its health 0..1 after.
  repair(id, amount) {
    const n = this.#get(id);
    if (!n.max || n.hp >= n.max || !(amount > 0)) return n.max ? n.hp / n.max : 1;
    n.hp = Math.min(n.max, n.hp + amount);
    if (n.hp === n.max) this.#emit('repaired', n);
    return n.hp / n.max;
  }
  // A stopgap: the node works at least at level (0..1) for seconds, whatever its health. Defaults from data.patch.
  patch(id, level = this.data.patch?.level ?? 0.5, seconds = this.data.patch?.time ?? 30) {
    const n = this.#get(id);
    n.patchLevel = clamp(level);
    n.patch = seconds;
    this.#emit('patched', n, { level: r2(n.patchLevel), time: seconds });
  }
  // Controls. Keys: on (any node, 0 or 1), open (valve, 0..1), level (throttle, 0..max), priority (any node),
  // side (gravity device, a direction [x, y, z]). Returns false for a key the node does not have.
  set(id, key, value) {
    const n = this.#get(id);
    if (key === 'on') n.on = value ? 1 : 0;
    else if (key === 'priority') n.priority = value;
    else if (key === 'open' && n.kind === 'valve') {
      const was = n.open;
      n.open = clamp(value);
      if (!was && n.open) this.#emit('rerouted', n, { open: r2(n.open) });
      if (was && !n.open) this.#emit('closed', n);
    } else if (key === 'level' && n.kind === 'throttle') n.level = clamp(value, 0, n.d.max ?? 1.5);
    else if (key === 'side' && n.kind === 'gravity') n.side = value;
    else return false;
    return true;
  }
  // Haulers bring scrap: to the fabricator, or dead robots' scrap to the hold's pile. Returns how much fitted.
  deliver(id, amount) {
    const n = this.#get(id);
    if (n.scrap === undefined || !(amount > 0)) return 0;
    const took = Math.min(amount, (n.d.scrapMax ?? Infinity) - n.scrap);
    n.scrap += took;
    for (const l of n.ins) if (l.flow === 'matter') l.recent += took;
    return took;
  }
  // Haulers pick scrap up. Returns how much they got.
  take(id, amount) {
    const n = this.#get(id);
    if (n.scrap === undefined || !(amount > 0)) return 0;
    const got = Math.min(amount, n.scrap);
    n.scrap -= got;
    return got;
  }

  // ================================================================ asking
  // Everything about one node. Fields that do not apply to its kind are left out.
  node(id) {
    const n = this.#get(id),
      o = {
        id: n.id,
        kind: n.kind,
        room: n.room,
        health: n.max ? n.hp / n.max : 1,
        broken: n.max > 0 && n.hp <= 0,
        patch: n.patch,
        on: n.on,
        working: this.#working(n),
      };
    if (n.need) o.power = this.#power(n);
    if (n.armor) o.armor = n.armor;
    if (n.sealed) o.sealed = true;
    if (n.shield) Object.assign(o, { shield: n.shield.id, shieldCharge: n.shield.charge / n.shield.d.strength });
    if (n.kind === 'shield') Object.assign(o, { charge: n.charge / n.d.strength, covers: n.d.covers });
    if (n.kind === 'reactor')
      Object.assign(o, { heat: n.heat, coolant: n.coolant, output: this.#throttled(n), made: n.made });
    if (n.kind === 'router') o.through = n.outs.reduce((s, l) => s + l.amount, 0);
    if (n.kind === 'valve') o.open = n.open;
    if (n.kind === 'throttle') Object.assign(o, { level: n.level, strength: n.strength });
    if (n.kind === 'gravity') Object.assign(o, { field: n.field, side: n.side });
    if (n.scrap !== undefined) Object.assign(o, { scrap: n.scrap, scrapMax: n.d.scrapMax });
    if (n.kind === 'fabricator')
      Object.assign(o, { building: n.building, progress: n.progress / n.d.buildTime, starved: n.starved });
    return o;
  }
  nodes() {
    return this.#list.map(n => this.node(n.id));
  }
  // A room: its power (0..1) and its gravity as a vector in multiples of normal gravity.
  // In the shaft the gravity device bends "down" toward its side; as its field fades, gravity swings back down the shaft.
  room(id) {
    if (!this.#rooms.has(id)) throw new Error('no room called ' + id);
    const s = this.#strength(),
      dev = this.#list.find(n => n.kind === 'gravity' && n.room === id);
    let g = this.down;
    if (dev) {
      const f = dev.field,
        v = g.map((d, i) => d * (1 - f) + dev.side[i] * f),
        len = Math.hypot(...v) || 1;
      g = v.map(c => c / len);
    }
    const p = this.#roomPower(id),
      wants = this.#list.some(n => n.room === id && n.need);
    return { id, power: p ?? (wants ? 0 : 1), gravity: g.map(c => c * s), strength: s, field: dev ? dev.field : 0 };
  }
  rooms() {
    return [...this.#rooms.keys()].map(id => this.room(id));
  }
  // Every link and how full it is right now, 0..1 of its capacity, for drawing flows on the map.
  links() {
    return this.#links.map(l => ({
      from: l.from.id,
      to: l.to.id,
      flow: l.flow,
      capacity: l.capacity,
      amount: clamp((l.flow === 'matter' ? l.recent / (this.data.matterWindow ?? 3) : l.amount) / l.capacity),
    }));
  }
  // For repair robots later: every node that is not whole, most important first.
  troubles() {
    return this.#list
      .filter(n => n.max && n.hp < n.max)
      .sort((a, b) => this.#rank(b) - this.#rank(a))
      .map(n => ({ id: n.id, room: n.room, health: n.hp / n.max, broken: n.hp <= 0, patch: n.patch }));
  }

  // ================================================================ sharing
  // A small plain copy of the state, nodes in data order. Each node is [hp, ...] with its kind's extras:
  //   reactor [hp, heat], throttle [hp, level, strength], gravity [hp, field], valve [hp, open],
  //   fabricator [hp, scrap, progress, building, starved], scrap pile [0, scrap], shield [hp, charge], others [hp].
  // Rare things only when present: p patches {id: [level, seconds]}, off [ids switched off], pr changed priorities {id: n}.
  // m: scrap lately delivered on each matter link, in data order.
  snapshot() {
    const s = { t: r1(this.time), n: this.#list.map(n => this.#pack(n)) },
      p = {},
      pr = {},
      off = [];
    for (const n of this.#list) {
      if (n.patch > 0) p[n.id] = [r2(n.patchLevel), r1(n.patch)];
      if (!n.on) off.push(n.id);
      if (n.priority !== (n.d.priority ?? 0)) pr[n.id] = n.priority;
    }
    if (Object.keys(p).length) s.p = p;
    if (off.length) s.off = off;
    if (Object.keys(pr).length) s.pr = pr;
    const m = this.#links.filter(l => l.flow === 'matter').map(l => r1(l.recent));
    if (m.some(v => v)) s.m = m;
    return s;
  }
  #pack(n) {
    const hp = r1(n.hp);
    if (n.kind === 'reactor') return [hp, r3(n.heat)];
    if (n.kind === 'throttle') return [hp, r2(n.level), r3(n.strength)];
    if (n.kind === 'gravity') return [hp, r3(n.field)];
    if (n.kind === 'valve') return [hp, r2(n.open)];
    if (n.kind === 'fabricator') return [hp, r1(n.scrap), r1(n.progress), +n.building, +n.starved];
    if (n.kind === 'scrap') return [hp, r1(n.scrap)];
    if (n.kind === 'shield') return [hp, r1(n.charge)];
    return hp;
  }
  // Take a snapshot as the current state and work out everything that follows from it, without moving time or making events.
  load(s) {
    this.time = s.t;
    s.n.forEach((v, i) => {
      const n = this.#list[i],
        a = Array.isArray(v) ? v : [v];
      n.hp = a[0];
      if (n.kind === 'reactor') n.heat = a[1];
      if (n.kind === 'throttle') [n.level, n.strength] = [a[1], a[2]];
      if (n.kind === 'gravity') n.field = a[1];
      if (n.kind === 'valve') n.open = a[1];
      if (n.kind === 'fabricator') [n.scrap, n.progress, n.building, n.starved] = [a[1], a[2], !!a[3], !!a[4]];
      if (n.kind === 'scrap') n.scrap = a[1];
      if (n.kind === 'shield') n.charge = a[1];
      n.patch = s.p?.[n.id]?.[1] ?? 0;
      n.patchLevel = s.p?.[n.id]?.[0] ?? 0;
      n.on = s.off?.includes(n.id) ? 0 : 1;
      n.priority = s.pr?.[n.id] ?? n.d.priority ?? 0;
    });
    this.#links.filter(l => l.flow === 'matter').forEach((l, i) => (l.recent = s.m?.[i] ?? 0));
    // a zero-length tick: power, coolant and flows follow from the state; heat, gravity and building stay put
    this.#quietly(() => this.#run(0));
  }
}
