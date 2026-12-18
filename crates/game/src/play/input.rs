//! The player's keys and mouse (the input half of src/main.js): WASD moves relative to the camera, the mouse aims at
//! the floor the fighter stands on, buttons and keys use skills, and the part of the giant or a robot under the mouse
//! is what attacks go for. Each frame fills `Game::held[me]`; each press goes through `Game::drivers[me].press`,
//! exactly as main.js hands them to its Driver.
//!   WASD move, mouse aim, 1/2/3/4 or X weapon, left click attack (hold to repeat), right click block (not the gun),
//!   Q thrust (sword) or leap slam (mallet), E loaded move (hold to load) or, with mines, set them all off, F stroke
//!   direction, O ship systems overlay, Space jump (again in the air: booster down), C dodge, G gravity test (100, 50,
//!   20, 0, 150%), K places in turn (ship, deep room, great hall), Shift slow motion, T new monster, R reset, P pause,
//!   Tab tuning panel. The camera's keys (middle drag, wheel, V) and the look (L) belong to the view.
//! The slow motion of main.js `tick` is here too: Shift, a short beat of slow motion as the fighter and the giant
//! meet, and a freeze on impact, all through `Game::speed`.
use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::core::{Owner, PartId};
use sim::drive::{hip, q_skill};
use sim::math::{Q4, V3};
use sim::{Cfg, Event, Sim};

use super::overlay::Flows;
use super::ui::{Panels, Story, UiWants};
use super::{Game, Play};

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
    seen: usize,
}

impl Default for Clock {
    fn default() -> Self {
        Clock {
            scale: 1.0,
            slow_clash: true,
            hold: 0.0,
            after: 0.0,
            freeze: 0.0,
            seen: 0,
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
            .add_systems(Update, (keys, steer, clock).chain().in_set(Play::Input));
    }
}

/// The events not read yet by this reader, out of the sim's list (STAND-IN until the play module hands out each
/// frame's events: the list is never drained here, so a reader keeps its own place in it).
pub fn fresh<'a>(events: &'a [Event], seen: &mut usize) -> &'a [Event] {
    if events.len() < *seen {
        *seen = 0;
    }
    let out = &events[*seen..];
    *seen = events.len();
    out
}

// ---------------------------------------------------------------- what the keys and buttons do

/// The weapons in key order (main.js `guns`, KIT order).
pub const GUNS: [&str; 4] = ["sword", "mallet", "gun", "mines"];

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
    clock.seen = 0;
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
            "The great hall: walk the bridge to the tower. V: the low camera (the mouse looks around); wheel: zoom far out"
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
) {
    pressed.0.clear();
    let now = time.elapsed_secs_f64();
    let wants = wants.map(|w| *w).unwrap_or_default();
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
        if hit(KeyCode::KeyQ) {
            press(g, &mut pointer, &mut lit, &mut pressed, "q", now);
        }
        if hit(KeyCode::KeyE) {
            press(g, &mut pointer, &mut lit, &mut pressed, "bash", now);
        }
        if hit(KeyCode::KeyF) {
            stroke(g, &mut story);
        }
        for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4]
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
    if me >= g.sim.crew.len() {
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
    let f = &g.sim.crew[me].f;
    let pos = f.pos;
    if g.sim.map.is_none() && !g.sim.deep && pos.length() > 22.0 && wish.dot(pos) > 0.0 {
        wish = V3::ZERO; // the arena's edge; in the ship the walls do this, the deep room and the hall have their own
    }
    // the mouse points at the floor the fighter stands on
    let floor = 0.6 + f.gy;
    let ray = match (windows.iter().next(), cam.as_ref()) {
        (Some(w), Some((t, p))) => w.cursor_position().map(|c| {
            let fov = match p {
                Projection::Perspective(p) => p.fov,
                _ => std::f32::consts::FRAC_PI_4,
            };
            cursor_ray(c, Vec2::new(w.width(), w.height()), t, fov)
        }),
        _ => None,
    };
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
    let on = if arm == "gun" { pointer.hover } else { t };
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
    };
    lit.bash = held;
}

/// main.js `tick`'s clock: slow motion on Shift, a short beat of slow motion as they meet, a freeze on impact.
fn clock(
    time: Res<Time<Real>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
) {
    let real = time.delta_secs_f64().min(0.05);
    let g = &mut *game;
    let c = &mut *clock;
    // the events since the last frame: impacts freeze the picture a moment
    for e in fresh(&g.sim.events, &mut c.seen) {
        match e.kind {
            "meet" => c.freeze = 0.06,
            "zdie" => c.freeze = c.freeze.max(0.035),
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

/// The settings the page starts with (main.js PLAY): the ship, with a pack of small robots.
pub fn play_cfg() -> Cfg {
    Cfg {
        mobs: 6,
        map: "ship".into(),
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
