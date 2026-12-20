//! The monofilament whip in the fight (design doc: "The monofilament whip"). The line itself is sim::whip, which knows
//! nothing of the world; this is the fighter's end of it: one line per crew member who carries the whip, fed each step
//! with the hand, what the player asks, the deck under it and the parts near it as capsules, and what it hits turned
//! into harm, wear and pulls.
//!
//! - Left click lashes at the point aimed at (the part under the cursor, as the gun aims). The tip cuts: some life
//!   off, and a mark on the part it went into. A second cut on the same part takes it off (temporary first,
//!   permanent last); the cut that ends a robot slices it. The slower line only scratches.
//! - Q grabs what is aimed at; held, the line drags it towards where the player aims. What that does depends on the
//!   reel's pull against the weight: a robot whose footing the reel beats is yanked off its feet and dragged as a
//!   ragdoll, and let go of it flies on (a throw); the giant is far too heavy, so the pull only strains the limb held
//!   and dazes it, slowing it. Held round a robot the line saws the part, wearing it down. A tap snaps it towards the
//!   player.
use std::collections::BTreeMap;

use crate::arms::{HARM, How};
use crate::core::{DT, MobId, Owner, PartId};
use crate::fighter::Target;
use crate::math::{UP, V3, Z, clamp, ease, yaw_dir, yaw_dir_y, yaw_of};
use crate::mobs::MobHow;
use crate::sim::Sim;
use crate::whip::{Ask, Body, Hit, HitKind, Kit, Phase, SPARE, Whip};

/// Wear one cut puts on the part it went into, and wear a part takes before it comes off; wear a second of sawing
/// puts on.
pub const CUT_WEAR: f64 = 1.0;
pub const WEAR_LIMIT: f64 = 2.0;
pub const SAW_WEAR: f64 = 1.0;
/// The giant's weight as the line feels it (kg): no reel moves it, the pull only strains the limb.
pub const GIANT_KG: f64 = 20000.0;
/// How hard a robot's feet hold it to the deck, as a share of g: the reel must pull harder than this to yank it off
/// its feet.
pub const FOOTING: f64 = 0.5;
/// What a crack does to stop what it hits: the speed it knocks a robot back (m/s), and the daze it puts on the giant
/// (staggered past about 0.8, and it fades in about half a second).
pub const STAGGER_PUSH: f64 = 2.4;
pub const GIANT_DAZE: f64 = 0.6;
/// The least tip speed that snaps (m/s). A real tip passes the speed of sound; the sim's line is coarser and slower,
/// so the snap is heard where its tip is fastest, if it is past this.
pub const SNAP_SPEED: f64 = 40.0;
const G: f64 = 9.81;

/// Every crew member's whip: the line (None until they first carry it), what they asked for since the last step,
/// whether Q is held, and the wear the whip has put on robot parts.
#[derive(Clone, Debug, Default)]
pub struct Whips {
    pub lines: Vec<Option<Whip>>,
    pub asks: Vec<Ask>,
    pub hold: Vec<bool>,
    pub wear: BTreeMap<PartId, f64>,
    /// when each crew member's saw sparks last showed
    saw_at: Vec<f64>,
    /// whether this lash's tip has broken the sound barrier yet (the snap is heard once a lash)
    snapped: Vec<bool>,
    /// the tip's speed and place last step, to find when it is fastest
    tip_was: Vec<(f64, V3)>,
}

impl Whips {
    fn fit(&mut self, n: usize) {
        if self.lines.len() < n {
            self.lines.resize(n, None);
            self.asks.resize(n, Ask::default());
            self.hold.resize(n, false);
            self.saw_at.resize(n, 0.0);
            self.snapped.resize(n, false);
            self.tip_was.resize(n, (0.0, V3::ZERO));
        }
    }
    /// How far crew member c's swing has got: (wind-up 0..1, throw 0..1, the point aimed at, the point held).
    pub fn swing(&self, c: usize) -> Option<(f64, f64, V3, Option<V3>)> {
        let w = self.lines.get(c)?.as_ref()?;
        let (wind, lash) = w.swing();
        (wind > 0.0 || lash > 0.0).then(|| (wind, lash, w.aimed(), w.held_at()))
    }
    /// The line of crew member c while it is out (to draw and to send).
    pub fn shown(&self, c: usize) -> Option<&Whip> {
        self.lines.get(c).and_then(Option::as_ref).filter(|w| w.shown())
    }
}

/// What a capsule handed to the line stands for.
#[derive(Clone, Copy, Debug)]
enum Held {
    Mob(MobId),
    Giant,
    Loose,
}

impl Sim {
    /// The bound fighter's whip, asked to lash (attack) or grab (q) at what they aim at. Anything else is ignored.
    pub fn whip_use(&mut self, skill: &str) {
        let w = self.who;
        let at = self.whip_aim();
        self.whips.fit(w + 1);
        // in the fight: the body turns to what it lashes at, instead of looking where it runs
        let f = self.f_mut();
        f.hot = f.hot.max(1.4);
        match skill {
            "attack" => self.whips.asks[w].strike = Some(at),
            "grab" => self.whips.asks[w].grab = Some(at),
            _ => {}
        }
    }
    /// Whether the bound fighter holds Q down (the grab is kept while it is).
    pub fn whip_hold(&mut self, q: bool) {
        let w = self.who;
        self.whips.fit(w + 1);
        self.whips.hold[w] = q;
    }
    /// Where the bound fighter aims the whip: the exact point under the cursor on what it hovers, else the point on the
    /// deck under the cursor raised to chest height.
    fn whip_aim(&self) -> V3 {
        let f = self.f();
        f.point.unwrap_or_else(|| {
            let floor = self.ground_at(f.aim.x, f.aim.z, f.aim.y + 2.0);
            f.aim.set_y(floor.max(f.aim.y - 0.5) + 1.0)
        })
    }
    /// Where the line leaves the hand: the grip of what the fighter holds.
    /// Where the line comes out: the head of the grip, where the reel is.
    fn whip_hand(&self, c: usize) -> V3 {
        let s = &self.crew[c].s;
        s.p.add_scaled(Z.apply_quaternion(s.q), 0.12)
    }

    /// The body in the swing of crew member c's whip: how cocked back it is (1 at the top of the wind-up) and how
    /// far through the throw (1 with the arm out). The hand leads: it snaps through in the first part of the lash,
    /// the line rolling out after it.
    pub fn whip_body(&self, c: usize) -> Option<(f64, f64)> {
        let (wind, lash, _, held) = self.whips.swing(c)?;
        if wind > 0.0 {
            return Some((ease(wind), 0.0));
        }
        let line = self.whips.lines[c].as_ref()?;
        Some(match line.phase {
            Phase::Lash => {
                let snap = ease(clamp(lash / 0.3, 0.0, 1.0));
                (1.0 - snap, snap)
            }
            _ if held.is_some() => (0.0, 0.6),
            _ => (0.0, lash),
        })
    }

    /// Where the whip's grip wants to be: at the right hip, pointing down, at rest; up and back over the right
    /// shoulder at the top of the wind-up; out at arm's length towards the aim at the end of the throw; held out
    /// towards what the line holds, pulling.
    pub fn whip_target(&mut self) -> Target {
        let w = self.who;
        let body = self.whip_body(w);
        let swing = self.whips.swing(w);
        let torso = self.f().parts.get("torso").map(|id| (self.parts[id].p, self.parts[id].q));
        let f = self.f_mut();
        let grip_len = crate::arms::arm(f.arm).grip;
        let right = yaw_dir(f.facing - std::f64::consts::PI / 2.0);
        let sh = match torso {
            Some((tp, tq)) => tp + V3::new(-0.47, 0.56, 0.0).apply_quaternion(tq),
            None => f.pos.add_scaled(right, 0.47).set_y(1.8 + f.air - f.low),
        };
        let mut rest = f.pos.add_scaled(yaw_dir(f.facing - 0.8), 0.4);
        rest.y = 1.12 + f.air - f.low * 0.7;
        let rest_d = yaw_dir_y(f.facing - 0.3, -0.6).normalize();
        let (cock, strike) = body.unwrap_or((0.0, 0.0));
        f.cock = cock;
        let (grip, d) = match swing {
            Some((_, _, at, held)) => {
                let u = yaw_dir(yaw_of((at - f.pos).set_y(0.0)));
                let up = sh + UP.scale(0.42) - u.scale(0.22) + right.scale(0.06);
                let up_d = (u.scale(-0.55) + UP.scale(0.85)).normalize();
                let (out, out_d) = match held {
                    Some(h) => {
                        let to = (h - sh).normalize();
                        (sh + to.scale(0.5) - UP.scale(0.3), to)
                    }
                    None => (sh + u.scale(0.72) - UP.scale(0.32), (u - UP.scale(0.45)).normalize()),
                };
                // from rest up into the cock, then from the cock out; reeling in, from out back to rest
                let (mut g, mut d) = (rest.lerp(up, cock), rest_d.lerp(up_d, cock));
                if strike > 0.0 {
                    let from = if cock > 0.0 { up } else { rest };
                    let from_d = if cock > 0.0 { up_d } else { rest_d };
                    g = from.lerp(out, strike);
                    d = from_d.lerp(out_d, strike);
                }
                (g, d.normalize())
            }
            None => (rest, rest_d),
        };
        Target { grip, d, com: grip.add_scaled(d, grip_len) }
    }

    /// Every whip one step: the line moved, what it hit carried out. Lines of those who put the whip away are reeled
    /// in at once.
    pub fn step_whips(&mut self) {
        let n = self.crew.len();
        self.whips.fit(n);
        for c in 0..n {
            if self.crew[c].f.arm != "whip" {
                self.whips.lines[c] = None;
                self.whips.asks[c] = Ask::default();
                continue;
            }
            self.bind(c);
            let hand = self.whip_hand(c);
            if self.whips.lines[c].is_none() {
                self.whips.lines[c] = Some(Whip::new(Kit::default(), hand));
            }
            let floor = self.ground_at(hand.x, hand.z, hand.y);
            let reach = self.whips.lines[c].as_ref().map_or(5.0, |w| w.length()) * SPARE + 1.0;
            let (bodies, what) = self.whip_bodies(hand, reach);
            let mut ask = std::mem::take(&mut self.whips.asks[c]);
            ask.hold = self.whips.hold[c];
            ask.aim = Some(self.whip_aim());
            let Some(line) = self.whips.lines[c].as_mut() else { continue };
            line.floor = if floor > -100.0 { floor } else { hand.y - 1.3 };
            let was = line.phase;
            line.step(hand, ask, &bodies);
            let hits = line.hits.clone();
            let lashed = line.phase == Phase::Lash && was != Phase::Lash;
            let grabbing = line.grabbing();
            let (tip, fast, phase) = (line.tip(), line.tip_speed, line.phase);
            if lashed {
                self.whips.snapped[c] = false;
                self.emit("lash", ev!["p" => hand, "grab" => grabbing]);
            }
            // the crack of a whip is its tip breaking the sound barrier, hit or miss: heard where the tip was fastest
            let (was_fast, was_at) = self.whips.tip_was[c];
            self.whips.tip_was[c] = (fast, tip);
            if phase == Phase::Lash && !grabbing && !self.whips.snapped[c] && was_fast > SNAP_SPEED && fast < was_fast {
                self.whips.snapped[c] = true;
                self.emit("snap", ev!["p" => was_at, "s" => was_fast]);
            }
            for h in hits {
                if let Some(&(_, held)) = what.iter().find(|(id, _)| id.0 == h.on) {
                    self.whip_hit(c, &h, PartId(h.on), held, &bodies);
                }
            }
        }
    }

    /// The parts near the hand, as capsules round their cubes, and what each stands for: robots' parts (a robot
    /// weighs its parts together), the giant's (too heavy to move), loose pieces (their own weight).
    fn whip_bodies(&self, hand: V3, reach: f64) -> (Vec<Body>, Vec<(PartId, Held)>) {
        let mut bodies = Vec::new();
        let mut what = Vec::new();
        let mut robot_kg: BTreeMap<MobId, f64> = BTreeMap::new();
        for (id, p) in self.parts.iter() {
            if p.gone || p.owner == Owner::F || !p.on {
                continue;
            }
            let mid = p.mid();
            if mid.distance_to(hand) > reach + p.rad {
                continue;
            }
            let (held, enemy, mass) = match p.owner {
                Owner::Z => {
                    let Some(z) = p.z else { continue };
                    let kg = *robot_kg.entry(z).or_insert_with(|| self.mobs.get(z).parts.ids().iter().map(|&q| self.parts[q].mass).sum::<f64>().max(40.0));
                    (Held::Mob(z), self.mobs.get(z).alive, kg)
                }
                Owner::M => {
                    if !p.attached && p.limb.is_some() {
                        (Held::Loose, false, p.mass.max(1.0))
                    } else {
                        (Held::Giant, self.monster.alive, GIANT_KG)
                    }
                }
                Owner::D => (Held::Loose, false, p.mass.max(1.0)),
                Owner::F => continue,
            };
            // the capsule along the longest side of its cubes, as thick as the thicker of the other two
            let (half, m) = (p.b.half, p.b.mid);
            let k = (0..3).max_by(|&a, &b| half[a].total_cmp(&half[b])).unwrap_or(1);
            let r = (0..3).filter(|&j| j != k).map(|j| half[j]).fold(0.0, f64::max).max(0.03);
            let len = (half[k] - r).max(0.0);
            let mut e = [0.0; 3];
            e[k] = 1.0;
            let ax = V3::from_array(e);
            let c = V3::from_array(m);
            bodies.push(Body {
                id: id.0,
                a: p.world(c - ax.scale(len)),
                b: p.world(c + ax.scale(len)),
                r,
                enemy,
                thin: false,
                mass,
            });
            what.push((id, held));
        }
        (bodies, what)
    }

    /// One thing the line did to one part.
    fn whip_hit(&mut self, c: usize, h: &Hit, part: PartId, held: Held, bodies: &[Body]) {
        let thin = self.whips.lines[c].as_ref().map_or(1.0, |w| w.kit.thin);
        let dir = (h.at - self.whip_hand(c)).normalize();
        match h.kind {
            HitKind::Cut => {
                self.emit("crack", ev!["p" => h.at, "n" => h.n, "s" => h.amount, "what" => held.name()]);
                self.whip_harm(part, held, HARM::LASH * thin, CUT_WEAR * thin, h.at, dir);
                self.whip_stagger(held, dir);
            }
            HitKind::Scratch => {
                self.emit("scratch", ev!["p" => h.at, "n" => h.n]);
                if let Held::Mob(z) = held {
                    self.hurt_mob(z, HARM::LASH * 0.1, MobHow::new("blunt", h.at, dir, 0.1));
                }
            }
            HitKind::Grab => self.emit("wrap", ev!["p" => h.at, "n" => h.n, "what" => held.name()]),
            HitKind::Saw => {
                if self.time - self.whips.saw_at[c] > 0.12 {
                    self.whips.saw_at[c] = self.time;
                    self.emit("saw", ev!["p" => h.at, "n" => h.n]);
                }
                self.whip_harm(part, held, HARM::SAW * h.amount, SAW_WEAR * h.amount, h.at, dir);
            }
            HitKind::Pull => self.whip_pull(part, held, h, bodies),
            HitKind::Free | HitKind::Sever => {
                let v = self.parts[part].rb.map_or(V3::ZERO, |rb| V3::from(self.world.bodies[rb].linvel()));
                let speed = v.length();
                self.emit("unwrap", ev!["p" => h.at, "s" => speed, "what" => held.name()]);
            }
        }
    }

    /// Harm and wear on one part. A robot's part worn past WEAR_LIMIT comes off (its head ends it); the cut that empties
    /// a robot slices it along the lash.
    /// The crack stops what it hits: a robot on its feet flinches back out of whatever it was doing and is knocked a
    /// step away; the giant is dazed a little, so a crack and another blow stagger it.
    fn whip_stagger(&mut self, held: Held, dir: V3) {
        match held {
            Held::Mob(z) => {
                let m = self.mobs.get(z);
                if !m.alive || m.rag || m.crawl {
                    return;
                }
                let root = m.root;
                self.mob_set(z, "recoil");
                let m = self.mobs.get_mut(z);
                m.jerk = 1.0;
                m.grab = 0.0;
                let push = dir.set_y(0.0).normalize().scale(crate::mobs::ROBOT_KG * STAGGER_PUSH);
                self.world.bodies[root].apply_impulse(push.r(), true);
            }
            Held::Giant => self.monster.daze += GIANT_DAZE,
            Held::Loose => {}
        }
    }

    fn whip_harm(&mut self, part: PartId, held: Held, harm: f64, wear: f64, at: V3, dir: V3) {
        match held {
            Held::Mob(z) => {
                if !self.mobs.get(z).alive {
                    return;
                }
                let worn = {
                    let w = self.whips.wear.entry(part).or_insert(0.0);
                    *w += wear;
                    *w
                };
                // the harm, with no part named, so the blow itself never takes a limb
                self.hurt_mob(z, harm, MobHow::new("cut", at, dir, 0.2));
                if !self.mobs.get(z).alive || worn < WEAR_LIMIT {
                    return;
                }
                let role = self.parts[part].role.clone();
                if self.mobs.get(z).parts.get(&role) != Some(part) {
                    return;
                }
                self.whips.wear.remove(&part);
                if role == "head" {
                    self.kill_mob(z, MobHow::new("cut", at, dir, 0.2));
                } else {
                    self.sever_mob(z, &role, dir);
                    self.emit("worn", ev!["p" => at]);
                }
            }
            Held::Giant => self.hurt(
                harm,
                How {
                    kind: "cut",
                    at,
                    dir,
                    over: false,
                    size: 0.2,
                },
            ),
            Held::Loose => {}
        }
    }

    /// The line pulls on what it holds. A robot standing is yanked off its feet once the reel beats its footing, and
    /// dragged as a ragdoll; the giant's limb only strains, and the giant is dazed by it; a loose piece is dragged.
    fn whip_pull(&mut self, part: PartId, held: Held, h: &Hit, bodies: &[Body]) {
        let kg = bodies.iter().find(|b| b.id == part.0).map_or(1.0, |b| b.mass);
        match held {
            Held::Mob(z) => {
                let (alive, rag) = (self.mobs.get(z).alive, self.mobs.get(z).rag);
                if alive && !rag {
                    if h.amount > FOOTING * G {
                        let v = h.n.set_y(0.0).scale(2.5) + UP.scale(1.2);
                        self.knock_mob(z, v);
                        self.emit("yank", ev!["p" => h.at]);
                    }
                    // too heavy to pull over: its feet hold it (no robot is that heavy yet)
                    return;
                }
                if let Some(rb) = self.parts[part].rb {
                    let j = h.n.scale(h.amount * kg * DT);
                    self.world.bodies[rb].apply_impulse_at_point(j.r(), h.at.r(), true);
                }
            }
            Held::Giant => {
                // the limb gives a little, the giant staggers under the strain
                if let Some(rb) = self.parts[part].rb {
                    let j = h.n.scale(h.force * DT);
                    self.world.bodies[rb].apply_impulse_at_point(j.r(), h.at.r(), true);
                }
                self.monster.daze += 0.5 * DT * h.force / 3000.0;
            }
            Held::Loose => {
                if let Some(rb) = self.parts[part].rb {
                    let j = h.n.scale(h.amount * kg * DT);
                    self.world.bodies[rb].apply_impulse_at_point(j.r(), h.at.r(), true);
                }
            }
        }
    }
}

impl Held {
    fn name(self) -> &'static str {
        match self {
            Held::Mob(_) => "robot",
            Held::Giant => "giant",
            Held::Loose => "debris",
        }
    }
}
