// The great hall: a look test, not a level. A vast round hall after reference #49 (a giant, airy machine
// space with detail at every distance), at the size of a whole faction's area: the fighter only ever walks a sliver of it: a dark tower in the middle, floating platforms with buildings on top and machinery
// hanging under them, giant rings, drones, light falling through an opening in the roof, all fading into haze. The
// fighter walks a terrace, a bridge and a ring around the tower; everything else is scenery (drawn, never collided).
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

// The scenery: smooth, sweeping forms with sharp points, as in #49, not big boxes. Two kinds of piece:
//  - boxes: one shape stretched and turned, drawn many at a time: { c, h, q, kind, tone, shape }. Shapes, each one
//    unit across: box; cyl (a round column, its axis up); cone (a round point, up); lens (a hull seen from above, two
//    curves meeting in a point at each end of local x, flat top and bottom); drop (a hull with one point, at +x, and a
//    round stern); keel (a lens that narrows downwards to a thin edge); prow (a block narrowing to an edge at +x).
//  - lathes: a cross-section turned round an upright axis, for everything round: the wall and roof, the tower, rings,
//    rails. { pts: [[radius, height]...], kind, c, q, s, arc: [start, length] or null }. Angles in arc as src/hallview.js
//    gives them to three.js (lathe angle = PI/2 - the polar angle used here).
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
    lathe = (pts, kind, o = {}) =>
      lathes.push({ pts, kind, c: o.c || [0, 0, 0], q: o.q || [0, 0, 0, 1], s: o.s || [1, 1, 1], arc: o.arc || null }),
    // the lathe arc covering polar angles a - w/2 to a + w/2
    arc = (a, w) => [Math.PI / 2 - a - w / 2, w],
    // a closed cross-section: a rectangle whose corners are slightly bevelled, so its edges catch the light while its
    // faces stay flat; counter-clockwise, so the turned faces look outwards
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
      });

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
  // great ribs following the sweep, round beams that run up the wall and across the roof to the opening, each with a
  // thin polished line beside it; ledges round the wall between them, each with a line of light under it
  const rib = inset(wall, 2.4),
    line = inset(wall, 4.2);
  for (let k = 0; k < 28; k++) {
    const a = (k * 2 * Math.PI) / 28;
    for (let i = 4; i < rib.length - 3; i++) {
      rod(polar(rib[i][0], a, rib[i][1]), polar(rib[i + 1][0], a, rib[i + 1][1]), 1.1, 'dark', R(0.9, 1.1));
      rod(polar(line[i][0], a, line[i][1]), polar(line[i + 1][0], a, line[i + 1][1]), 0.16, 'blade');
    }
  }
  for (const y of [-120, -70, -25, 20, 65]) {
    lathe(rect(H.R - 3.5, H.R + 0.5, y - 0.8, y, 0.25), 'shade');
    lathe(rect(H.R - 3.55, H.R - 3.4, y - 1.05, y - 0.9, 0.02), 'glow');
  }
  // short slots of light in the wall, in rows just above the ledges
  for (let k = 0; k < 70; k++) {
    const a = R(0, 2 * Math.PI),
      y = [-120, -70, -25, 20, 65][k % 5] + R(1.5, 4);
    put('box', polar(H.R - 0.1, a, y), [R(0.8, 3), 0.12, 0.15], 'glow', -a - Math.PI / 2, 0, R(0.6, 1.1));
  }

  // the tower: one dark turned form, broad at the foot, two collars that taper long and sharp underneath, polished
  // ribs, belts of light; it rises on through the roof's opening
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
      [-55, 52],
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
    put('prow', polar(tw + len / 2, a, R(-120, 100)), [len / 2, hgt / 2, 0.14], 'blade', -a);
  }

  // great curved panes of glass round the tower, nearly clear, with thin polished mullions and frames
  for (const [rad, a0, span, y0, y1] of [
    [46, R(0, 6.3), 1.9, -20, 60],
    [92, R(0, 6.3), 1.2, -70, 40],
    [140, R(0, 6.3), 0.8, 10, 110],
  ]) {
    lathe(
      [
        [rad, y0],
        [rad, y1],
      ],
      'glass',
      { arc: arc(a0 + span / 2, span) },
    );
    for (const y of [y0, y1])
      lathe(rect(rad - 0.3, rad + 0.3, y - 0.3, y + 0.3, 0.05), 'dark', { arc: arc(a0 + span / 2, span) });
    const n = Math.ceil((span * rad) / 9);
    for (let k = 0; k <= n; k++) {
      const a = a0 + (k * span) / n;
      rod(polar(rad + 0.05, a, y0), polar(rad + 0.05, a, y1), 0.09, 'blade');
    }
  }

  // giant rings round the tower, slightly tilted, with a line of light round the inside; and one broad flat band,
  // oval, the sweeping ring in front of the tower in #49
  for (const [rad, y, tilt] of [
    [55, 9, 0],
    [110, -30, 0.05],
    [175, 40, -0.04],
  ]) {
    const q = turn(R(0, 6), tilt),
      c = [0, y, 0];
    lathe(rect(rad, rad + 1.4, -0.4, 0.4, 0.12), 'shade', { c, q });
    lathe(rect(rad - 0.04, rad, -0.06, 0.06, 0.01), 'glow', { c, q });
  }
  lathe(rect(72, 78, -0.2, 0.2, 0.08), 'dark', { c: [0, -9, 0], q: turn(0.4, 0.05), s: [1.3, 1, 1] });
  lathe(rect(71.95, 72, -0.05, 0.05, 0.01), 'glow', { c: [0, -9, 0], q: turn(0.4, 0.05), s: [1.3, 1, 1] });

  // floating platforms: smooth hulls with pointed ends, some several decks deep with lines of light between the
  // decks; khaki tops, sleek buildings, a keel narrowing to an edge underneath, polished plates like fins
  const [tx, tz] = [DIR[0] * H.terrace, DIR[1] * H.terrace],
    cam = camAt(tx, tz),
    walk = (x, z, y) => {
      // keep clear of the walkways and of the camera's view of the fighter
      const along = x * DIR[0] + z * DIR[1],
        across = Math.abs(-x * DIR[1] + z * DIR[0]);
      if (y > -8 && along > 0 && across < 18) return false;
      if (y > -8 && Math.hypot(x, z) < H.ring[1] + 8) return false;
      const dx = x - cam[0],
        dz = z - cam[2];
      return !(y > -6 && Math.hypot(dx, dz) < 40);
    };
  let placed = 0;
  for (let tries = 0; placed < 100 && tries < 4000; tries++) {
    // the first 30 make a district below the bridge, where the game camera looks down; the rest fill the hall
    const low = placed < 30,
      rad = low ? R(40, H.terrace + 10) : R(H.tower + 24, H.R - 15),
      a = low ? AT + R(-0.5, 0.5) : R(0, 2 * Math.PI),
      y = low ? R(-60, -12) : R(-150, 80),
      [x, , z] = polar(rad, a, y),
      w = R(12, 52),
      d = w * R(0.3, 0.6);
    if (!walk(x, z, y) || rad + w / 2 > H.R - 6) continue;
    placed++;
    const yaw = R(0, Math.PI),
      th = R(1.2, 2.6),
      c = Math.cos(yaw),
      s = Math.sin(yaw),
      at = (u, v, h) => [x + u * c + v * s, h, z - u * s + v * c],
      shape = r() < 0.65 ? 'lens' : 'drop',
      // about half the big platforms are dark hulls, the near-black masses of #49; the rest are grey
      hull = w > 24 && r() < 0.55,
      mk = hull ? 'dark' : 'struct',
      sk = hull ? 'hull' : 'shade';
    put(shape, [x, y, z], [w / 2, th / 2, d / 2], mk, yaw, 0, R(0.85, 1.05));
    put(shape, [x, y + th / 2 + 0.12, z], [w / 2 - 0.6, 0.12, d / 2 - 0.6], 'deck', yaw, 0, R(0.85, 1.05));
    if (r() < 0.7)
      put(
        shape,
        [x, y + th / 2 - 0.4, z],
        [w / 2 + 0.05, 0.05, d / 2 + 0.05],
        r() < 0.15 ? 'green' : 'glow',
        yaw,
        0,
        0.7,
      );
    // a long needle reaching out from the bow
    if (r() < 0.45) {
      const len = R(6, w * 0.5);
      put('lens', at(w / 2 + len / 2 - 2, 0, y - 0.1), [len / 2 + 2, 0.18, 0.7], 'blade', yaw);
    }
    // decks below the first, each a little smaller, with a dark recess and a line of light between them
    let bot = y - th / 2;
    const decks = w > 22 ? Math.floor(R(1, 4.99)) : 0;
    for (let k = 1; k <= decks; k++) {
      const gap = R(1.2, 2.2),
        dt = R(1.4, 2.6),
        shrink = 1 - k * R(0.04, 0.09),
        hw = (w / 2) * shrink,
        hd = (d / 2) * shrink;
      put(shape, at(0, 0, bot - gap / 2), [hw - 1.2, gap / 2, hd - 0.8], 'dark', yaw, 0, R(0.8, 1.1));
      put(shape, at(0, 0, bot - gap / 2), [hw - 1.15, 0.07, hd - 0.75], 'glow', yaw, 0, R(0.5, 0.9));
      bot -= gap;
      put(shape, at(0, 0, bot - dt / 2), [hw, dt / 2, hd], k % 2 ? sk : mk, yaw, 0, R(0.85, 1.05));
      bot -= dt;
    }
    // thin polished plates sliding out past a long side, like fins
    for (let b = 0; b < (r() < 0.6 ? Math.floor(R(1, 3.99)) : 0); b++) {
      const side = r() < 0.5 ? -1 : 1,
        reach = R(3, 10),
        span = R(8, w * 0.8);
      put(
        'lens',
        at(R(-w / 4, w / 4), side * (d / 2 + reach / 2 - 2), R(bot + 0.5, y + th / 2 - 0.3)),
        [span / 2, 0.07, reach / 2 + 2],
        'blade',
        yaw,
      );
    }
    // underneath: a keel narrowing to an edge, round pods along it, a few pipes hanging into the haze
    const keel = R(1.5, 5);
    put('keel', at(0, 0, bot - keel / 2), [w * 0.46, keel / 2, d * 0.42], 'dark', yaw, 0, R(0.8, 1.1));
    for (let p = 0; p < (w > 20 ? 2 : 0); p++) {
      const len = R(5, w * 0.4);
      put(
        'cyl',
        at(R(-w / 5, w / 5), (p ? -1 : 1) * d * 0.18, bot - 0.9),
        [0.9, len / 2, 0.9],
        'shade',
        yaw,
        Math.PI / 2,
      );
    }
    for (let p = 0; p < 3; p++) {
      const len = R(3, 16),
        [px, , pz] = at(R(-w / 4, w / 4), R(-d / 5, d / 5), 0);
      rod([px, bot - 1, pz], [px, bot - 1 - len, pz], 0.14, 'dark');
    }
    // on top: a few sleek buildings, round or pointed, with lines of light wrapped round them
    const nb = Math.floor(R(0, 4));
    for (let b = 0; b < nb; b++) {
      const bw = R(2, Math.min(9, w / 3)),
        bd = R(1.5, Math.min(5, d / 2.5)),
        bh = R(2, 12),
        u = R(-w / 4, w / 4),
        v = R(-d / 6, d / 6),
        base = y + th / 2 + 0.25,
        bs = r() < 0.4 ? 'cyl' : r() < 0.5 ? 'drop' : 'lens';
      put(bs, at(u, v, base + bh / 2), [bw / 2, bh / 2, bd / 2], r() < 0.3 ? 'shade' : 'struct', yaw, 0, R(0.9, 1.1));
      for (let l = 0; l < Math.floor(R(1, 4)); l++)
        put(bs, at(u, v, base + R(0.8, bh - 0.4)), [bw / 2 + 0.03, 0.05, bd / 2 + 0.03], 'glow', yaw, 0, R(0.5, 0.9));
      if (bs !== 'cyl') put('keel', at(u, v, base + bh + 0.8), [bw / 2, 0.8, bd / 2], 'shade', yaw, Math.PI);
    }
    // now and then a slender spire with a small ring of light
    if (r() < 0.35) {
      const ph = R(8, 24),
        [px, , pz] = at(R(-w / 4, w / 4), 0, 0),
        top = y + th / 2 + ph;
      put('cyl', [px, y + th / 2 + ph / 2, pz], [0.3, ph / 2, 0.3], 'shade');
      put('cone', [px, top + 3, pz], [0.3, 3, 0.3], 'blade');
      lathe(rect(2.1, 2.35, -0.05, 0.05, 0.01), 'glow', { c: [px, top - 1.5, pz] });
    }
  }

  // the walkways: smooth decks with lines of light along their edges and thin round railings (none of it collides;
  // the solids come from hallSolids). The ring round the tower is one turned piece.
  const [r0, r1] = H.ring;
  lathe(rect(r0, r1, -0.8, 0, 0.06), 'walk');
  lathe(rect(r0 - 0.4, r1 + 0.4, -2.2, -0.8, 0.2), 'dark');
  for (const rr of [r0 + 0.5, r1 - 0.5]) lathe(rect(rr - 0.05, rr + 0.05, -0.01, 0.01, 0.01), 'glow', {});
  // its railings: a top rail and a lower one, posts, and panes of glass; the outer one opens where the bridge meets it
  const gap = 2.6 / r1,
    rails = (rr, open) => {
      const o = open ? { arc: arc(AT + Math.PI, 2 * Math.PI - 2 * gap) } : {};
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
      const n = Math.round((2 * Math.PI * rr) / 4);
      for (let k = 0; k < n; k++) {
        const a = AT + gap + ((k + 0.5) * (2 * Math.PI - (open ? 2 * gap : 0))) / n;
        rod(polar(rr, a, 0), polar(rr, a, 1.1), 0.05, 'dark');
      }
    };
  rails(r0 + 0.3, false);
  rails(r1 - 0.3, true);

  for (const sol of hallSolids(H)) {
    if (!['terrace', 'bridge', 'balcony'].includes(sol.kind)) continue;
    const [hx, , hz] = sol.h,
      top = sol.c[1] + sol.h[1],
      yaw = 2 * Math.atan2(sol.q[1], sol.q[3]),
      c = Math.cos(yaw),
      sn = Math.sin(yaw),
      at = (u, v, h) => [sol.c[0] + u * c + v * sn, h, sol.c[2] - u * sn + v * c];
    // a line of light round the edge, a keel underneath
    for (const side of [-1, 1]) {
      put('box', at(0, side * (hz + 0.02), top - 0.2), [hx, 0.05, 0.03], 'glow', yaw, 0, 0.8);
      if (sol.kind !== 'bridge')
        put('box', at(side * (hx + 0.02), 0, top - 0.2), [0.03, 0.05, hz], 'glow', yaw, 0, 0.8);
    }
    const kd = sol.kind === 'terrace' ? 9 : sol.kind === 'bridge' ? 3 : 4;
    put(
      'keel',
      at(0, 0, top - 2 * sol.h[1] - kd / 2),
      [hx + (sol.kind === 'terrace' ? 4 : 2), kd / 2, hz + 0.6],
      'dark',
      yaw,
    );
    if (sol.kind === 'terrace') put('cyl', at(0, 0, top - 60), [2.5, 50, 2.5], 'dark');
    // railings: along both sides of the bridge (with an opening where you step down to the balcony), round the
    // terrace except where the bridge arrives
    const rail = (u0, u1, v, across = false) => {
      const p = (u, h) => (across ? at(v, u, h) : at(u, v, h));
      rod(p(u0, top + 1.1), p(u1, top + 1.1), 0.05, 'blade');
      rod(p(u0, top + 0.55), p(u1, top + 0.55), 0.03, 'dark');
      const len = u1 - u0,
        n = Math.max(1, Math.round(len / 4));
      for (let k = 0; k <= n; k++) {
        const u = u0 + (k * len) / n;
        rod(p(u, top), p(u, top + 1.1), 0.05, 'dark');
      }
      const mid = p((u0 + u1) / 2, top + 0.52);
      put('box', mid, across ? [0.02, 0.48, len / 2] : [len / 2, 0.48, 0.02], 'glass', yaw);
    };
    if (sol.kind === 'bridge') {
      // the balcony lies on the bridge's +z side (src/hall.js hallSolids), 26 m in from the terrace
      const B = H.terrace - 26 - (H.ring[1] - 1 + H.terrace - 8) / 2;
      rail(-hx + 0.5, hx - 0.5, -(hz - 0.1));
      rail(-hx + 0.5, B - 6, hz - 0.1);
      rail(B + 2, hx - 0.5, hz - 0.1);
    }
    if (sol.kind === 'terrace') {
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
