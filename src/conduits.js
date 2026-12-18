// The ship's conduits: every link of the systems graph as a real thing in the rooms, laid once per map from plain data.
// Power and the gravity control line are cables in trays, coolant runs in pipes, scrap on a conveyor belt. They run along the
// foot of the walls, dive into covered floor channels to cross open floor and doorways, pass through a wall where there is no
// door (the reactor core's glass), and end at a port on each machine. Everything stays below the cutaway's wall stub, so a
// sunk wall never leaves a conduit hanging, and nothing stands where anyone walks: the floor channels are flush.
// Shield links and the lines that hold doors shut have no body (a field, a signal): they get a path for the overlay only.
// Pure data, no drawing and no randomness: the view (src/conduitview.js) and the overlay (src/overlay.js) both draw from it,
// so the overlay lights up the very pipe the rooms show.
//   conduitsFor(map, links)  the laid conduits for a map and the systems' links (sys.links()), cached per map and link set:
//     { list, byKey, runs }
//     list[i]: one conduit per link: { id, key, link (index into links, null for a door hold), from, to, flow, carrier,
//       top, pts, segs }. pts: its middle line, from -> to, as {x, y, z}. top: from the middle line to its top (metres).
//       segs: its straight pieces { id, conduit, i, a, b, kind, room, len }; kind 'port' (into a machine), 'wall' (along a
//       wall), 'floor' (in a floor channel), 'door' (a channel through a doorway), 'through' (inside a wall), 'riser' (up or
//       down). room: the room id the piece is in (a door's id for 'door'). A later step can give each seg health and a body.
//     byKey: key -> conduit. key is `${index}:${from}>${to}` for a link, `hold:${door}` for a lock's hold on its door.
//     runs: what is built, merged: straight pieces of one carrier shared by the same conduits (a tray carries several
//       cables): { carrier, axis 'x' | 'z' | 'y', a, b, mount, n, off, members, room }. mount: 'wall' | 'floor' | 'door' |
//       'through' | 'port' | 'riser'. n: for 'wall', the way from the wall into the room. face: for 'port', the point on the machine. off: sideways shift when two
//       carriers share a cell. members: conduit ids, in order. room: the map's room index (-1: none).
// Hints, if a route needs one: data/rooms.json may hold "conduits": { "hints": { "<from>><to>": { "via": [[x, z], ...] } } }.
import { MAPS } from './map.js';

const OUT = 0,
  DOOR = 2,
  WALL = 3,
  MACHINE = 4;

// what carries each flow; flows not listed have no body
export const CARRIERS = { power: 'tray', gravity: 'tray', coolant: 'pipe', matter: 'belt' };
// where a carrier's middle line runs, by where it is: on a wall, in a floor channel or doorway, inside a wall, at a port
export const HEIGHT = {
  pipe: { wall: 0.3, floor: 0, door: 0, through: 0.3, port: 0.3 },
  tray: { wall: 0.15, floor: 0, door: 0, through: 0.15, port: 0.15 },
  belt: { wall: 0, floor: 0, door: 0, through: 0, port: 0 },
  none: { wall: 0, floor: 0, door: 0, through: 0, port: 0 },
};
export const TOP = { pipe: 0.13, tray: 0.08, belt: 0.03, none: 0 }; // middle line to top
const WALL_GAP = { pipe: 0.17, tray: 0.2 }; // on a wall: from the wall's face to the middle line (a cell's middle is 0.25)
const LANE = 0.3; // sideways spacing when two carriers share a cell

const r3 = v => Math.round(v * 1000) / 1000,
  clamp = (v, a, b) => Math.max(a, Math.min(b, v));

const cache = new Map();
export function conduitsFor(map, links) {
  const list = links.map((l, i) => ({ key: `${i}:${l.from}>${l.to}`, link: i, from: l.from, to: l.to, flow: l.flow }));
  for (const d of map.doors)
    if (d.lock && d.lock.node)
      list.push({ key: `hold:${d.id}`, link: null, from: d.lock.node, to: d.id, flow: 'hold' });
  const tag = map.name + '|' + list.map(l => l.key + l.flow).join(',');
  if (!cache.has(tag)) cache.set(tag, layConduits(map, list, ((MAPS[map.name] || {}).conduits || {}).hints || {}));
  return cache.get(tag);
}

// ================================================================ laying them
export function layConduits(map, links, hints = {}) {
  const { nx, nz, gx, gz, cell: g, kind, doorOf } = map,
    N = nx * nz,
    block = new Uint8Array(N),
    wd = new Uint8Array(N).fill(255), // cells to the nearest wall
    occ = { pipe: new Uint8Array(N), tray: new Uint8Array(N), belt: new Uint8Array(N), none: new Uint8Array(N) },
    queue = [];
  for (let k = 0; k < N; k++) {
    block[k] = kind[k] === OUT || kind[k] === MACHINE ? 1 : 0;
    if (kind[k] === WALL || kind[k] === OUT) {
      wd[k] = 0;
      queue.push(k);
    }
  }
  const DX = [1, -1, 0, 0],
    DZ = [0, 0, 1, -1],
    BACK = [1, 0, 3, 2];
  for (let q = 0; q < queue.length; q++) {
    const k = queue[q],
      i = k % nx,
      j = (k / nx) | 0;
    for (let d = 0; d < 4; d++) {
      const u = i + DX[d],
        w = j + DZ[d];
      if (u < 0 || w < 0 || u >= nx || w >= nz) continue;
      const n = u + w * nx;
      if (wd[n] > wd[k] + 1) {
        wd[n] = wd[k] + 1;
        queue.push(n);
      }
    }
  }
  const centre = k => ({ x: gx + ((k % nx) + 0.5) * g, z: gz + (((k / nx) | 0) + 0.5) * g }),
    cellAt = (x, z) => clamp(Math.floor((x - gx) / g), 0, nx - 1) + clamp(Math.floor((z - gz) / g), 0, nz - 1) * nx,
    solid = k => kind[k] === WALL || kind[k] === OUT,
    // a door's cells are crossed straight, along the way through the door, never along the threshold
    doorAxis = k => (kind[k] === DOOR ? (Math.abs(map.doors[doorOf[k]].n.x) > 0.5 ? 0 : 1) : -1),
    // free cells right beside a box (not at its corners), within reach of it
    beside = b => {
      const out = [];
      for (let k = 0; k < N; k++) {
        if (block[k] || kind[k] === WALL) continue;
        const c = centre(k),
          inX = c.x > b.x0 && c.x < b.x1,
          inZ = c.z > b.z0 && c.z < b.z1,
          dx = Math.max(b.x0 - c.x, c.x - b.x1),
          dz = Math.max(b.z0 - c.z, c.z - b.z1);
        if ((inX && dz > 0 && dz < 0.8) || (inZ && dx > 0 && dx < 0.8)) out.push(k);
      }
      return out;
    },
    HUG = [0, 0.4, 0, 0.3, 1.1]; // a bodiless line: a little off the wall, as the overlay always drew it

  // The cheapest way between two sets of cells. A body runs best right against a wall, less well in a floor channel;
  // cables seek each other's trays, pipes and belts keep their own lane, different carriers keep apart.
  const search = (starts, goal, target, carrier) => {
    const S = N * 5,
      cost = new Float64Array(S).fill(Infinity),
      prev = new Int32Array(S).fill(-1),
      heap = [],
      body = carrier !== 'none',
      h = k => {
        const c = centre(k),
          b = target;
        return (
          0.35 * Math.max(0, (Math.max(0, b.x0 - c.x, c.x - b.x1) + Math.max(0, b.z0 - c.z, c.z - b.z1)) / g - 1.6)
        );
      },
      push = (f, s) => {
        heap.push([f, s]);
        let i = heap.length - 1;
        while (i > 0) {
          const p = (i - 1) >> 1;
          if (heap[p][0] < heap[i][0] || (heap[p][0] === heap[i][0] && heap[p][1] <= heap[i][1])) break;
          [heap[p], heap[i]] = [heap[i], heap[p]];
          i = p;
        }
      },
      less = (a, b) => heap[a][0] < heap[b][0] || (heap[a][0] === heap[b][0] && heap[a][1] < heap[b][1]),
      pop = () => {
        const top = heap[0],
          last = heap.pop();
        if (heap.length) {
          heap[0] = last;
          let i = 0;
          for (;;) {
            const l = i * 2 + 1,
              r = l + 1;
            let m = i;
            if (l < heap.length && less(l, m)) m = l;
            if (r < heap.length && less(r, m)) m = r;
            if (m === i) break;
            [heap[m], heap[i]] = [heap[i], heap[m]];
            i = m;
          }
        }
        return top;
      };
    for (const k of starts) {
      cost[k * 5 + 4] = 0;
      push(h(k), k * 5 + 4);
    }
    let end = -1;
    while (heap.length) {
      const [f, s] = pop(),
        k = (s / 5) | 0,
        dir = s % 5,
        c = cost[s];
      if (f - h(k) > c + 1e-9) continue;
      if (goal.has(k)) {
        end = s;
        break;
      }
      const i = k % nx,
        j = (k / nx) | 0;
      for (let d = 0; d < 4; d++) {
        if (dir < 4 && d === BACK[dir]) continue;
        if (dir < 4 && d !== dir && kind[k] === WALL) continue; // straight through a wall, never along inside it
        const u = i + DX[d],
          w = j + DZ[d];
        if (u < 0 || w < 0 || u >= nx || w >= nz) continue;
        const n = u + w * nx;
        if (block[n]) continue;
        const ax = d < 2 ? 0 : 1;
        if ((doorAxis(n) >= 0 && doorAxis(n) !== ax) || (doorAxis(k) >= 0 && doorAxis(k) !== ax)) continue;
        let step = 1 + (kind[n] === WALL ? 40 : 0) + (dir < 4 && d !== dir ? 3 : 0);
        if (!body) step += HUG[Math.min(4, wd[n])] + occ.none[n] * 3;
        else {
          step += wd[n] === 1 ? 0 : wd[n] === 2 ? 1.2 : 2.5;
          const mine = occ[carrier][n],
            other = ['pipe', 'tray', 'belt'].some(c => c !== carrier && occ[c][n]);
          if (other) step += 6;
          if (mine) step += carrier === 'tray' ? -0.6 : 4;
        }
        const t = n * 5 + d;
        if (c + step < cost[t] - 1e-9) {
          cost[t] = c + step;
          prev[t] = s;
          push(c + step + h(n), t);
        }
      }
    }
    if (end < 0) return null;
    const cells = [];
    for (let s = end; s >= 0; s = prev[s]) cells.unshift((s / 5) | 0);
    return cells;
  };

  const spot = id => {
    const m = map.machines.get(id);
    if (m) return { id, box: m.box };
    const d = map.doors.find(d => d.id === id);
    if (d) {
      const [x0, z0, x1, z1] = d.rect;
      return { id, box: { x0, z0, x1, z1 } };
    }
    return null;
  };
  const route = (A, B, carrier, via) => {
    let starts = beside(A.box),
      cells = [];
    if (!starts.length) return null;
    const stops = [
      ...via.map(([x, z]) => {
        const k = cellAt(x, z);
        return { goal: new Set([k]), box: { x0: x, x1: x, z0: z, z1: z } };
      }),
      { goal: new Set(beside(B.box)), box: B.box },
    ];
    for (const s of stops) {
      if (!s.goal.size) return null;
      const part = search(starts, s.goal, s.box, carrier);
      if (!part) return null;
      cells = cells.length ? cells.concat(part.slice(1)) : part;
      starts = [part[part.length - 1]];
    }
    return cells;
  };

  // cables first, so the breaker's trays are laid and the rest keeps clear of them; bodiless lines last
  const rank = l => ({ tray: 0, pipe: 1, belt: 2 })[CARRIERS[l.flow]] ?? 3,
    order = links.map((l, i) => i).sort((a, b) => rank(links[a]) - rank(links[b]) || a - b),
    out = new Array(links.length).fill(null);
  for (const i of order) {
    const l = links[i],
      carrier = CARRIERS[l.flow] || 'none',
      A = spot(l.from),
      B = spot(l.to);
    if (!A || !B) continue;
    const hint = hints[`${l.from}>${l.to}`],
      cells = route(A, B, carrier, (hint && hint.via) || []);
    if (!cells) continue;
    for (const k of cells) occ[carrier][k] = Math.min(250, occ[carrier][k] + 1);
    out[i] = { l, carrier, cells, A, B };
  }

  // ---- each conduit's shape: unit steps between cell centres, with a mount and a height each
  const list = [],
    pieces = []; // { carrier, place, conduit, axis, a, b, mount, n, room }
  const roomOf = (x, z) => {
      const r = map.nearRoom(x, z);
      return r ? r : null;
    },
    mountOf = (k, n, ax) => {
      if (kind[k] === WALL || kind[n] === WALL) return { mount: 'through' };
      if (kind[k] === DOOR || kind[n] === DOOR)
        return { mount: 'door', door: map.doors[doorOf[kind[k] === DOOR ? k : n]] };
      // the same wall on one side of both cells: run along it
      for (const s of [1, -1]) {
        const side = c => (ax === 0 ? c + s * nx : c + s);
        if (solid(side(k)) && solid(side(n))) return { mount: 'wall', n: ax === 0 ? { x: 0, z: -s } : { x: -s, z: 0 } };
      }
      return { mount: 'floor' };
    };
  out.forEach((o, li) => {
    if (!o) return;
    const { l, carrier, cells, A, B } = o,
      id = 'c' + li,
      H = HEIGHT[carrier];
    let segs = [];
    const P = (x, y, z) => ({ x: r3(x), y: r3(y), z: r3(z) }),
      add = (a, b, kind, extra) => {
        if (Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + Math.abs(a.z - b.z) < 1e-6) return;
        segs.push({ a, b, kind, ...extra });
      },
      near = (box, p) => ({ x: clamp(p.x, box.x0, box.x1), z: clamp(p.z, box.z0, box.z1) });
    // the port on the first machine, the stub to the first cell
    const c0 = centre(cells[0]),
      s0 = near(A.box, c0);
    let y = H.port;
    add(P(s0.x, y, s0.z), P(c0.x, y, c0.z), 'port', { room: roomOf(c0.x, c0.z), face: P(s0.x, y, s0.z) });
    for (let q = 0; q + 1 < cells.length; q++) {
      const k = cells[q],
        n = cells[q + 1],
        ax = Math.abs(n - k) === 1 ? 0 : 1,
        m = mountOf(k, n, ax),
        a = centre(k),
        b = centre(n),
        h = carrier === 'none' ? 0 : H[m.mount],
        mid = { x: (a.x + b.x) / 2, z: (a.z + b.z) / 2 },
        room = m.door ? null : roomOf(mid.x, mid.z);
      if (h !== y) add(P(a.x, y, a.z), P(a.x, h, a.z), 'riser', { room: roomOf(a.x, a.z) });
      y = h;
      add(P(a.x, y, a.z), P(b.x, y, b.z), m.mount, { n: m.n || null, room, door: m.door ? m.door.id : null });
    }
    const cl = centre(cells[cells.length - 1]),
      e = near(B.box, cl);
    if (H.port !== y) add(P(cl.x, y, cl.z), P(cl.x, H.port, cl.z), 'riser', { room: roomOf(cl.x, cl.z) });
    add(P(cl.x, H.port, cl.z), P(e.x, H.port, e.z), 'port', { room: roomOf(cl.x, cl.z), face: P(e.x, H.port, e.z) });
    // hug the wall: a piece on a wall sits nearer to it than the cell's middle, and the joints follow
    const gap = WALL_GAP[carrier];
    if (gap !== undefined) {
      const half = g / 2,
        sh = segs.map(s => (s.kind === 'wall' && s.n ? { x: -s.n.x * (half - gap), z: -s.n.z * (half - gap) } : null));
      // a riser takes the shift of the wall piece it leaves or meets
      segs.forEach((s, i) => {
        if (s.kind !== 'riser') return;
        const w = [i - 1, i + 1].find(j => segs[j] && segs[j].kind === 'wall');
        if (w !== undefined) sh[i] = sh[w];
      });
      const moved = segs.map((s, i) => {
          const d = sh[i] || { x: 0, z: 0 };
          return { ...s, a: P(s.a.x + d.x, s.a.y, s.a.z + d.z), b: P(s.b.x + d.x, s.b.y, s.b.z + d.z) };
        }),
        flat = s => Math.abs(s.a.y - s.b.y) < 1e-6,
        axisOf = s => (Math.abs(s.b.x - s.a.x) > 1e-6 ? 'x' : 'z'),
        same = (p, q) => Math.abs(p.x - q.x) + Math.abs(p.y - q.y) + Math.abs(p.z - q.z) < 1e-6,
        joined = [];
      for (let i = 0; i < moved.length; i++) {
        const s = moved[i],
          t = moved[i + 1];
        joined.push(s);
        if (!t || same(s.b, t.a)) continue;
        if (flat(s) && flat(t) && axisOf(s) !== axisOf(t)) {
          // a corner: the two lines meet where they cross
          const J = axisOf(s) === 'x' ? P(t.a.x, s.b.y, s.b.z) : P(s.b.x, s.b.y, t.a.z);
          s.b = J;
          t.a = J;
          continue;
        }
        // else a short jog between them, one way at a time
        let p = s.b;
        for (const ax of ['x', 'z'])
          if (Math.abs(t.a[ax] - p[ax]) > 1e-6) {
            const q = P(ax === 'x' ? t.a.x : p.x, p.y, ax === 'z' ? t.a.z : p.z);
            joined.push({
              ...t,
              kind: t.kind === 'riser' || t.kind === 'port' ? s.kind : t.kind,
              a: p,
              b: q,
              face: null,
            });
            p = q;
          }
      }
      segs = joined;
    }
    // the unit pieces, for building; then the conduit's own straight pieces, merged
    for (const s of segs) pieces.push({ carrier, conduit: id, ...s });
    const merged = [];
    for (const s of segs) {
      const t = merged[merged.length - 1],
        dir = v => [Math.sign(r3(v.b.x - v.a.x)), Math.sign(r3(v.b.y - v.a.y)), Math.sign(r3(v.b.z - v.a.z))].join();
      if (
        t &&
        t.kind === s.kind &&
        dir(t) === dir(s) &&
        (t.room && t.room.id) === (s.room && s.room.id) &&
        t.door === s.door
      )
        t.b = s.b;
      else merged.push({ ...s });
    }
    const conduit = {
      id,
      key: l.key,
      link: l.link,
      from: l.from,
      to: l.to,
      flow: l.flow,
      carrier: carrier === 'none' ? null : carrier,
      top: TOP[carrier],
      pts: [merged[0].a, ...merged.map(s => s.b)],
      segs: merged.map((s, i) => ({
        id: `${id}.${i}`,
        conduit: id,
        i,
        a: s.a,
        b: s.b,
        kind: s.kind,
        room: s.door || (s.room ? s.room.id : null),
        len: r3(Math.hypot(s.b.x - s.a.x, s.b.y - s.a.y, s.b.z - s.a.z)),
      })),
    };
    list.push(conduit);
  });

  // ---- runs: the unit pieces of bodies, bundled (one tray for many cables) and merged into straight runs
  const bodies = pieces.filter(p => p.carrier !== 'none'),
    placeKey = p => {
      const lo = p.a.x + p.a.y + p.a.z <= p.b.x + p.b.y + p.b.z ? [p.a, p.b] : [p.b, p.a];
      return `${lo[0].x},${lo[0].y},${lo[0].z}|${lo[1].x},${lo[1].y},${lo[1].z}`;
    },
    places = new Map();
  for (const p of bodies) {
    const k = placeKey(p);
    if (!places.has(k)) places.set(k, []);
    places.get(k).push(p);
  }
  const units = [];
  for (const [, ps] of places) {
    // lanes in this place: one tray holds every cable; each pipe and belt is its own
    const lanes = [];
    for (const p of ps) {
      const lane = p.carrier === 'tray' ? lanes.find(q => q.carrier === 'tray') : null;
      if (lane) {
        if (!lane.members.includes(p.conduit)) lane.members.push(p.conduit);
      } else lanes.push({ carrier: p.carrier, members: [p.conduit], p });
    }
    lanes.sort((a, b) => a.carrier.localeCompare(b.carrier) || a.members[0].localeCompare(b.members[0]));
    lanes.forEach((q, i) => {
      const p = q.p,
        lo = placeKey(p).split('|')[0].split(',').map(Number),
        a = { x: lo[0], y: lo[1], z: lo[2] },
        b = r3(a.x) === r3(p.a.x) && r3(a.y) === r3(p.a.y) && r3(a.z) === r3(p.a.z) ? p.b : p.a,
        axis = Math.abs(b.y - a.y) > 1e-6 ? 'y' : Math.abs(b.x - a.x) > 1e-6 ? 'x' : 'z',
        mount = p.kind === 'riser' ? 'riser' : p.kind;
      q.members.sort((u, v) => +u.slice(1) - +v.slice(1));
      units.push({
        carrier: q.carrier,
        axis,
        a,
        b,
        mount,
        n: p.n || null,
        face: p.face || null,
        off: lanes.length > 1 ? r3((i - (lanes.length - 1) / 2) * LANE) : 0,
        members: q.members,
        room: p.room ? p.room.i : p.door ? map.doors.find(d => d.id === p.door).rooms[0].i : -1,
      });
    });
  }
  // merge units that continue each other: same carrier, line, mount, shift and members
  const line = u =>
      [
        u.carrier,
        u.axis,
        u.mount,
        u.off,
        u.n ? `${u.n.x},${u.n.z}` : '-',
        u.members.join('+'),
        u.axis === 'x' ? `${u.a.y},${u.a.z}` : u.axis === 'z' ? `${u.a.x},${u.a.y}` : `${u.a.x},${u.a.z}`,
      ].join('|'),
    along = (u, p) => p[u.axis],
    groups = new Map();
  for (const u of units) {
    const k = line(u);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(u);
  }
  const runs = [];
  for (const k of [...groups.keys()].sort()) {
    const us = groups.get(k).sort((u, v) => along(u, u.a) - along(v, v.a));
    let cur = null;
    for (const u of us) {
      if (cur && Math.abs(along(cur, cur.b) - along(u, u.a)) < 1e-6 && u.mount !== 'port') cur.b = u.b;
      else {
        cur = { ...u, a: { ...u.a }, b: { ...u.b } };
        runs.push(cur);
      }
    }
  }
  return { list, byKey: new Map(list.map(c => [c.key, c])), runs };
}
