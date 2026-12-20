//! The envoy's body as a tree of parts joined at couplings, growing from the core in the chest (design doc:
//! Progression 2 "Size, shape and look", 5 "Fitting"; Technical "Bodies and animation").
//!
//! The tree is the body. A body plan is only a preset: which couplings exist, where they sit, and which of today's
//! pose slots (the fighter's procedural pose, `pose_fighter`) each node drives. The biped is the first plan; nothing
//! here counts limbs or assumes two arms, so other plans only add presets.
//!
//! Every gap in the tree holds nano-matter (`Fill::Liquid`): a weak stand-in that does the part's job badly but
//! rebuilds itself. A real part (`Fill::Part`) beats it at its job, never heals, and can be knocked off.
//!
//! Size classes: small 1.2 m, medium 1.8 m (today's robots, and what every voxel model was drawn at), large 2.6 m,
//! huge 3.5 m. A part may hang on a part at most one class smaller; the frame carries `Tune::oversized_max` such
//! oversized couplings. All the numbers that decide the feel are in `Tune`.

/// Height of each size class (m).
pub const CLASS_H: [f64; 4] = [1.2, 1.8, 2.6, 3.5];
pub const CLASS_NAME: [&str; 4] = ["small", "medium", "large", "huge"];
/// The class every voxel model in the game was drawn at (robots, the fighter): scale 1.
pub const MADE: usize = 1;
/// A grid filled with nano-matter carries this as its skin, so the view draws it as liquid.
pub const NANO: &str = "nano";

/// A part of this class drawn from a model made at MADE: how much bigger or smaller.
pub fn scale_of(class: usize) -> f64 {
    CLASS_H[class] / CLASS_H[MADE]
}

/// Every number that decides how size and grafting feel, in one place.
#[derive(Clone, Debug)]
pub struct Tune {
    /// the frame's size class at the start (0 small)
    pub start_class: usize,
    /// pose slots that start as nano-matter gaps
    pub start_gaps: Vec<&'static str>,

    /// strength of a nano-matter stand-in against a small builders' part (1)
    pub liquid_strength: f64,
    /// the envoy's own parts at the start: strength and durability (hits before it comes off)
    pub own_strength: f64,
    pub own_durability: f64,
    /// a zombie robot's part as it was on its old owner, for a small part (medium is one class up)
    pub robot_strength: f64,
    pub robot_durability: f64,
    /// each class up multiplies a part's strength and durability by these
    pub class_strength: f64,
    pub class_durability: f64,
    /// nano-matter soaks into a grafted part: it works better and lasts longer on you than on its old owner
    pub graft_strength: f64,
    pub graft_durability: f64,

    /// seconds of grafting, open to hits
    pub graft_time: f64,
    /// how close (m) a loose part must be to take it
    pub pick_range: f64,
    /// game speed while the construction screen is open
    pub choose_speed: f64,

    /// how many parts one class above the frame it carries
    pub oversized_max: usize,
    /// turning speed with an oversized part (per oversized part)
    pub oversized_turn: f64,
    /// extra power drawn by each oversized part (store per second)
    pub oversized_draw: f64,
    /// chance per hit taken that an oversized part's improvised coupling lets go
    pub oversized_pop: f64,
    /// how far the body leans toward an oversized arm's side
    pub oversized_lean: f64,
    /// hip drop (m, at medium size) over the heavy or short side in each step: the lopsided gait
    pub limp: f64,

    /// durability a hit takes from the part it lands on
    pub hit_wear: f64,
    /// the power store: refill per second, cost of each blow, what each part and gap draws per second
    pub power_regen: f64,
    pub swing_cost: f64,
    pub part_draw: f64,
    pub liquid_draw: f64,
    /// below this much stored power the arms weaken
    pub low_power: f64,
    /// walking and running speed on a nano-matter leg
    pub liquid_leg_speed: f64,

    /// loose parts lie this long (s), and no more than this many at once
    pub loot_keep: f64,
    pub loot_max: usize,

    /// the builds a part can come in: the first is the plain one every robot and the envoy are made of; the test
    /// racks drop the rest
    pub builds: Vec<Build>,
    /// a worn part (test rack) starts with this much of its durability
    pub worn: f64,
}

/// A part's build: its shape and what that shape does, against the plain part of its kind and class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// "" for the plain build
    pub name: &'static str,
    /// how much longer along the limb (reach, stride), and thicker across it
    pub len: f64,
    pub girth: f64,
    /// strength, durability and power draw, as multiples of the plain part's
    pub strength: f64,
    pub durability: f64,
    pub draw: f64,
    /// how fast the body turns with it on (a heavy part swings round slowly)
    pub turn: f64,
}

impl Build {
    pub const PLAIN: Build = Build {
        name: "",
        len: 1.0,
        girth: 1.0,
        strength: 1.0,
        durability: 1.0,
        draw: 1.0,
        turn: 1.0,
    };
    /// The grid stretch for a segment of this kind: along the limb (y for arms and legs, z for a foot), and across.
    pub fn form(&self, kind: &str) -> [f64; 3] {
        let (l, g) = (self.len, self.girth);
        match kind {
            "foot" => [g, g.sqrt(), l],
            "uarm" | "farm" | "thigh" | "shin" => [g, l, g],
            _ => [g, 1.0, g],
        }
    }
}

impl Default for Tune {
    fn default() -> Tune {
        Tune {
            start_class: 0,
            start_gaps: vec!["farmR", "shinL"],
            liquid_strength: 0.5,
            own_strength: 1.0,
            own_durability: 8.0,
            robot_strength: 0.85,
            robot_durability: 4.0,
            class_strength: 1.5,
            class_durability: 1.35,
            graft_strength: 1.15,
            graft_durability: 1.3,
            graft_time: 3.0,
            pick_range: 1.7,
            choose_speed: 0.25,
            oversized_max: 1,
            oversized_turn: 0.6,
            oversized_draw: 0.1,
            oversized_pop: 0.2,
            oversized_lean: 0.12,
            limp: 0.06,
            hit_wear: 1.0,
            power_regen: 0.3,
            swing_cost: 0.12,
            part_draw: 0.004,
            liquid_draw: 0.012,
            low_power: 0.3,
            liquid_leg_speed: 0.82,
            loot_keep: 60.0,
            loot_max: 8,
            builds: vec![
                Build::PLAIN,
                // long and thin: reach, but fragile and hungry
                Build { name: "long", len: 1.3, girth: 0.8, strength: 0.85, durability: 0.75, draw: 1.3, turn: 0.97 },
                // armour plate over the frame: strong and tough, heavy to swing round, draws a lot
                Build { name: "plated", len: 1.0, girth: 1.4, strength: 1.3, durability: 1.8, draw: 1.6, turn: 0.86 },
                // a bare strut: light and cheap to run, weak, breaks easily
                Build { name: "strut", len: 1.05, girth: 0.6, strength: 0.7, durability: 0.5, draw: 0.5, turn: 1.04 },
                // short and stocky: less reach, a little stronger
                Build { name: "stub", len: 0.75, girth: 1.2, strength: 1.15, durability: 1.3, draw: 0.9, turn: 1.0 },
            ],
            worn: 0.25,
        }
    }
}

/// Who made a part (rarity is who made it; only two makers in the prototype).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    /// the builders' parts the envoy started with
    Envoy,
    /// salvaged from a zombie robot
    Robot,
}

/// One real part in the tree, or loose on the floor.
#[derive(Clone, Debug)]
pub struct Piece {
    pub class: usize,
    pub maker: Maker,
    pub strength: f64,
    pub hp: f64,
    pub hp_max: f64,
    /// fitted by nano-matter in the field (gets the graft boosts once)
    pub grafted: bool,
    pub build: Build,
}

impl Piece {
    pub fn own(t: &Tune, class: usize) -> Piece {
        let up = class as i32 - t.start_class as i32;
        let hp = t.own_durability * t.class_durability.powi(up);
        Piece {
            class,
            maker: Maker::Envoy,
            strength: t.own_strength * t.class_strength.powi(up),
            hp,
            hp_max: hp,
            grafted: false,
            build: Build::PLAIN,
        }
    }
    /// A zombie's part, as it was on the robot.
    pub fn robot(t: &Tune, class: usize) -> Piece {
        let hp = t.robot_durability * t.class_durability.powi(class as i32);
        Piece {
            class,
            maker: Maker::Robot,
            strength: t.robot_strength * t.class_strength.powi(class as i32),
            hp,
            hp_max: hp,
            grafted: false,
            build: Build::PLAIN,
        }
    }
    /// The same part in another build.
    pub fn built(mut self, b: Build) -> Piece {
        self.strength *= b.strength / self.build.strength;
        let k = b.durability / self.build.durability;
        self.hp_max *= k;
        self.hp *= k;
        self.build = b;
        self
    }
    /// Nano-matter soaks in: stronger and tougher, once.
    pub fn graft(&mut self, t: &Tune) {
        if self.grafted {
            return;
        }
        self.grafted = true;
        self.strength *= t.graft_strength;
        let k = t.graft_durability;
        self.hp_max *= k;
        self.hp *= k;
    }
}

#[derive(Clone, Debug)]
pub enum Fill {
    /// nano-matter: weak, never lost
    Liquid,
    Part(Piece),
}

/// What a chain of segments does (the doc's "limbs with jobs"). The part decides its job, the job how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Core,
    Arm,
    Leg,
}

/// One coupling and what is in it.
#[derive(Clone, Debug)]
pub struct Node {
    /// the shape of part that couples here: torso, pelvis, head, uarm, farm, thigh, shin, foot
    pub kind: &'static str,
    pub job: Job,
    pub parent: Option<usize>,
    /// +1 left, -1 right, 0 on the middle line (front view: the player's left is the screen's right)
    pub side: f64,
    /// the coupling's place in a front view of the plan, metres at medium size (x to the body's left, y up)
    pub at: [f64; 2],
    /// the pose slot of the current plan this node drives
    pub slot: &'static str,
    pub fill: Fill,
}

/// A whole body: the tree, its frame class, and the state of field grafting.
#[derive(Clone, Debug)]
pub struct Body {
    pub plan: &'static str,
    pub class: usize,
    pub nodes: Vec<Node>,
    /// the power store, 0..1
    pub power: f64,
    /// the loose part whose construction screen is open
    pub choosing: Option<u32>,
    /// a graft under way
    pub graft: Option<Grafting>,
    /// the body's own part ids last applied (a reset makes new ones)
    pub applied: Option<crate::core::PartId>,
    /// what the fighter had done when last looked at: blows struck, robot hits taken
    pub seen_stamp: u32,
    pub seen_hits: u32,
    /// the latest thing worth saying, and when
    pub note: Option<(String, f64)>,
}

#[derive(Clone, Debug)]
pub struct Grafting {
    /// the nodes being filled, top first, each with its piece
    pub into: Vec<(usize, Piece)>,
    pub t: f64,
    pub dur: f64,
}

/// A part on the floor that came off whole: one or more segments still joined (an arm from the elbow down, a leg
/// from the knee down...). The sim part ids are loose debris until taken.
#[derive(Clone, Debug)]
pub struct Loot {
    pub id: u32,
    /// (kind, the side it came from, the loose part, its state), top segment first
    pub pieces: Vec<(&'static str, f64, crate::core::PartId, Piece)>,
    pub t: f64,
    /// from a test rack: lies until the next rack replaces it
    pub rack: bool,
}

impl Loot {
    pub fn name(&self) -> String {
        let p = &self.pieces[0];
        let what = match self.pieces[0].0 {
            "uarm" => "arm",
            "farm" => "forearm",
            "thigh" => "leg",
            "shin" => "shin",
            "foot" => "foot",
            k => k,
        };
        let who = match p.3.maker {
            Maker::Robot => "robot",
            Maker::Envoy => "envoy",
        };
        let worn = if p.3.hp < p.3.hp_max * 0.5 { "worn " } else { "" };
        let build = if p.3.build.name.is_empty() {
            String::new()
        } else {
            format!("{} ", p.3.build.name)
        };
        // a chain of mixed builds or sizes says so
        let mixed = if self.pieces.iter().any(|q| q.3.build != p.3.build || q.3.class != p.3.class) {
            " (mixed)"
        } else {
            ""
        };
        format!("{worn}{} {who} {build}{what}{mixed}", CLASS_NAME[p.3.class])
    }
}

/// Every body in the game, the loose parts, and the tuning.
#[derive(Clone, Debug, Default)]
pub struct Bodies {
    /// by crew index; None: a fighter without a part tree (today's fighter, unchanged)
    pub of: Vec<Option<Body>>,
    pub loot: Vec<Loot>,
    pub tune: Tune,
    pub next: u32,
    /// how many test racks have been dropped (they take turns)
    pub rack: usize,
}

impl Bodies {
    pub fn get(&self, w: usize) -> Option<&Body> {
        self.of.get(w).and_then(|b| b.as_ref())
    }
    pub fn get_mut(&mut self, w: usize) -> Option<&mut Body> {
        self.of.get_mut(w).and_then(|b| b.as_mut())
    }
}

/// The kind of segment a pose slot or robot part name stands for, and its side: "farmR" -> ("farm", -1).
pub fn kind_of(slot: &str) -> (&'static str, f64) {
    let side = if slot.ends_with('L') {
        1.0
    } else if slot.ends_with('R') {
        -1.0
    } else {
        0.0
    };
    let base = slot.trim_end_matches(['L', 'R']);
    let k = ["torso", "pelvis", "head", "uarm", "farm", "thigh", "shin", "foot"]
        .into_iter()
        .find(|k| *k == base)
        .unwrap_or("torso");
    (k, side)
}

impl Body {
    /// The biped plan: torso (with the core) at the root; head, two arms and the pelvis on it; two legs on the
    /// pelvis. Every part the envoy's own, small, except the gaps.
    pub fn biped(t: &Tune) -> Body {
        let mut nodes: Vec<Node> = Vec::new();
        let mut add = |kind: &'static str, job, parent, side: f64, at: [f64; 2], slot: &'static str| {
            nodes.push(Node {
                kind,
                job,
                parent,
                side,
                at,
                slot,
                fill: if t.start_gaps.contains(&slot) {
                    Fill::Liquid
                } else {
                    Fill::Part(Piece::own(t, t.start_class))
                },
            });
            nodes.len() - 1
        };
        let torso = add("torso", Job::Core, None, 0.0, [0.0, 1.45], "torso");
        add("head", Job::Core, Some(torso), 0.0, [0.0, 1.98], "head");
        let pelvis = add("pelvis", Job::Core, Some(torso), 0.0, [0.0, 1.02], "pelvis");
        for (s, n) in [(1.0, "L"), (-1.0, "R")] {
            let (u, f, th, sh, ft) = if n == "L" {
                ("uarmL", "farmL", "thighL", "shinL", "footL")
            } else {
                ("uarmR", "farmR", "thighR", "shinR", "footR")
            };
            let ua = add("uarm", Job::Arm, Some(torso), s, [s * 0.47, 1.62], u);
            add("farm", Job::Arm, Some(ua), s, [s * 0.6, 1.17], f);
            let tg = add("thigh", Job::Leg, Some(pelvis), s, [s * 0.15, 0.96], th);
            let sn = add("shin", Job::Leg, Some(tg), s, [s * 0.17, 0.5], sh);
            add("foot", Job::Leg, Some(sn), s, [s * 0.19, 0.08], ft);
        }
        Body {
            plan: "biped",
            class: t.start_class,
            nodes,
            power: 1.0,
            choosing: None,
            graft: None,
            applied: None,
            seen_stamp: 0,
            seen_hits: 0,
            note: None,
        }
    }

    pub fn size(&self) -> f64 {
        scale_of(self.class)
    }
    pub fn slot(&self, slot: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.slot == slot)
    }
    pub fn children(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter(move |(_, n)| n.parent == Some(i))
            .map(|(j, _)| j)
    }
    /// The class a node works at: its part's, or the frame's for nano-matter.
    pub fn class_at(&self, i: usize) -> usize {
        match &self.nodes[i].fill {
            Fill::Part(p) => p.class,
            Fill::Liquid => self.class,
        }
    }
    /// How big the node's part is drawn and posed, against a medium model.
    pub fn scale(&self, i: usize) -> f64 {
        scale_of(self.class_at(i))
    }
    /// Scale of the node in a pose slot (1 if the plan has no such slot).
    pub fn slot_scale(&self, slot: &str) -> f64 {
        self.slot(slot).map_or(1.0, |i| self.scale(i))
    }
    /// The node's build (nano-matter takes the plain shape).
    pub fn build(&self, i: usize) -> Build {
        match &self.nodes[i].fill {
            Fill::Part(p) => p.build,
            Fill::Liquid => Build::PLAIN,
        }
    }
    /// How long the node's segment is against a medium plain one: its size and its build.
    pub fn len(&self, i: usize) -> f64 {
        let b = self.build(i);
        if b.len == 1.0 { self.scale(i) } else { self.scale(i) * b.len }
    }
    /// Length of the node in a pose slot (1 if the plan has no such slot).
    pub fn slot_len(&self, slot: &str) -> f64 {
        self.slot(slot).map_or(1.0, |i| self.len(i))
    }
    /// The power the parts draw per second.
    pub fn draw(&self, t: &Tune) -> f64 {
        let mut draw = 0.0;
        for (i, nd) in self.nodes.iter().enumerate() {
            draw += match &nd.fill {
                Fill::Liquid => t.liquid_draw,
                Fill::Part(p) => t.part_draw * p.build.draw,
            };
            if self.oversized(i) {
                draw += t.oversized_draw;
            }
        }
        draw
    }
    /// How fast the body turns, 1 as built: slower with each oversized part and each heavy build.
    pub fn turn(&self, t: &Tune) -> f64 {
        let mut k = t.oversized_turn.powi(self.n_oversized() as i32);
        for i in 0..self.nodes.len() {
            let b = self.build(i);
            if b.turn != 1.0 {
                k *= b.turn;
            }
        }
        k
    }
    /// A part one class above what it hangs on, on an improvised coupling.
    pub fn oversized(&self, i: usize) -> bool {
        let parent = self.nodes[i].parent.map_or(self.class, |p| self.class_at(p));
        self.class_at(i) > parent
    }
    pub fn n_oversized(&self) -> usize {
        (0..self.nodes.len()).filter(|&i| self.oversized(i)).count()
    }
    pub fn strength(&self, i: usize, t: &Tune) -> f64 {
        match &self.nodes[i].fill {
            Fill::Part(p) => p.strength,
            Fill::Liquid => t.liquid_strength,
        }
    }
    /// The whole chain from a node outward, top first.
    pub fn chain(&self, i: usize) -> Vec<usize> {
        let mut out = vec![i];
        let mut k = 0;
        while k < out.len() {
            let n = out[k];
            out.extend(self.children(n));
            k += 1;
        }
        out
    }

    /// Where a loose part could go, node by node: the nodes it would fill, or why it will not couple there. Only
    /// nodes of the same kind as its top segment are asked; the rest of the chain fills the node's own children of
    /// the matching kinds.
    pub fn fits(&self, loot: &Loot, t: &Tune) -> Vec<(usize, Result<Vec<usize>, String>)> {
        let mut out = Vec::new();
        let top = loot.pieces[0].0;
        for (i, n) in self.nodes.iter().enumerate() {
            if n.kind != top {
                continue;
            }
            let mut into = vec![i];
            let mut at = i;
            for &(k, _, _, _) in &loot.pieces[1..] {
                match self.children(at).find(|&c| self.nodes[c].kind == k) {
                    Some(c) => {
                        into.push(c);
                        at = c;
                    }
                    None => break,
                }
            }
            // the body after the graft, to judge sizes on
            let mut after = self.clone();
            for (j, &node) in into.iter().enumerate() {
                after.nodes[node].fill = Fill::Part(loot.pieces[j].3.clone());
            }
            let parent = n.parent.map_or(self.class, |p| self.class_at(p));
            let class = loot.pieces[0].3.class;
            // anywhere in the body after it, a part two classes above what it hangs on (inside a mixed chain, or
            // what already hangs below the node)
            let jump = (0..after.nodes.len()).find_map(|j| {
                let up = after.nodes[j].parent.map_or(after.class, |p| after.class_at(p));
                let c = after.class_at(j);
                (c > up + 1).then_some((c, up))
            });
            let why = if let Some((c, up)) = jump {
                Some(format!(
                    "{} part on a {} coupling: two classes bigger will not couple",
                    CLASS_NAME[c], CLASS_NAME[up]
                ))
            } else if class + 1 < parent {
                Some("too small to carry what hangs on it".into())
            } else if after.n_oversized() > t.oversized_max {
                Some(format!(
                    "your frame carries {} oversized part{}",
                    t.oversized_max,
                    if t.oversized_max == 1 { "" } else { "s" }
                ))
            } else {
                None
            };
            out.push((i, why.map_or(Ok(into), Err)));
        }
        out
    }
}

/// What a body does, summed from its parts: for the construction screen's before and after.
#[derive(Clone, Copy, Debug)]
pub struct Effects {
    /// each arm's strength, left then right (sword arm right)
    pub arm: [f64; 2],
    /// each arm's and leg's length against a medium one
    pub reach: [f64; 2],
    pub leg: [f64; 2],
    pub oversized: usize,
    /// turning speed (1 as built)
    pub turn: f64,
    /// power drawn per second by the parts
    pub draw: f64,
}

impl Body {
    pub fn effects(&self, t: &Tune) -> Effects {
        let s = |slot: &str| self.slot(slot).map_or(1.0, |i| self.strength(i, t));
        let k = |slot: &str| self.slot_len(slot);
        let n = self.n_oversized();
        let draw = self.draw(t);
        Effects {
            arm: [0.4 * s("uarmL") + 0.6 * s("farmL"), 0.4 * s("uarmR") + 0.6 * s("farmR")],
            reach: [
                (0.47 * k("uarmL") + 0.6 * k("farmL")) / 1.07,
                (0.47 * k("uarmR") + 0.6 * k("farmR")) / 1.07,
            ],
            leg: [
                (0.47 * k("thighL") + 0.5 * k("shinL")) / 0.97,
                (0.47 * k("thighR") + 0.5 * k("shinR")) / 0.97,
            ],
            oversized: n,
            turn: self.turn(t),
            draw,
        }
    }
    /// The body as it would be with a loose part grafted into these nodes (as `fits` gave them).
    pub fn with(&self, loot: &Loot, into: &[usize], t: &Tune) -> Body {
        let mut b = self.clone();
        for (j, &node) in into.iter().enumerate() {
            let mut p = loot.pieces[j].3.clone();
            p.graft(t);
            b.nodes[node].fill = Fill::Part(p);
        }
        b
    }
}
