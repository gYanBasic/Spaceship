//! The walkable bay: every floor a fighter can stand on, derived from the parts (the balcony, the terraces, the
//! freight ramps between them, the robots' catwalks and decks, the bridge and the opening into the vehicle, the
//! nave's floor), and the solids made from them.
//!
//! A walk is a strip: a centre line on its top surface and, at every point, how far it reaches to the left and the
//! right of travel. The solids are thin boxes along it, one a segment; the renderer draws the same strips, so what is
//! drawn is what is stood on. Rails run along the edges a fall would be silly from, with gaps where another walk
//! joins.
//!
//! The freight ramps run along the wall in lanes (a lane is a distance from the wall). The grey-box only joined their
//! ends; here each ramp leaves its terrace at the terrace's end, keeps a gradient the fighter can walk (`MAX_SLOPE`,
//! steeper flights drawn as stairs) and, where the terraces are too close for that, runs past the lower terrace above
//! it, turns on a landing and comes back on the next lane out (a switchback). Each ramp takes the first lane that
//! keeps head room over and under everything already placed.

use super::*;

/// The steepest walkable gradient (rise over run): flights past `STAIRS` are drawn as stairs.
pub const MAX_SLOPE: f64 = 0.4;
pub const STAIRS: f64 = 0.22;
/// Head room a walk keeps over another.
const HEAD: f64 = 3.6;
/// A freight ramp's half width, and a catwalk's.
const RAMP_W: f64 = 2.6;
const CATWALK_W: f64 = 1.6;
/// The lanes ramps run in: their centre's distance from the wall.
const LANES: [f64; 4] = [4.0, 10.2, 16.4, 22.6];
/// How thick the solids of a walk are.
const SLAB: f64 = 0.6;
/// How high the rails stand.
pub const RAIL: f64 = 1.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkKind {
    /// the control balcony's gallery
    Balcony,
    Terrace,
    /// a freight ramp (original)
    Ramp,
    /// where a switchback turns
    Landing,
    /// the robots' catwalks and bridges (adaptation)
    Catwalk,
    /// decks the robots pushed out from the terraces (adaptation)
    Scaffold,
    /// the threshold of the cut opening and the deck inside the vehicle (adaptation)
    Inside,
    /// the nave's floor
    Floor,
}

impl WalkKind {
    pub fn name(self) -> &'static str {
        match self {
            WalkKind::Balcony => "balcony",
            WalkKind::Terrace => "terrace",
            WalkKind::Ramp => "ramp",
            WalkKind::Landing => "landing",
            WalkKind::Catwalk => "catwalk",
            WalkKind::Scaffold => "scaffold",
            WalkKind::Inside => "inside",
            WalkKind::Floor => "floor",
        }
    }
    /// built by the robots
    pub fn adapted(self) -> bool {
        matches!(self, WalkKind::Catwalk | WalkKind::Scaffold | WalkKind::Inside)
    }
}

/// A walkable strip: its centre line on the top surface, and at each point how far it reaches to its left (`hi`) and
/// right (`lo`, negative) of travel, along the level left of travel.
#[derive(Clone, Debug)]
pub struct Walk {
    pub kind: WalkKind,
    /// the part it is the floor of, if one
    pub part: Option<usize>,
    pub pts: Vec<V3>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    /// rails: runs of points at floor level along the edges a fall is beyond
    pub rails: Vec<Vec<V3>>,
}

impl Walk {
    fn new(kind: WalkKind, part: Option<usize>, pts: Vec<V3>, lo: Vec<f64>, hi: Vec<f64>) -> Walk {
        Walk { kind, part, pts, lo, hi, rails: Vec::new() }
    }
    fn even(kind: WalkKind, part: Option<usize>, pts: Vec<V3>, half: f64) -> Walk {
        let n = pts.len();
        Walk::new(kind, part, pts, vec![-half; n], vec![half; n])
    }
    /// The level left of travel at point i.
    pub fn left(&self, i: usize) -> V3 {
        let n = self.pts.len();
        let d = self.pts[(i + 1).min(n - 1)] - self.pts[i.saturating_sub(1)];
        Y.cross(flat(d)).normalize()
    }
    /// The edge point at i: side 0 right (lo), 1 left (hi).
    pub fn edge(&self, i: usize, side: usize) -> V3 {
        self.pts[i] + self.left(i) * if side == 0 { self.lo[i] } else { self.hi[i] }
    }
    /// How steep it is between points i and i + 1 (rise over run, signed).
    pub fn grade(&self, i: usize) -> f64 {
        let d = self.pts[i + 1] - self.pts[i];
        d.y / d.x.hypot(d.z).max(1e-6)
    }
    pub fn length(&self) -> f64 {
        self.pts.windows(2).map(|w| w[0].distance_to(w[1])).sum()
    }
    /// The height of its top at a plan point, if the point is on it.
    pub fn top_at(&self, p: V3) -> Option<f64> {
        for i in 0..self.pts.len() - 1 {
            let (a, b) = (self.pts[i], self.pts[i + 1]);
            let ab = V3::new(b.x - a.x, 0.0, b.z - a.z);
            let l2 = ab.length_sq();
            if l2 < 1e-9 {
                continue;
            }
            let t = V3::new(p.x - a.x, 0.0, p.z - a.z).dot(ab) / l2;
            if !(-1e-3..=1.0 + 1e-3).contains(&t) {
                continue;
            }
            let t = t.clamp(0.0, 1.0);
            let q = a.lerp(b, t);
            let left = Y.cross(ab.normalize());
            let off = V3::new(p.x - q.x, 0.0, p.z - q.z);
            let u = off.dot(left);
            let (lo, hi) = (lerp(self.lo[i], self.lo[i + 1], t), lerp(self.hi[i], self.hi[i + 1], t));
            if u >= lo - 0.01 && u <= hi + 0.01 {
                return Some(q.y);
            }
        }
        None
    }
}

// ------------------------------------------------------------------------------------------------- along the wall

/// Distance along the wall (at its foot) by angle, so ramps can be laid out in metres.
struct Wall {
    nave: Nave,
    /// (theta, metres) every quarter degree from -180 to 180
    table: Vec<(f64, f64)>,
}

impl Wall {
    fn new(nave: Nave) -> Wall {
        let mut table = vec![(-180.0, 0.0)];
        let mut m = 0.0;
        let mut th = -180.0;
        while th < 180.0 {
            let a = nave.at(th, 1.0, 0.0);
            let b = nave.at(th + 0.25, 1.0, 0.0);
            m += a.distance_to(b);
            th += 0.25;
            table.push((th, m));
        }
        Wall { nave, table }
    }
    fn m(&self, th: f64) -> f64 {
        let th = (th + 180.0).rem_euclid(360.0) - 180.0;
        let i = (((th + 180.0) / 0.25).floor() as usize).min(self.table.len() - 2);
        let (a, b) = (self.table[i], self.table[i + 1]);
        lerp(a.1, b.1, (th - a.0) / (b.0 - a.0))
    }
    fn th(&self, m: f64) -> f64 {
        let i = self.table.partition_point(|e| e.1 < m).clamp(1, self.table.len() - 1);
        let (a, b) = (self.table[i - 1], self.table[i]);
        lerp(a.0, b.0, ((m - a.1) / (b.1 - a.1).max(1e-9)).clamp(0.0, 1.0))
    }
    /// The lane point m along the wall, d from it, at height y.
    fn at(&self, m: f64, d: f64, y: f64) -> V3 {
        self.nave.inset(self.th(m), d, y)
    }
}

/// A terrace (or the balcony) as the ramps see it: its stretch of wall in metres, its height, its width by s.
#[derive(Clone, Copy, Debug)]
struct Shelf {
    part: usize,
    m0: f64,
    m1: f64,
    y: f64,
    depth: f64,
    balcony: bool,
}

impl Shelf {
    fn width(&self, m: f64) -> f64 {
        let s = ((m - self.m0) / (self.m1 - self.m0)).clamp(0.0, 1.0);
        if self.balcony { balcony_w(s) } else { terrace_w(s, self.depth) }
    }
}

/// The balcony gallery's depth by s.
pub fn balcony_w(s: f64) -> f64 {
    lobe(s, 6.0, 17.0, 0.45, 8.0)
}

/// The balcony's half length along the wall.
pub const BALCONY_HALF: f64 = 34.0;

fn shelf(bay: &Bay, wall: &Wall, part: usize) -> Shelf {
    match bay.g.parts[part].job {
        Job::Terrace { th0, th1, y, depth } => {
            Shelf { part, m0: wall.m(th0), m1: wall.m(th1), y, depth, balcony: false }
        }
        Job::Balcony { th, y } => {
            let m = wall.m(th);
            Shelf { part, m0: m - BALCONY_HALF, m1: m + BALCONY_HALF, y, depth: 17.0, balcony: true }
        }
        _ => unreachable!(),
    }
}

// ------------------------------------------------------------------------------------------------- the walks

/// Every walk of the bay: its floors, ramps, catwalks and the way into the vehicle; and the freight ramps that found
/// no lane with head room, which are the ones that collapsed.
pub fn walks(bay: &Bay) -> (Vec<Walk>, Vec<usize>) {
    let wall = Wall::new(bay.nave);
    let g = &bay.g;
    let mut out: Vec<Walk> = Vec::new();
    let mut fallen = Vec::new();

    // the balcony and the terraces: strips along the wall, reaching out by their width
    let shelves: Vec<Shelf> =
        std::iter::once(bay.balcony).chain(bay.terraces.iter().copied()).map(|p| shelf(bay, &wall, p)).collect();
    for sh in &shelves {
        let n = ((sh.m1 - sh.m0) / 3.0).ceil().max(8.0) as usize;
        let mut pts = Vec::new();
        let (mut lo, mut hi) = (Vec::new(), Vec::new());
        for k in 0..=n {
            let m = lerp(sh.m0, sh.m1, k as f64 / n as f64);
            pts.push(wall.at(m, 0.3, sh.y));
            // going up in theta the wall is on the left: the shelf reaches right, into the room
            lo.push(-sh.width(m));
            hi.push(0.0);
        }
        let kind = if sh.balcony { WalkKind::Balcony } else { WalkKind::Terrace };
        let w = Walk::new(kind, Some(sh.part), pts, lo, hi);
        out.push(w);
    }

    // the freight ramps (original), and the robots' catwalk from the balcony down to their settlement
    let mut ramps: Vec<(usize, usize, Option<usize>, bool)> = Vec::new();
    for i in g.find(|j| matches!(j, Job::Ramp { .. })) {
        let Job::Ramp { from, to } = g.parts[i].job else { unreachable!() };
        let near = |p: V3| {
            shelves
                .iter()
                .min_by(|a, b| {
                    let d = |s: &Shelf| (s.y - p.y).abs() + (wall.m(bay.nave.theta(p)) - (s.m0 + s.m1) * 0.5).abs() * 0.01;
                    d(a).partial_cmp(&d(b)).unwrap()
                })
                .unwrap()
                .part
        };
        ramps.push((near(from), near(to), Some(i), false));
    }
    // the highest terrace below the balcony (where the robots settled first): they hung a catwalk down to it
    let below = bay
        .terraces
        .iter()
        .copied()
        .filter(|&t| shelves.iter().find(|s| s.part == t).unwrap().y < shelves[0].y)
        .max_by(|&a, &b| {
            let y = |t: usize| shelves.iter().find(|s| s.part == t).unwrap().y;
            y(a).partial_cmp(&y(b)).unwrap()
        });
    if let Some(t) = below {
        ramps.push((bay.balcony, t, None, true));
    }
    // the catwalk first: the route matters most; then the ramps in order
    ramps.sort_by_key(|r| !r.3);
    for (a, b, part, adapt) in ramps {
        let (sa, sb) = (shelves.iter().find(|s| s.part == a).unwrap(), shelves.iter().find(|s| s.part == b).unwrap());
        // the lanes both shelves are wide enough for; the robots' catwalk hangs as far out as it can
        let half = if adapt { CATWALK_W } else { RAMP_W };
        let wide = |s: &Shelf| (0..=20).map(|k| s.width(lerp(s.m0, s.m1, k as f64 / 20.0))).fold(0.0, f64::max);
        let mut lanes: Vec<f64> =
            LANES.iter().copied().filter(|l| l + half + 0.3 <= wide(sa).min(wide(sb))).collect();
        if lanes.is_empty() {
            lanes.push(LANES[0]);
        }
        if adapt {
            lanes.reverse();
        }
        let mut placed = None;
        for &lane in &lanes {
            let cand = ramp(&wall, sa, sb, lane, part, adapt);
            if cand.iter().all(|(w, joins)| clear(w, &out, joins)) {
                placed = Some(cand);
                break;
            }
        }
        // no lane is clear: a freight ramp that could not keep its head room is the one that came down (decay)
        match placed {
            Some(cand) => out.extend(cand.into_iter().map(|(w, _)| w)),
            None => fallen.extend(part),
        }
    }

    // the scaffold decks the robots pushed out from the terraces' lips
    for i in g.find(|j| matches!(j, Job::Scaffold { .. })) {
        let Job::Scaffold { s, reach, w } = g.parts[i].job else { unreachable!() };
        let t = g.parts[i].serves.unwrap();
        let lp = bay.lip(t, s, 0.6);
        let outv = recipe::scaffold_out(&bay.nave, g, t, s);
        let pts = vec![lp, lp + outv * (reach * 0.5), lp + outv * reach];
        let wk = Walk::even(WalkKind::Scaffold, Some(i), pts, w * 0.5);
        out.push(wk);
    }

    // the way into the vehicle: the bridge from the terrace's lip to the cut opening, a threshold, a deck inside
    if let Some(door) = door(bay) {
        let b = g.find(|j| matches!(j, Job::Bridge { .. }))[0];
        let Job::Bridge { from, sag, .. } = g.parts[b].job else { unreachable!() };
        let _ = from;
        let t = bay
            .terraces
            .iter()
            .copied()
            .min_by(|&x, &y| {
                let d = |t: usize| (shelves.iter().find(|s| s.part == t).unwrap().y - from.y).abs();
                d(x).partial_cmp(&d(y)).unwrap()
            })
            .unwrap();
        // it leaves from the lip where the terrace is wide (its ends are where the ramps leave), nearest the door
        let lip_at = |q: f64| bay.lip(t, q, 1.0);
        let s_best = (0..=12)
            .map(|k| lerp(0.25, 0.75, k as f64 / 12.0))
            .min_by(|&x, &y| plan_dist(lip_at(x), door.sill).partial_cmp(&plan_dist(lip_at(y), door.sill)).unwrap())
            .unwrap();
        let from = lip_at(s_best);
        let th = bay.nave.theta(from);
        let sh = shelves.iter().find(|s| s.part == t).unwrap();
        let back = bay.nave.inward(th) * -(sh.width(wall.m(th)) * 0.3).min(6.0);
        let start = from + back;
        let end = door.sill + door.out * 2.0;
        // level over the terrace to just past its lip, then a hanging span, its sag kept to what the fighter can walk
        let edge = from + bay.nave.inward(th) * 3.5;
        let span0 = edge.set_y(from.y);
        let run = plan_dist(span0, end);
        let base = (end.y - span0.y) / run;
        let sag = sag.min(((MAX_SLOPE * 0.8 - base.abs()) * run / 4.0).max(0.0));
        let n = (run / 2.5).ceil() as usize;
        let mut pts = vec![start, from];
        pts.extend((0..=n).map(|k| {
            let s = k as f64 / n as f64;
            span0.lerp(end, s) - Y * (4.0 * sag * s * (1.0 - s))
        }));
        let wk = Walk::even(WalkKind::Catwalk, Some(b), pts, CATWALK_W);
        out.push(wk);
        // the threshold through the opening, and the deck the robots laid inside
        let pts = vec![end, door.sill, door.sill - door.out * door.deep];
        let wk = Walk::even(WalkKind::Inside, Some(door.part), pts, door.half);
        out.push(wk);
    }

    // the nave's floor: everything that falls ends here
    let r = bay.nave.ra.max(bay.nave.rb) + 20.0;
    let floor = Walk::new(
        WalkKind::Floor,
        None,
        vec![V3::new(-r, BAY, 0.0), V3::new(r, BAY, 0.0)],
        vec![-r, -r],
        vec![r, r],
    );
    out.push(floor);

    // rails along every edge with a fall beyond it: not where another floor carries on at the same height, not
    // along the wall
    let rails: Vec<Vec<Vec<V3>>> = (0..out.len()).map(|i| rails_of(&out, i)).collect();
    for (w, r) in out.iter_mut().zip(rails) {
        w.rails = r;
    }
    (out, fallen)
}

/// The rails of walk i: its outline (the wall side of a shelf left out), sampled every metre or so, in runs where a
/// step beyond the edge would find no floor at its height.
fn rails_of(walks: &[Walk], i: usize) -> Vec<Vec<V3>> {
    let w = &walks[i];
    if w.kind == WalkKind::Floor {
        return Vec::new();
    }
    let shelf = matches!(w.kind, WalkKind::Terrace | WalkKind::Balcony);
    let n = w.pts.len();
    // the outline, each edge with its outward direction: the right edge, the far end, the left edge back, the start
    // (from, to, outward, whether the rail breaks before it: a shelf has no rail along its wall, so its start cap is
    // a run of its own)
    let mut edges: Vec<(V3, V3, V3, bool)> = Vec::new();
    let right: Vec<V3> = (0..n).map(|k| w.edge(k, 0)).collect();
    let left: Vec<V3> = (0..n).map(|k| w.edge(k, 1)).collect();
    let fwd = |k: usize| flat(w.pts[(k + 1).min(n - 1)] - w.pts[k.saturating_sub(1)]);
    for k in 0..n - 1 {
        edges.push((right[k], right[k + 1], -w.left(k), false));
    }
    edges.push((right[n - 1], left[n - 1], fwd(n - 1), false));
    if !shelf {
        for k in (0..n - 1).rev() {
            edges.push((left[k + 1], left[k], w.left(k), false));
        }
    }
    edges.push((left[0], right[0], -fwd(0), shelf));
    let floor_beyond = |p: V3, out: V3| {
        let q = p + out * 0.7;
        walks.iter().enumerate().any(|(j, o)| {
            j != i && o.kind != WalkKind::Floor && o.top_at(q).is_some_and(|y| (y - p.y).abs() < 0.7)
                || j != i && o.kind != WalkKind::Floor && o.top_at(p + out * 0.1).is_some_and(|y| (y - p.y).abs() < 0.7)
        })
    };
    let mut runs: Vec<Vec<V3>> = Vec::new();
    let mut cur: Vec<V3> = Vec::new();
    for (a, b, out, brk) in edges {
        if brk {
            if cur.len() > 1 {
                runs.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        let m = (a.distance_to(b) / 1.0).ceil().max(1.0) as usize;
        for k in 0..m {
            let p = a.lerp(b, k as f64 / m as f64);
            if floor_beyond(p, out) {
                if cur.len() > 1 {
                    runs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            } else {
                cur.push(p);
            }
        }
    }
    if let Some(&last) = cur.last() {
        let end = right[0];
        if !floor_beyond(end, -fwd(0)) && last.distance_to(end) > 1e-6 {
            cur.push(end);
        }
    }
    if cur.len() > 1 {
        runs.push(cur);
    }
    runs
}

/// A ramp from shelf a to shelf b in a lane: it leaves a at the end facing b, keeps to `MAX_SLOPE` (or less), and
/// arrives on b's near end; where the gradient would be too steep it runs on over b, turns on a landing beyond b's
/// far end, and comes back one lane further out onto b's far end. Each walk comes with the shelves it may touch.
fn ramp(wall: &Wall, a: &Shelf, b: &Shelf, lane: f64, part: Option<usize>, adapt: bool) -> Vec<(Walk, Vec<usize>)> {
    let kind = if adapt { WalkKind::Catwalk } else { WalkKind::Ramp };
    let half = if adapt { CATWALK_W } else { RAMP_W };
    let dir = if (b.m0 + b.m1) > (a.m0 + a.m1) { 1.0 } else { -1.0 };
    // the point near a shelf's end (toward `toward`) where it is wide enough for a lane
    let inset_end = |s: &Shelf, toward: f64, l: f64| {
        let end = if toward > 0.0 { s.m1 } else { s.m0 };
        let mut m = end;
        while (m - end).abs() < (s.m1 - s.m0) * 0.5 && s.width(m) < l + half + 0.3 {
            m -= toward * 0.5;
        }
        m
    };
    let plan = |m0: f64, m1: f64, l: f64| -> Vec<V3> {
        let n = ((m1 - m0).abs() / 3.0).ceil().max(1.0) as usize;
        (0..=n).map(|k| wall.at(lerp(m0, m1, k as f64 / n as f64), l, 0.0)).collect()
    };
    let hlen = |p: &[V3]| p.windows(2).map(|w| plan_dist(w[0], w[1])).sum::<f64>();
    // y along a plan path from y0 to y1, evenly by length
    let graded = |p: Vec<V3>, y0: f64, y1: f64| -> Vec<V3> {
        let total = hlen(&p).max(1e-6);
        let mut acc = 0.0;
        let mut out = Vec::with_capacity(p.len());
        for i in 0..p.len() {
            if i > 0 {
                acc += plan_dist(p[i - 1], p[i]);
            }
            out.push(p[i].set_y(lerp(y0, y1, acc / total)));
        }
        out
    };
    let join = |mut x: Vec<V3>, y: Vec<V3>| {
        x.extend(y.into_iter().skip(1));
        x
    };
    let m_a = inset_end(a, dir, lane);
    let a_end = if dir > 0.0 { a.m1 } else { a.m0 };
    let m_leave = a_end + dir * 2.0;
    let near_b = if dir > 0.0 { b.m0 } else { b.m1 };
    let far_b = if dir > 0.0 { b.m1 } else { b.m0 };
    let drop = a.y - b.y;
    let lead_in = graded(plan(m_a, m_leave, lane), a.y, a.y);
    let run = plan(m_leave, near_b - dir * 2.0, lane);
    if drop.abs() / hlen(&run).max(1.0) <= MAX_SLOPE {
        let m_land = inset_end(b, -dir, lane);
        let lead_out = graded(plan(near_b - dir * 2.0, m_land, lane), b.y, b.y);
        let (n_in, n_out) = (lead_in.len() - 1, lead_out.len() - 1);
        let pts = join(join(lead_in, graded(run, a.y, b.y)), lead_out);
        let _ = (n_in, n_out);
        return vec![(Walk::even(kind, part, pts, half), vec![a.part, b.part])];
    }
    // a switchback: on past b's far end by x, a landing, back one lane out
    let lane2 = lane + 2.0 * half + 1.2;
    let m_in = inset_end(b, dir, lane2);
    let mut x = 10.0;
    loop {
        let m_turn = far_b + dir * x;
        let lw = half + 0.6;
        let run1 = plan(m_leave, m_turn - dir * lw, lane);
        let run2 = plan(m_turn - dir * lw, far_b + dir * 2.0, lane2);
        let (l1, l2) = (hlen(&run1), hlen(&run2));
        let grade = drop / (l1 + l2);
        let y_turn = a.y - grade * l1;
        // over b's far end, the first flight must keep head room
        let over = a.y - grade * hlen(&plan(m_leave, far_b + dir * 3.0, lane));
        if (grade.abs() > MAX_SLOPE || (drop > 0.0 && over < b.y + HEAD + 0.6)) && x < 400.0 {
            x += 3.0;
            continue;
        }
        let n_in = lead_in.len() - 1;
        let _ = n_in;
        let f1 = Walk::even(kind, part, join(lead_in, graded(run1, a.y, y_turn)), half);
        let mid = (lane + lane2) * 0.5;
        let pts = vec![wall.at(m_turn - dir * lw, mid, y_turn), wall.at(m_turn + dir * lw, mid, y_turn)];
        let land = Walk::even(WalkKind::Landing, part, pts, (lane2 - lane) * 0.5 + half);
        let lead_out = graded(plan(far_b + dir * 2.0, m_in, lane2), b.y, b.y);
        let n_out = lead_out.len() - 1;
        let _ = n_out;
        let f2 = Walk::even(kind, part, join(graded(run2, y_turn, b.y), lead_out), half);
        return vec![(f1, vec![a.part]), (land, vec![]), (f2, vec![b.part])];
    }
}

/// Whether a candidate walk keeps head room over and under every placed walk (but the shelves it joins, and the
/// floor).
fn clear(w: &Walk, placed: &[Walk], joins: &[usize]) -> bool {
    for i in 0..w.pts.len() {
        for side in [-1.0, 0.0, 1.0] {
            let p = w.pts[i] + w.left(i) * (side * (w.hi[i] - 0.3));
            for o in placed {
                if o.kind == WalkKind::Floor || o.part.is_some_and(|q| joins.contains(&q)) {
                    continue;
                }
                if let Some(y) = o.top_at(p)
                    && (y - p.y).abs() < HEAD
                {
                    return false;
                }
            }
        }
    }
    true
}

/// The cut opening into the habitat: its threshold (level, at the foot of the cut), the way out of it (level),
/// its half width and how deep the deck inside reaches.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub part: usize,
    pub sill: V3,
    /// level, out of the vehicle
    pub out: V3,
    /// the cut's middle on the hull
    pub at: V3,
    pub half: f64,
    pub high: f64,
    pub deep: f64,
}

pub fn door(bay: &Bay) -> Option<Door> {
    let g = &bay.g;
    let i = bay.first(|j| matches!(j, Job::Opening { .. }))?;
    let Job::Opening { d, phi, .. } = g.parts[i].job else { unreachable!() };
    let f = bay.frame();
    let at = f.surface(d, phi, 0.0);
    let out = flat(f.round(phi));
    // the threshold sits at the cut's foot, a little out from the hull
    let sill = at - Y * 2.6 + out * 0.6;
    Some(Door { part: i, sill, out, at, half: 2.6, high: 5.4, deep: 11.0 })
}

// ------------------------------------------------------------------------------------------------- solids

/// One thin box under every segment of every walk, and one along every run of rail.
pub fn solids(bay: &Bay) -> Vec<super::super::Solid> {
    use super::super::Solid;
    let mut out = Vec::new();
    let o = bay.origin;
    let mut boxed = |a: V3, b: V3, left: V3, lo: f64, hi: f64, th: f64, kind: &'static str, up: f64| {
        // a box from a to b (its top's centre line), reaching lo..hi to the left, th thick, standing up by `up`
        let d = b - a;
        let len = d.length();
        if len < 1e-6 {
            return;
        }
        let x = d / len;
        let z0 = left - x * left.dot(x);
        let z = z0.normalize();
        let y = z.cross(x).normalize();
        let y = if y.y < 0.0 { -y } else { y };
        let z = x.cross(y);
        let mid = (a + b) * 0.5 + left * ((lo + hi) * 0.5) + y * (up - th * 0.5);
        let q = crate::math::Q4::from_basis(x, y, z).to_array();
        out.push(Solid {
            c: (mid + o).to_array(),
            h: [len * 0.5 + 0.05, th * 0.5, (hi - lo) * 0.5],
            q,
            kind,
        });
    };
    for w in &bay.walks {
        let kind = w.kind.name();
        if w.kind == WalkKind::Floor {
            let r = w.hi[0];
            boxed(V3::new(-r, BAY, 0.0), V3::new(r, BAY, 0.0), V3::new(0.0, 0.0, -1.0), -r, r, 2.0, kind, 0.0);
            continue;
        }
        for i in 0..w.pts.len() - 1 {
            let l = (w.left(i) + w.left(i + 1)).normalize();
            let lo = (w.lo[i] + w.lo[i + 1]) * 0.5;
            let hi = (w.hi[i] + w.hi[i + 1]) * 0.5;
            boxed(w.pts[i], w.pts[i + 1], l, lo, hi, SLAB, kind, 0.0);
        }
        for run in &w.rails {
            for seg in run.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                let side = Y.cross(flat(b - a)).normalize();
                boxed(a, b.set_y(a.y), side, -0.1, 0.1, RAIL, "rail", RAIL);
            }
        }
    }
    out
}

/// The way through the bay a fighter takes: from the balcony, down the robots' catwalk to their settlement, down the
/// freight ramps terrace by terrace, over the bridge and in through the cut opening. Points to walk through, in order
/// (bay frame), every few metres.
pub fn route(bay: &Bay) -> Vec<V3> {
    let walks = &bay.walks;
    let door = door(bay);
    // the chain of walks from the balcony: each next walk starts where the last left off (by its first point, or its
    // last, walked backwards), or on the shelf the last arrived on
    let mut path = vec![start_point(bay)];
    let mut at = path[0];
    let mut used = vec![false; walks.len()];
    let target = door.map(|d| d.sill - d.out * (d.deep - 2.0)).unwrap_or(at);
    for _ in 0..60 {
        if plan_dist(at, target) < 1.0 && (at.y - target.y).abs() < 0.5 {
            break;
        }
        // the walks that leave from here (their first or last point level with where we are, near), not shelves and
        // not the floor; the one that ends nearest the target, preferring going down
        let mut best: Option<(f64, usize, bool)> = None;
        for (i, w) in walks.iter().enumerate() {
            if used[i] || matches!(w.kind, WalkKind::Floor | WalkKind::Terrace | WalkKind::Balcony | WalkKind::Scaffold) {
                continue;
            }
            for rev in [false, true] {
                let (s, e) = if rev { (*w.pts.last().unwrap(), w.pts[0]) } else { (w.pts[0], *w.pts.last().unwrap()) };
                if (s.y - at.y).abs() > 0.6 || !reachable(walks, at, s) {
                    continue;
                }
                let score = (e.y - target.y).abs() + plan_dist(e, target) * 0.05 + if e.y > at.y + 0.5 { 500.0 } else { 0.0 };
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, i, rev));
                }
            }
        }
        let Some((_, i, rev)) = best else { break };
        used[i] = true;
        let w = &walks[i];
        let mut pts = w.pts.clone();
        if rev {
            pts.reverse();
        }
        // across the shelf to the walk's start, along the wall
        let s = pts[0];
        path.extend(across(bay, at, s));
        path.extend(pts.iter().copied());
        at = *pts.last().unwrap();
    }
    path
}

/// Whether two points at one height are on the same shelf (or the same point).
fn reachable(walks: &[Walk], a: V3, b: V3) -> bool {
    if a.distance_to(b) < 1.5 {
        return true;
    }
    walks.iter().filter(|w| matches!(w.kind, WalkKind::Terrace | WalkKind::Balcony | WalkKind::Landing)).any(|w| {
        w.top_at(a).is_some_and(|y| (y - a.y).abs() < 0.3) && w.top_at(b).is_some_and(|y| (y - b.y).abs() < 0.3)
    })
}

/// Points across a shelf from a to b, staying on it: straight if the line between them is all on the shelf, else
/// along the shelf's middle.
fn across(bay: &Bay, a: V3, b: V3) -> Vec<V3> {
    let n = (plan_dist(a, b) / 3.0).ceil().max(1.0) as usize;
    let line: Vec<V3> = (1..=n).map(|k| a.lerp(b, k as f64 / n as f64)).collect();
    let on = |p: V3| bay.walks.iter().any(|w| w.kind != WalkKind::Floor && w.top_at(p).is_some_and(|y| (y - p.y).abs() < 0.3));
    if line.iter().all(|&p| on(p)) {
        return line;
    }
    let Some(sh) = bay.walks.iter().find(|w| {
        matches!(w.kind, WalkKind::Terrace | WalkKind::Balcony | WalkKind::Landing)
            && w.top_at(a).is_some_and(|y| (y - a.y).abs() < 0.3)
            && w.top_at(b).is_some_and(|y| (y - b.y).abs() < 0.3)
    }) else {
        return line;
    };
    let nearest = |p: V3| (0..sh.pts.len()).min_by(|&i, &j| plan_dist(sh.pts[i], p).partial_cmp(&plan_dist(sh.pts[j], p)).unwrap()).unwrap();
    let (ia, ib) = (nearest(a), nearest(b));
    let mid = |k: usize| sh.pts[k] + sh.left(k) * ((sh.lo[k] + sh.hi[k]) * 0.5);
    let mut out = Vec::new();
    if ia <= ib {
        out.extend((ia..=ib).map(mid));
    } else {
        out.extend((ib..=ia).rev().map(mid));
    }
    out.push(b);
    out
}

/// Where the fighter starts: on the balcony's gallery, in its middle, back from the lip.
pub fn start_point(bay: &Bay) -> V3 {
    let Job::Balcony { th, y } = bay.g.parts[bay.balcony].job else { unreachable!() };
    bay.nave.inset(th, 9.0, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn print_bay() {
        let b = Bay::build(SEED);
        println!("{}", recipe::notes(&b));
        for w in &b.walks {
            let steep = (0..w.pts.len() - 1).map(|i| w.grade(i).abs()).fold(0.0, f64::max);
            println!(
                "{:<9} part {:?} {} pts, {:.0} m, from {:.1?} to {:.1?}, steepest {steep:.2}, rails {:?}",
                w.kind.name(),
                w.part,
                w.pts.len(),
                w.length(),
                w.pts[0],
                w.pts.last().unwrap(),
                w.rails.iter().map(|r| r.len()).collect::<Vec<_>>()
            );
            for r in &w.rails {
                println!("    rail {:.1?} .. {:.1?}", r[0], r.last().unwrap());
            }
        }
        let r = route(&b);
        for p in &r {
            println!("  {:.1} {:.1} {:.1}", p.x, p.y, p.z);
        }
        println!("route: {} points, {:.0} m, ends {:.1?}", r.len(), r.windows(2).map(|w| w[0].distance_to(w[1])).sum::<f64>(), r.last());
        println!("door {:?}", door(&b));
    }
}
