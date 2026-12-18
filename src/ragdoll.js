// Limp bodies that still move like bodies. Every joint has a natural resting angle and a range it may bend through, per axis.
// Inside the range there is slack with a little muscle tone; past it the joint pushes back hard. Knees never fold forwards.
import { V3, Q4, clamp, toV, toQ } from './math.js';
import { DT } from './core.js';

const X1 = new V3(1, 0, 0),
  AXES = [X1, new V3(0, 1, 0), new V3(0, 0, 1)],
  rot = a => new Q4().setFromAxisAngle(X1, a);
// One joint between parent a and child b. rest: child's natural turn relative to the parent. lo, hi: range around it (radians, x y z in the child's frame).
export function ease(pa, pb, rest, lo, hi, tone, grip = 1) {
  // pa: a Part, or a bare body too heavy to mind
  const a = pa.rb || pa,
    b = pb.rb,
    qa = toQ(a.rotation()),
    qb = toQ(b.rotation()),
    home = qa.clone().multiply(rest),
    d = home.clone().invert().multiply(qb);
  if (d.w < 0) d.set(-d.x, -d.y, -d.z, -d.w);
  const ang = 2 * Math.acos(clamp(d.w, -1, 1)),
    r = new V3(d.x, d.y, d.z);
  if (r.lengthSq() > 1e-10) r.setLength(ang);
  else r.set(0, 0, 0);
  const w = toV(b.angvel()).sub(toV(a.angvel())),
    push = new V3(),
    qbi = qb.clone().invert(),
    qai = qa.clone().invert();
  const against = (part, n) => n.x * n.x * part.about[0] + n.y * n.y * part.about[1] + n.z * n.z * part.about[2];
  for (let i = 0; i < 3; i++) {
    // each axis: the exact push that both bodies together need
    const n = AXES[i].clone().applyQuaternion(home),
      x = r.getComponent(i),
      past = x - clamp(x, lo[i], hi[i]),
      v = w.dot(n),
      mass =
        1 /
        (1 / against(pb, n.clone().applyQuaternion(qbi)) +
          (pa.about ? 1 / against(pa, n.clone().applyQuaternion(qai)) : 0));
    const want = past ? -clamp(past * 16, -9, 9) - v : 0,
      j = past && want * past < 0 ? want * 0.8 * grip : (-tone * x - (1.6 + Math.sqrt(tone) * 1.1) * v) * DT;
    push.addScaledVector(n, j * mass);
  }
  b.applyTorqueImpulse(push, true);
  a.applyTorqueImpulse(push.negate(), true);
}

// The fighter. Rest pose is a loose tuck: what a falling body does to protect itself.
const S = [
  ['pelvis', 'torso', 0.25, [-0.5, -0.5, -0.35], [0.6, 0.5, 0.35]],
  ['torso', 'head', 0.15, [-0.5, -0.7, -0.35], [0.45, 0.7, 0.35]],
];
for (const [n, s] of [
  ['L', 1],
  ['R', -1],
]) {
  const side = (a, b) => (s > 0 ? [a, b] : [-b, -a]),
    sh = side(-0.25, 1.4),
    hp = side(-0.2, 0.6);
  S.push(
    ['torso', 'uarm' + n, -0.5, [-1.9, -0.9, sh[0]], [1.0, 0.9, sh[1]]],
    ['uarm' + n, 'farm' + n, -0.9, [-1.3, -0.9, -0.3], [0.85, 0.9, 0.3]],
    ['pelvis', 'thigh' + n, -0.6, [-1.2, -0.35, hp[0]], [0.95, 0.35, hp[1]]],
    ['thigh' + n, 'shin' + n, 0.9, [-0.86, -0.06, -0.06], [1.3, 0.06, 0.06]],
    ['shin' + n, 'foot' + n, 0.15, [-0.5, -0.12, -0.12], [0.7, 0.12, 0.12]],
  );
}
export const SKELETON = S.map(([a, b, x, lo, hi]) => ({ a, b, rest: rot(x), lo, hi }));

// The monster: how far each segment may bend from how it normally hangs.
const M = {
  tail: () => [0.4, 0.5, 0.2],
  wing: i => (i ? [0.9, 0.5, 0.3] : [0.8, 0.8, 0.5]),
  arm: i => (i ? [1.0, 0.3, 0.4] : [1.2, 1.0, 0.7]),
  leg: i =>
    i === 0
      ? [
          [-1.2, -0.35, -0.3],
          [0.6, 0.35, 0.3],
        ]
      : i === 1
        ? [
            [-0.35, -0.08, -0.08],
            [1.6, 0.08, 0.08],
          ]
        : [
            [-0.7, -0.15, -0.15],
            [0.7, 0.15, 0.15],
          ],
};
export const rangeOf = (kind, i) => {
  const r = M[kind](i);
  return Array.isArray(r[0]) ? r : [r.map(x => -x), r];
};
