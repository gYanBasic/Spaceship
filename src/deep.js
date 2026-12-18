// The deep room: a proof of concept for ground at any height. A round hall whose middle is a pit 24 m deep. A ramp
// spirals down around the pit, between the pit's edge and the hall's wall, stacked so each lap is one storey lower;
// stepping stones go down the pit itself, each a jump below the last. The top floor is y = 0 (the floor of everything
// else); the pit's floor is y = -depth. Pure data: the simulation turns each solid into a fixed collider and the view
// draws the same solids, so a shared game's page could build it too.

export const DEEP = {
  outer: 15, // the hall's radius, to the inside of its wall
  pit: 6.5, // the pit's radius
  depth: 24, // top floor to the pit's floor
  laps: 4, // the ramp goes round this many times, dropping depth / laps each lap
  pieces: 96, // flat pieces per lap
  slab: 0.35, // thickness of the ramp and the top floor
  wall: 1, // thickness of the hall's wall
  rise: 3, // how far the wall stands above the top floor
  head: 2.6, // the top floor starts where the first lap has dropped this far, so nobody hits their head
  stones: 9, // stepping stones down the pit
};

// Every solid: { c: centre [x, y, z], h: half sizes [x, y, z], q: rotation [x, y, z, w], kind }.
// kind: floor (top floor and the pit's floor) | ramp | wall | stone
export function deepSolids(D = DEEP) {
  const out = [],
    add = (c, h, kind, yaw = 0, tilt = 0) => out.push({ c, h, kind, q: turn(yaw, tilt) }),
    mid = (D.pit + D.outer) / 2,
    wide = D.outer - D.pit,
    drop = D.depth / D.laps,
    n = D.pieces,
    step = (2 * Math.PI) / n,
    len = step * D.outer + 0.08, // long enough to close the gaps at the wall; pieces overlap near the pit
    slope = drop / (2 * Math.PI * mid);
  // the pit's floor
  add([0, -D.depth - 0.5, 0], [D.outer + D.wall, 0.5, D.outer + D.wall], 'floor');
  // the ramp: lap after lap, going round with the angle and down with it
  for (let k = 0; k < n * D.laps; k++) {
    const a = (k + 0.5) * step,
      y = -(a / (2 * Math.PI)) * drop - D.slab / 2;
    add(
      [Math.cos(a) * mid, y, Math.sin(a) * mid],
      [len / 2, D.slab / 2, wide / 2],
      'ramp',
      -a - Math.PI / 2,
      -Math.atan(slope),
    );
  }
  // the top floor: the same ring at y = 0, except over the ramp's mouth, where the first lap is still too shallow to walk under
  const open = Math.ceil(((D.head / drop) * 2 * Math.PI) / step);
  for (let k = open; k < n; k++) {
    const a = (k + 0.5) * step;
    add(
      [Math.cos(a) * mid, -D.slab / 2, Math.sin(a) * mid],
      [len / 2, D.slab / 2, wide / 2],
      'floor',
      -a - Math.PI / 2,
    );
  }
  // the wall: a ring of tall slabs from the pit's floor to above the top floor
  const wn = 64,
    wl = ((2 * Math.PI) / wn) * (D.outer + D.wall) + 0.1,
    wy = (-D.depth + D.rise) / 2,
    wh = (D.depth + D.rise) / 2,
    wr = D.outer + D.wall / 2;
  for (let k = 0; k < wn; k++) {
    const a = ((k + 0.5) * 2 * Math.PI) / wn;
    add([Math.cos(a) * wr, wy, Math.sin(a) * wr], [wl / 2, wh, D.wall / 2], 'wall', -a - Math.PI / 2);
  }
  // stepping stones down the pit: each one lower and a little further round, a short jump from the last
  for (let i = 0; i < D.stones; i++) {
    const a = 3.6 + i * 0.75,
      r = D.pit - 2.2 - (i % 2) * 0.8,
      y = -((i + 1) * D.depth) / (D.stones + 1);
    add([Math.cos(a) * r, y - 0.3, Math.sin(a) * r], [1.1, 0.3, 1.1], 'stone', -a);
  }
  return out;
}

// turn about y by yaw, then tilt the piece's length (its local x) by tilt: positive lifts the +x end
export function turn(yaw, tilt = 0) {
  const s1 = Math.sin(yaw / 2),
    c1 = Math.cos(yaw / 2),
    s2 = Math.sin(tilt / 2),
    c2 = Math.cos(tilt / 2);
  return [s1 * s2, s1 * c2, c1 * s2, c1 * c2];
}

// where a fighter starts: on the top floor, beside the ramp's mouth
export function deepStart(D = DEEP) {
  const a = 2 * Math.PI - 0.35,
    r = (D.pit + D.outer) / 2;
  return { x: Math.cos(a) * r, z: Math.sin(a) * r, yaw: 0 };
}
