// The great hall: a look test, not a level. A vast round hall built from cubes, after reference #49 (a giant, airy machine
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

// The scenery. Kinds: struct (pale structure), shade (its darker parts), dark (the tower, machinery), glow (lights),
// green (AHIMSA's side lights, kept small). Shapes: box, and three cuts of the cube for sharp forms, all on the cube's
// grid: wedge (a cube cut corner to corner: flat bottom, a slope up to its back edge, local -z), prow (a block that
// narrows to a point at local +x, seen from above), spike (a pyramid, point up).
// { boxes: [{ c, h, q, kind, tone, shape }], shafts: [{ c, h, q }], drones: [...] }
export function hallScene(seed = 49, H = HALL) {
  const r = rng(seed),
    R = (a, b) => a + (b - a) * r(),
    boxes = [],
    box = (c, h, kind, yaw = 0, tilt = 0, tone = 1, shape = 'box') =>
      boxes.push({ c, h, q: turn(yaw, tilt), kind, tone, shape }),
    cut = (shape, c, h, kind, yaw = 0, tilt = 0, tone = 1) => box(c, h, kind, yaw, tilt, tone, shape),
    polar = (rad, a, y) => [Math.cos(a) * rad, y, Math.sin(a) * rad],
    tall = H.roof - H.floor;

  // the hall's wall: tall panels, ribs, ledges round it, light slots, small machinery along the ledges
  const wn = 160,
    ledges = [-140, -100, -60, -20, 20, 60, 100, 135];
  for (let k = 0; k < wn; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / wn,
      yaw = -a - Math.PI / 2,
      wide = ((2 * Math.PI) / wn) * H.R + 0.05,
      rib = k % 6 === 0,
      d = rib ? -3 : R(0, 1.6);
    box(
      polar(H.R + 2 + d, a, (H.floor + H.roof) / 2),
      [wide / 2, tall / 2, 2],
      rib ? 'shade' : 'struct',
      yaw,
      0,
      R(0.85, 1.05),
    );
    if (rib) cut('prow', polar(H.R - 3.5, a, (H.floor + H.roof) / 2), [3.5, tall / 2, 1.1], 'dark', Math.PI - a);
    for (const y of ledges) {
      box(polar(H.R - 1, a, y), [wide / 2, 0.6, 1.4], 'shade', yaw, 0, 0.9);
      for (let i = 0; i < 3; i++)
        if (r() < 0.7) {
          const s = R(0.3, 1.1);
          box(
            polar(H.R - 1.6 - R(0, 1), a + R(-0.03, 0.03), y + 0.6 + s),
            [s * R(0.6, 1.4), s, s],
            r() < 0.5 ? 'dark' : 'shade',
            yaw,
          );
        }
    }
    if (!rib && r() < 0.55) {
      const y = R(H.floor + 10, H.roof - 15),
        h = R(3, 12);
      box(polar(H.R + d - 0.1, a, y), [0.25, h, 0.15], 'glow', yaw, 0, R(0.7, 1.2));
    }
  }
  // the roof: a ring with a wide opening over the tower, beams under it
  const open = 60,
    rm = (H.R + open) / 2,
    rw = (H.R - open) / 2 + 2;
  for (let k = 0; k < 96; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / 96;
    box(polar(rm, a, H.roof + 2), [(((2 * Math.PI) / 96) * H.R) / 2 + 0.1, 2, rw], 'shade', -a - Math.PI / 2, 0, 0.8);
  }
  for (let k = 0; k < 32; k++) {
    const a = (k * 2 * Math.PI) / 32;
    box(polar(rm, a, H.roof - 1.5), [rw, 1.2, 0.7], 'dark', -a);
  }

  // the tower: dark, ribbed, with belts of light and two broad collars
  for (let k = 0; k < 24; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / 24;
    box(
      polar(H.tower, a, (H.floor + H.roof) / 2),
      [(Math.PI * H.tower) / 24 + 0.05, tall / 2, 0.8],
      'dark',
      -a - Math.PI / 2,
      0,
      R(0.9, 1.1),
    );
    if (k % 2 === 0)
      box(polar(H.tower + 1, a, (H.floor + H.roof) / 2), [0.35, tall / 2, 0.8], 'dark', -a - Math.PI / 2, 0, 1.3);
  }
  for (const y of [-120, -70, -30, 9, 50, 100]) {
    for (let k = 0; k < 120; k++) {
      const a = (k * 2 * Math.PI) / 120;
      box(polar(H.tower + 1.4, a, y), [0.45, 0.35, 0.2], 'glow', -a - Math.PI / 2);
    }
  }
  for (const [y, ro] of [
    [-60, 34],
    [70, 30],
  ]) {
    for (let k = 0; k < 40; k++) {
      const a = ((k + 0.5) * 2 * Math.PI) / 40,
        mid = (H.tower + ro) / 2;
      box(
        polar(mid, a, y),
        [(((2 * Math.PI) / 40) * ro) / 2 + 0.05, 1.2, (ro - H.tower) / 2],
        'shade',
        -a - Math.PI / 2,
      );
      cut(
        'wedge',
        polar(mid, a, y - 6.2),
        [(((2 * Math.PI) / 40) * ro) / 2 + 0.05, 5, (ro - H.tower) / 2],
        'dark',
        -a + Math.PI / 2,
        Math.PI,
      ); // the collar's underside tapers back into the tower
      if (k % 2) box(polar(ro + 0.1, a, y), [0.5, 0.25, 0.1], 'glow', -a - Math.PI / 2);
    }
  }

  // great blades standing out from the tower, thin and polished
  for (let k = 0; k < 7; k++) {
    const a = R(0, 2 * Math.PI),
      len = R(10, 26),
      hgt = R(18, 60);
    cut('prow', polar(H.tower + len / 2, a, R(-120, 90)), [len / 2, hgt / 2, 0.14], 'blade', -a);
  }
  // great curved panes of glass round the tower, nearly clear, catching the light
  for (const [rad, a0, span, y0, y1] of [
    [46, R(0, 6.3), 1.9, -20, 60],
    [92, R(0, 6.3), 1.2, -70, 40],
    [140, R(0, 6.3), 0.8, 10, 110],
  ]) {
    const n = Math.ceil((span * rad) / 6);
    for (let k = 0; k < n; k++) {
      const a = a0 + (k + 0.5) * (span / n);
      box(
        polar(rad, a, (y0 + y1) / 2),
        [((span / n) * rad) / 2 + 0.02, (y1 - y0) / 2, 0.06],
        'glass',
        -a - Math.PI / 2,
      );
      if (k % 3 === 0) box(polar(rad + 0.1, a, (y0 + y1) / 2), [0.08, (y1 - y0) / 2, 0.1], 'blade', -a - Math.PI / 2);
    }
    for (const yy of [y0, y1])
      for (let k = 0; k < n; k++) {
        const a = a0 + (k + 0.5) * (span / n);
        box(polar(rad, a, yy), [((span / n) * rad) / 2 + 0.05, 0.25, 0.3], 'dark', -a - Math.PI / 2);
      }
  }

  // giant rings round the tower, slightly tilted, studded with lights
  for (const [rad, y, tilt, n] of [
    [55, 1.5, 0, 200],
    [110, -30, 0.05, 320],
    [175, 40, -0.04, 440],
  ]) {
    for (let k = 0; k < n; k++) {
      const a = ((k + 0.5) * 2 * Math.PI) / n,
        yy = y + Math.sin(a) * tilt * rad;
      box(polar(rad, a, yy), [(((2 * Math.PI) / n) * rad) / 2 + 0.03, 0.35, 0.6], 'shade', -a - Math.PI / 2, 0, 0.95);
      if (k % 6 === 0) box(polar(rad, a, yy - 0.4), [0.2, 0.1, 0.2], 'glow', -a);
    }
  }

  // floating platforms: a slab, buildings on top, machinery hung under it, a strip of light along an edge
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
      rad = low ? R(40, H.terrace + 10) : R(H.tower + 20, H.R - 15),
      a = low ? AT + R(-0.5, 0.5) : R(0, 2 * Math.PI),
      y = low ? R(-60, -12) : R(-150, 80),
      [x, , z] = polar(rad, a, y),
      w = R(8, 40),
      d = R(8, 30);
    if (!walk(x, z, y) || rad + Math.max(w, d) / 2 > H.R - 4) continue;
    placed++;
    const yaw = R(0, Math.PI),
      th = R(1.2, 2.6),
      c = Math.cos(yaw),
      s = Math.sin(yaw),
      at = (u, v, h) => [x + u * c + v * s, h, z - u * s + v * c];
    // about half the big platforms are dark hulls, the near-black masses of #49; the rest are grey. Their decks are
    // khaki, the one warm tint in the haze
    const hull = w > 18 && r() < 0.55,
      mk = hull ? 'dark' : 'struct',
      sk = hull ? 'hull' : 'shade';
    box([x, y, z], [w / 2, th / 2, d / 2], mk, yaw, 0, R(0.85, 1.05));
    box(at(0, 0, y + th / 2 + 0.15), [w / 2 - 0.4, 0.15, d / 2 - 0.4], 'deck', yaw, 0, R(0.85, 1.05));
    box(at(0, d / 2 - 0.1, y + th / 2 - 0.3), [w / 2 - 0.8, 0.1, 0.1], r() < 0.18 ? 'green' : 'glow', yaw);
    // a row of small lights along each long edge of a deck
    const dots = (yy, hw, hd) => {
      for (const side of [-1, 1])
        for (let u = -hw + 0.8; u < hw; u += 1.7)
          box(at(u, side * (hd + 0.03), yy), [0.11, 0.07, 0.04], 'glow', yaw, 0, 0.75);
    };
    const ends = r() < 0.6 ? [1, -1] : r() < 0.5 ? [1] : [],
      lens = ends.map(() => R(4, Math.min(16, w * 0.6)));
    ends.forEach((end, i) => {
      const len = lens[i],
        e = end > 0 ? 0 : Math.PI;
      cut('prow', at(end * (w / 2 + len / 2), 0, y), [len / 2, th / 2, d / 2], mk, yaw + e, 0, R(0.85, 1.05));
    });
    dots(y + th / 2 - 0.35, w / 2, d / 2);
    // big platforms are several decks, like floors of a building: a dark recessed band between each, lights along
    // every deck edge and in the bands, and each deck's bow a little shorter, so the bow steps down to a point
    let bot = y - th / 2;
    const decks = w > 16 ? Math.floor(R(1, 4.99)) : 0;
    for (let k = 1; k <= decks; k++) {
      const gap = R(1.2, 2.4),
        dt = R(1.4, 2.6),
        shrink = 1 - k * R(0.04, 0.1),
        hw = (w / 2) * shrink,
        hd = (d / 2) * shrink;
      box(at(0, 0, bot - gap / 2), [hw - 1.2, gap / 2, hd - 1.2], 'dark', yaw, 0, R(0.8, 1.1));
      for (let l = 0; l < hw * 1.2; l++)
        if (r() < 0.5)
          box(
            at(R(-hw + 2, hw - 2), (r() < 0.5 ? -1 : 1) * (hd - 1.15), bot - gap / 2),
            [R(0.2, 0.9), 0.12, 0.04],
            'glow',
            yaw,
            0,
            R(0.5, 0.9),
          );
      bot -= gap;
      box(at(0, 0, bot - dt / 2), [hw, dt / 2, hd], k % 2 ? sk : mk, yaw, 0, R(0.85, 1.05));
      ends.forEach((end, i) => {
        const len = lens[i] * (1 - k * 0.22);
        if (len > 1.5)
          cut(
            'prow',
            at(end * (hw + len / 2), 0, bot - dt / 2),
            [len / 2, dt / 2, hd],
            k % 2 ? sk : mk,
            yaw + (end > 0 ? 0 : Math.PI),
            0,
            R(0.85, 1.05),
          );
      });
      dots(bot - 0.3, hw, hd);
      bot -= dt;
    }
    // thin sharp plates of polished metal sliding out past a long edge, knife-edged
    for (let b = 0; b < (r() < 0.7 ? Math.floor(R(1, 3.99)) : 0); b++) {
      const side = r() < 0.5 ? -1 : 1,
        reach = R(2.5, 9),
        span = R(4, w * 0.8),
        hy = R(bot + 0.5, y + th / 2 - 0.3);
      cut(
        'prow',
        at(R(-w / 2 + span / 2, w / 2 - span / 2), side * (d / 2 + reach / 2 - 0.5), hy),
        [reach / 2, 0.07, span / 2],
        'blade',
        yaw - side * (Math.PI / 2),
      );
    }
    // under it all: a keel narrowing to a point, shrinking tiers, pipes and loose machinery
    let uw = w * 0.8,
      ud = d * 0.8,
      uy = bot;
    const keel = R(3, 12);
    cut('spike', at(0, 0, bot - keel / 2), [w * 0.42, keel / 2, d * 0.38], 'dark', yaw, Math.PI, R(0.8, 1.1));
    for (let t = 0; t < 2 && uw > 2; t++) {
      const hh = R(0.8, 2.2);
      box(at(R(-1, 1), R(-1, 1), uy - hh / 2), [uw / 2, hh / 2, ud / 2], 'dark', yaw, 0, R(0.8, 1.2));
      uy -= hh;
      uw *= R(0.5, 0.8);
      ud *= R(0.5, 0.8);
    }
    for (let p = 0; p < 4; p++) {
      const len = R(2, 12);
      box(at(R(-w / 3, w / 3), R(-d / 3, d / 3), bot - len / 2), [0.15, len / 2, 0.15], 'dark', yaw);
    }
    for (let p = 0; p < 14; p++) {
      const sz = R(0.25, 0.8);
      box(
        at(R(-w / 2.4, w / 2.4), R(-d / 2.4, d / 2.4), bot - sz),
        [sz, sz, sz * R(0.6, 1.5)],
        r() < 0.5 ? 'dark' : 'shade',
        yaw,
      );
    }
    // on top: a few blocks of buildings with lit slots
    const nb = Math.floor(R(1, 5));
    for (let b = 0; b < nb; b++) {
      const bw = R(1.5, Math.min(6, w / 2.5)),
        bd = R(1.5, Math.min(6, d / 2.5)),
        bh = R(1.5, 9),
        u = R(-w / 2 + bw, w / 2 - bw),
        v = R(-d / 2 + bd, d / 2 - bd),
        base = y + th / 2 + 0.3;
      box(at(u, v, base + bh / 2), [bw / 2, bh / 2, bd / 2], r() < 0.3 ? 'shade' : 'struct', yaw, 0, R(0.9, 1.1));
      if (r() < 0.45)
        cut('wedge', at(u, v, base + bh + 0.9), [bw / 2, 0.9, bd / 2], 'shade', yaw + (r() < 0.5 ? 0 : Math.PI));
      else box(at(u, v, base + bh + 0.2), [bw / 2 - 0.2, 0.2, bd / 2 - 0.2], 'shade', yaw);
      for (let l = 0; l < 6; l++)
        if (r() < 0.7)
          box(
            at(u + R(-bw / 3, bw / 3), v + bd / 2 + 0.02, base + R(0.6, bh - 0.4)),
            [R(0.2, 0.6), 0.08, 0.04],
            'glow',
            yaw,
          );
    }
    // now and then a slender spire with a small ring of light
    if (r() < 0.35) {
      const ph = R(8, 24),
        u = R(-w / 3, w / 3),
        v = R(-d / 3, d / 3),
        [px, , pz] = at(u, v, 0),
        top = y + th / 2 + ph;
      box([px, y + th / 2 + ph / 2, pz], [0.3, ph / 2, 0.3], 'shade', 0);
      cut('spike', [px, top + 3, pz], [0.32, 3, 0.32], 'shade');
      for (let k = 0; k < 20; k++) {
        const aa = (k * 2 * Math.PI) / 20;
        box(
          [px + Math.cos(aa) * 2.2, top - 1.5, pz + Math.sin(aa) * 2.2],
          [0.35, 0.06, 0.12],
          k % 5 ? 'shade' : 'glow',
          -aa - Math.PI / 2,
        );
      }
    }
  }

  // the walkways, dressed: tiles with dark seams between them, a dark lip round each edge with a strip of light,
  // posts with small lights, and trusses under the bridge (none of it collides; the solids come from hallSolids)
  for (const s of hallSolids(H)) {
    if (!['terrace', 'bridge', 'balcony', 'walk'].includes(s.kind)) continue;
    const [hx, hy, hz] = s.h,
      top = s.c[1] + hy,
      yaw = 2 * Math.atan2(s.q[1], s.q[3]),
      c = Math.cos(yaw),
      sn = Math.sin(yaw),
      at = (u, v, h) => [s.c[0] + u * c + v * sn, h, s.c[2] - u * sn + v * c],
      tile = s.kind === 'walk' ? Math.min(hx, 2.2) : 2.2;
    for (let u = -hx + tile / 2; u < hx; u += tile)
      for (let v = -hz + tile / 2; v < hz; v += tile) {
        const tu = Math.min(tile, hx - u + tile / 2) / 2 - 0.035,
          tv = Math.min(tile, hz - v + tile / 2) / 2 - 0.035;
        if (tu > 0.1 && tv > 0.1) box(at(u, v, top + 0.02), [tu, 0.03, tv], 'tile', yaw, 0, R(0.92, 1.06));
      }
    if (s.kind === 'walk') continue;
    for (const side of [-1, 1]) {
      box(at(0, side * (hz - 0.15), top + 0.12), [hx, 0.12, 0.15], 'dark', yaw);
      box(at(0, side * (hz - 0.32), top + 0.06), [hx - 0.2, 0.03, 0.04], 'glow', yaw, 0, 0.8);
      for (let u = -hx + 1.5; u < hx; u += 6) {
        box(at(u, side * (hz - 0.2), top + 0.6), [0.09, 0.6, 0.09], 'dark', yaw);
        box(at(u, side * (hz - 0.2), top + 1.22), [0.1, 0.03, 0.1], 'glow', yaw, 0, 0.9);
      }
    }
    if (s.kind === 'terrace')
      for (const side of [-1, 1]) box(at(side * (hx - 0.15), 0, top + 0.12), [0.15, 0.12, hz], 'dark', yaw);
    if (s.kind === 'bridge' || s.kind === 'terrace')
      for (let u = -hx + 4; u < hx; u += 8) {
        const drop = s.kind === 'terrace' ? 14 : 5 + 3 * Math.sin(u);
        box(at(u, 0, top - 0.8 - drop / 2), [0.5, drop / 2, hz * 0.7], 'dark', yaw);
        box(at(u, 0, top - 1.2), [0.5, 0.4, hz + 0.3], 'shade', yaw);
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
  return { boxes: boxes.filter(b => b.kind !== 'none'), shafts, drones };
}
