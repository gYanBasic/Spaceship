//! The envoy's body as a tree of parts joined at couplings, growing from the core in the chest (design doc:
//! Progression 2 "Size, shape and look", 5 "Fitting"; Technical "Bodies and animation").
//!
//! The tree is the body. Four types of bot, chosen at the start (`TYPES`): upright (a pelvis and two legs), tracked
//! (a track base and two treads), spider (a hub and six legs) and flyer (a slim, bug-like walker, thin in the arm and
//! leg, a head covered in sensor lenses, and a small jet pack carrying four jump jets), each with a torso, head and two
//! arms. The flyer is built smaller than the others (`Tune::flyer_size`). It walks with its jets tucked down, and takes
//! off and really flies: up, down and about, the jets drawing power the whole time it is up, the more the faster it
//! goes; as the store runs out it sinks, and empty it drops. Each type has
//! its own gear: a part couples only where its own kind goes, on a bot of the type it was made for (`Piece::bot`).
//! Only heads and the internals are made for any type.
//!
//! Internals sit inside the torso (`Job::Inner`): a power plant, which sets how fast the power store refills, and
//! batteries, which set how much it holds. A torso has room for one battery per size class from small (one) up;
//! sockets past its room are closed (`Body::open`). An internal never sits in a torso smaller than itself, is not
//! drawn, and only comes out when something replaces it.
//!
//! Enemy robots are trees too (`Body::robot`, when `Cfg::mixed_robots` is on): scrap robots are haphazardly patched
//! together, a part here and there a size bigger or smaller or in another build; soldiers and heavies wear a full
//! proper set; cutters are quick, and carry a cutting laser for a right forearm (crate::cutter). Whatever a robot is
//! made of is what it fights with and what comes off it.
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
    /// pose slots that start as nano-matter gaps, by bot type
    pub start_gaps: Vec<(&'static str, Vec<&'static str>)>,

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
    /// the power store: refill per second from a plain small power plant, what a plain small battery holds (1 is
    /// the whole bar of a small bot), cost of each blow, what each part and gap draws per second
    pub power_regen: f64,
    pub cell_store: f64,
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

    /// a torso or hips takes this many times as long to graft (the core moves, or the whole underside)
    pub core_graft: f64,
    /// on a track base: walking speed and turning, against legs
    pub track_speed: f64,
    pub track_turn: f64,
    /// on a spider hub: walking speed and turning, against two legs
    pub spider_speed: f64,
    pub spider_turn: f64,
    /// the flyer is built this much smaller than the other types, class for class
    pub flyer_size: f64,
    /// a flyer: flying speed and turning, against two legs
    pub flyer_speed: f64,
    pub flyer_turn: f64,
    /// a flyer's climb and drop (m/s), how fast it sinks with no lift, how high over the floor it can go (m)
    pub flyer_climb: f64,
    pub flyer_sink: f64,
    pub flyer_top: f64,
    /// how hard it speeds up and brakes in the air (m/s², flat and up-down), and how quickly it answers the keys
    /// (lower drifts more, like a racing drone)
    pub flyer_accel: f64,
    pub flyer_accel_y: f64,
    pub flyer_answer: f64,
    /// how long the jets take to swing out for flight or tuck in when it lands (s)
    pub jet_swing: f64,
    /// the jets' power draw: to hover in place (all four), and more for each metre a second of speed
    pub lift_hover: f64,
    pub lift_move: f64,
    /// how much a nano-matter jet lifts, against a real one
    pub liquid_lift: f64,

    /// enemy robots (Cfg::mixed_robots): how often each rank comes, and the chance each part of a scrap robot is
    /// another size or build than its frame
    pub robot_ranks: Vec<(&'static str, f64)>,
    pub scrap_odd: f64,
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
            "tread" => [g, g.sqrt(), l],
            "jet" => [g, l, g],
            "uarm" | "farm" | "thigh" | "shin" | "sleg" | "stip" => [g, l, g],
            _ => [g, 1.0, g],
        }
    }
}

impl Default for Tune {
    fn default() -> Tune {
        Tune {
            start_class: 0,
            start_gaps: vec![
                ("upright", vec!["farmR", "shinL"]),
                ("tracked", vec!["farmR", "treadL"]),
                ("spider", vec!["farmR", "stipL1", "slegR3"]),
                ("flyer", vec!["farmR", "jetL2"]),
            ],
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
            cell_store: 1.0,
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
            core_graft: 2.0,
            track_speed: 1.3,
            track_turn: 0.65,
            spider_speed: 0.95,
            spider_turn: 1.3,
            flyer_size: 0.85,
            flyer_speed: 1.15,
            flyer_turn: 1.4,
            flyer_climb: 4.0,
            flyer_sink: 2.5,
            flyer_top: 6.0,
            flyer_accel: 26.0,
            flyer_accel_y: 30.0,
            flyer_answer: 5.0,
            jet_swing: 0.2,
            lift_hover: 0.1,
            lift_move: 0.04,
            liquid_lift: 0.7,
            robot_ranks: vec![("scrap", 0.6), ("soldier", 0.3), ("heavy", 0.1), ("cutter", 0.25)],
            scrap_odd: 0.45,
        }
    }
}

impl Tune {
    /// How big a type of bot is built, against the class heights (1 but for the flyer).
    pub fn type_size(&self, bot: &str) -> f64 {
        if bot == "flyer" { self.flyer_size } else { 1.0 }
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
    /// the type of bot it was made for (TYPES); "" for any (heads)
    pub bot: &'static str,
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
            bot: "",
        }
    }
    /// The same part, made for this type of bot ("" any). A head is made for any type, whatever it came off.
    pub fn of(mut self, bot: &'static str, kind: &str) -> Piece {
        self.bot = if shared(kind) { "" } else { bot };
        self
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
            bot: "",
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
    /// inside the torso: the power plant and batteries
    Inner,
}

/// One coupling and what is in it.
#[derive(Clone, Debug)]
pub struct Node {
    /// the kind of part that couples here (KINDS)
    pub kind: &'static str,
    /// which one of its kind on the parent: "", "L", "R", "L1".."R3" (a spider's legs, front to back)
    pub sfx: &'static str,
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
    /// how big this type is built, against the class heights (Tune::type_size)
    pub k: f64,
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
    /// a flyer's jets: 0 tucked in to walk, 1 swung out to fly
    pub jets: f64,
    /// where each spider foot stands or is stepping to (posed by crate::plans)
    pub feet: Vec<(&'static str, Foot)>,
}

/// A foot of a many-legged body: planted where it is, or stepping from one place to another.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub p: crate::math::V3,
    pub from: crate::math::V3,
    pub to: crate::math::V3,
    /// 0..1 through a step; 1 planted
    pub t: f64,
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
        let what = what_of(self.pieces[0].0);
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
        let bot = if p.3.bot.is_empty() { String::new() } else { format!("{} ", p.3.bot) };
        format!("{worn}{} {bot}{who} {build}{what}{mixed}", CLASS_NAME[p.3.class])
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
    /// labels the last rack laid on the floor: where, and what they say
    pub signs: Vec<(crate::math::V3, String)>,
    /// the type of bot a new body starts as (TYPES)
    pub start_type: &'static str,
}

impl Bodies {
    pub fn get(&self, w: usize) -> Option<&Body> {
        self.of.get(w).and_then(|b| b.as_ref())
    }
    pub fn get_mut(&mut self, w: usize) -> Option<&mut Body> {
        self.of.get_mut(w).and_then(|b| b.as_mut())
    }
}

/// Every part kind there is.
pub const KINDS: [&str; 16] = [
    "torso", "pelvis", "hub", "tracks", "head", "uarm", "farm", "thigh", "shin", "foot", "sleg", "stip", "tread", "jet",
    "plant", "cell",
];

/// The bot types, and the hips that make each.
pub const TYPES: [(&str, &str); 4] = [("upright", "pelvis"), ("tracked", "tracks"), ("spider", "hub"), ("flyer", "pelvis")];

/// Every pose slot any type has: the upright's thirteen (the fighter's parts as the JS named them), a spider's six
/// legs of two segments, two treads, a flyer's four jets, and the internals.
pub const SLOTS: [&str; 36] = [
    "pelvis", "torso", "head", "uarmL", "uarmR", "farmL", "farmR", "thighL", "thighR", "shinL", "shinR", "footL", "footR",
    "slegL1", "slegL2", "slegL3", "slegR1", "slegR2", "slegR3", "stipL1", "stipL2", "stipL3", "stipR1", "stipR2",
    "stipR3", "treadL", "treadR", "jetL1", "jetL2", "jetR1", "jetR2", "plant", "cell1", "cell2", "cell3", "cell4",
];

/// What a part is called on screen.
pub fn what_of(kind: &str) -> &'static str {
    match kind {
        "torso" => "torso",
        "pelvis" => "hips",
        "hub" => "spider hub",
        "tracks" => "track base",
        "jet" => "jump jet",
        "head" => "head",
        "uarm" => "arm",
        "farm" => "forearm",
        "thigh" => "leg",
        "shin" => "shin",
        "foot" => "foot",
        "sleg" => "spider leg",
        "stip" => "spider shin",
        "tread" => "tread",
        "plant" => "power plant",
        "cell" => "battery",
        _ => "part",
    }
}

/// What a kind of part was made to do.
pub fn job_of(kind: &str) -> Job {
    match kind {
        "uarm" | "farm" => Job::Arm,
        "thigh" | "shin" | "foot" | "sleg" | "stip" | "tread" | "jet" => Job::Leg,
        "plant" | "cell" => Job::Inner,
        _ => Job::Core,
    }
}

/// What every type of bot can take: parts made for no one type.
pub fn shared(kind: &str) -> bool {
    matches!(kind, "head" | "plant" | "cell")
}

/// The pose slot of a part of this kind in this place (any hips drive the pelvis slot).
pub fn slot_of(kind: &str, sfx: &str) -> &'static str {
    let base = match kind {
        "hub" | "tracks" => "pelvis",
        k => k,
    };
    let name = format!("{base}{sfx}");
    SLOTS.iter().copied().find(|s| *s == name).unwrap_or_else(|| panic!("no slot {name}"))
}

fn side_of(sfx: &str) -> f64 {
    if sfx.starts_with('L') {
        1.0
    } else if sfx.starts_with('R') {
        -1.0
    } else {
        0.0
    }
}

/// One coupling a part carries: the kind of part made for it, which one, and where it sits on a front view of the
/// body (metres at medium size, x to the body's left, y up).
#[derive(Clone, Copy, Debug)]
pub struct Coupling {
    pub kind: &'static str,
    pub sfx: &'static str,
    pub at: [f64; 2],
}

/// The couplings a part of this kind carries, in this place (`sfx` is its own: an upper arm's forearm is on the
/// same side), on a bot of this type (TYPES).
pub fn couplings(kind: &str, sfx: &'static str, plan: &str) -> Vec<Coupling> {
    let c = |kind, sfx, x: f64, y: f64| Coupling { kind, sfx, at: [x, y] };
    let s = side_of(sfx);
    let hips = TYPES.iter().find(|(n, _)| *n == plan).map_or("pelvis", |(_, h)| *h);
    match kind {
        "torso" if plan == "flyer" => [
            couplings("torso", sfx, "upright"),
            // a flyer's jump jets, on the pack on its back: the upper pair, then the lower
            vec![c("jet", "L1", 0.22, 1.72), c("jet", "R1", -0.22, 1.72), c("jet", "L2", 0.16, 1.5), c("jet", "R2", -0.16, 1.5)],
        ]
        .concat(),
        "torso" => vec![
            c("head", "", 0.0, 1.98),
            c(hips, "", 0.0, 1.02),
            c("uarm", "L", 0.47, 1.62),
            c("uarm", "R", -0.47, 1.62),
            // inside: the power plant, and room for up to four batteries
            c("plant", "", 0.0, 1.56),
            c("cell", "1", 0.13, 1.36),
            c("cell", "2", -0.13, 1.36),
            c("cell", "3", 0.13, 1.2),
            c("cell", "4", -0.13, 1.2),
        ],
        "uarm" => vec![c("farm", sfx, s * 0.6, 1.17)],
        "pelvis" => vec![c("thigh", "L", 0.15, 0.96), c("thigh", "R", -0.15, 0.96)],
        "thigh" => vec![c("shin", sfx, s * 0.17, 0.5)],
        "shin" => vec![c("foot", sfx, s * 0.19, 0.08)],
        "hub" => ["L1", "L2", "L3", "R1", "R2", "R3"]
            .into_iter()
            .map(|n| {
                let j = n[1..].parse::<f64>().unwrap_or(1.0) - 1.0;
                c("sleg", n, side_of(n) * (0.3 + 0.17 * j), 0.98 - 0.05 * j)
            })
            .collect(),
        "sleg" => {
            let j = sfx.get(1..).and_then(|d| d.parse::<f64>().ok()).unwrap_or(1.0) - 1.0;
            vec![c("stip", sfx, s * (0.62 + 0.2 * j), 0.3)]
        }
        "tracks" => vec![c("tread", "L", 0.3, 0.18), c("tread", "R", -0.3, 0.18)],
        _ => Vec::new(),
    }
}

/// The kind of segment a pose slot or robot part name stands for, and its side: "farmR" -> ("farm", -1),
/// "slegL2" -> ("sleg", 1).
pub fn kind_of(slot: &str) -> (&'static str, f64) {
    let bare = slot.trim_end_matches(|c: char| c.is_ascii_digit());
    let side = if bare.ends_with('L') {
        1.0
    } else if bare.ends_with('R') {
        -1.0
    } else {
        0.0
    };
    let base = bare.trim_end_matches(['L', 'R']);
    let k = KINDS.into_iter().find(|k| *k == base).unwrap_or("torso");
    (k, side)
}

impl Body {
    /// A bot of this type (TYPES; anything else is upright): the torso (with the core) at the root, head, two arms
    /// and the type's hips on it, the hips' legs or treads on them. Every part the envoy's own, at the starting
    /// size, except the type's gaps.
    pub fn of_type(t: &Tune, ty: &str) -> Body {
        let (ty, _) = TYPES.iter().copied().find(|(n, _)| *n == ty).unwrap_or(TYPES[0]);
        let gaps = t.start_gaps.iter().find(|(n, _)| *n == ty).map_or(&[][..], |(_, g)| &g[..]);
        let mut b = Body {
            plan: ty,
            class: t.start_class,
            k: t.type_size(ty),
            nodes: Vec::new(),
            power: 1.0,
            choosing: None,
            graft: None,
            applied: None,
            seen_stamp: 0,
            seen_hits: 0,
            note: None,
            jets: 0.0,
            feet: Vec::new(),
        };
        let room = 1 + t.start_class;
        let fill = |slot: &str, kind: &'static str| {
            // battery sockets past a small torso's room stay closed (nano-matter, unused)
            let closed = kind == "cell" && slot[4..].parse::<usize>().unwrap_or(1) > room;
            if gaps.contains(&slot) || closed {
                Fill::Liquid
            } else {
                Fill::Part(Piece::own(t, t.start_class).of(ty, kind))
            }
        };
        b.grow(None, Coupling { kind: "torso", sfx: "", at: [0.0, 1.45] }, ty, &fill);
        b
    }
    /// The upright bot (`of_type`).
    pub fn biped(t: &Tune) -> Body {
        Body::of_type(t, "upright")
    }
    /// An enemy robot of a rank (Tune::robot_ranks), every part robot-made, rolled with `roll` (0..1):
    /// - scrap: a medium frame patched together, each part (Tune::scrap_odd) a size bigger or smaller, or in another
    ///   build, at random;
    /// - soldier: a full proper medium set, plain or all in one build;
    /// - heavy: a full proper large set;
    /// - cutter: a full proper medium set, plain, its right forearm a cutting laser (crate::cutter).
    pub fn robot(t: &Tune, rank: &str, roll: &mut dyn FnMut() -> f64) -> Body {
        let mut b = Body::of_type(t, "upright");
        let class = if rank == "heavy" { 2 } else { 1 };
        b.class = class;
        let pick = |roll: &mut dyn FnMut() -> f64| t.builds[((roll() * t.builds.len() as f64) as usize).min(t.builds.len() - 1)];
        let set_build = if rank == "soldier" && roll() < 0.5 { pick(roll) } else { Build::PLAIN };
        for i in 0..b.nodes.len() {
            let kind = b.nodes[i].kind;
            let (mut c, mut bd) = (class, if b.nodes[i].job == Job::Arm || b.nodes[i].job == Job::Leg { set_build } else { Build::PLAIN });
            if rank == "scrap" && b.nodes[i].parent.is_some() && b.nodes[i].job != Job::Inner && roll() < t.scrap_odd {
                if roll() < 0.6 {
                    c = if roll() < 0.6 { class + 1 } else { class - 1 };
                } else {
                    bd = pick(roll);
                }
            }
            b.nodes[i].fill = Fill::Part(Piece::robot(t, c).built(bd).of("upright", kind));
        }
        b
    }

    /// Adds a node of this kind and, behind it, every coupling it carries, each filled as `fill` says by slot.
    fn grow(&mut self, parent: Option<usize>, c: Coupling, plan: &'static str, fill: &dyn Fn(&str, &'static str) -> Fill) -> usize {
        let slot = slot_of(c.kind, c.sfx);
        self.nodes.push(Node {
            kind: c.kind,
            sfx: c.sfx,
            job: job_of(c.kind),
            parent,
            side: side_of(c.sfx),
            at: c.at,
            slot,
            fill: fill(slot, c.kind),
        });
        let i = self.nodes.len() - 1;
        for k in couplings(c.kind, c.sfx, plan) {
            self.grow(Some(i), k, plan, fill);
        }
        i
    }

    /// How many batteries the torso has room for: one a size class from small.
    pub fn room(&self) -> usize {
        1 + self.slot("torso").map_or(self.class, |i| self.class_at(i))
    }
    /// Whether node i is in use: every coupling is, but a battery socket past the torso's room.
    pub fn open(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.kind != "cell" || n.sfx.parse::<usize>().unwrap_or(1) <= self.room()
    }
    /// What the power plant puts into the store a second.
    pub fn regen(&self, t: &Tune) -> f64 {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].kind == "plant")
            .map(|i| t.power_regen * self.strength(i, t))
            .sum()
    }
    /// How much the batteries hold.
    pub fn store(&self, t: &Tune) -> f64 {
        let s: f64 = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].kind == "cell" && self.open(i))
            .map(|i| t.cell_store * self.strength(i, t))
            .sum();
        s.max(0.1)
    }

    /// The kind of part in the hips: pelvis, hub or tracks.
    pub fn hips(&self) -> &'static str {
        self.slot("pelvis").map_or("pelvis", |i| self.nodes[i].kind)
    }
    pub fn size(&self) -> f64 {
        scale_of(self.class) * self.k
    }
    /// The frame's height (m).
    pub fn height(&self) -> f64 {
        CLASS_H[self.class] * self.k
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
        scale_of(self.class_at(i)) * self.k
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
            if !self.open(i) {
                continue;
            }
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
    /// A part one class above what it hangs on, on an improvised coupling (nano-matter takes the shape it fills: never).
    pub fn oversized(&self, i: usize) -> bool {
        if matches!(self.nodes[i].fill, Fill::Liquid) || self.nodes[i].job == Job::Inner {
            return false;
        }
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
            // another type's gear: listed, but it will not couple
            let made = loot.pieces[0].3.bot;
            if !made.is_empty() && made != self.plan {
                out.push((i, Err(format!("made for the {made} bot, not the {}", self.plan))));
                continue;
            }
            // inside the torso: only in the room it has, and never bigger than the torso
            if n.job == Job::Inner {
                let torso = n.parent.map_or(self.class, |p| self.class_at(p));
                let why = if !self.open(i) {
                    let r = self.room();
                    Some(format!("a {} torso has room for {r} batter{}", CLASS_NAME[torso], if r == 1 { "y" } else { "ies" }))
                } else if loot.pieces[0].3.class > torso {
                    Some(format!("too big to fit inside a {} torso", CLASS_NAME[torso]))
                } else {
                    None
                };
                if let Some(why) = why {
                    out.push((i, Err(why)));
                    continue;
                }
            }
            let mut into = vec![i];
            let mut at = i;
            // the rest of the chain follows down the limb as far as it fits; what is left over stays on the floor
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
            let after = self.grafted(loot, &into, None);
            let parent = n.parent.map_or(self.class, |p| self.class_at(p));
            let class = loot.pieces[0].3.class;
            // anywhere in the body after it, a part two classes above what it hangs on (inside a mixed chain, or
            // what already hangs below the node)
            let jump = (0..after.nodes.len()).find_map(|j| {
                if matches!(after.nodes[j].fill, Fill::Liquid) {
                    return None;
                }
                let up = after.nodes[j].parent.map_or(after.class, |p| after.class_at(p));
                let c = after.class_at(j);
                (c > up + 1).then_some((c, up))
            });
            let why = if let Some((c, up)) = jump {
                Some(format!(
                    "{} part on a {} coupling: two classes bigger will not couple",
                    CLASS_NAME[c], CLASS_NAME[up]
                ))
            } else if class + 1 < parent && n.job != Job::Inner {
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
    /// what the power plant puts back a second, and what the batteries hold
    pub regen: f64,
    pub store: f64,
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
            leg: if self.hips() == "pelvis" {
                [
                    (0.47 * k("thighL") + 0.5 * k("shinL")) / 0.97,
                    (0.47 * k("thighR") + 0.5 * k("shinR")) / 0.97,
                ]
            } else {
                [k("pelvis"); 2]
            },
            oversized: n,
            turn: self.turn(t),
            draw,
            regen: self.regen(t),
            store: self.store(t),
        }
    }
    /// The body as it would be with a loose part grafted into these nodes (as `fits` gave them).
    pub fn with(&self, loot: &Loot, into: &[usize], t: &Tune) -> Body {
        self.grafted(loot, into, Some(t))
    }
    /// A loose part put into these nodes (boosted by the graft when the tuning is given); a torso brings the core,
    /// and the frame takes its class.
    pub fn grafted(&self, loot: &Loot, into: &[usize], t: Option<&Tune>) -> Body {
        let mut b = self.clone();
        for (j, &node) in into.iter().enumerate() {
            let mut p = loot.pieces[j].3.clone();
            if let Some(t) = t {
                p.graft(t);
            }
            if b.nodes[node].parent.is_none() {
                b.class = p.class;
            }
            b.nodes[node].fill = Fill::Part(p);
        }
        b
    }
}
