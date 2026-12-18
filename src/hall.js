// The great hall: a look test, not a level. A vast round hall after reference #49 (a giant, airy machine space with
// detail at every distance), at the size of a whole faction's area: a dark tower on a stepped district in the middle,
// structures growing out of the outer wall with thin bridges to the tower, giant rings on spokes, drones, light falling
// through an opening in the roof, all fading into haze. The fighter walks a pier out of the wall, a terrace at its end,
// a bridge and a ring round the tower; everything else is scenery (drawn, never collided).
// Pure data, seeded, so the page draws the same hall every time and another engine could read it.
import { turn } from './deep.js';

export const HALL = {
  R: 240, // the hall's radius, to the inside of its wall
  floor: -170, // where a fall ends, deep in the haze
  roof: 150,
  tower: 16, // the central tower's radius
  ring: [20, 27], // the walkway round the tower, inner and outer radius
  view: 0.62, // the game camera's turn (src/view.js): the terrace sits on that side, so the camera looks across the hall
  terrace: 150, // the terrace's distance from the middle
};

const DIR = [Math.sin(HALL.view), Math.cos(HALL.view)], // from the middle towards the terrace and the camera
  AT = Math.atan2(DIR[1], DIR[0]); // that direction as an angle

// Every walkable solid: { c, h, q, kind }, as src/deep.js gives them.
export function hallSolids(H = HALL) {
  const out = [],
    add = (c, h, kind, yaw = 0, tilt = 0) => out.push({ c, h, kind, q: turn(yaw, tilt) }),
    [dx, dz] = DIR,
    T = H.terrace;
  add([dx * T, -0.5, dz * T], [9, 0.5, 9], 'terrace', -AT);
  // the pier the terrace stands at the end of, out to the hall's wall behind it
  const pm = (T + 9 + H.R - 4) / 2;
  add([dx * pm, -0.5, dz * pm], [(H.R - 4 - T - 9) / 2, 0.5, 7], 'pier', -AT);
  // the bridge from the terrace to the ring round the tower
  const r0 = H.ring[1] - 1,
    r1 = T - 8,
    mid = (r0 + r1) / 2;
  add([dx * mid, -0.4, dz * mid], [(r1 - r0) / 2, 0.4, 1.8], 'bridge', -AT);
  // a balcony beside the bridge, a drop below it, with two steps back up
  const B = T - 26,
    bx = dx * B + -dz * 7.5,
    bz = dz * B + dx * 7.5;
  add([bx, -2.9, bz], [4, 0.4, 4], 'balcony', -AT);
  add([dx * (B - 3) + -dz * 3.4, -1.95, dz * (B - 3) + dx * 3.4], [0.9, 0.35, 0.9], 'step', -AT);
  add([dx * (B - 3) + -dz * 2.1, -0.95, dz * (B - 3) + dx * 2.1], [0.9, 0.35, 0.9], 'step', -AT);
  // the ring walkway
  const n = 48,
    rm = (H.ring[0] + H.ring[1]) / 2,
    w = H.ring[1] - H.ring[0];
  for (let k = 0; k < n; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / n,
      len = ((2 * Math.PI) / n) * H.ring[1] + 0.1;
    add([Math.cos(a) * rm, -0.4, Math.sin(a) * rm], [len / 2, 0.4, w / 2], 'walk', -a - Math.PI / 2);
  }
  // the tower itself stops you walking into it; the floor far below catches a fall
  for (let k = 0; k < 24; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / 24;
    add(
      [Math.cos(a) * H.tower, 0, Math.sin(a) * H.tower],
      [(Math.PI * H.tower) / 24 + 0.1, 40, 0.8],
      'towerwall',
      -a - Math.PI / 2,
    );
  }
  add([0, H.floor - 1, 0], [H.R, 1, H.R], 'bottom');
  return out;
}

export function hallStart(H = HALL) {
  return { x: DIR[0] * (H.terrace - 3), z: DIR[1] * (H.terrace - 3), yaw: 0 };
}

// Where the game camera sits when the fighter stands at (x, z): scenery stays out of its line of sight.
const camAt = (x, z) => [x + DIR[0] * 20, 18, z + DIR[1] * 20];

function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// The scenery: smooth, sweeping forms with sharp points, as in #49, and all of it holding together: structures grow
// out of the outer wall on braces, thin bridges run from them to the tower, the tower stands on a stepped district,
// rings hang on spokes. Nothing floats but the drones. Two kinds of piece:
//  - boxes: one shape stretched and turned, drawn many at a time: { c, h, q, kind, tone, shape }. Shapes, each one
//    unit across: box; cyl (a round column, its axis up); cone (a round point, up); lens (a hull seen from above, two
//    curves meeting in a point at each end of local x, flat top and bottom); drop (a hull with one point, at +x, and a
//    round stern); keel (a lens that narrows downwards); prow (a block narrowing to an edge at +x).
//  - lathes: a cross-section turned round an upright axis, for everything round: the wall and roof, the tower, rings,
//    rails. { pts: [[radius, height]...], kind, c, q, s, arc: [start, length] or null }. Angles in arc as three.js
//    takes them (lathe angle = PI/2 - the polar angle used here).
// Kinds: struct (pale structure), shade (its darker parts), dark (near-black masses), hull (their lighter decks), deck
// (platform tops, khaki), walk (walkways), blade (polished metal), glass, glow (lights), green (AHIMSA's side lights).
// { boxes, lathes, shafts, drones, eye }
export function hallScene(seed = 49, H = HALL) {
  const r = rng(seed),
    R = (a, b) => a + (b - a) * r(),
    boxes = [],
    lathes = [],
    put = (shape, c, h, kind, yaw = 0, tilt = 0, tone = 1) =>
      boxes.push({ c, h, q: turn(yaw, tilt), kind, tone, shape }),
    polar = (rad, a, y) => [Math.cos(a) * rad, y, Math.sin(a) * rad],
    // a thin round rod from one point to another
    rod = (p0, p1, rad, kind, tone = 1) => {
      const d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
        len = Math.hypot(...d),
        [x, y, z] = d.map(v => v / len),
        q = [z, 0, -x, 1 + y],
        n = Math.hypot(...q);
      boxes.push({
        c: p0.map((v, i) => v + d[i] / 2),
        h: [rad, len / 2, rad],
        q: n < 1e-6 ? [1, 0, 0, 0] : q.map(v => v / n),
        kind,
        tone,
        shape: 'cyl',
      });
    },
    // a fine line inlaid in a floor, from one point to another at the height of the first
    hair = (p0, p1, w, kind, tone = 1) => {
      const dx = p1[0] - p0[0],
        dz = p1[2] - p0[2];
      put(
        'box',
        [(p0[0] + p1[0]) / 2, p0[1] + 0.006, (p0[2] + p1[2]) / 2],
        [Math.hypot(dx, dz) / 2, 0.006, w / 2],
        kind,
        Math.atan2(-dz, dx),
        0,
        tone,
      );
    },
    lathe = (pts, kind, o = {}) =>
      lathes.push({ pts, kind, c: o.c || [0, 0, 0], q: o.q || [0, 0, 0, 1], s: o.s || [1, 1, 1], arc: o.arc || null }),
    // the lathe arc covering polar angles a - w/2 to a + w/2
    arc = (a, w) => [Math.PI / 2 - a - w / 2, w],
    // a closed cross-section: a rectangle whose corners are slightly bevelled, so its edges catch the light while its
    // faces stay flat
    rect = (r0, r1, y0, y1, c = 0.1) => {
      const P = [
          [r0, y0],
          [r1, y0],
          [r1, y1],
          [r0, y1],
        ],
        out = [];
      c = Math.min(c, (r1 - r0) / 5, (y1 - y0) / 5);
      for (let i = 0; i < 4; i++) {
        const p = P[i],
          a = P[(i + 3) % 4],
          b = P[(i + 1) % 4],
          ln = Math.hypot(p[0] - a[0], p[1] - a[1]),
          lo = Math.hypot(b[0] - p[0], b[1] - p[1]),
          di = [(p[0] - a[0]) / ln, (p[1] - a[1]) / ln],
          dout = [(b[0] - p[0]) / lo, (b[1] - p[1]) / lo];
        for (const k of [-2, -1]) out.push([p[0] + di[0] * k * c, p[1] + di[1] * k * c]);
        for (const k of [1, 2]) out.push([p[0] + dout[0] * k * c, p[1] + dout[1] * k * c]);
      }
      out.push(out[0]);
      return out;
    },
    // a thin ring inlaid in a floor at height y
    inlay = (rad, w, y, kind, c = [0, 0, 0]) =>
      lathe(rect(rad - w / 2, rad + w / 2, y, y + 0.012, 0.002), kind, { c: [c[0], 0, c[2]] }),
    // points along a quadratic curve
    curve = (p0, k, p1, n = 12) => {
      const out = [];
      for (let i = 0; i <= n; i++) {
        const t = i / n,
          u = 1 - t;
        out.push([u * u * p0[0] + 2 * u * t * k[0] + t * t * p1[0], u * u * p0[1] + 2 * u * t * k[1] + t * t * p1[1]]);
      }
      return out;
    },
    // a profile moved by d towards the inside of the hall (towards the axis on the wall, downwards under the roof)
    inset = (pts, d) =>
      pts.map((p, i) => {
        const a = pts[Math.max(0, i - 1)],
          b = pts[Math.min(pts.length - 1, i + 1)],
          tr = b[0] - a[0],
          ty = b[1] - a[1],
          l = Math.hypot(tr, ty) || 1;
        return [p[0] - (ty / l) * d, p[1] + (tr / l) * d];
      }),
    near = (a, b) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));

  // the hall's wall and roof: one smooth sweep, curving in at the foot into the haze, rising straight, then curving
  // over into the roof up to the opening above the tower
  const open = 60,
    wall = [
      ...curve([H.R - 70, H.floor - 10], [H.R, H.floor - 10], [H.R, H.floor + 70], 16),
      ...curve([H.R, 90], [H.R, H.roof + 14], [H.R - 80, H.roof + 14], 18),
      [open + 4, H.roof + 14],
      [open, H.roof + 10],
    ];
  lathe(wall, 'struct');
  // great ribs following the sweep, round beams up the wall and across the roof, each with a thin polished line
  // beside it; ledges round the wall, each with a line of light under it and short slots of light above it
  const rib = inset(wall, 2.4),
    line = inset(wall, 4.2);
  for (let k = 0; k < 28; k++) {
    const a = (k * 2 * Math.PI) / 28;
    for (let i = 4; i < rib.length - 3; i++) {
      rod(polar(rib[i][0], a, rib[i][1]), polar(rib[i + 1][0], a, rib[i + 1][1]), 1.1, 'dark', R(0.9, 1.1));
      rod(polar(line[i][0], a, line[i][1]), polar(line[i + 1][0], a, line[i + 1][1]), 0.16, 'blade');
    }
  }
  const ledges = [-120, -70, -25, 20, 65];
  for (const y of ledges) {
    lathe(rect(H.R - 3.5, H.R + 0.5, y - 0.8, y, 0.25), 'shade');
    lathe(rect(H.R - 3.55, H.R - 3.4, y - 1.05, y - 0.9, 0.02), 'glow');
  }
  for (let k = 0; k < 70; k++) {
    const a = R(0, 2 * Math.PI),
      y = ledges[k % 5] + R(1.5, 4);
    put('box', polar(H.R - 0.1, a, y), [R(0.8, 3), 0.12, 0.15], 'glow', -a - Math.PI / 2, 0, R(0.6, 1.1));
  }

  // the tower: one dark turned form, two collars that taper long and sharp underneath, polished ribs, belts of light;
  // it rises on through the roof's opening
  const tw = H.tower + 0.6,
    collar = (y, ro) => [
      [tw, y - 18],
      [tw + 1.2, y - 12],
      [ro - 4, y - 3],
      [ro - 0.6, y - 1.3],
      [ro, y - 0.6],
      [ro, y + 0.8],
      [ro - 1, y + 1.6],
      [tw + 3, y + 2.6],
      [tw, y + 4.5],
    ],
    tower = [
      ...curve([34, H.floor - 10], [tw, H.floor - 10], [tw, -120], 10),
      ...collar(-60, 34),
      ...collar(72, 30),
      ...curve([tw, 140], [tw, 175], [tw - 5, 190], 6),
      [tw - 5, 260],
    ];
  lathe(tower, 'dark');
  for (let k = 0; k < 16; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / 16;
    for (const [y0, y1] of [
      [-115, -80],
      [-55, -2],
      [3, 52],
      [78, 140],
    ])
      rod(polar(tw + 0.45, a, y0), polar(tw + 0.45, a, y1), 0.32, 'blade');
  }
  for (const y of [-100, -30, 9, 40, 110]) lathe(rect(tw - 0.1, tw + 0.22, y - 0.25, y + 0.25, 0.03), 'glow');
  for (const [y, ro] of [
    [-60, 34],
    [72, 30],
  ])
    lathe(rect(ro - 0.05, ro + 0.05, y - 0.15, y + 0.15, 0.01), 'glow');
  // great blades standing out from the tower, thin, polished and sharp
  for (let k = 0; k < 7; k++) {
    const a = R(0, 2 * Math.PI),
      len = R(10, 26),
      hgt = R(18, 60);
    put('prow', polar(tw + len / 2, a, R(30, 120)), [len / 2, hgt / 2, 0.14], 'blade', -a);
  }

  // the tower's foot: a stepped district below the bridge, each step a ring of deck with buildings on it, lines of
  // light along its edges, and slender pylons up to the bridge
  const steps = [
      [tw, 38, -26],
      [38, 66, -34],
      [66, 98, -46],
    ],
    foot = [[tw, -130]];
  foot.push([60, -95], [100, -64]);
  for (let i = steps.length - 1; i >= 0; i--) {
    const [r0, r1, y] = steps[i];
    foot.push([r1, y - 1.5], [r1 - 0.4, y], [r0 + 0.4, y]);
  }
  foot.push([tw, -24]);
  lathe(foot, 'dark');
  for (const [r0, r1, y] of steps) {
    lathe(rect(r0 + 0.6, r1 - 0.6, y, y + 0.12, 0.03), 'deck');
    lathe(rect(r1 - 0.05, r1 + 0.02, y - 0.9, y - 0.75, 0.01), 'glow');
    inlay(r1 - 1.4, 0.05, y + 0.12, 'blade');
    for (let k = 0; k < Math.round(r1 * 0.55); k++) {
      const a = R(0, 2 * Math.PI),
        rad = R(r0 + 3, r1 - 3),
        bw = R(2, 7),
        bh = R(2, 14),
        bs = r() < 0.5 ? 'cyl' : 'drop',
        yaw = -a + R(-0.3, 0.3),
        c = polar(rad, a, y + 0.12 + bh / 2);
      if (near(a, AT) < 0.12 && bh > 10) continue;
      put(bs, c, [bw / 2, bh / 2, (bw / 2) * R(0.5, 1)], r() < 0.4 ? 'shade' : 'struct', yaw, 0, R(0.85, 1.1));
      for (let l = 0; l < Math.floor(R(1, 4)); l++)
        put(
          bs,
          [c[0], y + R(0.8, bh), c[2]],
          [bw / 2 + 0.03, 0.04, (bw / 2) * 0.75 + 0.03],
          'glow',
          yaw,
          0,
          R(0.4, 0.8),
        );
    }
  }
  for (const rad of [56, 88])
    for (const side of [-1, 1]) {
      const a = AT + (side * 2.6) / rad,
        y = steps[rad < 66 ? 1 : 2][2];
      rod(polar(rad, a, y), polar(rad, a, -1.2), 0.45, 'dark');
      rod(polar(rad + 0.6, a, y), polar(rad + 0.6, a, -1.2), 0.08, 'blade');
    }

  // giant rings round the tower, each hung on thin spokes, with a line of light round the inside
  for (const [rad, y, toWall] of [
    [55, 9, false],
    [110, -18, false],
    [175, 40, true],
  ]) {
    const c = [0, y, 0];
    lathe(rect(rad, rad + 1.4, -0.4, 0.4, 0.12), 'shade', { c });
    lathe(rect(rad - 0.04, rad, -0.06, 0.06, 0.01), 'glow', { c });
    const n = toWall ? 12 : 6,
      a0 = R(0, 1);
    for (let k = 0; k < n; k++) {
      const a = a0 + (k * 2 * Math.PI) / n,
        [from, to] = toWall ? [rad + 1.4, H.R - 1] : [tw, rad];
      put('box', polar((from + to) / 2, a, y), [(to - from) / 2, 0.25, 0.5], 'dark', -a);
      hair(polar(from, a, y + 0.25), polar(to, a, y + 0.25), 0.06, 'glow', 0.5);
    }
  }

  // a hull: a deck, several decks under it with dark recesses and lines of light between, polished fins, a keel,
  // and sleek buildings on top. Local +x is its bow. Returns the height of its underside.
  const hull = ({ x, y, z, yaw, w, d, shape, dark, decks, top = true, keel = true }) => {
    const th = R(1.2, 2.6),
      c = Math.cos(yaw),
      s = Math.sin(yaw),
      at = (u, v, h) => [x + u * c + v * s, h, z - u * s + v * c],
      mk = dark ? 'dark' : 'struct',
      sk = dark ? 'hull' : 'shade';
    put(shape, [x, y, z], [w / 2, th / 2, d / 2], mk, yaw, 0, R(0.85, 1.05));
    if (top) put(shape, [x, y + th / 2 + 0.12, z], [w / 2 - 0.6, 0.12, d / 2 - 0.6], 'deck', yaw, 0, R(0.85, 1.05));
    put(
      shape,
      [x, y + th / 2 - 0.4, z],
      [w / 2 + 0.05, 0.05, d / 2 + 0.05],
      r() < 0.15 ? 'green' : 'glow',
      yaw,
      0,
      0.7,
    );
    let bot = y - th / 2;
    for (let k = 1; k <= decks; k++) {
      const gap = R(1.2, 2.2),
        dt = R(1.4, 2.6),
        shrink = 1 - k * R(0.03, 0.07),
        hw = (w / 2) * shrink,
        hd = (d / 2) * shrink;
      put(shape, at(0, 0, bot - gap / 2), [hw - 1.2, gap / 2, hd - 0.8], 'dark', yaw, 0, R(0.8, 1.1));
      put(shape, at(0, 0, bot - gap / 2), [hw - 1.15, 0.07, hd - 0.75], 'glow', yaw, 0, R(0.5, 0.9));
      bot -= gap;
      put(shape, at(0, 0, bot - dt / 2), [hw, dt / 2, hd], k % 2 ? sk : mk, yaw, 0, R(0.85, 1.05));
      bot -= dt;
    }
    for (let b = 0; b < (r() < 0.6 ? Math.floor(R(1, 3.99)) : 0); b++) {
      const side = r() < 0.5 ? -1 : 1,
        reach = R(3, 9),
        span = R(8, w * 0.7);
      put(
        'lens',
        at(R(-w / 6, w / 4), side * (d / 2 + reach / 2 - 2), R(bot + 0.5, y + th / 2 - 0.3)),
        [span / 2, 0.07, reach / 2 + 2],
        'blade',
        yaw,
      );
    }
    if (keel) {
      const kd = R(1.5, 5);
      put('keel', at(0, 0, bot - kd / 2), [w * 0.46, kd / 2, d * 0.42], 'dark', yaw, 0, R(0.8, 1.1));
      bot -= kd;
    }
    if (top)
      for (let b = 0; b < Math.floor(R(0, 4)); b++) {
        const bw = R(2, Math.min(9, w / 3)),
          bd = R(1.5, Math.min(5, d / 2.5)),
          bh = R(2, 12),
          u = R(-w / 5, w / 4),
          v = R(-d / 6, d / 6),
          base = y + th / 2 + 0.25,
          bs = r() < 0.4 ? 'cyl' : r() < 0.5 ? 'drop' : 'lens';
        put(bs, at(u, v, base + bh / 2), [bw / 2, bh / 2, bd / 2], r() < 0.3 ? 'shade' : 'struct', yaw, 0, R(0.9, 1.1));
        for (let l = 0; l < Math.floor(R(1, 4)); l++)
          put(bs, at(u, v, base + R(0.8, bh - 0.4)), [bw / 2 + 0.03, 0.05, bd / 2 + 0.03], 'glow', yaw, 0, R(0.5, 0.9));
        if (bs !== 'cyl') put('keel', at(u, v, base + bh + 0.8), [bw / 2, 0.8, bd / 2], 'shade', yaw, Math.PI);
      }
    return { top: y + th / 2 + 0.24, bot, at };
  };

  // a thin bridge from one point to another at one height: a slim deck with a polished line down its middle and a
  // light along each edge, round rails, a slim keel
  const span = (p0, p1, y) => {
    const dx = p1[0] - p0[0],
      dz = p1[2] - p0[2],
      len = Math.hypot(dx, dz),
      yaw = Math.atan2(-dz, dx),
      c = [(p0[0] + p1[0]) / 2, y - 0.18, (p0[2] + p1[2]) / 2],
      ux = dx / len,
      uz = dz / len;
    put('box', c, [len / 2, 0.18, 1.1], 'walk', yaw);
    put('keel', [c[0], y - 0.36 - 0.6, c[2]], [len / 2, 0.6, 0.9], 'dark', yaw);
    hair([p0[0], y, p0[2]], [p1[0], y, p1[2]], 0.04, 'blade');
    for (const side of [-1, 1]) {
      const ox = -uz * side,
        oz = ux * side,
        q0 = [p0[0] + ox * 1.12, y - 0.1, p0[2] + oz * 1.12],
        q1 = [p1[0] + ox * 1.12, y - 0.1, p1[2] + oz * 1.12];
      put('box', [(q0[0] + q1[0]) / 2, y - 0.1, (q0[2] + q1[2]) / 2], [len / 2, 0.03, 0.02], 'glow', yaw, 0, 0.7);
      const t0 = [p0[0] + ox * 1.0, y + 1.1, p0[2] + oz * 1.0],
        t1 = [p1[0] + ox * 1.0, y + 1.1, p1[2] + oz * 1.0];
      rod(t0, t1, 0.04, 'blade');
      for (let k = 0; k <= Math.floor(len / 6); k++) {
        const f = (k * 6) / len,
          pp = [t0[0] + (t1[0] - t0[0]) * f, y, t0[2] + (t1[2] - t0[2]) * f];
        rod(pp, [pp[0], y + 1.1, pp[2]], 0.035, 'dark');
      }
    }
  };

  // structures growing out of the outer wall: stacks of hulls, one above another, their round sterns in the wall and
  // their points towards the tower, each held on braces from the wall, a dark spine up the wall behind them. Now and
  // then a thin bridge runs from a hull's point to the tower, which has a landing there.
  const n = 18;
  for (let k = 0; k < n; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / n + R(-0.06, 0.06);
    if (near(a, AT) < 0.32) continue;
    let y = R(-150, -90);
    const levels = [];
    while (y < 95) {
      levels.push(y);
      y += R(16, 48);
    }
    const lo = levels[0],
      hi = levels[levels.length - 1],
      sw = R(6, 12);
    put(
      'drop',
      polar(H.R - 1, a, (lo + hi) / 2),
      [sw, (hi - lo) / 2 + 12, sw * 0.6],
      'dark',
      Math.PI - a,
      0,
      R(0.8, 1),
    );
    for (let l = 0; l < Math.floor((hi - lo) / 5); l++)
      put('box', polar(H.R - 1 - sw * 0.6, a, lo + l * 5), [0.05, 0.08, sw * 0.4], 'glow', -a, 0, R(0.3, 0.8));
    let bridged = false;
    for (const ly of levels) {
      const w = R(26, 80),
        d = R(14, 34),
        cr = H.R - w / 2 + 4,
        yaw = Math.PI - a,
        hl = hull({
          x: Math.cos(a) * cr,
          y: ly,
          z: Math.sin(a) * cr,
          yaw,
          w,
          d,
          shape: 'drop',
          dark: r() < 0.55,
          decks: Math.floor(R(1, 4.99)),
        });
      for (const side of [-1, 1]) {
        const off = (side * d) / 3 / H.R;
        rod(
          polar(H.R - 1, a + off, hl.bot - R(14, 26)),
          polar(H.R - w * 0.55, a + off * 0.8, hl.bot + 0.5),
          0.6,
          'dark',
        );
      }
      const tip = H.R - w + 4;
      if (!bridged && ly > -80 && ly < 80 && r() < 0.35 && tip > 60) {
        bridged = true;
        span(polar(tip - 1, a, 0), polar(tw + 4, a, 0), hl.top);
        lathe(rect(tw, tw + 5, hl.top - 0.6, hl.top, 0.1), 'shade');
        lathe(rect(tw + 4.95, tw + 5.02, hl.top - 0.35, hl.top - 0.25, 0.01), 'glow');
      }
    }
  }

  // the pier the terrace stands at the end of: out of the wall behind the camera, a hull under a walkable deck
  const pier = hull({
    x: DIR[0] * (H.R - 47),
    y: -1.9,
    z: DIR[1] * (H.R - 47),
    yaw: -AT + Math.PI,
    w: 100,
    d: 34,
    shape: 'drop',
    dark: true,
    decks: 3,
    top: false,
  });
  for (const side of [-1, 1]) {
    const off = (side * 10) / H.R;
    rod(polar(H.R - 1, AT + off, pier.bot - 30), polar(H.R - 60, AT + off * 0.8, pier.bot + 0.5), 0.8, 'dark');
  }

  // the curved pane of glass standing on the ring round the tower, away from the bridge, with polished mullions
  {
    const rad = H.ring[1] - 0.35,
      sp = 2.4,
      a0 = AT + Math.PI - sp / 2;
    lathe(
      [
        [rad, 0],
        [rad, 14],
      ],
      'glass',
      { arc: arc(AT + Math.PI, sp) },
    );
    lathe(rect(rad - 0.25, rad + 0.25, 14, 14.4, 0.05), 'dark', { arc: arc(AT + Math.PI, sp) });
    const m = Math.ceil((sp * rad) / 3);
    for (let k = 0; k <= m; k++) {
      const a = a0 + (k * sp) / m;
      rod(polar(rad, a, 0), polar(rad, a, 14), 0.06, 'blade');
    }
  }

  // the walkways: smooth decks with fine inlays (a channel with a thread of light, polished lines, edge bands with
  // small lights, joints, inset plates), lines of light along their edges and thin round railings (none of it
  // collides; the solids come from hallSolids). The ring round the tower is one turned piece.
  const [r0, r1] = H.ring;
  lathe(rect(r0, r1, -0.8, 0, 0.06), 'walk');
  lathe(rect(r0 - 0.4, r1 + 0.4, -2.2, -0.8, 0.2), 'dark');
  inlay(r0 + 0.55, 0.7, 0, 'shade');
  inlay(r1 - 0.55, 0.7, 0, 'shade');
  inlay(r0 + 1.2, 0.03, 0, 'blade');
  inlay(r1 - 1.2, 0.03, 0, 'blade');
  inlay((r0 + r1) / 2, 0.36, 0, 'dark');
  inlay((r0 + r1) / 2, 0.03, 0.002, 'glow');
  for (let k = 0; k < 64; k++) {
    const a = (k * 2 * Math.PI) / 64;
    if (near(a, AT) < 0.06) continue;
    hair(polar(r0 + 1.3, a, 0.003), polar((r0 + r1) / 2 - 0.25, a, 0.003), 0.02, 'dark');
    hair(polar((r0 + r1) / 2 + 0.25, a, 0.003), polar(r1 - 1.3, a, 0.003), 0.02, 'dark');
    if (k % 2)
      for (const rr of [r0 + 0.55, r1 - 0.55]) put('box', polar(rr, a, 0.012), [0.1, 0.01, 0.05], 'glow', -a, 0, 0.8);
  }
  for (const rr of [r0 + 0.5, r1 - 0.5]) lathe(rect(rr - 0.05, rr + 0.05, -0.02, 0.0, 0.01), 'glow');
  const gap = 2.6 / r1,
    rails = (rr, opening) => {
      const o = opening ? { arc: arc(AT + Math.PI, 2 * Math.PI - 2 * gap) } : {};
      lathe(rect(rr - 0.05, rr + 0.05, 1.05, 1.15, 0.02), 'blade', o);
      lathe(rect(rr - 0.03, rr + 0.03, 0.5, 0.56, 0.01), 'dark', o);
      lathe(
        [
          [rr, 0.05],
          [rr, 1.0],
        ],
        'glass',
        o,
      );
      const m = Math.round((2 * Math.PI * rr) / 3);
      for (let k = 0; k < m; k++) {
        const a = AT + gap + ((k + 0.5) * (2 * Math.PI - (opening ? 2 * gap : 0))) / m;
        rod(polar(rr, a, 0), polar(rr, a, 1.1), 0.045, 'dark');
      }
    };
  rails(r0 + 0.3, false);
  rails(r1 - 0.3, true);

  for (const sol of hallSolids(H)) {
    if (!['terrace', 'bridge', 'balcony', 'pier'].includes(sol.kind)) continue;
    const [hx, , hz] = sol.h,
      top = sol.c[1] + sol.h[1],
      yaw = 2 * Math.atan2(sol.q[1], sol.q[3]),
      c = Math.cos(yaw),
      sn = Math.sin(yaw),
      at = (u, v, h) => [sol.c[0] + u * c + v * sn, h, sol.c[2] - u * sn + v * c],
      flat = (u, v, hu, hv, kind, tone = 1, lift = 0) =>
        put('box', at(u, v, top + 0.006 + lift), [hu, 0.006, hv], kind, yaw, 0, tone);
    // fine inlays: lanes along the deck's length, a channel with a thread of light, joints across, inset plates
    if (sol.kind !== 'terrace') {
      const lanes = sol.kind === 'pier' ? [-4.5, -2, 2, 4.5] : sol.kind === 'bridge' ? [-0.9, 0.9] : [-1.6, 1.6],
        jl = sol.kind === 'pier' ? 5 : 4;
      flat(0, 0, hx - 0.3, 0.22, 'dark');
      flat(0, 0, hx - 0.3, 0.025, 'glow', 0.5, 0.002);
      for (const v of lanes) flat(0, v, hx - 0.3, 0.012, 'blade');
      for (const side of [-1, 1]) {
        flat(0, side * (hz - 0.22), hx - 0.1, 0.18, 'shade');
        for (let u = -hx + 1; u < hx - 0.5; u += 2) flat(u, side * (hz - 0.22), 0.12, 0.05, 'glow', 0.8, 0.004);
      }
      for (let u = -hx + jl; u < hx - 1; u += jl) {
        flat(u, 0, 0.012, hz - 0.45, 'dark', 1, 0.001);
        for (const v of [-1, 1])
          flat(u + jl / 2, v * (lanes[lanes.length - 1] / 2 + 0.2), 0.32, 0.14, 'shade', 1, 0.001);
      }
    } else {
      // the terrace: a border band, a fine square inside it, and a round emblem: rings of polished metal and light
      // with fine spokes between them
      for (const side of [-1, 1]) {
        flat(0, side * (hz - 0.6), hx, 0.6, 'shade');
        flat(side * (hx - 0.6), 0, 0.6, hz - 1.2, 'shade');
        flat(0, side * (hz - 1.5), hx - 1.5, 0.012, 'blade');
        flat(side * (hx - 1.5), 0, 0.012, hz - 1.5, 'blade');
        for (const s2 of [-1, 1]) flat(side * (hx - 0.6), s2 * (hz - 0.6), 0.18, 0.18, 'glow', 0.8, 0.003);
      }
      const ctr = at(0, 0, 0);
      inlay(2.2, 0.05, top, 'blade', ctr);
      inlay(3.0, 0.04, top, 'blade', ctr);
      inlay(5.4, 0.5, top, 'dark', ctr);
      inlay(5.4, 0.012, top + 0.002, 'glow', ctr);
      inlay(7.2, 0.04, top, 'blade', ctr);
      for (let k = 0; k < 16; k++) {
        const t = (k * Math.PI) / 8;
        hair(
          at(Math.cos(t) * 3.1, Math.sin(t) * 3.1, top),
          at(Math.cos(t) * 5.1, Math.sin(t) * 5.1, top),
          0.02,
          'blade',
        );
        hair(
          at(Math.cos(t) * 5.7, Math.sin(t) * 5.7, top),
          at(Math.cos(t) * 7.1, Math.sin(t) * 7.1, top),
          0.02,
          'dark',
        );
      }
    }
    // a line of light round the edge, a keel underneath
    for (const side of [-1, 1]) {
      put('box', at(0, side * (hz + 0.02), top - 0.2), [hx, 0.05, 0.03], 'glow', yaw, 0, 0.8);
      if (sol.kind === 'balcony')
        put('box', at(side * (hx + 0.02), 0, top - 0.2), [0.03, 0.05, hz], 'glow', yaw, 0, 0.8);
    }
    if (sol.kind !== 'pier') {
      const kd = sol.kind === 'terrace' ? 6 : sol.kind === 'bridge' ? 3 : 4;
      put('keel', at(0, 0, top - 2 * sol.h[1] - kd / 2), [hx + 2, kd / 2, hz + 0.6], 'dark', yaw);
    }
    // railings: along both sides of the bridge (with an opening where you step down to the balcony), the pier's
    // sides and its end at the wall, the terrace's two sides
    const rail = (u0, u1, v, across = false) => {
      const p = (u, h) => (across ? at(v, u, h) : at(u, v, h));
      rod(p(u0, top + 1.1), p(u1, top + 1.1), 0.05, 'blade');
      rod(p(u0, top + 0.55), p(u1, top + 0.55), 0.03, 'dark');
      const len = u1 - u0,
        m = Math.max(1, Math.round(len / 3));
      for (let k = 0; k <= m; k++) {
        const u = u0 + (k * len) / m;
        rod(p(u, top), p(u, top + 1.1), 0.045, 'dark');
        put('box', p(u, top + 1.16), [0.06, 0.02, 0.06], 'glow', yaw, 0, 0.6);
      }
      put('box', p((u0 + u1) / 2, top + 0.52), across ? [0.02, 0.48, len / 2] : [len / 2, 0.48, 0.02], 'glass', yaw);
    };
    if (sol.kind === 'bridge') {
      // the balcony lies on the bridge's +z side (hallSolids), 26 m in from the terrace
      const B = H.terrace - 26 - (H.ring[1] - 1 + H.terrace - 8) / 2;
      rail(-hx + 0.5, hx - 0.5, -(hz - 0.1));
      rail(-hx + 0.5, B - 6, hz - 0.1);
      rail(B + 2, hx - 0.5, hz - 0.1);
    }
    if (sol.kind === 'terrace') {
      rail(-hx + 0.2, hx - 0.2, hz - 0.1);
      rail(-hx + 0.2, hx - 0.2, -(hz - 0.1));
    }
    if (sol.kind === 'pier') {
      rail(-hx + 0.2, hx - 0.2, hz - 0.1);
      rail(-hx + 0.2, hx - 0.2, -(hz - 0.1));
      rail(-hz + 0.2, hz - 0.2, hx - 0.1, true);
    }
  }

  // light falling through the roof's opening
  const shafts = [];
  for (let k = 0; k < 7; k++) {
    const a = R(0, 2 * Math.PI),
      rad = R(20, 55),
      len = R(200, 300),
      tiltA = R(0.12, 0.22);
    shafts.push({
      c: [Math.cos(a) * rad, H.roof - len / 2 + 6, Math.sin(a) * rad],
      h: [R(2.5, 6), len / 2, R(2.5, 6)],
      q: turn(R(0, Math.PI), tiltA),
      alpha: R(0.05, 0.11),
    });
  }

  // drones drifting on slow circles
  const drones = [];
  for (let k = 0; k < 40; k++) {
    const rad = R(30, H.R - 20),
      y = R(-100, 60);
    drones.push({
      rad,
      y,
      a: R(0, 2 * Math.PI),
      speed: R(0.01, 0.04) * (r() < 0.5 ? -1 : 1),
      bob: R(0, 6),
      size: R(0.7, 1.6),
    });
  }
  // where the hall's reflections are seen from (src/hallview.js): open air above the bridge, halfway to the tower
  const eye = [DIR[0] * 80, 12, DIR[1] * 80];
  return { boxes, lathes, shafts, drones, eye };
}
