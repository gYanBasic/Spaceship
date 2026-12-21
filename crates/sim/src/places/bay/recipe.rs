//! The recipe: the part graph placed (original), decayed, adapted, for a seed. A port of the approved grey-box
//! (crates/game/examples/greybox/launch.rs) to f64, with the same parts, layers and dice.

use super::*;

const TAU: f64 = 2.0 * PI;

// ------------------------------------------------------------------------------------------------- original

pub fn place(seed: u32) -> Bay {
    let mut r = Dice(seed.wrapping_mul(7919));
    let mut g = Graph::default();

    // 1. the machine. Entry sets the shield; the payload stack behind it is shorter than the shield is wide
    let rs = r.range(90.0, 100.0);
    let len = 2.0 * rs * r.range(0.58, 0.7);
    let dish = rs * r.range(0.24, 0.3);
    let br = rs + 6.0;
    // the nave: a hull space along the ship (or across it), its width set by the shield's clearance, tall
    let beta = if r.f() < 0.7 { PI / 2.0 } else { 0.0 } + r.range(-10.0, 10.0).to_radians();
    let ax = V3::new(beta.cos(), 0.0, beta.sin());
    let nave = Nave {
        c: V3::ZERO,
        ax,
        ay: ax.cross(Y),
        ra: r.range(270.0, 330.0),
        rb: rs + r.range(30.0, 45.0),
        n: r.range(3.0, 4.5),
    };
    // the launch: nearly sideways, out through one end wall; the vehicle froze most of the way over
    let end = r.sign();
    let launch_tilt = r.range(70.0, 88.0).to_radians();
    let tilt = launch_tilt * r.range(0.82, 0.97);
    let elev = PI / 2.0 - launch_tilt;
    let h = rot_y(ax * end, r.range(-6.0, 6.0).to_radians());
    // the trunnions high enough that the shield's rim clears the floor all through the swing
    let low = |t: f64| (len - STERN) * t.cos() - rs * t.sin();
    let pivot_y0 = BAY + 12.0 - low(launch_tilt).min(low(0.0));
    // the cradle along the nave: where the bore is far enough ahead for the shield, the swing clears the walls, and
    // the bore's mouth fits in the end wall
    let mut found = Vec::new();
    for _ in 0..500 {
        let x = r.range(-0.65, 0.65) * nave.ra;
        let lat = r.range(-1.0, 1.0) * (nave.rb - rs - 20.0).max(0.0) * 0.6;
        let pc = nave.c + ax * x + nave.ay * lat;
        let t_h = nave.hit(pc, h);
        if t_h < len + dish + 60.0 || t_h > len + dish + 300.0 {
            continue;
        }
        let hh = (br + 12.0) / elev.cos();
        let pivot_y = pivot_y0.max(BAY + 8.0 + hh - t_h * elev.tan());
        if pivot_y + t_h * elev.tan() + hh > ROOF - 60.0 {
            continue;
        }
        let u = Y.cross(h).normalize();
        let clear = [0.0, tilt, launch_tilt].iter().all(|&t| {
            let sc = pc + h * ((len - STERN) * t.sin());
            // upright the disc is flat (a circle in plan); tipped over it is a bar across the nave
            let reach = lerp(rs, 6.0, t.sin());
            (0..16).all(|k| {
                let a = TAU * k as f64 / 16.0;
                let p = sc + u * (rs * a.sin()) + h * (reach * a.cos());
                nave.k(p) < 0.97
            })
        });
        let behind = nave.k(pc - h * 70.0) < 0.92;
        if clear && behind {
            found.push((pc, pivot_y, t_h));
        }
    }
    let want = r.range(-0.45, 0.45) * nave.ra;
    let &(pc, pivot_y, t_h) = found
        .iter()
        .min_by(|a, b| {
            let d = |p: &(V3, f64, f64)| (nave.local(p.0).0 - want).abs();
            d(a).partial_cmp(&d(b)).unwrap()
        })
        .expect("no spot along the nave clears the cradle's swing");
    let pivot = pc + Y * pivot_y;
    let vessel = g.add(Job::Vessel { pivot, h, len, tilt, launch_tilt }, None);
    g.add(Job::Shield { r: rs, dish }, Some(vessel));
    // which long wall the terraces climb, and the direction round the axis that faces it
    let sgn = r.sign();
    let side = nave.ay * sgn;
    // the payload: the habitat (the biggest, facing the terraces, so it can be loaded), then uneven pods round the
    // spine, tucked up behind the shield; the outer ones are shorter, which makes the taper to the stern
    let (u0, w0) = {
        let a = (h * tilt.sin() + Y * tilt.cos()).normalize();
        let u = Y.cross(h).normalize();
        (u, a.cross(u).normalize())
    };
    let phi_side = side.dot(w0).atan2(side.dot(u0));
    let n_pod = r.int(4, 6);
    let phi0 = phi_side + r.range(-0.5, 0.5);
    for i in 0..n_pod {
        let habitat = i == 0;
        let pr = if habitat { rs * r.range(0.32, 0.38) } else { rs * r.range(0.13, 0.25) };
        let phi = phi0 + TAU * i as f64 / n_pod as f64 + if habitat { 0.0 } else { r.range(-0.4, 0.4) };
        let off = rs * 0.22 + pr * r.range(0.6, 0.95);
        let under = len - shield_back(rs, off) + pr * 0.2;
        let tank = !habitat && r.f() < 0.35;
        let (d0, d1) = if tank {
            let d1 = r.range(len * 0.5, under);
            (d1 - pr * 2.3, d1)
        } else {
            let span =
                if habitat { len * r.range(0.62, 0.76) } else { len * r.range(0.4, 0.7) * (1.0 - off / rs * 0.4) };
            (under - span, under)
        };
        g.add(Job::Pod { phi, off, r: pr, d0: d0.max(len * 0.14), d1, habitat }, Some(vessel));
    }
    for i in 0..r.int(3, 4) {
        let phi = phi0 + TAU * (i as f64 + 0.5) / 4.0 + r.range(-0.3, 0.3);
        g.add(Job::Leg { phi }, Some(vessel));
    }
    g.add(Job::Sled, Some(vessel));
    g.add(Job::Cradle { arm: rs * 0.17 + 24.0 }, Some(vessel));
    g.add(Job::Nave, Some(vessel));
    let f = VFrame::of(&g);

    // 2. what serves it. The bore: on the full-tilt line through the trunnions
    let mouth = pivot + h * t_h + Y * (t_h * elev.tan());
    let dir = (h * elev.cos() + Y * elev.sin()).normalize();
    let tunnel = g.add(Job::Tunnel { mouth, dir, r: br }, Some(vessel));
    let mut d = r.range(6.0, 12.0);
    while d < 300.0 {
        g.add(Job::Coil { d, l: r.range(5.0, 10.0) }, Some(tunnel));
        d += r.range(14.0, 40.0) * (1.0 + d / 220.0);
    }
    // the nave's far end, behind the vehicle
    let far = nave.hit(pc, -h);
    // room taken in plan, so machines do not stand in each other: (centre, radius)
    let mut taken: Vec<(V3, f64)> = vec![(pc, rs + 22.0)];
    let fits = |taken: &[(V3, f64)], c: V3, rr: f64| {
        taken.iter().all(|&(q, s)| plan_dist(q, c) > s + rr + 6.0)
            && (0..8).all(|k| {
                let a = TAU * k as f64 / 8.0;
                nave.k(c + V3::new(a.cos(), 0.0, a.sin()) * (rr + 6.0)) < 0.97
            })
    };
    // what stands up from the floor, for sight lines: (centre, radius, top)
    let mut tall: Vec<(V3, f64, f64)> = Vec::new();
    // banks: between the vehicle and the far end, at uneven sizes and heights
    for _ in 0..r.int(3, 5) {
        for _ in 0..80 {
            let flywheel = r.f() < 0.6;
            let rr = if flywheel { r.range(16.0, 30.0) } else { r.range(22.0, 38.0) };
            let c = pc - h * r.range(rs + 30.0, (far - 80.0).max(rs + 40.0)) + nave.ay * r.range(-1.0, 1.0) * nave.rb;
            let c = V3::new(c.x, BAY, c.z);
            if !fits(&taken, c, rr) {
                continue;
            }
            taken.push((c, rr));
            let ht = if flywheel { r.range(40.0, 120.0) } else { rr * 2.0 };
            let plinth = if r.f() < 0.6 { r.range(4.0, 60.0) } else { 0.0 };
            tall.push((c, rr, BAY + plinth + ht + 10.0));
            let bank = g.add(Job::Bank { c, r: rr, h: ht, flywheel, plinth }, Some(tunnel));
            // its bus bar to the collar, along the long wall on its side
            let (_, lat) = nave.local(c);
            g.add(Job::Feed { side: if lat > 0.0 { 1.0 } else { -1.0 }, y: r.range(40.0, 180.0) }, Some(bank));
            break;
        }
    }
    // coolant stacks: tall, out of the swing, beside the launch line or behind the vehicle
    for _ in 0..r.int(3, 5) {
        for _ in 0..80 {
            let rr = r.range(6.0, 11.0);
            let along = r.range(-(far - 80.0), t_h - 40.0);
            let c = pc + h * along + nave.ay * r.range(-1.0, 1.0) * nave.rb;
            let c = V3::new(c.x, BAY, c.z);
            // beside the launch line the corridor must stay clear
            let lat = (c - pc).dot(f.u).abs();
            if along > -(rs + 25.0) && lat < rs + rr + 10.0 {
                continue;
            }
            if !fits(&taken, c, rr) {
                continue;
            }
            taken.push((c, rr));
            let ht = r.range(170.0, ROOF - BAY - 60.0);
            tall.push((c, rr, BAY + ht));
            g.add(Job::Stack { c, r: rr, h: ht }, Some(tunnel));
            break;
        }
    }

    // the loading port faces the terraces' wall; its height is the loading level
    let d_load = len * r.range(0.35, 0.62);
    let phi_load = phi_side + r.range(-0.45, 0.25);
    let pod_load = r.range(6.0, 10.0);
    let port_at = f.surface(d_load, phi_load, pod_load + 1.5);
    let y_load = port_at.y.max(BAY + 4.0);
    let port = g.add(Job::Port { d: d_load, phi: phi_load, loading: true, pod: pod_load }, Some(vessel));
    // the control balcony: high on the far end wall, looking down the nave at the vehicle and the bore; where on that
    // wall: the spot that sees most of the shield past the machines
    let y_b = r.range(170.0, 250.0);
    let target = f.shield();
    let th_b = (0..9)
        .map(|_| {
            let th = nave.theta(pc - h * far + nave.ay * (r.range(-0.6, 0.6) * nave.rb));
            let eye = nave.inset(th, 16.0, y_b + 4.0);
            let hidden = (0..17)
                .map(|k| target + f.round(TAU * k as f64 / 16.0) * (rs * if k == 16 { 0.0 } else { 0.9 }))
                .filter(|&q| {
                    (1..24).any(|i| {
                        let p = eye.lerp(q, i as f64 / 24.0);
                        tall.iter().any(|&(c, rr, top)| plan_dist(p, c) < rr + 6.0 && p.y < top)
                    })
                })
                .count();
            (hidden as f64 + r.f() * 0.5, th)
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, th)| th)
        .unwrap();
    let balcony = g.add(Job::Balcony { th: th_b, y: y_b }, Some(vessel));
    // loading terraces: a cliff city climbing the long wall from the loading level, between the vehicle and the far
    // end, switching back
    let wall_th = |along: f64| nave.theta(pc + h * along + side * (nave.rb * 1.2));
    let n_t = r.int(5, 8) as usize;
    let y_top = r.range(200.0, 290.0);
    let a_load = (port_at - pc).dot(h);
    let a_far = -(far - 40.0);
    let mut terraces = Vec::new();
    for i in 0..n_t {
        let bottom = i == n_t - 1;
        let s = i as f64 / (n_t - 1) as f64;
        let y = if bottom { y_load } else { lerp(y_top, y_load + 25.0, s.powf(r.range(0.8, 1.3))) };
        let along = if bottom {
            a_load
        } else {
            lerp(a_far, a_load, if i % 2 == 0 { r.range(0.0, 0.35) } else { r.range(0.45, 0.85) })
        };
        let centre = wall_th(along);
        let length = if bottom { r.range(60.0, 90.0) } else { r.range(45.0, 95.0) };
        let half = nave.span(centre, length) * 0.5;
        let wall = nave.at(centre, 1.0, 0.0);
        let depth = if bottom {
            // reach out to the loading port
            (plan_dist(wall, port_at) - 14.0).max(20.0)
        } else {
            let want = r.range(18.0, 40.0);
            // clear of the vehicle's swing and the launch corridor
            let room = plan_dist(wall, f.axis(0.0).set_y(0.0)) - rs - 18.0;
            if along > -(rs + 20.0) && y > BAY + 10.0 { want.min(room).max(10.0) } else { want }
        };
        let t = g.add(Job::Terrace { th0: centre - half, th1: centre + half, y, depth }, Some(vessel));
        terraces.push(t);
        if !bottom && r.f() < 0.7 {
            // the module it staged, lying along the wall
            let mr = r.range(5.0, 11.0);
            let mth = centre + r.range(-0.3, 0.3) * half;
            let mc = nave.inset(mth, depth * r.range(0.35, 0.55), y + mr);
            let axis = (nave.at(mth + 1.0, 1.0, 0.0) - nave.at(mth - 1.0, 1.0, 0.0)).normalize();
            g.add(Job::Module { c: mc, axis, r: mr, len: mr * r.range(3.0, 5.0) }, Some(t));
        }
    }
    // the loading arm, from the loading terrace's tip to the port
    let tip = lip(&nave, &g, *terraces.last().unwrap(), 0.5, 0.0);
    let mid = tip.lerp(port_at, 0.5);
    g.add(Job::Arm { from: tip, to: port_at, bow: mid }, Some(port));
    // freight ramps: balcony to the top terrace, then down terrace to terrace
    let b_end = nave.inset(
        th_b + nave.span(th_b, 14.0) * if (wall_th(a_far) - th_b).rem_euclid(360.0) < 180.0 { 1.0 } else { -1.0 },
        6.0,
        y_b,
    );
    let first = lip(&nave, &g, terraces[0], 0.5, 3.0);
    g.add(Job::Ramp { from: b_end, to: first }, Some(terraces[0]));
    for k in 0..n_t - 1 {
        let from = lip(&nave, &g, terraces[k], if k % 2 == 0 { 0.85 } else { 0.15 }, 3.0);
        let to = lip(&nave, &g, terraces[k + 1], 0.5, 3.0);
        g.add(Job::Ramp { from, to }, Some(terraces[k + 1]));
    }
    // service ports with a gantry tower each, beside the vehicle
    let mut phis = vec![phi_load];
    for _ in 0..r.int(2, 4) {
        let d = len * r.range(0.25, 0.75);
        let mut phi = 0.0;
        for _ in 0..30 {
            // to either side, not straight up or down
            phi = if r.f() < 0.5 { 0.0 } else { PI } + r.range(-0.9, 0.9);
            if phis.iter().all(|p| wrap(phi - p).abs() > 0.7) {
                break;
            }
        }
        phis.push(phi);
        let pod = r.range(6.0, 12.0);
        let port = g.add(Job::Port { d, phi, loading: false, pod }, Some(vessel));
        let to = f.surface(d, phi, pod + 1.5);
        let out = flat(f.round(phi));
        let mut foot = to + out * r.range(16.0, 34.0) + h * r.range(-12.0, 12.0);
        while nave.k(foot) > 0.93 {
            foot -= out * 3.0;
        }
        let foot = V3::new(foot.x, BAY, foot.z);
        let top = to.y + r.range(6.0, 30.0);
        let tower = g.add(Job::Tower { foot, top }, Some(port));
        let from = V3::new(foot.x, to.y, foot.z);
        let bow = from.lerp(to, 0.5) + (to - from).cross(Y).normalize() * r.range(-0.2, 0.2) * from.distance_to(to);
        g.add(Job::Arm { from, to, bow }, Some(tower));
    }

    // 3. structure: the ship's frames that cross this nave, as ribs
    for z in STATIONS {
        let p = V3::new(nave.c.x, 0.0, z);
        if nave.k(p) < 0.9 {
            g.add(Job::Frame { z }, None);
        }
    }
    Bay {
        seed,
        g,
        nave,
        vessel,
        tunnel,
        terraces,
        balcony,
        sgn,
        origin: V3::ZERO,
        walks: Vec::new(),
    }
}

// ------------------------------------------------------------------------------------------------- decay

/// The launch froze when SOLUS turned; centuries since: arms frozen mid-swing, one collapsed; coils and banks dead
/// but one; a stack toppled against another; a bus bar cut; a pod gone, a leg sagging; a rib broken and fallen.
pub fn decay(p: &mut Bay, seed: u32) {
    let mut r = Dice(seed.wrapping_mul(104_729) ^ 0x5bd1);
    let nave = p.nave;
    let g = &mut p.g;
    // arms: the loading one still docked; of the rest one collapsed, the others frozen mid-swing
    let arms = g.find(|j| matches!(j, Job::Arm { .. }));
    let mut others = Vec::new();
    for &i in &arms {
        if matches!(g.parts[g.parts[i].serves.unwrap()].job, Job::Port { loading: true, .. }) {
            g.parts[i].state = State::Docked;
        } else {
            others.push(i);
        }
    }
    if !others.is_empty() {
        let fall = others[r.int(0, others.len() as u32 - 1) as usize];
        for &i in &others {
            g.parts[i].state =
                if i == fall { State::Collapsed } else { State::Swung(r.range(28.0, 80.0).to_radians() * r.sign()) };
        }
    }
    // coils dead but a few; one fell out of the bore
    let coils = g.find(|j| matches!(j, Job::Coil { .. }));
    for (k, &i) in coils.iter().enumerate() {
        if k > 0 && r.f() < 0.7 {
            g.parts[i].state = State::Dead;
        }
    }
    if coils.len() > 2 {
        let i = coils[r.int(1, 2) as usize];
        g.parts[i].state = State::Fallen;
    }
    // banks: all dead but one, which still glows faintly
    let banks = g.find(|j| matches!(j, Job::Bank { .. }));
    let live = banks[r.int(0, banks.len() as u32 - 1) as usize];
    for &i in &banks {
        if i != live {
            g.parts[i].state = State::Dead;
        }
    }
    // one bus bar cut, its ends hanging
    let feeds = g.find(|j| matches!(j, Job::Feed { .. }));
    let cut = feeds[r.int(0, feeds.len() as u32 - 1) as usize];
    g.parts[cut].state = State::Broken;
    // one stack toppled against its nearest neighbour (or to the floor)
    let stacks = g.find(|j| matches!(j, Job::Stack { .. }));
    if !stacks.is_empty() {
        let i = stacks[r.int(0, stacks.len() as u32 - 1) as usize];
        g.parts[i].state = State::Toppled;
    }
    // the vehicle: one leg sagged out of its stowage; one pod taken (not the habitat, not one a port faces)
    let legs = g.find(|j| matches!(j, Job::Leg { .. }));
    let sag = legs[r.int(0, legs.len() as u32 - 1) as usize];
    g.parts[sag].state = State::Swung(r.range(0.22, 0.45));
    let ports: Vec<f64> =
        g.parts.iter().filter_map(|p| if let Job::Port { phi, .. } = p.job { Some(phi) } else { None }).collect();
    let free: Vec<usize> = g
        .find(|j| matches!(j, Job::Pod { habitat: false, .. }))
        .into_iter()
        .filter(|&i| {
            let Job::Pod { phi, .. } = g.parts[i].job else { return false };
            ports.iter().all(|p| wrap(phi - p).abs() > 0.8)
        })
        .collect();
    if !free.is_empty() {
        g.parts[free[r.int(0, free.len() as u32 - 1) as usize]].state = State::Gone;
    }
    // staged modules: some taken, one toppled
    let modules = g.find(|j| matches!(j, Job::Module { .. }));
    if !modules.is_empty() {
        let top = modules[r.int(0, modules.len() as u32 - 1) as usize];
        for &i in &modules {
            if i == top {
                g.parts[i].state = State::Toppled;
            } else if r.f() < 0.35 {
                g.parts[i].state = State::Gone;
            }
        }
    }
    // a rib broke; its middle came down
    let frames = g.find(|j| matches!(j, Job::Frame { .. }));
    if !frames.is_empty() {
        let fi = frames[r.int(0, frames.len() as u32 - 1) as usize];
        g.parts[fi].state = State::Broken;
        let Job::Frame { z } = g.parts[fi].job else { unreachable!() };
        for _ in 0..r.int(4, 7) {
            let x = nave.c.x + r.range(-0.8, 0.8) * nave.ra.max(nave.rb);
            let at = V3::new(x, 0.0, z + r.range(-18.0, 18.0));
            if nave.k(at) > 0.9 {
                continue;
            }
            g.decay(Job::Debris { c: at, r: r.range(6.0, 16.0) }, Some(fi));
        }
    }
}

// ------------------------------------------------------------------------------------------------- adaptation

/// What the robots made of it since, in generations, each built on the last: a way into the vehicle (a cut opening
/// and a bridge to it), dwellings on the biggest terraces, and the seed's picks.
pub fn adapt(p: &mut Bay, seed: u32) {
    let mut r = Dice(seed.wrapping_mul(15_485_863) ^ 0xADA9);
    let f = VFrame::of(&p.g);
    let nave = p.nave;
    let terraces = p.terraces.clone();
    let tunnel = p.tunnel;
    let g = &mut p.g;
    let Job::Tunnel { mouth, dir, r: br } = g.parts[tunnel].job else { unreachable!() };

    // generation 1, always: a way into the vehicle. An opening cut into the habitat on the terraces' side, and a
    // bridge to it from the terrace nearest its height
    let hab = g.find(|j| matches!(j, Job::Pod { habitat: true, .. }))[0];
    let Job::Pod { phi, d0, d1, .. } = g.parts[hab].job else { unreachable!() };
    let d_o = lerp(d0, d1, r.range(0.35, 0.65));
    let phi_o = phi + r.range(-0.35, 0.35);
    let opening = g.adapt(Job::Opening { pod: hab, d: d_o, phi: phi_o }, Some(hab), 1, "a way into the vehicle");
    let door = f.surface(d_o, phi_o, 0.5);
    let load = *terraces.last().unwrap();
    let from_t = terraces
        .iter()
        .copied()
        .filter(|&t| t != load)
        .min_by(|&a, &b| {
            let y = |t: usize| match g.parts[t].job {
                Job::Terrace { y, .. } => (y - door.y).abs(),
                _ => f64::MAX,
            };
            y(a).partial_cmp(&y(b)).unwrap()
        })
        .unwrap_or(load);
    // the lip point nearest the door
    let near = (0..=10)
        .map(|k| k as f64 / 10.0)
        .min_by(|&a, &b| {
            let q = |s: f64| plan_dist(lip(&nave, g, from_t, s, 1.0), door);
            q(a).partial_cmp(&q(b)).unwrap()
        })
        .unwrap();
    let start = lip(&nave, g, from_t, near, 1.0);
    g.adapt(
        Job::Bridge { from: start, to: door + f.round(phi_o) * 1.5, sag: r.range(2.0, 6.0) },
        Some(opening),
        1,
        "the route into the vehicle",
    );

    // dwellings on the two biggest terraces, the oldest settlement
    let mut ts = terraces.clone();
    ts.sort_by(|a, b| {
        let size = |i: usize| match g.parts[i].job {
            Job::Terrace { th0, th1, depth, .. } => (th1 - th0).abs() * depth,
            _ => 0.0,
        };
        size(*b).partial_cmp(&size(*a)).unwrap()
    });
    for &t in ts.iter().take(2) {
        let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { continue };
        let end = r.f() < 0.5;
        for _ in 0..r.int(5, 10) {
            let s = r.f().powf(1.6);
            let s = if end { s } else { 1.0 - s };
            let th = lerp(th0, th1, lerp(0.08, 0.92, s));
            let c = nave.inset(th, r.range(3.0, (terrace_w(s, depth) * 0.6).max(4.0)), y);
            let job = Job::Shack {
                c,
                sx: r.range(3.0, 8.0),
                sz: r.range(3.0, 6.0),
                h: r.range(2.8, 6.5),
                yaw: r.range(0.0, PI),
            };
            g.adapt(job, Some(t), 1, "living");
        }
    }

    // the seed's picks, built later, each on what came before
    let mut picks = [0usize, 1, 2, 3];
    for i in (1..picks.len()).rev() {
        picks.swap(i, r.int(0, i as u32) as usize);
    }
    let n_pick = r.int(1, 2) as usize;
    for &pick in &picks[..n_pick] {
        match pick {
            0 => {
                // the shield's back as a platform: decks hung off it, stairs between, dwellings on the decks later
                let mut last = None;
                let n = r.int(2, 3);
                for k in 0..n {
                    let v = lerp(-0.45, 0.6, (k as f64 + r.range(0.0, 0.6)) / n as f64) * f.rs;
                    let chord = (f.rs * f.rs - v * v).max(0.0).sqrt();
                    let half = chord * r.range(0.25, 0.55);
                    let mid = r.range(-1.0, 1.0) * (chord - half) * 0.8;
                    let out = r.range(9.0, 18.0);
                    let deck = g.adapt(Job::Deck { v, mid, half, out }, Some(1), 2, "lookout and workshop decks");
                    if let Some(prev) = last {
                        g.adapt(
                            Job::Bridge { from: deck_point(&f, g, prev, 0.8), to: deck_point(&f, g, deck, 0.2), sag: 0.0 },
                            Some(deck),
                            2,
                            "stairs between the decks",
                        );
                    }
                    for _ in 0..r.int(1, 3) {
                        let c = deck_point(&f, g, deck, r.range(0.15, 0.85)) - flat(f.a) * r.range(2.0, out - 3.0);
                        g.adapt(
                            Job::Shack { c, sx: r.range(3.0, 6.0), sz: r.range(3.0, 5.0), h: r.range(2.8, 5.0), yaw: r.range(0.0, PI) },
                            Some(deck),
                            3,
                            "living",
                        );
                    }
                    last = Some(deck);
                }
                // and a catwalk from the lowest deck down to the opening
                if let Some(first) = g.find(|j| matches!(j, Job::Deck { .. })).first() {
                    g.adapt(
                        Job::Bridge { from: deck_point(&f, g, *first, 0.5), to: door + f.round(phi_o) * 1.5, sag: 1.0 },
                        Some(*first),
                        2,
                        "the decks down to the way in",
                    );
                }
            }
            1 => {
                // the bore as a passage: a walkway up from the floor and on into the bore through the dead coils
                let foot = V3::new(mouth.x, BAY, mouth.z) - flat(dir) * r.range(30.0, 60.0)
                    + flat(dir).cross(Y) * r.range(-0.5, 0.5) * br;
                let sill = mouth - Y * (br - 2.0);
                let inside = sill + dir * 260.0;
                g.adapt(Job::Bridge { from: foot, to: sill, sag: -6.0 }, Some(tunnel), 2, "a passage out to the rest of the ship");
                g.adapt(Job::Bridge { from: sill, to: inside, sag: 0.0 }, Some(tunnel), 3, "a passage out to the rest of the ship");
            }
            2 => {
                // a dead bank as a foundry: a doorway cut in and a ramp up to it
                let dead: Vec<usize> = g
                    .find(|j| matches!(j, Job::Bank { .. }))
                    .into_iter()
                    .filter(|&i| g.parts[i].state == State::Dead)
                    .collect();
                if let Some(&b) = dead.first() {
                    g.adapt(Job::Foundry, Some(b), 2, "a foundry");
                }
            }
            _ => {
                // scaffold decks pushed out from terraces towards the vehicle, dwellings on them later
                for &t in ts.iter().skip(1).take(2) {
                    let s = r.range(0.25, 0.75);
                    let sc = g.adapt(Job::Scaffold { s, reach: r.range(14.0, 30.0), w: r.range(10.0, 18.0) }, Some(t), 2, "staging and lookout");
                    let Job::Scaffold { reach, .. } = g.parts[sc].job else { unreachable!() };
                    let c = lip(&nave, g, t, s, 0.0) + scaffold_out(&nave, g, t, s) * (reach * r.range(0.3, 0.8));
                    g.adapt(
                        Job::Shack { c, sx: r.range(3.0, 6.0), sz: r.range(3.0, 5.0), h: r.range(2.8, 5.0), yaw: r.range(0.0, PI) },
                        Some(sc),
                        3,
                        "living",
                    );
                }
            }
        }
    }
}

/// A point on the inner edge of a shield deck, s across it.
pub fn deck_point(f: &VFrame, g: &Graph, deck: usize, s: f64) -> V3 {
    let Job::Deck { v, mid, half, .. } = g.parts[deck].job else { unreachable!() };
    let rho = (v * v + mid * mid).sqrt();
    let c = f.axis(f.len - f.back(rho.min(f.rs)) - 1.0) + f.w * v + f.u * (mid + half * (2.0 * s - 1.0));
    V3::new(c.x, (f.shield() + f.w * v).y, c.z)
}

/// The way out from a terrace's lip, towards the room.
pub fn scaffold_out(nave: &Nave, g: &Graph, t: usize, s: f64) -> V3 {
    let Job::Terrace { th0, th1, .. } = g.parts[t].job else { unreachable!() };
    nave.inward(lerp(th0, th1, s))
}

/// The graph as text, for reading.
pub fn notes(bay: &Bay) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for (i, p) in bay.g.parts.iter().enumerate() {
        let serves = p.serves.map(|s| format!("serves #{s}")).unwrap_or_default();
        let layer = match p.layer {
            Layer::Original if p.state == State::Working || p.state == State::Docked => "original".to_string(),
            Layer::Original => format!("original, {:?}", p.state).to_lowercase(),
            Layer::Decay => "decay".to_string(),
            Layer::Adapt(generation, used) => format!("adapt {generation}: {used}"),
        };
        let nums: Vec<String> = p.job.numbers().iter().map(|x| format!("{x:.1}")).collect();
        let _ = writeln!(out, "#{i:<3} {:<9} {serves:<11} {layer:<44} {}", p.job.role(), nums.join(" "));
    }
    out
}
