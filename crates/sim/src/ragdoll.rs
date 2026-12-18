//! Limp bodies that still move like bodies (src/ragdoll.js). Every joint has a natural resting angle and a range it may
//! bend through, per axis. Inside the range there is slack with a little muscle tone; past it the joint pushes back
//! hard. Knees never fold forwards.
use std::sync::LazyLock;

use rapier3d::prelude::{RigidBodyHandle, RigidBodySet};

use crate::core::{DT, Part};
use crate::math::{Q4, V3, X, clamp};

const AXES: [V3; 3] = [V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0)];
fn rot(a: f64) -> Q4 {
    Q4::from_axis_angle(X, a)
}

/// The parent side of a joint: a Part (with its own `about`), or a bare body too heavy to mind (JS passed either).
#[derive(Clone, Copy)]
pub enum Parent<'a> {
    Part(&'a Part),
    Body(RigidBodyHandle),
}

/// One joint between parent a and child b. rest: child's natural turn relative to the parent. lo, hi: range around it
/// (radians, x y z in the child's frame). Called `ease` in ragdoll.js (and imported as `loosely` elsewhere).
#[allow(clippy::too_many_arguments)]
pub fn ease(
    bodies: &mut RigidBodySet,
    pa: Parent,
    pb: &Part,
    rest: Q4,
    lo: [f64; 3],
    hi: [f64; 3],
    tone: f64,
    grip: f64,
) {
    let (ha, about_a) = match pa {
        Parent::Part(p) => (p.rb.expect("ragdoll parent without a body"), Some(p.about)),
        Parent::Body(h) => (h, None),
    };
    let hb = pb.rb.expect("ragdoll child without a body");
    let (qa, wa) = {
        let a = &bodies[ha];
        (Q4::from(a.rotation()), V3::from(a.angvel()))
    };
    let (qb, wb) = {
        let b = &bodies[hb];
        (Q4::from(b.rotation()), V3::from(b.angvel()))
    };
    let home = qa.multiply(rest);
    let mut d = home.invert().multiply(qb);
    if d.w < 0.0 {
        d = Q4::new(-d.x, -d.y, -d.z, -d.w);
    }
    let ang = 2.0 * clamp(d.w, -1.0, 1.0).acos();
    let mut r = V3::new(d.x, d.y, d.z);
    r = if r.length_sq() > 1e-10 {
        r.set_length(ang)
    } else {
        V3::ZERO
    };
    let w = wb - wa;
    let mut push = V3::ZERO;
    let qbi = qb.invert();
    let qai = qa.invert();
    let against = |about: [f64; 3], n: V3| n.x * n.x * about[0] + n.y * n.y * about[1] + n.z * n.z * about[2];
    for (i, axis) in AXES.iter().enumerate() {
        // each axis: the exact push that both bodies together need
        let n = axis.apply_quaternion(home);
        let x = r.get_component(i);
        let past = x - clamp(x, lo[i], hi[i]);
        let v = w.dot(n);
        let mass = 1.0
            / (1.0 / against(pb.about, n.apply_quaternion(qbi))
                + about_a.map_or(0.0, |ab| 1.0 / against(ab, n.apply_quaternion(qai))));
        let want = if past != 0.0 {
            -clamp(past * 16.0, -9.0, 9.0) - v
        } else {
            0.0
        };
        let j = if past != 0.0 && want * past < 0.0 {
            want * 0.8 * grip
        } else {
            (-tone * x - (1.6 + tone.sqrt() * 1.1) * v) * DT
        };
        push = push.add_scaled(n, j * mass);
    }
    bodies[hb].apply_torque_impulse(push.r(), true);
    bodies[ha].apply_torque_impulse((-push).r(), true);
}

/// One joint of a body's skeleton: parent and child part names, the child's resting turn, and its range.
#[derive(Clone, Debug)]
pub struct Bone {
    pub a: String,
    pub b: String,
    pub rest: Q4,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// The fighter. Rest pose is a loose tuck: what a falling body does to protect itself.
pub static SKELETON: LazyLock<Vec<Bone>> = LazyLock::new(|| {
    let mut s: Vec<(String, String, f64, [f64; 3], [f64; 3])> = vec![
        (
            "pelvis".into(),
            "torso".into(),
            0.25,
            [-0.5, -0.5, -0.35],
            [0.6, 0.5, 0.35],
        ),
        (
            "torso".into(),
            "head".into(),
            0.15,
            [-0.5, -0.7, -0.35],
            [0.45, 0.7, 0.35],
        ),
    ];
    for (n, side) in [("L", 1.0), ("R", -1.0)] {
        let sd = |a: f64, b: f64| if side > 0.0 { [a, b] } else { [-b, -a] };
        let sh = sd(-0.25, 1.4);
        let hp = sd(-0.2, 0.6);
        s.push((
            "torso".into(),
            format!("uarm{n}"),
            -0.5,
            [-1.9, -0.9, sh[0]],
            [1.0, 0.9, sh[1]],
        ));
        s.push((
            format!("uarm{n}"),
            format!("farm{n}"),
            -0.9,
            [-1.3, -0.9, -0.3],
            [0.85, 0.9, 0.3],
        ));
        s.push((
            "pelvis".into(),
            format!("thigh{n}"),
            -0.6,
            [-1.2, -0.35, hp[0]],
            [0.95, 0.35, hp[1]],
        ));
        s.push((
            format!("thigh{n}"),
            format!("shin{n}"),
            0.9,
            [-0.86, -0.06, -0.06],
            [1.3, 0.06, 0.06],
        ));
        s.push((
            format!("shin{n}"),
            format!("foot{n}"),
            0.15,
            [-0.5, -0.12, -0.12],
            [0.7, 0.12, 0.12],
        ));
    }
    s.into_iter()
        .map(|(a, b, x, lo, hi)| Bone {
            a,
            b,
            rest: rot(x),
            lo,
            hi,
        })
        .collect()
});

/// The monster: how far segment i of a limb of this kind may bend from how it normally hangs: (lo, hi).
pub fn range_of(kind: &str, i: usize) -> ([f64; 3], [f64; 3]) {
    let sym = |r: [f64; 3]| ([-r[0], -r[1], -r[2]], r);
    match kind {
        "tail" => sym([0.4, 0.5, 0.2]),
        "wing" => sym(if i != 0 { [0.9, 0.5, 0.3] } else { [0.8, 0.8, 0.5] }),
        "arm" => sym(if i != 0 { [1.0, 0.3, 0.4] } else { [1.2, 1.0, 0.7] }),
        "leg" => match i {
            0 => ([-1.2, -0.35, -0.3], [0.6, 0.35, 0.3]),
            1 => ([-0.35, -0.08, -0.08], [1.6, 0.08, 0.08]),
            _ => ([-0.7, -0.15, -0.15], [0.7, 0.15, 0.15]),
        },
        _ => panic!("range_of: unknown limb kind {kind}"),
    }
}
