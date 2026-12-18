//! Small maths shared by the whole simulation (src/math.js): vectors and quaternions with three.js behaviour, in f64,
//! and the helpers built on them. Rapier works in f32; convert at the boundary with `From` / `.r()`.
//!
//! V3 and Q4 are `Copy` values, so the JS habit `a.clone().addScaledVector(d, s)` becomes `a.add_scaled(d, s)`: every
//! method returns a new value and leaves `self` alone (they are all `#[must_use]`, so a forgotten result warns).
//! Where JS changed a vector in place (`v.set(...)`, `p.copy(q)`), assign instead: `v = V3::new(...)`, `p = q`.
use std::f64::consts::PI;
use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

use rapier3d::math::{Rotation, Vector};

/// A point or direction, three.js `Vector3` in f64.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[must_use]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A rotation, three.js `Quaternion` in f64 (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Q4 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Q4 {
    fn default() -> Self {
        Q4::IDENTITY
    }
}

pub const UP: V3 = V3 { x: 0.0, y: 1.0, z: 0.0 };
pub const Z: V3 = V3 { x: 0.0, y: 0.0, z: 1.0 };
pub const X: V3 = V3 { x: 1.0, y: 0.0, z: 0.0 };

impl V3 {
    pub const ZERO: V3 = V3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const fn new(x: f64, y: f64, z: f64) -> V3 {
        V3 { x, y, z }
    }
    pub fn from_array(a: [f64; 3]) -> V3 {
        V3::new(a[0], a[1], a[2])
    }
    pub fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
    pub fn set_x(self, x: f64) -> V3 {
        V3 { x, ..self }
    }
    pub fn set_y(self, y: f64) -> V3 {
        V3 { y, ..self }
    }
    pub fn set_z(self, z: f64) -> V3 {
        V3 { z, ..self }
    }
    pub fn get_component(self, i: usize) -> f64 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
    pub fn set_component(self, i: usize, v: f64) -> V3 {
        match i {
            0 => self.set_x(v),
            1 => self.set_y(v),
            _ => self.set_z(v),
        }
    }
    pub fn add_scaled(self, v: V3, s: f64) -> V3 {
        V3::new(self.x + v.x * s, self.y + v.y * s, self.z + v.z * s)
    }
    pub fn scale(self, s: f64) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
    pub fn dot(self, v: V3) -> f64 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
    pub fn cross(self, v: V3) -> V3 {
        V3::new(
            self.y * v.z - self.z * v.y,
            self.z * v.x - self.x * v.z,
            self.x * v.y - self.y * v.x,
        )
    }
    pub fn length_sq(self) -> f64 {
        self.dot(self)
    }
    pub fn length(self) -> f64 {
        self.length_sq().sqrt()
    }
    /// three.js: divides by the length, or by 1 when the length is 0 (a zero vector stays zero).
    pub fn normalize(self) -> V3 {
        let l = self.length();
        self / if l == 0.0 { 1.0 } else { l }
    }
    pub fn set_length(self, l: f64) -> V3 {
        self.normalize().scale(l)
    }
    pub fn distance_to(self, v: V3) -> f64 {
        self.distance_to_sq(v).sqrt()
    }
    pub fn distance_to_sq(self, v: V3) -> f64 {
        (self - v).length_sq()
    }
    pub fn lerp(self, v: V3, t: f64) -> V3 {
        V3::new(
            self.x + (v.x - self.x) * t,
            self.y + (v.y - self.y) * t,
            self.z + (v.z - self.z) * t,
        )
    }
    pub fn lerp_vectors(a: V3, b: V3, t: f64) -> V3 {
        a.lerp(b, t)
    }
    pub fn negate(self) -> V3 {
        -self
    }
    /// three.js applyQuaternion (t = 2 q.xyz x v; v + w t + q.xyz x t).
    pub fn apply_quaternion(self, q: Q4) -> V3 {
        let (vx, vy, vz) = (self.x, self.y, self.z);
        let (qx, qy, qz, qw) = (q.x, q.y, q.z, q.w);
        let tx = 2.0 * (qy * vz - qz * vy);
        let ty = 2.0 * (qz * vx - qx * vz);
        let tz = 2.0 * (qx * vy - qy * vx);
        V3::new(
            vx + qw * tx + qy * tz - qz * ty,
            vy + qw * ty + qz * tx - qx * tz,
            vz + qw * tz + qx * ty - qy * tx,
        )
    }
    pub fn apply_axis_angle(self, axis: V3, angle: f64) -> V3 {
        self.apply_quaternion(Q4::from_axis_angle(axis, angle))
    }
    /// three.js angleTo: the angle between two vectors, PI/2 if either is zero.
    pub fn angle_to(self, v: V3) -> f64 {
        let den = (self.length_sq() * v.length_sq()).sqrt();
        if den == 0.0 {
            return PI / 2.0;
        }
        clamp(self.dot(v) / den, -1.0, 1.0).acos()
    }
    pub fn project_on_vector(self, v: V3) -> V3 {
        let d = v.length_sq();
        if d == 0.0 { V3::ZERO } else { v.scale(v.dot(self) / d) }
    }
    pub fn project_on_plane(self, n: V3) -> V3 {
        self - self.project_on_vector(n)
    }
    pub fn min(self, v: V3) -> V3 {
        V3::new(self.x.min(v.x), self.y.min(v.y), self.z.min(v.z))
    }
    pub fn max(self, v: V3) -> V3 {
        V3::new(self.x.max(v.x), self.y.max(v.y), self.z.max(v.z))
    }
    /// To rapier (f32).
    pub fn r(self) -> Vector {
        Vector::new(self.x as f32, self.y as f32, self.z as f32)
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, v: V3) -> V3 {
        V3::new(self.x + v.x, self.y + v.y, self.z + v.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, v: V3) -> V3 {
        V3::new(self.x - v.x, self.y - v.y, self.z - v.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, s: f64) -> V3 {
        self.scale(s)
    }
}
impl Div<f64> for V3 {
    type Output = V3;
    fn div(self, s: f64) -> V3 {
        self.scale(1.0 / s)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        V3::new(-self.x, -self.y, -self.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, v: V3) {
        *self = *self + v;
    }
}
impl SubAssign for V3 {
    fn sub_assign(&mut self, v: V3) {
        *self = *self - v;
    }
}
impl MulAssign<f64> for V3 {
    fn mul_assign(&mut self, s: f64) {
        *self = *self * s;
    }
}
impl From<Vector> for V3 {
    fn from(v: Vector) -> V3 {
        V3::new(v.x as f64, v.y as f64, v.z as f64)
    }
}
impl From<V3> for Vector {
    fn from(v: V3) -> Vector {
        v.r()
    }
}
impl From<[f64; 3]> for V3 {
    fn from(a: [f64; 3]) -> V3 {
        V3::from_array(a)
    }
}

impl Q4 {
    pub const IDENTITY: Q4 = Q4 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Q4 {
        Q4 { x, y, z, w }
    }
    pub fn from_array(a: [f64; 4]) -> Q4 {
        Q4::new(a[0], a[1], a[2], a[3])
    }
    pub fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
    /// three.js setFromAxisAngle (axis must be unit length).
    pub fn from_axis_angle(axis: V3, angle: f64) -> Q4 {
        let h = angle / 2.0;
        let s = h.sin();
        Q4::new(axis.x * s, axis.y * s, axis.z * s, h.cos())
    }
    /// three.js setFromUnitVectors: the shortest turn from one unit vector onto another.
    pub fn from_unit_vectors(from: V3, to: V3) -> Q4 {
        let mut r = from.dot(to) + 1.0;
        let q = if r < f64::EPSILON {
            r = 0.0;
            if from.x.abs() > from.z.abs() {
                Q4::new(-from.y, from.x, 0.0, r)
            } else {
                Q4::new(0.0, -from.z, from.y, r)
            }
        } else {
            Q4::new(
                from.y * to.z - from.z * to.y,
                from.z * to.x - from.x * to.z,
                from.x * to.y - from.y * to.x,
                r,
            )
        };
        q.normalize()
    }
    /// three.js makeBasis + setFromRotationMatrix: the rotation whose columns are the three axes.
    pub fn from_basis(x: V3, y: V3, z: V3) -> Q4 {
        let (m11, m12, m13) = (x.x, y.x, z.x);
        let (m21, m22, m23) = (x.y, y.y, z.y);
        let (m31, m32, m33) = (x.z, y.z, z.z);
        let trace = m11 + m22 + m33;
        if trace > 0.0 {
            let s = 0.5 / (trace + 1.0).sqrt();
            Q4::new((m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s)
        } else if m11 > m22 && m11 > m33 {
            let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
            Q4::new(0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s)
        } else if m22 > m33 {
            let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
            Q4::new((m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s)
        } else {
            let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
            Q4::new((m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s)
        }
    }
    /// self * b (three.js q.multiply(b)): b's turn first, then self's.
    pub fn multiply(self, b: Q4) -> Q4 {
        let a = self;
        Q4::new(
            a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
            a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
            a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        )
    }
    /// a * self (three.js q.premultiply(a)).
    pub fn premultiply(self, a: Q4) -> Q4 {
        a.multiply(self)
    }
    /// three.js invert: the conjugate (unit quaternions only).
    pub fn invert(self) -> Q4 {
        Q4::new(-self.x, -self.y, -self.z, self.w)
    }
    pub fn dot(self, q: Q4) -> f64 {
        self.x * q.x + self.y * q.y + self.z * q.z + self.w * q.w
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn normalize(self) -> Q4 {
        let l = self.length();
        if l == 0.0 {
            Q4::IDENTITY
        } else {
            Q4::new(self.x / l, self.y / l, self.z / l, self.w / l)
        }
    }
    pub fn angle_to(self, q: Q4) -> f64 {
        2.0 * clamp(self.dot(q), -1.0, 1.0).abs().acos()
    }
    /// three.js slerp, step for step.
    pub fn slerp(self, qb: Q4, t: f64) -> Q4 {
        if t == 0.0 {
            return self;
        }
        if t == 1.0 {
            return qb;
        }
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let mut cos_half = w * qb.w + x * qb.x + y * qb.y + z * qb.z;
        let mut o = if cos_half < 0.0 {
            cos_half = -cos_half;
            Q4::new(-qb.x, -qb.y, -qb.z, -qb.w)
        } else {
            qb
        };
        if cos_half >= 1.0 {
            return self;
        }
        let sqr_sin_half = 1.0 - cos_half * cos_half;
        if sqr_sin_half <= f64::EPSILON {
            let s = 1.0 - t;
            o = Q4::new(s * x + t * o.x, s * y + t * o.y, s * z + t * o.z, s * w + t * o.w);
            return o.normalize();
        }
        let sin_half = sqr_sin_half.sqrt();
        let half = sin_half.atan2(cos_half);
        let ra = ((1.0 - t) * half).sin() / sin_half;
        let rb = (t * half).sin() / sin_half;
        Q4::new(
            x * ra + o.x * rb,
            y * ra + o.y * rb,
            z * ra + o.z * rb,
            w * ra + o.w * rb,
        )
    }
    /// To rapier (f32).
    pub fn r(self) -> Rotation {
        Rotation::from_xyzw(self.x as f32, self.y as f32, self.z as f32, self.w as f32)
    }
}

impl Mul for Q4 {
    type Output = Q4;
    fn mul(self, b: Q4) -> Q4 {
        self.multiply(b)
    }
}
impl From<Rotation> for Q4 {
    fn from(q: Rotation) -> Q4 {
        Q4::new(q.x as f64, q.y as f64, q.z as f64, q.w as f64)
    }
}
impl From<&Rotation> for Q4 {
    fn from(q: &Rotation) -> Q4 {
        Q4::from(*q)
    }
}
impl From<Q4> for Rotation {
    fn from(q: Q4) -> Rotation {
        q.r()
    }
}

pub fn clamp(x: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(x))
}
/// An angle brought into (-PI, PI].
pub fn wrap(mut a: f64) -> f64 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}
pub fn yaw_dir(a: f64) -> V3 {
    yaw_dir_y(a, 0.0)
}
pub fn yaw_dir_y(a: f64, y: f64) -> V3 {
    V3::new(a.sin(), y, a.cos())
}
pub fn yaw_of(v: V3) -> f64 {
    v.x.atan2(v.z)
}
pub fn yaw_q(a: f64) -> Q4 {
    Q4::from_axis_angle(UP, a)
}
pub fn turn_x(a: f64) -> Q4 {
    Q4::from_axis_angle(X, a)
}
pub fn approach(x: f64, t: f64, d: f64) -> f64 {
    if x < t { t.min(x + d) } else { t.max(x - d) }
}
pub fn limit(v: V3, m: f64) -> V3 {
    if v.length() > m { v.set_length(m) } else { v }
}
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub fn ease(t: f64) -> f64 {
    let t = clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// The rotation whose +y is `y` and whose +z leans to z_hint.
pub fn frame(y: V3, z_hint: V3) -> Q4 {
    let mut x = y.cross(z_hint);
    if x.length_sq() < 1e-6 {
        x = y.cross(V3::new(0.3, 0.2, 1.0));
    }
    let x = x.normalize();
    Q4::from_basis(x, y, x.cross(y))
}
/// The rotation whose +z is `z` and whose +y leans to up.
pub fn aim_q(z: V3, up: V3) -> Q4 {
    let mut x = up.cross(z);
    if x.length_sq() < 1e-6 {
        x = V3::new(0.2, 0.3, 1.0).cross(z);
    }
    let x = x.normalize();
    Q4::from_basis(x, z.cross(x), z)
}

/// What an elbow or knee remembers between steps (`mem` in knee): the side it last bent to.
#[derive(Clone, Copy, Debug, Default)]
pub struct KneeMem {
    pub n: Option<V3>,
}
/// Two-bone IK: the middle joint and the reachable end.
pub fn knee(a: V3, b: V3, l1: f64, l2: f64, pole: V3, mem: Option<&mut KneeMem>) -> (V3, V3) {
    let d = b - a;
    let mut ll = d.length();
    let d = d.normalize();
    let end = if ll > (l1 + l2) * 0.999 {
        a.add_scaled(d, (l1 + l2) * 0.999)
    } else {
        b
    };
    ll = clamp(ll, (l1 - l2).abs() + 0.01, (l1 + l2) * 0.999);
    let c = (l1 * l1 + ll * ll - l2 * l2) / (2.0 * ll);
    let h = (l1 * l1 - c * c).max(0.0).sqrt();
    let mut n = pole.add_scaled(d, -pole.dot(d));
    let pl = pole.length();
    let sure = (n.length() / if pl == 0.0 { 1.0 } else { pl }).min(1.0);
    if n.length_sq() < 1e-6 {
        n = V3::new(0.0, 0.0, 1.0);
    }
    n = n.normalize();
    if let Some(mem) = mem {
        if let Some(was) = mem.n.map(|m| m.add_scaled(d, -m.dot(d)))
            && was.length_sq() > 1e-4
        {
            let was = was.normalize();
            let ang = was.cross(n).dot(d).atan2(was.dot(n));
            n = was.apply_axis_angle(d, clamp(ang, -0.09, 0.09) * (sure * 3.0).min(1.0));
        }
        mem.n = Some(n);
    } // an elbow swings round, it never jumps to the other side
    (a.add_scaled(d, c).add_scaled(n, h), end)
}

/// The last orientation, turned the shortest way onto a new long axis y; its twist then drifts toward the hint, never
/// faster than a wrist can turn.
pub fn follow(prev: Option<Q4>, y: V3, hint: V3) -> Q4 {
    let Some(prev) = prev else { return frame(y, hint) };
    let q = Q4::from_unit_vectors(UP.apply_quaternion(prev), y).multiply(prev);
    let hl = hint.length();
    let s = y.cross(hint).length() / if hl == 0.0 { 1.0 } else { hl };
    if s < 1e-3 {
        return q;
    }
    let t = frame(y, hint);
    let ang = 2.0 * q.dot(t).abs().min(1.0).acos();
    if ang < 1e-4 {
        t
    } else {
        q.slerp(t, ((0.1 * (s * 2.0).min(1.0)) / ang).min(1.0))
    }
}

/// Math.random for the simulation: mulberry32, the generator tools/checks/same.mjs installs, so a seed gives the same
/// dice in JS and Rust. Every random choice in the sim draws from `Sim::random()`, never from anything global.
#[derive(Clone, Debug)]
pub struct Rng {
    pub seed: u32,
}
impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng { seed }
    }
    /// A number in [0, 1).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.seed = self.seed.wrapping_add(0x6d2b79f5);
        let s = self.seed;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mulberry_matches_js() {
        // first numbers of same.mjs's generator with seed 12345, from node
        let mut r = Rng::new(12345);
        assert_eq!(r.next(), 0.9797282677609473);
        assert_eq!(r.next(), 0.3067522644996643);
        assert_eq!(r.next(), 0.484205421525985);
    }
    #[test]
    fn turn_round_trip() {
        let q = Q4::from_axis_angle(UP, 0.7).multiply(turn_x(0.3));
        let v = V3::new(0.2, -1.0, 3.0);
        let back = v.apply_quaternion(q).apply_quaternion(q.invert());
        assert!(back.distance_to(v) < 1e-12);
        let f = frame(V3::new(0.0, 0.0, 1.0), UP);
        assert!((UP.apply_quaternion(f) - V3::new(0.0, 0.0, 1.0)).length() < 1e-12);
    }
}
