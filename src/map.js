// The ship as space: rooms, doors and machines read from plain data (data/rooms.json), and what the fight needs from them.
// The simulation turns the walls and machines into fixed bodies; the view draws them; the page in a shared game builds the same
// map from the same file, so nothing static ever travels over the network.
//   roomAt(x, z)           the room a point stands in (null in a doorway or outside)
//   route(from, to, o)     the next point to walk toward, through the doors. o: radius, or { r, keys } (keys open locked doors)
//   clear(a, b, r, keys)   can a body of radius r walk straight from a to b?
//   ray(from, dir, len)    the first wall, machine or shut door along a line: { t, p, n }
//   free(p, r)             moves p out of walls and machines, to the nearest spot with room for radius r
//   setLocked(id, on)      shuts or opens a locked door (the simulation also adds or removes its body: use sim.lock / sim.unlock)
// Walls come from a grid: every cell that is not floor or doorway but lies within 'wall' metres of one is wall.
// So any set of rectangles a person or a generator writes gets closed walls, with gaps only where a door is.
// Important machines are protected by the layout itself: sealed side rooms (part_of), see-through walls (glass), locked doors
// and guard posts. Which doors are shut is the only thing here that changes during a game; every game builds its own map.
import { Vector3 as V3 } from 'three';
import SHIP from '../data/rooms.json';

export const MAPS = { ship: SHIP };
const OUT = 0,
  FLOOR = 1,
  DOOR = 2,
  WALL = 3,
  MACHINE = 4,
  FAR = 4; // the distance field stops counting here (metres)
const DEG = Math.PI / 180;

export class ShipMap {
  constructor(data, name = 'ship') {
    this.name = name;
    const g = (this.cell = data.grid || 0.5),
      T = (this.wall = data.wall || 1);
    this.rooms = data.rooms.map((r, i) => {
      const [x0, z0, x1, z1] = r.rect,
        s = r.spawns || {},
        pt = ([x, z, f = 0]) => ({ x, z, yaw: f * DEG });
      return {
        i,
        id: r.id,
        name: r.name,
        x0,
        z0,
        x1,
        z1,
        floor: r.floor || 0,
        height: r.height || 6,
        partOf: r.part_of || null,
        style: (data.styles || {})[r.style] ? { id: r.style, ...data.styles[r.style] } : null, // how it looks, for the view
        glass: !!r.glass,
        doors: [],
        players: (s.players || []).map(pt),
        robots: (s.robots || []).map(pt),
        giant: (s.giant || []).map(pt),
      };
    });
    for (const r of this.rooms)
      if (r.floor !== 0) console.warn(`room ${r.id}: floor heights other than 0 are not supported yet; drawn at 0`);
    this.byId = new Map(this.rooms.map(r => [r.id, r]));
    // a door is the gap between two rooms that face each other, as wide as given, as deep as the wall between them
    this.doors = data.doors.map(d => {
      const a = this.byId.get(d.rooms[0]),
        b = this.byId.get(d.rooms[1]),
        [x, z] = d.at,
        h = d.width / 2;
      if (!a || !b) throw new Error(`door ${d.id}: unknown room`);
      let rect, n; // n: the way from a into b
      if (a.z1 <= b.z0 || b.z1 <= a.z0) {
        const s = a.z1 <= b.z0 ? 1 : -1;
        rect = [x - h, s > 0 ? a.z1 : b.z1, x + h, s > 0 ? b.z0 : a.z0];
        n = new V3(0, 0, s);
        if (x - h < Math.max(a.x0, b.x0) || x + h > Math.min(a.x1, b.x1))
          throw new Error(`door ${d.id} runs past a wall`);
      } else if (a.x1 <= b.x0 || b.x1 <= a.x0) {
        const s = a.x1 <= b.x0 ? 1 : -1;
        rect = [s > 0 ? a.x1 : b.x1, z - h, s > 0 ? b.x0 : a.x0, z + h];
        n = new V3(s, 0, 0);
        if (z - h < Math.max(a.z0, b.z0) || z + h > Math.min(a.z1, b.z1))
          throw new Error(`door ${d.id} runs past a wall`);
      } else throw new Error(`door ${d.id}: its rooms overlap`);
      const door = {
        id: d.id,
        rooms: [a, b],
        at: new V3(x, 0, z),
        width: d.width,
        n,
        rect,
        lock: d.lock || null, // { kind: 'card', card } or { kind: 'power', node }: kept as data, opened by sim.unlock for now
        locked: !!d.lock,
        box: { x0: rect[0], z0: rect[1], x1: rect[2], z1: rect[3], y0: -0.5, y1: Math.max(a.height, b.height) },
      };
      a.doors.push(door);
      b.doors.push(door);
      return door;
    });
    // machines: a box on the floor, turned only in quarter turns. Props (crate stacks and the like) are the same, without an id.
    const boxed = m => {
      const [w, h, d] = m.size,
        yaw = (m.facing || 0) * DEG,
        side = Math.round(Math.abs(Math.sin(yaw))) === 1,
        hx = (side ? d : w) / 2,
        hz = (side ? w : d) / 2,
        [x, z] = m.at;
      return {
        id: m.id,
        kind: m.kind,
        room: m.room,
        p: new V3(x, 0, z),
        size: [w, h, d],
        yaw,
        box: { x0: x - hx, z0: z - hz, x1: x + hx, z1: z + hz, y0: 0, y1: h },
      };
    };
    this.machines = new Map(data.machines.map(m => [m.id, boxed(m)]));
    this.props = (data.props || []).map(boxed);
    for (const m of this.machines.values())
      if (!this.byId.has(m.room)) throw new Error(`machine ${m.id}: unknown room ${m.room}`);
    // guard posts: robots stationed in front of a protected machine's door
    this.guards = (data.guards || []).map(q => ({
      machine: q.machine,
      room: q.room,
      x: q.at[0],
      z: q.at[1],
      count: q.count || 1,
    }));
    // ---- the grid
    let x0 = 1e9,
      z0 = 1e9,
      x1 = -1e9,
      z1 = -1e9;
    for (const r of this.rooms) {
      x0 = Math.min(x0, r.x0);
      z0 = Math.min(z0, r.z0);
      x1 = Math.max(x1, r.x1);
      z1 = Math.max(z1, r.z1);
    }
    this.gx = x0 - T - g * 2;
    this.gz = z0 - T - g * 2;
    const nx = (this.nx = Math.ceil((x1 + T + g * 2 - this.gx) / g)),
      nz = (this.nz = Math.ceil((z1 + T + g * 2 - this.gz) / g)),
      kind = (this.kind = new Uint8Array(nx * nz)),
      doorOf = (this.doorOf = new Int8Array(nx * nz).fill(-1)),
      tall = new Float32Array(nx * nz),
      inRect = (cx, cz, [a, b, c, d]) => cx > a && cx < c && cz > b && cz < d;
    for (let j = 0; j < nz; j++)
      for (let i = 0; i < nx; i++) {
        const cx = this.gx + (i + 0.5) * g,
          cz = this.gz + (j + 0.5) * g;
        if (this.rooms.some(r => inRect(cx, cz, [r.x0, r.z0, r.x1, r.z1]))) kind[i + j * nx] = FLOOR;
        else {
          const d = this.doors.findIndex(d => inRect(cx, cz, d.rect));
          if (d >= 0) {
            kind[i + j * nx] = DOOR;
            doorOf[i + j * nx] = d;
          }
        }
      }
    const reach = Math.round(T / g);
    for (let j = 0; j < nz; j++)
      for (let i = 0; i < nx; i++) {
        if (kind[i + j * nx] !== OUT) continue;
        let near = false;
        for (let b = -reach; b <= reach && !near; b++)
          for (let a = -reach; a <= reach && !near; a++) {
            const k = this.at(i + a, j + b);
            if (k === FLOOR || k === DOOR) near = true;
          }
        if (near) kind[i + j * nx] = WALL;
      }
    // a wall is as tall as the tallest room it closes
    for (const r of this.rooms)
      for (let j = 0; j < nz; j++)
        for (let i = 0; i < nx; i++) {
          const cx = this.gx + (i + 0.5) * g,
            cz = this.gz + (j + 0.5) * g;
          if (kind[i + j * nx] === WALL && cx > r.x0 - T && cx < r.x1 + T && cz > r.z0 - T && cz < r.z1 + T)
            tall[i + j * nx] = Math.max(tall[i + j * nx], r.height);
        }
    for (const m of [...this.machines.values(), ...this.props]) {
      const b = m.box;
      for (let j = 0; j < nz; j++)
        for (let i = 0; i < nx; i++) {
          const cx0 = this.gx + i * g,
            cz0 = this.gz + j * g;
          if (cx0 < b.x1 && cx0 + g > b.x0 && cz0 < b.z1 && cz0 + g > b.z0 && kind[i + j * nx] === FLOOR)
            kind[i + j * nx] = MACHINE;
        }
    }
    // ---- walls as few boxes as possible (for the physics and for line tests), each row of cells merged, then rows stacked
    const used = new Uint8Array(nx * nz);
    this.walls = [];
    for (let j = 0; j < nz; j++)
      for (let i = 0; i < nx; i++) {
        const k = i + j * nx;
        if (kind[k] !== WALL || used[k]) continue;
        const h = tall[k],
          same = (a, b) => kind[a + b * nx] === WALL && !used[a + b * nx] && tall[a + b * nx] === h;
        let e = i;
        while (e + 1 < nx && same(e + 1, j)) e++;
        let f = j;
        for (;;) {
          if (f + 1 >= nz) break;
          let ok = true;
          for (let a = i; a <= e && ok; a++) ok = same(a, f + 1);
          if (!ok) break;
          f++;
        }
        for (let b = j; b <= f; b++) for (let a = i; a <= e; a++) used[a + b * nx] = 1;
        this.walls.push({
          x0: this.gx + i * g,
          z0: this.gz + j * g,
          x1: this.gx + (e + 1) * g,
          z1: this.gz + (f + 1) * g,
          y0: -0.5,
          y1: h,
        });
      }
    this.fixed = [...this.walls, ...[...this.machines.values(), ...this.props].map(m => m.box)];
    // ---- wall panels for drawing: no longer than about 2 m, each knowing which room it closes and on which side
    this.panels = [];
    for (const w of this.walls) {
      const along = w.x1 - w.x0 >= w.z1 - w.z0 ? 'x' : 'z',
        len = along === 'x' ? w.x1 - w.x0 : w.z1 - w.z0,
        n = Math.max(1, Math.round(len / 2));
      for (let s = 0; s < n; s++) {
        const p =
          along === 'x'
            ? { x0: w.x0 + (len * s) / n, x1: w.x0 + (len * (s + 1)) / n, z0: w.z0, z1: w.z1 }
            : { x0: w.x0, x1: w.x1, z0: w.z0 + (len * s) / n, z1: w.z0 + (len * (s + 1)) / n };
        p.h = w.y1;
        p.sides = [];
        const cx = (p.x0 + p.x1) / 2,
          cz = (p.z0 + p.z1) / 2;
        for (const r of this.rooms) {
          const dx = cx < r.x0 ? cx - r.x0 : cx > r.x1 ? cx - r.x1 : 0,
            dz = cz < r.z0 ? cz - r.z0 : cz > r.z1 ? cz - r.z1 : 0,
            d = Math.hypot(dx, dz);
          if (d > 0 && d < T + g) p.sides.push({ room: r, nx: dx / d, nz: dz / d });
        }
        this.panels.push(p);
      }
    }
    this.room = new Float32Array(nx * nz);
    this.shut();
  }

  // After a door opens or shuts: what is solid, and how far each cell is from anything solid (walls, machines, shut doors,
  // outside), for clear lines and for pushing things free.
  shut() {
    this.solids = [...this.fixed, ...this.doors.filter(d => d.locked).map(d => d.box)];
    const g = this.cell,
      nx = this.nx,
      nz = this.nz,
      R = Math.round(FAR / g),
      room = this.room;
    for (let j = 0; j < nz; j++)
      for (let i = 0; i < nx; i++) {
        room[i + j * nx] = 0;
        if (!this.open(i, j)) continue;
        let best = FAR * FAR;
        for (let b = -R; b <= R; b++)
          for (let a = -R; a <= R; a++) {
            if (this.open(i + a, j + b)) continue;
            const dd = (a * a + b * b) * g * g;
            if (dd < best) best = dd;
          }
        room[i + j * nx] = Math.max(0.01, Math.sqrt(best) - g / 2);
      }
  }
  setLocked(id, on) {
    const d = this.doors.find(d => d.id === id);
    if (!d || !d.lock || d.locked === !!on) return d || null;
    d.locked = !!on;
    this.shut();
    return d;
  }

  at(i, j) {
    return i < 0 || j < 0 || i >= this.nx || j >= this.nz ? OUT : this.kind[i + j * this.nx];
  }
  // can something stand in this cell: floor, or a doorway that is not shut
  open(i, j) {
    const q = this.at(i, j);
    return q === FLOOR || (q === DOOR && !this.doors[this.doorOf[i + j * this.nx]].locked);
  }
  cellOf(x, z) {
    return [Math.floor((x - this.gx) / this.cell), Math.floor((z - this.gz) / this.cell)];
  }
  // free room around a point: 0 inside anything solid, else the distance to the nearest solid (up to 4 m)
  roomAround(x, z) {
    const [i, j] = this.cellOf(x, z);
    return i < 0 || j < 0 || i >= this.nx || j >= this.nz ? 0 : this.room[i + j * this.nx];
  }
  // on floor or in a doorway, and not inside a wall or machine
  walkable(x, z) {
    return this.roomAround(x, z) > 0;
  }
  roomAt(x, z) {
    for (const r of this.rooms) if (x >= r.x0 && x <= r.x1 && z >= r.z0 && z <= r.z1) return r;
    return null;
  }
  doorAt(x, z) {
    for (const d of this.doors) {
      const [a, b, c, e] = d.rect;
      if (x >= a && x <= c && z >= b && z <= e) return d;
    }
    return null;
  }
  // the room a point belongs to for finding the way: the one it is in, or the nearest one (in a doorway)
  nearRoom(x, z) {
    const r = this.roomAt(x, z);
    if (r) return r;
    let best = null,
      bd = 1e9;
    for (const q of this.rooms) {
      const dx = Math.max(q.x0 - x, 0, x - q.x1),
        dz = Math.max(q.z0 - z, 0, z - q.z1),
        d = dx * dx + dz * dz;
      if (d < bd) {
        bd = d;
        best = q;
      }
    }
    return best;
  }

  // Can a body of radius r go straight from a to b? Near either end it only has to stay out of walls, so a body pressed
  // against a wall can still see the way out.
  clear(a, b, r = 0, keys = null) {
    const pass = keys ? this.doors.filter(d => d.locked && this.opens(d, keys)) : [],
      through = (x, z) =>
        pass.some(
          d => x > d.rect[0] - r - 0.3 && x < d.rect[2] + r + 0.3 && z > d.rect[1] - r - 0.3 && z < d.rect[3] + r + 0.3,
        ),
      dx = b.x - a.x,
      dz = b.z - a.z,
      L = Math.hypot(dx, dz),
      n = Math.max(1, Math.ceil(L / (this.cell * 0.5)));
    for (let s = 0; s <= n; s++) {
      const t = s / n,
        x = a.x + dx * t,
        z = a.z + dz * t,
        room = this.roomAround(x, z),
        end = Math.min(t, 1 - t) * L;
      if ((room <= 0 || (end > r && room < r)) && !through(x, z)) return false;
    }
    return true;
  }

  // The next point to walk toward on the way from `from` to `to`, for a body of radius r.
  // { p, direct: true } when the way is clear or both are in one room; otherwise the doors on the shortest way, taking the farthest
  // point on it that can be reached in a straight line. Doors narrower than the body (2r + 1 m) are not used. If only such a
  // door leads there, the body is sent to wait a little short of it: { stuck: true }.
  route(from, to, o = 0.4) {
    const r = typeof o === 'number' ? o : (o.r ?? 0.4),
      keys = (o && o.keys) || null;
    if (this.clear(from, to, r, keys)) return { p: to.clone().setY(0), direct: true };
    const a = this.nearRoom(from.x, from.z),
      b = this.nearRoom(to.x, to.z);
    if (a === b) return { p: to.clone().setY(0), direct: true }; // in one room nothing but a machine can be in the way
    let path = this.path(a, b, r, keys),
      stuck = false;
    if (!path) {
      path = this.path(a, b, 0, ['*']);
      if (!path) return { p: from.clone().setY(0), direct: false, stuck: true };
      const k = path.findIndex(s => !this.fits(s.door, r, keys));
      path = path.slice(0, k);
      stuck = true;
      const d = path.length ? path[path.length - 1] : null,
        last = d ? d.into : a;
      const w = this.path(last, b, 0, ['*'])[0];
      path = path.flatMap(s => [s.near, s.far]);
      path.push(w.near.clone().addScaledVector(w.side, -2.5));
    } else {
      path = path.flatMap(s => [s.near, s.far]);
      path.push(to.clone().setY(0));
    }
    for (let k = path.length - 1; k > 0; k--)
      if (this.clear(from, path[k], r, keys)) return { p: path[k], direct: false, stuck };
    return { p: path[0], direct: false, stuck };
  }
  // does a key open this door: its id, its card, its power node, or '*' (any)
  opens(d, keys) {
    return (
      !!keys && (keys.includes('*') || keys.includes(d.id) || keys.includes(d.lock.card) || keys.includes(d.lock.node))
    );
  }
  // can a body of radius r with these keys go through this door
  fits(d, r, keys) {
    return (r === 0 || d.width >= 2 * r + 1) && (!d.locked || this.opens(d, keys));
  }
  // The shortest way through the doors from room a to room b, for a body of radius r (0: any width) holding keys.
  // A list of { door, into, near, far, side }: near and far are points just before and just past the doorway.
  path(a, b, r, keys = null) {
    const ok = d => this.fits(d, r, keys),
      key = (d, room) => d.id + '>' + room.id,
      dist = new Map(),
      prev = new Map(),
      open = [];
    const step = (d, from) => {
      const into = d.rooms[0] === from ? d.rooms[1] : d.rooms[0],
        side = d.n.clone().multiplyScalar(d.rooms[0] === from ? 1 : -1),
        depth = d.n.x ? d.rect[2] - d.rect[0] : d.rect[3] - d.rect[1],
        off = depth / 2 + Math.max(1, r + 0.8);
      return {
        door: d,
        into,
        side,
        near: d.at.clone().addScaledVector(side, -off),
        far: d.at.clone().addScaledVector(side, off),
      };
    };
    for (const d of a.doors)
      if (ok(d)) {
        const s = step(d, a),
          k = key(d, s.into);
        dist.set(k, 0);
        prev.set(k, [null, s]);
        open.push([0, k, s]);
      }
    let end = null;
    while (open.length) {
      open.sort((x, y) => x[0] - y[0]);
      const [c, k, s] = open.shift();
      if (c > dist.get(k)) continue;
      if (s.into === b) {
        end = k;
        break;
      }
      for (const d of s.into.doors) {
        if (d === s.door || !ok(d)) continue;
        const t = step(d, s.into),
          nk = key(d, t.into),
          nc = c + s.far.distanceTo(t.near) + 2;
        if (nc < (dist.has(nk) ? dist.get(nk) : 1e9)) {
          dist.set(nk, nc);
          prev.set(nk, [k, t]);
          open.push([nc, nk, t]);
        }
      }
    }
    if (!end) return null;
    const out = [];
    for (let k = end; k; k = prev.get(k)[0]) out.unshift(prev.get(k)[1]);
    return out;
  }

  // The first wall or machine along a line from `from` (a unit direction, up to len metres). The floor is not included.
  ray(from, dir, len) {
    let best = null;
    for (const b of this.solids) {
      let t0 = 0,
        t1 = best ? best.t : len,
        axis = -1,
        sign = 0;
      const o = [from.x, from.y, from.z],
        d = [dir.x, dir.y, dir.z],
        lo = [b.x0, b.y0, b.z0],
        hi = [b.x1, b.y1, b.z1];
      if (o[0] > lo[0] && o[0] < hi[0] && o[1] > lo[1] && o[1] < hi[1] && o[2] > lo[2] && o[2] < hi[2]) continue;
      for (let k = 0; k < 3 && t0 <= t1; k++) {
        if (Math.abs(d[k]) < 1e-9) {
          if (o[k] < lo[k] || o[k] > hi[k]) t1 = -1;
          continue;
        }
        let u = (lo[k] - o[k]) / d[k],
          w = (hi[k] - o[k]) / d[k],
          s = -1;
        if (u > w) {
          [u, w] = [w, u];
          s = 1;
        }
        if (u > t0) {
          t0 = u;
          axis = k;
          sign = s;
        }
        t1 = Math.min(t1, w);
      }
      if (t0 <= t1 && axis >= 0) {
        const n = new V3();
        n.setComponent(axis, sign);
        best = { t: t0, p: from.clone().addScaledVector(dir, t0), n, box: b };
      }
    }
    return best;
  }

  // Moves p (in place) to the nearest spot with at least r of room, if it is not in one already. Returns p.
  free(p, r = 0.3) {
    if (this.roomAround(p.x, p.z) >= r) return p;
    const [i, j] = this.cellOf(p.x, p.z),
      g = this.cell;
    let best = null,
      bd = 1e9;
    for (let b = -12; b <= 12; b++)
      for (let a = -12; a <= 12; a++) {
        const q = this.at(i + a, j + b);
        if (!this.open(i + a, j + b) || this.room[i + a + (j + b) * this.nx] < r) continue;
        const d = a * a + b * b;
        if (d < bd) {
          bd = d;
          best = [i + a, j + b];
        }
      }
    if (best) {
      p.x = this.gx + (best[0] + 0.5) * g;
      p.z = this.gz + (best[1] + 0.5) * g;
    }
    return p;
  }
}

// A fresh map for one game (each game shuts and opens its own doors), or null for the arena.
export function mapNamed(name) {
  return MAPS[name] ? new ShipMap(MAPS[name], name) : null;
}
