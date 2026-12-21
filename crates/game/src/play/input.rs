//! The player's keys and mouse (the input half of src/main.js): WASD moves relative to the camera, the mouse aims at
//! the floor the fighter stands on, buttons and keys use skills, and the part of the giant or a robot under the mouse
//! is what attacks go for. Each frame fills `Game::held[me]`; each press goes through `Game::drivers[me].press`,
//! exactly as main.js hands them to its Driver.
//!   WASD move, mouse aim, 1/2/3/4 or X weapon, left click attack (hold to repeat), right click block (not the gun),
//!   Q thrust (sword) or leap slam (mallet), E loaded move (hold to load) or, with the lightning charges, set them all
//!   off, F stroke direction, O ship systems overlay, Space jump (again in the air: booster down), C dodge, G gravity
//!   test (100, 50, 20, 0, 150%), B vent the room you stand in or let the air back (the charges need air), K places in turn (ship, deep room, great hall), Shift slow motion, T new monster, R reset, P pause,
//!   Tab tuning panel. The camera's keys (middle drag, wheel, V) and the look (L) belong to the view.
//! The slow motion of main.js `tick` is here too: Shift, a short beat of slow motion as the fighter and the giant
//! meet, and a freeze on impact, all through `Game::speed`.
//!
//! A player in someone else's game (main.js with NET): what is held down goes into `net::NetInput::intent` instead,
//! with the parts under the mouse named by their ids in the host's game (picked from the mirror, which has no physics:
//! the middle of the part stands in for the exact point); presses go into `NetInput::presses`, and weapon, stroke,
//! gravity, new monster and reset go to the host as commands. Pause and the places are for one player. There is no
//! slow motion: the host's clock runs the fight. While playing in someone else's game, `Pointer`'s parts are
//! `PartId(id on the wire)` and a marked robot is `MobId(its Mob::id)`, as play::view::sync keys them.
//! `Script` (main.rs `--bot`): a small scripted player for test runs in someone else's game.
use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::core::{MobId, Owner, PartId};
use sim::drive::{hip, q_skill};
use sim::math::{Q4, V3};
use sim::net::{Intent, MPart, Mirror};
use sim::{Cfg, Sim};

use super::overlay::Flows;
use super::ui::{Panels, Story, UiWants};
use super::{Game, Play};
use crate::net::{Live, NetInput, Shared};

/// What attacks go for: a robot, or the giant as a whole (the view outlines it; view.js `marked`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marked {
    Giant,
    Robot(sim::core::MobId),
}

/// The mouse and what it points at (main.js `hover`, `lock`, `lockEnd`, `at`, `mouse`).
#[derive(Resource, Default, Clone, Debug)]
pub struct Pointer {
    /// the part under the mouse
    pub hover: Option<PartId>,
    /// the part an attack locked onto: the blow follows it even if the mouse slides off
    pub lock: Option<PartId>,
    pub lock_end: f64,
    /// the exact point under the mouse on what it hovers
    pub at: Option<V3>,
    /// what the view outlines
    pub marked: Option<Marked>,
    /// where the mouse meets the fighter's floor (kept when the mouse is off the window)
    pub aim: V3,
    pub lmb: bool,
    pub rmb: bool,
}

/// The skill buttons lit for a moment after a press (main.js `lit`), by real time.
#[derive(Resource, Default, Clone, Debug)]
pub struct Lit {
    /// (skill, lit until)
    pub until: Vec<(&'static str, f64)>,
    /// held on: block (right button) and bash (E)
    pub block: bool,
    pub bash: bool,
}

impl Lit {
    pub fn on(&self, k: &str, now: f64) -> bool {
        (k == "block" && self.block)
            || (k == "bash" && self.bash)
            || self.until.iter().any(|(s, t)| *s == k && *t > now)
    }
    fn flash(&mut self, k: &'static str, now: f64) {
        self.until.retain(|(s, t)| *s != k && *t > now);
        self.until.push((k, now + 0.16));
    }
}

/// Time as main.js runs it: slow motion on Shift, a beat of slow motion as they meet, a freeze on impact.
#[derive(Resource, Clone, Debug)]
pub struct Clock {
    pub scale: f64,
    /// "Slow the clash" (on by default)
    pub slow_clash: bool,
    hold: f64,
    after: f64,
    freeze: f64,
    /// the gravity asked for last (a player in someone else's game cannot read the host's throttle: main.js `gWant`)
    pub g_want: f64,
}

impl Default for Clock {
    fn default() -> Self {
        Clock {
            scale: 1.0,
            slow_clash: true,
            hold: 0.0,
            after: 0.0,
            freeze: 0.0,
            g_want: 1.0,
        }
    }
}

/// A small scripted player for test runs in someone else's game (main.rs `--bot`): it takes `arm` once the host's
/// game arrives, walks at the giant (or the nearest robot once the giant is down), aims at it and attacks now and then.
#[derive(Resource, Default, Clone, Debug)]
pub struct Script {
    pub on: bool,
    pub arm: Option<String>,
    armed: bool,
    next: f64,
    /// in the great hall the bot walks the robots' route instead (as the hall check's driver): how far along it is,
    /// and where along it the tour's pictures are taken (crate::hall::bay::views::tour)
    pub tour: Option<Tour>,
    /// in the climbing place, playing its own window's fighter (host or alone): which part of the climb it is on, and
    /// when that part began (sim seconds)
    pub climb: (u8, f64),
}

/// The bot's walk along the great hall's route.
#[derive(Clone, Debug)]
pub struct Tour {
    pub route: Vec<V3>,
    pub along: Vec<f64>,
    pub done: f64,
    pub marks: Vec<(f64, &'static str)>,
}

impl Tour {
    fn point_at(&self, d: f64) -> V3 {
        let i = self.along.partition_point(|&a| a < d).clamp(1, self.route.len() - 1);
        let t = ((d - self.along[i - 1]) / (self.along[i] - self.along[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        self.route[i - 1].lerp(self.route[i], t)
    }
    pub fn total(&self) -> f64 {
        *self.along.last().unwrap_or(&0.0)
    }
}

impl Script {
    /// A scripted player, on, taking `arm` once the host's game arrives.
    pub fn new(arm: Option<String>) -> Script {
        Script {
            on: true,
            arm,
            ..Script::default()
        }
    }
}

/// The presses this frame, in order (for tests and for anything that wants to show them): "attack", "q", "bash",
/// "jump", "dodge".
#[derive(Resource, Default, Clone, Debug)]
pub struct Pressed(pub Vec<&'static str>);

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pointer>()
            .init_resource::<Lit>()
            .init_resource::<Clock>()
            .init_resource::<Pressed>()
            .init_resource::<Story>()
            .init_resource::<Panels>()
            .init_resource::<Flows>()
            .init_resource::<Script>()
            .add_systems(Update, (keys, steer, script, clock).chain().in_set(Play::Input));
    }
}

// ---------------------------------------------------------------- what the keys and buttons do

/// The weapons in key order (main.js `guns`, KIT order).
pub const GUNS: [&str; 5] = ["sword", "mallet", "gun", "mines", "whip"];

/// The weapon of the crew member this window plays.
pub fn arm_of(game: &Game) -> &'static str {
    game.sim.crew.get(game.me).map_or("sword", |c| c.f.arm)
}

/// The stroke in force: the fighter's own, or the setting.
pub fn stroke_now(game: &Game) -> String {
    game.sim
        .crew
        .get(game.me)
        .and_then(|c| c.f.stroke)
        .map(str::to_string)
        .unwrap_or_else(|| game.sim.cfg.stroke.clone())
}

/// Every crew member gets a driver and held input after a reset (the crew may have changed size).
pub fn fit_crew(game: &mut Game) {
    let n = game.sim.crew.len();
    game.drivers.resize(n, sim::drive::Driver::new());
    game.held.resize(n, sim::drive::Held::default());
    if game.me >= n {
        game.me = 0;
    }
}

/// R: a new game with the same settings.
pub fn reset(game: &mut Game, story: &mut Story, clock: &mut Clock, pointer: &mut Pointer) {
    game.sim.reset();
    fit_crew(game);
    game.owed = 0.0;
    story.clear();
    clock.scale = 1.0;
    clock.hold = 0.0;
    pointer.hover = None;
    pointer.lock = None;
    pointer.at = None;
}

/// A weapon for this window's fighter.
pub fn equip(game: &mut Game, k: &str) {
    let me = game.me;
    game.sim.bind(me);
    game.sim.equip(k);
}

/// T: a new monster.
pub fn respawn(game: &mut Game, story: &mut Story) {
    game.sim.respawn_monster();
    story.clear();
}

/// F: the stroke direction in turn (auto, sideways, downward).
pub fn stroke(game: &mut Game, story: &mut Story) {
    let all = ["auto", "across", "down"];
    let now = stroke_now(game);
    let i = all.iter().position(|s| *s == now).unwrap_or(0);
    let k = all[(i + 1) % 3];
    game.sim.cfg.stroke = k.to_string();
    let t = game.sim.time;
    story.say(
        match k {
            "auto" => "Picks the swing by itself",
            "across" => "Always swings sideways",
            _ => "Always swings downward",
        },
        t,
    );
}

/// G: a test of gravity: 100%, 50%, 20%, none, 150%, and round again (in the ship, through the engine throttle).
pub fn gravity(game: &mut Game, story: &mut Story) {
    let now = game.sim.gravity_wanted();
    let steps = [1.0, 0.5, 0.2, 0.0, 1.5];
    let i = steps.iter().position(|g| (g - now).abs() < 0.01).map_or(0, |i| i + 1);
    let next = steps[i % steps.len()];
    game.sim.set_gravity(next);
    let t = game.sim.time;
    let tail = if game.sim.systems.is_some() {
        ": the engine throttle moves, the field follows"
    } else {
        ""
    };
    story.say(&format!("Gravity {}%{tail}", (next * 100.0).round()), t);
}

/// What each place says when you arrive.
fn place_line(to: &str) -> &'static str {
    match to {
        "deep" => "The deep room: walk the ramp down, or jump from stone to stone",
        "hall" => {
            "The great hall: down from the balcony, terrace by terrace, over the robots' bridge and into the vehicle. V: the low camera (the mouse looks around); wheel: zoom far out"
        }
        _ => "Back in the ship",
    }
}

/// K: the ship, then the deep room (a pit with a spiral ramp, the test of ground at any height), then the great hall
/// (the look test after reference #49), then the ship again. Or straight to one (to: Some).
pub fn places(game: &mut Game, story: &mut Story, clock: &mut Clock, pointer: &mut Pointer, to: Option<&str>) {
    let to = to
        .map(str::to_string)
        .unwrap_or_else(|| match game.sim.cfg.map.as_str() {
            "ship" => "deep".into(),
            "deep" => "hall".into(),
            _ => "ship".into(),
        });
    game.sim.cfg.map = to.clone();
    game.sim.cfg.mobs = if to == "ship" { 6 } else { 0 };
    reset(game, story, clock, pointer);
    let t = game.sim.time;
    story.say(place_line(&to), t);
}

/// A key or button pressed once (main.js `use`): attack, q, bash, jump or dodge. An attack locks onto what the mouse
/// is on.
pub fn press(game: &mut Game, pointer: &mut Pointer, lit: &mut Lit, pressed: &mut Pressed, k: &'static str, now: f64) {
    let arm = arm_of(game);
    let skill = if k == "q" { q_skill(arm) } else { Some(k) };
    if skill.is_none() {
        return;
    }
    if pointer.hover.is_some() && k != "dodge" && k != "jump" {
        pointer.lock = pointer.hover;
        pointer.lock_end = game.sim.time + 0.25;
    }
    let me = game.me;
    let rmb = pointer.rmb;
    let g = &mut *game;
    g.sim.bind(me);
    g.drivers[me].press(&mut g.sim, k, Some(rmb));
    lit.flash(k, now);
    pressed.0.push(k);
}

// ---------------------------------------------------------------- in someone else's game

/// What a key or button does in someone else's game: the same as main.js with NET, which sent it to the host.
pub mod net {
    use super::*;

    /// A weapon: the host equips it.
    pub fn equip(input: &mut NetInput, k: &str) {
        input.cmds.push(("equip".into(), serde_json::json!(k)));
    }
    /// F: the next stroke, sent; the line is said here.
    pub fn stroke(input: &mut NetInput, live: Live, story: &mut Story) {
        let all = ["auto", "across", "down"];
        let now = live.stroke();
        let i = all.iter().position(|s| *s == now).unwrap_or(0);
        let k = all[(i + 1) % 3];
        input.cmds.push(("stroke".into(), serde_json::json!(k)));
        story.say(
            match k {
                "auto" => "Picks the swing by itself",
                "across" => "Always swings sideways",
                _ => "Always swings downward",
            },
            live.time(),
        );
    }
    /// G: the next gravity after the one asked for last.
    pub fn gravity(input: &mut NetInput, live: Live, clock: &mut Clock, story: &mut Story) {
        let steps = [1.0, 0.5, 0.2, 0.0, 1.5];
        let i = steps
            .iter()
            .position(|g| (g - clock.g_want).abs() < 0.01)
            .map_or(0, |i| i + 1);
        let next = steps[i % steps.len()];
        clock.g_want = next;
        input.cmds.push(("gravity".into(), serde_json::json!(next)));
        let tail = if live.systems().is_some() {
            ": the engine throttle moves, the field follows"
        } else {
            ""
        };
        story.say(&format!("Gravity {}%{tail}", (next * 100.0).round()), live.time());
    }
    /// The places are for one player for now.
    pub fn places(live: Live, story: &mut Story) {
        story.say("These places are for one player for now", live.time());
    }
    pub fn respawn(input: &mut NetInput) {
        input.cmds.push(("respawn".into(), serde_json::Value::Null));
    }
    pub fn reset(input: &mut NetInput) {
        input.cmds.push(("reset".into(), serde_json::Value::Null));
    }
    /// What the monster answers with: the host's setting.
    pub fn foe(input: &mut NetInput, k: &str) {
        input.cmds.push(("foe".into(), serde_json::json!(k)));
    }
    /// A key or button pressed once, for the host to press (main.js `use`).
    pub fn press(
        input: &mut NetInput,
        live: Live,
        pointer: &mut Pointer,
        lit: &mut Lit,
        pressed: &mut Pressed,
        k: &'static str,
        now: f64,
    ) {
        if k == "q" && q_skill(live.arm()).is_none() {
            return;
        }
        if pointer.hover.is_some() && k != "dodge" && k != "jump" {
            pointer.lock = pointer.hover;
            pointer.lock_end = live.time() + 0.25;
        }
        input.presses.push((k.to_string(), pointer.rmb));
        lit.flash(k, now);
        pressed.0.push(k);
    }
}

// ---------------------------------------------------------------- the systems

/// The key and button presses of this frame (main.js keydown and mousedown).
#[allow(clippy::too_many_arguments)]
fn keys(
    time: Res<Time<Real>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    wants: Option<Res<UiWants>>,
    mut game: ResMut<Game>,
    mut pointer: ResMut<Pointer>,
    mut lit: ResMut<Lit>,
    mut pressed: ResMut<Pressed>,
    mut story: ResMut<Story>,
    mut clock: ResMut<Clock>,
    mut panels: ResMut<Panels>,
    mut flows: ResMut<Flows>,
    shared: Option<Res<Shared>>,
    input: Option<ResMut<NetInput>>,
) {
    pressed.0.clear();
    let now = time.elapsed_secs_f64();
    let wants = wants.map(|w| *w).unwrap_or_default();
    if let (Some(sh), Some(mut input)) = (shared.as_deref(), input) {
        let live = Live::Net(&sh.mirror);
        keys_net(
            live,
            &mut input,
            keys.as_deref(),
            mouse.as_deref(),
            wants,
            now,
            (&mut pointer, &mut lit, &mut pressed),
            (&mut story, &mut clock, &mut panels, &mut flows),
        );
        return;
    }
    let g = &mut *game;
    if let Some(keys) = keys.as_deref()
        && !wants.keyboard
    {
        let hit = |k: KeyCode| keys.just_pressed(k);
        if hit(KeyCode::Space) {
            press(g, &mut pointer, &mut lit, &mut pressed, "jump", now);
        }
        if hit(KeyCode::KeyC) {
            press(g, &mut pointer, &mut lit, &mut pressed, "dodge", now);
        }
        if hit(KeyCode::KeyG) {
            gravity(g, &mut story);
        }
        if hit(KeyCode::KeyB) {
            let me = g.me;
            let p = g.sim.crew[me].f.pos;
            g.sim.vent(p);
        }
        if hit(KeyCode::KeyQ) {
            press(g, &mut pointer, &mut lit, &mut pressed, "q", now);
        }
        if hit(KeyCode::KeyE) {
            press(g, &mut pointer, &mut lit, &mut pressed, "bash", now);
        }
        if hit(KeyCode::KeyF) {
            stroke(g, &mut story);
        }
        for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5]
            .into_iter()
            .enumerate()
        {
            if hit(k) {
                equip(g, GUNS[i]);
            }
        }
        if hit(KeyCode::KeyX) {
            let i = GUNS.iter().position(|a| *a == arm_of(g)).unwrap_or(0);
            equip(g, GUNS[(i + 1) % GUNS.len()]);
        }
        if hit(KeyCode::KeyR) {
            reset(g, &mut story, &mut clock, &mut pointer);
        }
        if hit(KeyCode::KeyT) {
            respawn(g, &mut story);
        }
        if hit(KeyCode::KeyP) {
            g.paused = !g.paused;
        }
        if hit(KeyCode::KeyO) {
            flows.on = !flows.on;
            if flows.on && g.sim.map.is_none() {
                let t = g.sim.time;
                story.say("Systems show in the ship only", t);
            }
        }
        if hit(KeyCode::KeyK) {
            places(g, &mut story, &mut clock, &mut pointer, None);
        }
        if hit(KeyCode::Tab) {
            panels.tuning = !panels.tuning;
        }
    }
    // mousedown, not pointerdown: pressing a second button while the first is held still counts
    if let Some(mouse) = mouse.as_deref() {
        if !wants.pointer {
            if mouse.just_pressed(MouseButton::Left) {
                pointer.lmb = true;
                press(g, &mut pointer, &mut lit, &mut pressed, "attack", now);
            }
            if mouse.just_pressed(MouseButton::Right) {
                pointer.rmb = true;
            }
        }
        if mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left) {
            pointer.lmb = false;
        }
        if mouse.just_released(MouseButton::Right) || !mouse.pressed(MouseButton::Right) {
            pointer.rmb = false;
        }
    }
    lit.block = pointer.rmb && !hip(arm_of(g));
}

/// The keys and buttons in someone else's game (main.js keydown and mousedown with NET).
#[allow(clippy::too_many_arguments)]
fn keys_net(
    live: Live,
    input: &mut NetInput,
    keys: Option<&ButtonInput<KeyCode>>,
    mouse: Option<&ButtonInput<MouseButton>>,
    wants: UiWants,
    now: f64,
    (pointer, lit, pressed): (&mut Pointer, &mut Lit, &mut Pressed),
    (story, clock, panels, flows): (&mut Story, &mut Clock, &mut Panels, &mut Flows),
) {
    if let Some(keys) = keys
        && !wants.keyboard
    {
        let hit = |k: KeyCode| keys.just_pressed(k);
        for (code, k) in [
            (KeyCode::Space, "jump"),
            (KeyCode::KeyC, "dodge"),
            (KeyCode::KeyQ, "q"),
            (KeyCode::KeyE, "bash"),
        ] {
            if hit(code) {
                net::press(input, live, pointer, lit, pressed, k, now);
            }
        }
        if hit(KeyCode::KeyG) {
            net::gravity(input, live, clock, story);
        }
        if hit(KeyCode::KeyB) {
            input.cmds.push(("vent".into(), serde_json::Value::Null));
        }
        if hit(KeyCode::KeyF) {
            net::stroke(input, live, story);
        }
        for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5]
            .into_iter()
            .enumerate()
        {
            if hit(k) {
                net::equip(input, GUNS[i]);
            }
        }
        if hit(KeyCode::KeyX) {
            let i = GUNS.iter().position(|a| *a == live.arm()).unwrap_or(0);
            net::equip(input, GUNS[(i + 1) % GUNS.len()]);
        }
        if hit(KeyCode::KeyR) {
            net::reset(input);
        }
        if hit(KeyCode::KeyT) {
            net::respawn(input);
        }
        // P: the host's clock runs the fight, so no pause here
        if hit(KeyCode::KeyO) {
            flows.on = !flows.on;
            if flows.on && live.map().is_none() {
                story.say("Systems show in the ship only", live.time());
            }
        }
        if hit(KeyCode::KeyK) {
            net::places(live, story);
        }
        if hit(KeyCode::Tab) {
            panels.tuning = !panels.tuning;
        }
    }
    if let Some(mouse) = mouse {
        if !wants.pointer {
            if mouse.just_pressed(MouseButton::Left) {
                pointer.lmb = true;
                net::press(input, live, pointer, lit, pressed, "attack", now);
            }
            if mouse.just_pressed(MouseButton::Right) {
                pointer.rmb = true;
            }
        }
        if mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left) {
            pointer.lmb = false;
        }
        if mouse.just_released(MouseButton::Right) || !mouse.pressed(MouseButton::Right) {
            pointer.rmb = false;
        }
    }
    lit.block = pointer.rmb && !hip(live.arm());
}

/// The camera's ray through a point of the window (logical pixels), worked out from the camera's place and its
/// perspective, so it also works before anything is drawn.
pub fn cursor_ray(cursor: Vec2, size: Vec2, cam: &GlobalTransform, fov: f32) -> (Vec3, Vec3) {
    let ndc = Vec2::new(cursor.x / size.x * 2.0 - 1.0, 1.0 - cursor.y / size.y * 2.0);
    let t = (fov / 2.0).tan();
    let local = Vec3::new(ndc.x * t * size.x / size.y, ndc.y * t, -1.0);
    let (_, rot, origin) = cam.to_scale_rotation_translation();
    (origin, (rot * local).normalize())
}

fn v3(v: Vec3) -> V3 {
    V3::new(v.x as f64, v.y as f64, v.z as f64)
}

/// The robot a part belongs to and whether it is that robot's live part, or the giant's live part (main.js `live`).
fn live(sim: &Sim, p: PartId) -> bool {
    let part = &sim.parts[p];
    match part.z {
        Some(z) => {
            let m = sim.mobs.get(z);
            m.alive && m.parts.get(&part.role) == Some(p)
        }
        None => sim.monster.alive && part.on && !(part.limb.is_some() && !part.attached),
    }
}

/// The part of the giant or a robot under the mouse ray (main.js `pick`), and the exact point on it.
pub fn pick(sim: &Sim, origin: V3, dir: V3) -> (Option<PartId>, Option<V3>) {
    let mut best: Option<PartId> = None;
    let mut bd = 1e9;
    for (id, p) in sim.parts.iter() {
        let ok = match p.z {
            Some(_) => live(sim, id),
            None => p.owner == Owner::M && live(sim, id),
        };
        if !ok {
            continue;
        }
        let inv: Q4 = p.q.invert();
        let o = (origin - p.p).apply_quaternion(inv);
        let d = dir.apply_quaternion(inv);
        let g = if p.z.is_some() { 0.2 } else { 0.12 };
        let (h, m) = (p.b.half, p.b.mid);
        // the slab test against the part's box, a little grown
        let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
        let mut hit = true;
        for i in 0..3 {
            let (oi, di) = (o.get_component(i), d.get_component(i));
            let (lo, hi) = (m[i] - h[i] - g, m[i] + h[i] + g);
            if di.abs() < 1e-12 {
                if oi < lo || oi > hi {
                    hit = false;
                    break;
                }
            } else {
                let (a, b) = ((lo - oi) / di, (hi - oi) / di);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
        }
        if !hit || t0 > t1 {
            continue;
        }
        if t0 < bd {
            bd = t0;
            best = Some(id);
        }
    }
    let at = best.map(|b| {
        let bp = &sim.parts[b];
        // the cubes along the ray, if they belong to the same body; else the middle of the part will do
        match sim.cast(origin, dir, 90.0) {
            Some(h)
                if match bp.z {
                    Some(z) => sim.parts[h.part].z == Some(z),
                    None => sim.parts[h.part].owner == Owner::M,
                } =>
            {
                h.p
            }
            _ => bp.mid(),
        }
    });
    (best, at)
}

/// A part of the mirror the mouse can mark: a living robot's own part, or the standing giant's (main.js `live`).
fn live_net(m: &Mirror, p: &MPart) -> bool {
    match p.z {
        Some(z) => m
            .mob_map
            .get(&z)
            .is_some_and(|r| r.alive && r.parts.iter().any(|(k, id)| *k == p.role && *id == p.id)),
        None => m.monster.alive && p.on && !(p.limb && !p.attached),
    }
}

/// The part of the giant or a robot under the mouse ray in the mirror (main.js `pick` on a player's page), and the
/// middle of that part (the mirror has no physics to cast against).
pub fn pick_net(m: &Mirror, origin: V3, dir: V3) -> (Option<u32>, Option<V3>) {
    let mut best: Option<&MPart> = None;
    let mut bd = 1e9;
    for p in m.iter() {
        let ok = match p.z {
            Some(_) => live_net(m, p),
            None => p.owner == Owner::M && live_net(m, p),
        };
        if !ok {
            continue;
        }
        let inv: Q4 = p.q.invert();
        let o = (origin - p.p).apply_quaternion(inv);
        let d = dir.apply_quaternion(inv);
        let g = if p.z.is_some() { 0.2 } else { 0.12 };
        let (h, mid) = (p.b.half, p.b.mid);
        let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
        let mut hit = true;
        for i in 0..3 {
            let (oi, di) = (o.get_component(i), d.get_component(i));
            let (lo, hi) = (mid[i] - h[i] - g, mid[i] + h[i] + g);
            if di.abs() < 1e-12 {
                if oi < lo || oi > hi {
                    hit = false;
                    break;
                }
            } else {
                let (a, b) = ((lo - oi) / di, (hi - oi) / di);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
        }
        if !hit || t0 > t1 {
            continue;
        }
        if t0 < bd {
            bd = t0;
            best = Some(p);
        }
    }
    (best.map(|p| p.id), best.map(|p| p.world(V3::from_array(p.b.mid))))
}

/// What is held down in someone else's game, into `NetInput::intent` (main.js `steer` with NET). wish: from the keys,
/// already turned with the camera; ray: the mouse's, if it is over the window.
fn steer_net(
    m: &Mirror,
    mut wish: V3,
    ray: Option<(Vec3, Vec3)>,
    key_e: bool,
    key_q: bool,
    pointer: &mut Pointer,
    input: &mut NetInput,
    lit: &mut Lit,
) {
    input.own = true;
    let Some(f) = m.crew.get(m.me).map(|c| &c.f).filter(|_| m.ready) else {
        return;
    };
    let pos = f.pos;
    if m.map_name == "arena" && pos.length() > 22.0 && wish.dot(pos) > 0.0 {
        wish = V3::ZERO; // the arena's edge; in the ship the walls do this, the deep room and the hall have their own
    }
    let floor = 0.6 + f.gy;
    if let Some((o, d)) = ray
        && d.y.abs() > 1e-6
    {
        let t = (floor as f32 - o.y) / d.y;
        if t > 0.0 {
            pointer.aim = v3(o + d * t);
        }
    }
    let part = |id: PartId| m.part(id.0);
    if m.monster.alive || !m.mobs.is_empty() {
        let (h, at) = match ray {
            Some((o, d)) => pick_net(m, v3(o), v3(d)),
            None => (None, None),
        };
        let busy = [
            "windup", "swing", "crouch", "leap", "brace", "bash", "charge", "draw", "thrust",
        ]
        .contains(&f.mode.as_str());
        if let Some(lk) = pointer.lock
            && ((pointer.lmb && !pointer.rmb) || m.time < pointer.lock_end || busy)
        {
            if !part(lk).is_some_and(|p| live_net(m, p)) {
                pointer.lock = if part(lk).is_none_or(|p| p.z.is_some()) || !m.monster.alive {
                    None
                } else {
                    m.monster.body.map(PartId)
                };
            }
        } else {
            pointer.lock = None;
        }
        pointer.hover = h.map(PartId);
        pointer.at = at;
    } else {
        pointer.hover = None;
        pointer.lock = None;
        pointer.at = None;
    }
    // the gun and the whip aim at the exact point under the cursor
    let gun = f.arm == "gun" || f.arm == "whip";
    let t = pointer.lock.or(pointer.hover);
    let on = if gun { pointer.hover } else { t };
    pointer.marked = t.and_then(part).map(|p| match p.z {
        Some(z) => Marked::Robot(MobId(z)),
        None => Marked::Giant,
    });
    let held = key_e || (pointer.lmb && pointer.rmb && f.arm == "sword");
    // the part to keep in mind: a robot's, a giant's limb low enough to reach, else the giant's body
    let mark = match t.and_then(part) {
        Some(p) if p.z.is_some() => Some(p.id),
        Some(p) if p.limb && p.world(V3::from_array(p.b.mid)).y < 3.4 => Some(p.id),
        _ => m.monster.body,
    };
    input.intent = Intent {
        wish: Some(wish.to_array()),
        aim: Some(pointer.aim.to_array()),
        at: pointer.at.map(|v| v.to_array()),
        on: on.map_or(0, |p| p.0),
        mark: mark.unwrap_or(0),
        hover: pointer.hover.map_or(0, |p| p.0),
        rmb: pointer.rmb,
        lmb: pointer.lmb,
        held,
        q: key_q,
    };
    lit.bash = held;
}

/// The scripted player (`Script`): in someone else's game, once the host's game has arrived.
#[allow(clippy::too_many_arguments)]
fn script(
    time: Res<Time<Real>>,
    shared: Option<Res<Shared>>,
    input: Option<ResMut<NetInput>>,
    mut s: ResMut<Script>,
    mut pointer: ResMut<Pointer>,
    mut lit: ResMut<Lit>,
    mut pressed: ResMut<Pressed>,
    seen: Option<Res<crate::play::view::Seen>>,
    game: Option<ResMut<Game>>,
) {
    if shared.is_none()
        && s.on
        && let Some(mut g) = game.filter(|g| g.sim.cfg.map == "climb")
    {
        return climb_bot(&mut g, &mut s);
    }
    let (Some(sh), Some(mut input)) = (shared, input) else {
        return;
    };
    let m = &sh.mirror;
    if !s.on || !m.ready || m.me >= m.crew.len() {
        return;
    }
    if !s.armed {
        s.armed = true;
        if let Some(a) = s.arm.clone() {
            net::equip(&mut input, &a);
        }
    }
    let f = &m.crew[m.me].f;
    if seen.is_some_and(|s| s.map == "hall") {
        // walk the robots' route, keeping to the point a little ahead of the nearest one (checks/src/hall.rs)
        let t = s.tour.get_or_insert_with(|| {
            let (route, marks) = crate::hall::bay::views::tour();
            let mut along = vec![0.0];
            for w in route.windows(2) {
                along.push(along.last().unwrap() + w[0].distance_to(w[1]));
            }
            Tour { route, along, done: 0.0, marks }
        });
        let (p, gy) = (f.pos, f.gy);
        let total = t.total();
        let mut best = (f64::MAX, t.done);
        let mut d = t.done;
        while d < (t.done + 25.0).min(total) {
            let q = t.point_at(d);
            let e = (q.x - p.x).hypot(q.z - p.z) + (q.y - gy).abs() * 2.0;
            if e < best.0 {
                best = (e, d);
            }
            d += 0.5;
        }
        t.done = t.done.max(best.1);
        let aim = t.point_at((t.done + 3.0).min(total));
        let wish = V3::new(aim.x - p.x, 0.0, aim.z - p.z);
        let wish = if t.done >= total - 1.0 || wish.length() < 1e-3 { [0.0; 3] } else { wish.normalize().to_array() };
        input.own = true;
        input.intent = Intent { wish: Some(wish), ..Intent::default() };
        return;
    }
    // the giant, or once it is down the nearest living robot
    let target = if m.monster.alive {
        Some((m.monster.pos, m.monster.body.unwrap_or(0), 1.6))
    } else {
        m.listed()
            .filter(|z| z.alive)
            .min_by(|a, b| a.pos.distance_to(f.pos).total_cmp(&b.pos.distance_to(f.pos)))
            .map(|z| {
                (
                    z.pos,
                    z.parts.iter().find(|(k, _)| k == "torso").map_or(0, |p| p.1),
                    0.8,
                )
            })
    };
    let Some((to, id, up)) = target else {
        input.intent.wish = Some([0.0; 3]);
        input.intent.lmb = false;
        return;
    };
    let d = (to - f.pos).set_y(0.0);
    let reach = if f.arm == "gun" { 7.0 } else { 3.0 };
    let now = time.elapsed_secs_f64();
    let aim = V3::new(to.x, f.gy + 0.6, to.z);
    pointer.aim = aim;
    input.own = true;
    input.intent = Intent {
        wish: Some(if d.length() > reach {
            d.normalize().to_array()
        } else {
            [0.0; 3]
        }),
        aim: Some(aim.to_array()),
        at: Some([to.x, to.y + up, to.z]),
        on: id,
        mark: id,
        hover: id,
        rmb: false,
        lmb: (now * 10.0) as u64 % 9 < 1,
        held: false,
        q: false,
    };
    if now >= s.next {
        s.next = now + 0.7;
        input.presses.push(("attack".into(), false));
        lit.flash("attack", now);
        pressed.0.push("attack");
    }
}

/// The bot in the climbing place (`--map climb --bot`, playing its own window's fighter): the sword at work where it
/// starts (guard, a cut, a cut back, an overhead cut, a thrust, the shield held up), then the run to the tower and up
/// its ladder to the top. For pictures of strikes and climbing.
fn climb_bot(g: &mut Game, s: &mut Script) {
    let me = g.me;
    let Some(c) = g.sim.crew.get(me) else { return };
    let f = &c.f;
    let (p, gy, climbing, t) = (f.pos, f.gy, f.climb.now.is_some(), g.sim.time);
    let north = V3::new(0.0, 0.0, -1.0);
    // slowing as it gets there, so it stops where it means to
    let toward = |x: f64, z: f64| {
        let d = V3::new(x - p.x, 0.0, z - p.z);
        if d.length() < 0.2 {
            None
        } else {
            Some(d.normalize().scale((d.length() / 1.5).clamp(0.3, 1.0)))
        }
    };
    let (stage, since) = s.climb;
    let next = |s: &mut Script| s.climb = (stage + 1, t);
    let mut wish = V3::ZERO;
    let mut press: Option<&'static str> = None;
    let mut block = false;
    let wait = |secs: f64| t - since > secs;
    // the sword at work where it stands (guard, cuts both ways, an overhead cut, a thrust, the shield held up), then
    // the run to the tower and up its ladder
    match stage {
        0 if wait(1.0) => {
            press = Some("attack");
            next(s);
        }
        1 if wait(1.2) => {
            press = Some("attack");
            next(s);
        }
        2 if wait(1.2) => {
            if let Some(c) = g.sim.crew.get_mut(me) {
                c.f.stroke = Some("down");
            }
            press = Some("attack");
            next(s);
        }
        3 if wait(1.2) => {
            if let Some(c) = g.sim.crew.get_mut(me) {
                c.f.stroke = None;
            }
            press = Some("q");
            next(s);
        }
        4 => {
            block = t - since > 1.0;
            if wait(2.0) {
                next(s);
            }
        }
        5 => match toward(sim::climb::place::TOWER.0, 2.0) {
            Some(d) => wish = d,
            None => next(s),
        },
        6 => {
            wish = north;
            if !climbing && gy > 5.0 {
                next(s);
            }
        }
        _ => {}
    }
    let h = &mut g.held[me];
    h.wish = wish;
    h.aim = p.add_scaled(if wish.length() > 0.0 { wish } else { north }, 4.0);
    h.rmb = block;
    if let Some(k) = press {
        g.sim.bind(me);
        g.drivers[me].press(&mut g.sim, k, Some(block));
    }
}

/// What is held down this moment, into `Game::held[me]` (main.js `steer`).
#[allow(clippy::too_many_arguments)]
fn steer(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    wants: Option<Res<UiWants>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform, &Projection), With<Camera3d>>,
    mut game: ResMut<Game>,
    mut pointer: ResMut<Pointer>,
    mut lit: ResMut<Lit>,
    shared: Option<Res<Shared>>,
    input: Option<ResMut<NetInput>>,
) {
    let wants = wants.map(|w| *w).unwrap_or_default();
    let down = |a: KeyCode, b: KeyCode| -> f64 {
        match keys.as_deref() {
            Some(k) if !wants.keyboard && (k.pressed(a) || k.pressed(b)) => 1.0,
            _ => 0.0,
        }
    };
    let g = &mut *game;
    let me = g.me;
    let joined = shared.is_some() && input.is_some();
    if !joined && me >= g.sim.crew.len() {
        return;
    }
    let cam = cams
        .iter()
        .filter(|(c, _, _)| c.is_active)
        .max_by_key(|(c, _, _)| c.order)
        .map(|(_, t, p)| (*t, p.clone()));
    // walking is relative to the camera's turn about the vertical
    let turn = cam.as_ref().map_or(0.62, |(t, _)| {
        let b = t.back();
        (b.x as f64).atan2(b.z as f64)
    });
    let (sx, sz) = (
        down(KeyCode::KeyD, KeyCode::ArrowRight) - down(KeyCode::KeyA, KeyCode::ArrowLeft),
        down(KeyCode::KeyS, KeyCode::ArrowDown) - down(KeyCode::KeyW, KeyCode::ArrowUp),
    );
    let l = (sx * sx + sz * sz).sqrt();
    let (sx, sz) = if l > 1.0 { (sx / l, sz / l) } else { (sx, sz) };
    // turned by `turn` about y, as three.js applyAxisAngle does
    let mut wish = V3::new(
        sx * turn.cos() + sz * turn.sin(),
        0.0,
        -sx * turn.sin() + sz * turn.cos(),
    );
    let ray_now = || match (windows.iter().next(), cam.as_ref()) {
        (Some(w), Some((t, p))) => w.cursor_position().map(|c| {
            let fov = match p {
                Projection::Perspective(p) => p.fov,
                _ => std::f32::consts::FRAC_PI_4,
            };
            cursor_ray(c, Vec2::new(w.width(), w.height()), t, fov)
        }),
        _ => None,
    };
    if let (Some(sh), Some(mut input)) = (shared.as_deref(), input) {
        let key_e = down(KeyCode::KeyE, KeyCode::KeyE) > 0.0;
        let key_q = down(KeyCode::KeyQ, KeyCode::KeyQ) > 0.0;
        steer_net(&sh.mirror, wish, ray_now(), key_e, key_q, &mut pointer, &mut input, &mut lit);
        return;
    }
    let f = &g.sim.crew[me].f;
    let pos = f.pos;
    if g.sim.map.is_none() && !g.sim.deep && pos.length() > 22.0 && wish.dot(pos) > 0.0 {
        wish = V3::ZERO; // the arena's edge; in the ship the walls do this, the deep room and the hall have their own
    }
    // a bot that can fly: Space held climbs (and takes off), C held drops (sim::graft::fly_step)
    if g.sim.sizes(me).lift > 0.0 {
        wish.y = down(KeyCode::Space, KeyCode::Space) - down(KeyCode::KeyC, KeyCode::KeyC);
    }
    // the mouse points at the floor the fighter stands on
    let floor = 0.6 + f.gy;
    let ray = ray_now();
    if let Some((o, d)) = ray
        && d.y.abs() > 1e-6
    {
        let t = (floor as f32 - o.y) / d.y;
        if t > 0.0 {
            pointer.aim = v3(o + d * t);
        }
    }
    let sim = &g.sim;
    let (alive, mobs) = (sim.monster.alive, !sim.mobs.live.is_empty());
    if alive || mobs {
        let (h, at) = match ray {
            Some((o, d)) => pick(sim, v3(o), v3(d)),
            None => (None, None),
        };
        let mode = sim.crew[me].f.mode;
        let busy = [
            "windup", "swing", "crouch", "leap", "brace", "bash", "charge", "draw", "thrust",
        ]
        .contains(&mode);
        if let Some(lk) = pointer.lock
            && ((pointer.lmb && !pointer.rmb) || sim.time < pointer.lock_end || busy)
        {
            if !live(sim, lk) {
                pointer.lock = if sim.parts[lk].z.is_some() || !sim.monster.alive {
                    None
                } else {
                    Some(sim.monster.body)
                };
            }
        } else {
            pointer.lock = None;
        }
        pointer.hover = h;
        pointer.at = at;
    } else {
        pointer.hover = None;
        pointer.lock = None;
        pointer.at = None;
    }
    let arm = sim.crew[me].f.arm;
    let t = pointer.lock.or(pointer.hover);
    let on = if arm == "gun" || arm == "whip" { pointer.hover } else { t };
    pointer.marked = t.map(|p| match sim.parts[p].z {
        Some(z) => Marked::Robot(z),
        None => Marked::Giant,
    });
    let held = down(KeyCode::KeyE, KeyCode::KeyE) > 0.0 || (pointer.lmb && pointer.rmb && arm == "sword");
    // the part to keep in mind: a robot's, a giant's limb low enough to reach, else the giant's body
    let mark = match t {
        Some(p) if sim.parts[p].z.is_some() => Some(p),
        Some(p) if sim.parts[p].limb.is_some() && sim.parts[p].mid().y < 3.4 => Some(p),
        _ => Some(sim.monster.body),
    };
    g.held[me] = sim::drive::Held {
        wish,
        aim: pointer.aim,
        on,
        at: pointer.at,
        mark,
        hover: pointer.hover.is_some(),
        rmb: pointer.rmb,
        lmb: pointer.lmb,
        held,
        q: down(KeyCode::KeyQ, KeyCode::KeyQ) > 0.0,
    };
    lit.bash = held;
}

/// main.js `tick`'s clock: slow motion on Shift, a short beat of slow motion as they meet, a freeze on impact.
fn clock(
    time: Res<Time<Real>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
    shared: Option<Res<Shared>>,
) {
    // in someone else's game the host's clock runs the fight
    if shared.is_some() {
        game.speed = 1.0;
        return;
    }
    let real = time.delta_secs_f64().min(0.05);
    let g = &mut *game;
    let c = &mut *clock;
    // the events since the last frame: impacts freeze the picture a moment
    for e in &g.events {
        match e.kind {
            "meet" => c.freeze = 0.06,
            "zdie" => c.freeze = c.freeze.max(0.035),
            // the whip's tip biting: a short hold on the impact
            "crack" => c.freeze = c.freeze.max(0.055),
            "yank" => c.freeze = c.freeze.max(0.04),
            // the pinch's coil firing: the heaviest hold of all
            "pinch" => c.freeze = c.freeze.max(0.09),
            // the laser's jet: a blink of a hold, longer for a loaded pulse
            // a pulse through a body it killed: a real hold
            "punch" => c.freeze = c.freeze.max(0.08),
            "ablate" => c.freeze = c.freeze.max(0.02 + 0.05 * e.num("load").unwrap_or(0.0)),
            "finish" => {
                c.freeze = 0.16;
                c.after = 1.1;
            }
            "shove" if e.num("J").unwrap_or(0.0) > 3000.0 => c.freeze = 0.09,
            _ => {}
        }
    }
    let Some(crew) = g.sim.crew.get(g.me) else { return };
    let f = &crew.f;
    let close = f
        .coming
        .as_ref()
        .is_some_and(|k| k.t < 0.14 && f.pos.distance_to(g.sim.monster.pos) < 8.0)
        || f.contact > 0.0
        || f.sh.hit > 0.2;
    if close && c.hold <= -0.5 {
        c.hold = 0.26;
    } else {
        c.hold -= real; // a short beat of slow motion as they meet
    }
    c.after -= real;
    let shift = keys.as_deref().is_some_and(|k| k.pressed(KeyCode::ShiftLeft));
    let goal = if shift {
        0.2
    } else if c.slow_clash && c.after > 0.0 {
        0.28
    } else if c.slow_clash && c.hold > 0.0 {
        0.3
    } else {
        1.0
    };
    c.scale += (goal - c.scale) * (real * if goal < c.scale { 16.0 } else { 7.0 }).min(1.0);
    let still = c.freeze > 0.0 && c.slow_clash;
    c.freeze -= real;
    g.speed = if still { 0.05 } else { c.scale };
}

/// The settings the page starts with (main.js PLAY): the ship, with a pack of small robots. The giant starts on
/// "Nothing": it stands and does not attack until a button top right picks what it answers with.
pub fn play_cfg() -> Cfg {
    Cfg {
        mobs: 6,
        map: "ship".into(),
        foe: "none".into(),
        ..Cfg::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input::mouse::MouseButtonInput;

    /// A headless app: the input plugin over a fresh arena, a window 1600 by 900 and a game camera looking down at
    /// the fighter as the view does (turn 0.62, pitch 0.74).
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::input::InputPlugin))
            .insert_resource(Game::new(Cfg::default()))
            .add_plugins(InputPlugin);
        let mut w = Window {
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            ..default()
        };
        w.set_cursor_position(Some(Vec2::new(800.0, 450.0)));
        app.world_mut().spawn((w, PrimaryWindow));
        let (turn, pitch, d) = (0.62f32, 0.74f32, 27.0f32);
        let focus = Vec3::new(0.0, 2.1, 0.0);
        let eye = focus
            + Vec3::new(
                turn.sin() * pitch.cos() * d,
                pitch.sin() * d,
                turn.cos() * pitch.cos() * d,
            );
        let t = Transform::from_translation(eye).looking_at(focus, Vec3::Y);
        app.world_mut().spawn((
            Camera3d::default(),
            Camera::default(),
            GlobalTransform::from(t),
            Projection::Perspective(PerspectiveProjection {
                fov: 26f32.to_radians(),
                ..default()
            }),
        ));
        app.update();
        app
    }
    fn window(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .unwrap()
    }
    fn key(app: &mut App, code: KeyCode, down: bool) {
        let window = window(app);
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: if down {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window,
        });
    }
    fn button(app: &mut App, b: MouseButton, down: bool) {
        let window = window(app);
        app.world_mut().write_message(MouseButtonInput {
            button: b,
            state: if down {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            window,
        });
    }
    fn held(app: &App) -> sim::drive::Held {
        let g = app.world().resource::<Game>();
        g.held[g.me].clone()
    }

    #[test]
    fn walking_is_relative_to_the_camera() {
        let mut app = app();
        assert_eq!(held(&app).wish, V3::ZERO);
        key(&mut app, KeyCode::KeyW, true);
        app.update();
        let w = held(&app).wish;
        // W walks away from the camera: the camera sits at +sin(turn), +cos(turn) from the fighter
        let (s, c) = (0.62f64.sin(), 0.62f64.cos());
        assert!((w.x + s).abs() < 1e-3 && (w.z + c).abs() < 1e-3, "W gave {w:?}");
        key(&mut app, KeyCode::KeyD, true);
        app.update();
        let w = held(&app).wish;
        assert!((w.length() - 1.0).abs() < 1e-6, "diagonal is one long: {w:?}");
        key(&mut app, KeyCode::KeyW, false);
        key(&mut app, KeyCode::KeyD, false);
        app.update();
        assert_eq!(held(&app).wish, V3::ZERO);
    }

    #[test]
    fn the_mouse_aims_at_the_floor() {
        let mut app = app();
        // the middle of the window looks at the camera's focus; on the floor plane (0.6 up) that is near the fighter
        let a = held(&app).aim;
        assert!((a.y - 0.6).abs() < 1e-3, "aim on the plane: {a:?}");
        assert!(a.x.hypot(a.z) < 4.0, "aim near the middle: {a:?}");
        // moving the mouse right moves the aim to the camera's right
        let w = window(&mut app);
        app.world_mut()
            .get_mut::<Window>(w)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(1400.0, 450.0)));
        app.update();
        let b = held(&app).aim;
        let right = V3::new(0.62f64.cos(), 0.0, -0.62f64.sin());
        assert!((b - a).dot(right) > 3.0, "aim moved right: {a:?} -> {b:?}");
    }

    #[test]
    fn buttons_and_keys_press_skills() {
        let mut app = app();
        button(&mut app, MouseButton::Left, true);
        app.update();
        assert_eq!(app.world().resource::<Pressed>().0, vec!["attack"]);
        assert!(held(&app).lmb);
        button(&mut app, MouseButton::Right, true);
        app.update();
        let h = held(&app);
        assert!(h.lmb && h.rmb);
        // both buttons with the sword: the bash is held
        assert!(h.held);
        button(&mut app, MouseButton::Left, false);
        button(&mut app, MouseButton::Right, false);
        app.update();
        let h = held(&app);
        assert!(!h.lmb && !h.rmb && !h.held);
        for (code, skill) in [
            (KeyCode::Space, "jump"),
            (KeyCode::KeyC, "dodge"),
            (KeyCode::KeyQ, "q"),
            (KeyCode::KeyE, "bash"),
        ] {
            key(&mut app, code, true);
            app.update();
            assert_eq!(app.world().resource::<Pressed>().0, vec![skill]);
            key(&mut app, code, false);
            app.update();
        }
        // holding E loads the bash: held while down
        key(&mut app, KeyCode::KeyE, true);
        app.update();
        app.update();
        assert!(held(&app).held);
        assert!(
            app.world().resource::<Pressed>().0.is_empty(),
            "a held key presses once"
        );
    }

    #[test]
    fn keys_switch_weapons_pause_and_more() {
        let mut app = app();
        let arm = |app: &App| arm_of(app.world().resource::<Game>());
        assert_eq!(arm(&app), "sword");
        for (code, want) in [
            (KeyCode::Digit2, "mallet"),
            (KeyCode::Digit3, "gun"),
            (KeyCode::Digit4, "mines"),
            (KeyCode::Digit1, "sword"),
            (KeyCode::KeyX, "mallet"),
        ] {
            key(&mut app, code, true);
            app.update();
            key(&mut app, code, false);
            app.update();
            assert_eq!(arm(&app), want);
        }
        // the gun has no Q: nothing is pressed
        key(&mut app, KeyCode::Digit3, true);
        app.update();
        key(&mut app, KeyCode::Digit3, false);
        app.update();
        key(&mut app, KeyCode::KeyQ, true);
        app.update();
        assert!(app.world().resource::<Pressed>().0.is_empty());
        key(&mut app, KeyCode::KeyQ, false);
        let tap = |app: &mut App, code: KeyCode| {
            key(app, code, true);
            app.update();
            key(app, code, false);
            app.update();
        };
        tap(&mut app, KeyCode::KeyP);
        assert!(app.world().resource::<Game>().paused);
        tap(&mut app, KeyCode::KeyP);
        assert!(!app.world().resource::<Game>().paused);
        tap(&mut app, KeyCode::KeyO);
        assert!(app.world().resource::<Flows>().on);
        tap(&mut app, KeyCode::Tab);
        assert!(app.world().resource::<Panels>().tuning);
        tap(&mut app, KeyCode::KeyF);
        assert_eq!(app.world().resource::<Game>().sim.cfg.stroke, "across");
        tap(&mut app, KeyCode::KeyG);
        assert_eq!(app.world().resource::<Game>().sim.gravity_wanted(), 0.5);
        // Shift: slow motion
        key(&mut app, KeyCode::ShiftLeft, true);
        for _ in 0..30 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.world().resource::<Game>().speed < 0.9);
    }
}
