import { Vector3 as V3, Quaternion as Q4, Matrix4 } from 'three';
export { V3, Q4 };
export const UP = new V3(0, 1, 0),
  Z = new V3(0, 0, 1),
  X = new V3(1, 0, 0);
export const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
export const wrap = a => {
  while (a > Math.PI) a -= 2 * Math.PI;
  while (a < -Math.PI) a += 2 * Math.PI;
  return a;
};
export const yawDir = (a, y = 0) => new V3(Math.sin(a), y, Math.cos(a));
export const yawOf = v => Math.atan2(v.x, v.z);
export const toV = o => new V3(o.x, o.y, o.z),
  toQ = o => new Q4(o.x, o.y, o.z, o.w);
export const yawQ = a => new Q4().setFromAxisAngle(UP, a);
export const turnX = a => new Q4().setFromAxisAngle(X, a);
export const approach = (x, t, d) => (x < t ? Math.min(t, x + d) : Math.max(t, x - d));
export const limit = (v, m) => (v.length() > m ? v.setLength(m) : v);
export const lerp = (a, b, t) => a + (b - a) * t;
export const ease = t => {
  t = clamp(t, 0, 1);
  return t * t * (3 - 2 * t);
};
const basis = new Matrix4();
export function frame(y, zHint) {
  // rotation whose +y is `y` and whose +z leans to zHint
  const x = new V3().crossVectors(y, zHint);
  if (x.lengthSq() < 1e-6) x.crossVectors(y, new V3(0.3, 0.2, 1));
  x.normalize();
  return new Q4().setFromRotationMatrix(basis.makeBasis(x, y, new V3().crossVectors(x, y)));
}
export function aimQ(z, up) {
  // rotation whose +z is `z` and whose +y leans to up
  const x = new V3().crossVectors(up, z);
  if (x.lengthSq() < 1e-6) x.crossVectors(new V3(0.2, 0.3, 1), z);
  x.normalize();
  return new Q4().setFromRotationMatrix(basis.makeBasis(x, new V3().crossVectors(z, x), z));
}
export function knee(a, b, l1, l2, pole, mem) {
  // two-bone IK: the middle joint and the reachable end
  const d = b.clone().sub(a);
  let L = d.length();
  d.normalize();
  const end = L > (l1 + l2) * 0.999 ? a.clone().addScaledVector(d, (l1 + l2) * 0.999) : b.clone();
  L = clamp(L, Math.abs(l1 - l2) + 0.01, (l1 + l2) * 0.999);
  const c = (l1 * l1 + L * L - l2 * l2) / (2 * L),
    h = Math.sqrt(Math.max(0, l1 * l1 - c * c));
  let n = pole.clone().addScaledVector(d, -pole.dot(d));
  const sure = Math.min(1, n.length() / (pole.length() || 1));
  if (n.lengthSq() < 1e-6) n.set(0, 0, 1);
  n.normalize();
  if (mem) {
    const was = mem.n ? mem.n.clone().addScaledVector(d, -mem.n.dot(d)) : null;
    if (was && was.lengthSq() > 1e-4) {
      was.normalize();
      const ang = Math.atan2(was.clone().cross(n).dot(d), was.dot(n));
      n = was.applyAxisAngle(d, clamp(ang, -0.09, 0.09) * Math.min(1, sure * 3));
    }
    mem.n = n.clone();
  } // an elbow swings round, it never jumps to the other side
  return { mid: a.clone().addScaledVector(d, c).addScaledVector(n, h), end };
}
// The last orientation, turned the shortest way onto a new long axis y; its twist then drifts toward the hint, never faster than a wrist can turn.
export function follow(prev, y, hint) {
  if (!prev) return frame(y, hint);
  const q = new Q4().setFromUnitVectors(new V3(0, 1, 0).applyQuaternion(prev), y).multiply(prev),
    s = new V3().crossVectors(y, hint).length() / (hint.length() || 1);
  if (s < 1e-3) return q;
  const t = frame(y, hint),
    ang = 2 * Math.acos(Math.min(1, Math.abs(q.dot(t))));
  return ang < 1e-4 ? t : q.slerp(t, Math.min(1, (0.1 * Math.min(1, s * 2)) / ang));
}
