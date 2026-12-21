//! The page around the fight (src/main.js panels and src/page.html), drawn with egui: the lines of plain words for
//! what happens (top left), the monster's health (top middle), the weapons and what each button does with the one in
//! hand (bottom left), what the monster answers with (top right), the tools (bottom right: systems, places, slow the
//! clash, tuning, new monster, reset), the tuning panel (Tab) writing straight into the sim's settings, and the legend
//! of the ship's flows while the systems overlay is on (O).
//! The same flat look as the page: bone buttons with ink text, ink when pressed, no rounding.
//! In someone else's game (main.js with NET) the page reads the host's game from the mirror (`net::Live`): weapon,
//! monster, new monster and reset go to the host as commands; the tuning sliders are shown but disabled (the host's
//! settings rule a shared game), and the places are for one player.
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::drive::hip;
use sim::{Cfg, Event};

use super::input::{self, Clock, GUNS, Lit, Pointer};
use super::overlay::{FLOWS, Flows, SHIELD_COLOR};
use super::view::Seen;
use super::{Game, Play};
use crate::net::{Live, NetInput, Shared};

const BONE: egui::Color32 = egui::Color32::from_rgb(0xf3, 0xe9, 0xd2);
const INK: egui::Color32 = egui::Color32::from_rgb(0x20, 0x22, 0x2e);
const HOVER: egui::Color32 = egui::Color32::from_rgb(0xff, 0xfa, 0xf0);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x8f, 0x7f, 0xd6);

/// One slider of the tuning panel: the setting, its label, range and step, how its value reads, and whether a
/// change needs a new game.
pub struct Slider {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub fmt: fn(f64) -> String,
    pub fresh: bool,
}

fn pct(v: f64) -> String {
    format!("{}%", (v * 100.0).round())
}
fn kg(v: f64) -> String {
    format!("{v} kg")
}
fn ms(v: f64) -> String {
    format!("{} ms", (v * 1000.0).round())
}
fn plain(v: f64) -> String {
    format!("{v}")
}

pub const SLIDERS: [Slider; 11] = [
    Slider {
        key: "force",
        label: "Slam and bash power",
        min: 0.1,
        max: 2.5,
        step: 0.1,
        fmt: pct,
        fresh: false,
    },
    Slider {
        key: "heat",
        label: "Blade heat",
        min: 0.0,
        max: 2.0,
        step: 0.05,
        fmt: pct,
        fresh: false,
    },
    Slider {
        key: "swordMass",
        label: "Sword weight",
        min: 3.0,
        max: 16.0,
        step: 0.5,
        fmt: kg,
        fresh: true,
    },
    Slider {
        key: "footing",
        label: "Footing",
        min: 0.2,
        max: 2.0,
        step: 0.05,
        fmt: pct,
        fresh: false,
    },
    Slider {
        key: "reaction",
        label: "Reaction time",
        min: 0.0,
        max: 0.8,
        step: 0.01,
        fmt: ms,
        fresh: false,
    },
    Slider {
        key: "mobs",
        label: "Small robots",
        min: 0.0,
        max: 16.0,
        step: 1.0,
        fmt: plain,
        fresh: false,
    },
    Slider {
        key: "life",
        label: "Monster health",
        min: 0.1,
        max: 5.0,
        step: 0.1,
        fmt: pct,
        fresh: true,
    },
    Slider {
        key: "speed",
        label: "Monster speed",
        min: 0.5,
        max: 1.5,
        step: 0.05,
        fmt: pct,
        fresh: false,
    },
    Slider {
        key: "limbMass",
        label: "Monster limb weight",
        min: 0.4,
        max: 4.0,
        step: 0.1,
        fmt: pct,
        fresh: true,
    },
    Slider {
        key: "toughness",
        label: "Monster armour",
        min: 0.3,
        max: 4.0,
        step: 0.1,
        fmt: pct,
        fresh: false,
    },
    Slider {
        key: "poise",
        label: "Monster balance",
        min: 0.3,
        max: 3.0,
        step: 0.1,
        fmt: pct,
        fresh: false,
    },
];

/// A setting of the sim by its JS name.
pub fn cfg_value(c: &mut Cfg, key: &str) -> Option<f64> {
    Some(match key {
        "force" => c.force,
        "heat" => c.heat,
        "swordMass" => c.sword_mass,
        "footing" => c.footing,
        "reaction" => c.reaction,
        "mobs" => c.mobs as f64,
        "life" => c.life,
        "speed" => c.speed,
        "limbMass" => c.limb_mass,
        "toughness" => c.toughness,
        "poise" => c.poise,
        _ => return None,
    })
}
pub fn set_cfg(c: &mut Cfg, key: &str, v: f64) {
    match key {
        "force" => c.force = v,
        "heat" => c.heat = v,
        "swordMass" => c.sword_mass = v,
        "footing" => c.footing = v,
        "reaction" => c.reaction = v,
        "mobs" => c.mobs = v.round().max(0.0) as usize,
        "life" => c.life = v,
        "speed" => c.speed = v,
        "limbMass" => c.limb_mass = v,
        "toughness" => c.toughness = v,
        "poise" => c.poise = v,
        _ => {}
    }
}

pub const FOES: [(&str, &str); 6] = [
    ("any", "Anything"),
    ("tail", "Tail"),
    ("claw", "Claw"),
    ("wing", "Wing"),
    ("leg", "Raised leg"),
    ("none", "Nothing"),
];
pub const SKILLS: [(&str, &str); 6] = [
    ("attack", "LMB"),
    ("block", "RMB"),
    ("q", "Q"),
    ("bash", "E"),
    ("jump", "Space"),
    ("dodge", "C"),
];
/// What each button does with each weapon; None does nothing.
pub fn kit(arm: &str, k: &str) -> Option<&'static str> {
    match (arm, k) {
        ("sword", "name") => Some("Sword and shield"),
        ("sword", "attack") => Some("Sword"),
        ("sword", "block") => Some("Block"),
        ("sword", "q") => Some("Thrust"),
        ("sword", "bash") => Some("Shield bash (hold to load)"),
        ("mallet", "name") => Some("Magnetic pinch"),
        ("mallet", "attack") => Some("Hammer (bank full: the coil jams what it hits)"),
        ("mallet", "block") => Some("Block with the haft"),
        ("mallet", "q") => Some("Leap slam"),
        ("mallet", "bash") => Some("Crushing blow (hold to load)"),
        ("gun", "name") => Some("Ablation laser"),
        ("gun", "attack") => Some("Pulse (at your feet: launches you)"),
        ("gun", "bash") => Some("Loaded pulse (hold to load)"),
        ("mines", "name") => Some("Lightning charges"),
        ("mines", "attack") => Some("Throw a charge"),
        ("mines", "bash") => Some("Set them all off"),
        ("whip", "name") => Some("Monofilament whip"),
        ("whip", "attack") => Some("Lash"),
        ("whip", "q") => Some("Grab (hold: drag to aim; let go: throw)"),
        (_, "dodge") => Some("Dodge"),
        (_, "jump") => Some("Jump"),
        _ => None,
    }
}

/// The lines of plain words (main.js `say` and #story): at most four, each gone after 4.2 seconds, the same line not
/// twice within a second.
#[derive(Resource, Default, Clone, Debug)]
pub struct Story {
    /// (text, real time it appeared)
    pub lines: Vec<(String, f64)>,
    last: String,
    last_at: f64,
    /// the real clock, set each frame
    pub now: f64,
    /// how many of the host's lines have been told (in someone else's game)
    pub heard: usize,
}

impl Story {
    /// A line. t: the sim's time (so a repeated line is held back by game time, as main.js does).
    pub fn say(&mut self, text: &str, t: f64) {
        if text == self.last && t - self.last_at < 1.0 {
            return;
        }
        self.last = text.to_string();
        self.last_at = t;
        self.lines.push((text.to_string(), self.now));
        while self.lines.len() > 4 {
            self.lines.remove(0);
        }
    }
    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

/// Which panels are open.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Panels {
    /// the tuning panel (Tab)
    pub tuning: bool,
}

/// Is the pointer on a panel (so a click there is not an attack)? Set each frame from egui.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct UiWants {
    pub pointer: bool,
    pub keyboard: bool,
}

/// The monster's health bar as shown: it falls slowly behind the real one.
#[derive(Resource, Default)]
struct Life {
    shown: f64,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        // readable at 4K: egui zoomed to the screen, plus the player's own size (Ctrl+= / Ctrl+-, the panel's slider)
        if !app.is_plugin_added::<crate::uiscale::UiScalePlugin>() {
            app.add_plugins(crate::uiscale::UiScalePlugin);
        }
        app.init_resource::<Story>()
            .init_resource::<Panels>()
            .init_resource::<UiWants>()
            .init_resource::<Flows>()
            .insert_resource(Life { shown: 1.0 })
            .add_systems(Update, tell.in_set(Play::Draw))
            .add_systems(EguiPrimaryContextPass, page);
    }
}

// ---------------------------------------------------------------- the lines

/// The ship's machines in plain words.
fn nm(id: &str) -> String {
    match id {
        "reactor" => "reactor",
        "pump" => "coolant pump",
        "breaker" => "breaker",
        "throttle" => "engine throttle",
        "shield_reactor" => "reactor shield",
        "shield_shaft" => "shaft shield",
        "lock_chamber" => "chamber lock",
        "chamber_door" => "chamber door",
        "cage_door" => "cage door",
        "fabricator" => "fabricator",
        "charger_bay" => "bay charger",
        "charger_hold" => "hold charger",
        "station" => "station",
        "gravity_device" => "gravity device",
        "bypass_hold" => "bypass valve",
        "scrap_hold" => "scrap pile",
        _ => return id.replace('_', " "),
    }
    .to_string()
}
fn room_name(id: &str) -> String {
    match id {
        "reactor_room" => "reactor room".into(),
        "fab_bay" => "fabrication bay".into(),
        "shaft" => "shaft".into(),
        "cargo_hold" => "cargo hold".into(),
        _ => id.to_string(),
    }
}
fn cap(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
/// "a, b and c"
fn list(ids: &str) -> String {
    let names: Vec<String> = ids.split(',').filter(|s| !s.is_empty()).map(nm).collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
    }
}
/// A robot's part (or a giant's limb) in words: "uarmL" is the upper arm.
fn part_name(role: &str) -> String {
    let base = role.strip_suffix(['L', 'R']).unwrap_or(role);
    match base {
        "uarm" => "upper arm",
        "farm" => "forearm",
        "thigh" => "thigh",
        "shin" => "shin",
        "foot" => "foot",
        "torso" => "body",
        "pelvis" => "hips",
        "head" => "head",
        other => other,
    }
    .to_string()
}
fn the(w: &str) -> String {
    if w == "body" { "monster".into() } else { w.to_string() }
}
fn move_name(m: &str) -> &'static str {
    match m {
        "leap" => "Slam",
        "bash" => "Bash",
        "dodge" => "Dodge",
        "swing" => "Swing",
        "chop" => "Chop",
        "thrust" => "Thrust",
        _ => "",
    }
}

/// The line for one event, if it has one (main.js `shipLine` and `story`): worded by what moved what, never by which
/// limb it was.
pub fn line_for(e: &Event, me: usize, arm: &str, held: f64) -> Option<String> {
    let t = |k: &str| e.text(k).unwrap_or("").to_string();
    let n = |k: &str| e.num(k).unwrap_or(0.0);
    let b = |k: &str| e.flag(k).unwrap_or(false);
    let what = t("what");
    Some(match e.kind {
        "machine" => {
            if e.who != me {
                return None;
            }
            let id = nm(&t("id"));
            if b("sealed") {
                format!("The {id} is sealed: nothing gets through")
            } else if n("shield") > 0.0 && n("dealt") == 0.0 {
                format!("The {id}'s shield takes the blow")
            } else if b("armor") {
                format!("Too light for the {id}'s armour")
            } else {
                return None;
            }
        }
        "door" => format!("{} {}", cap(&nm(&t("id"))), if b("locked") { "shuts" } else { "opens" }),
        "sys" => {
            let id = t("id");
            match what.as_str() {
                "broken" => format!("{} broken", cap(&nm(&id))),
                "damaged" if n("health") <= 0.5 => format!("{} badly damaged", cap(&nm(&id))),
                "repaired" => format!("{} repaired", cap(&nm(&id))),
                "patched" => format!("A stopgap on the {}", nm(&id)),
                "shield_down" => format!("{} down: the {} are open", cap(&nm(&id)), list(&t("covers"))),
                "shield_up" => format!("{} back up", cap(&nm(&id))),
                "overheating" => "The reactor runs hot".into(),
                "throttled" => format!("The reactor throttles down to {}%", (n("output") * 100.0).round()),
                "cooled" => "The reactor cools".into(),
                "shed" => format!("The {} goes dark", room_name(&id)),
                "restored" => format!("Power back in the {}", room_name(&id)),
                "gravity_lost" => "Gravity in the shaft swings back down".into(),
                "gravity_restored" => "The shaft wall holds you again".into(),
                "starved" => "The fabricator runs out of scrap".into(),
                "rerouted" => "Coolant rerouted through the cargo hold".into(),
                "robot_out" => "A new robot walks out of the fabricator".into(),
                "gravity" => format!("Gravity holds at {}%", (n("strength") * 100.0).round()),
                _ => return None,
            }
        }
        "zwake" => "The small robots stir".into(),
        "dragged" => "Dragged down by robots".into(),
        "zhit" if t("what") == "laser" => "A cutter's laser burns you".into(),
        "zhit" if held == 1.0 => "A robot grabs hold".into(),
        "zsever" => format!("Cuts off a robot's {what}"),
        "zdie" => match t("kind").as_str() {
            "cut" => "Robot cut in half".into(),
            "shock" => "Robot burnt out by lightning".into(),
            "blunt" => "Robot smashed to pieces".into(),
            "pierce" => "Robot burned through".into(),
            _ => return None,
        },
        "stick" if what != "ground" && what != "debris" => format!("Charge sticks to the {what}"),
        "trigger" => {
            if n("n") > 1.0 {
                format!("Sets off {} charges", n("n"))
            } else {
                "Sets off the charge".into()
            }
        }
        "dry" => "The rack is empty: the next charge is printing".into(),
        "fizzle" => "No air: the charge only flickers".into(),
        "vent" => {
            if b("air") {
                "The air comes back in".into()
            } else {
                "Vented: no air, no lightning (B lets it back)".into()
            }
        }
        "burnt" => "A robot's actuators burn out for good".into(),
        "wrap" => format!("The line wraps the {what}"),
        "pinch" => {
            let part = t("part");
            let part = part_name(&part);
            if t("what") == "giant" {
                format!("The coil fires: the monster's {part} goes numb")
            } else {
                format!("The coil fires: the robot's {part} jams")
            }
        }
        "overheat" => "The laser overheats: shut off, venting".into(),
        "cooled" => "The laser is cool enough to fire".into(),
        "crushed" => format!("The robot's {} is crushed for good", part_name(&t("what"))),
        "unlocked" => format!("The lock gives: the robot's {} drops off whole", part_name(&t("what"))),
        "unwrap" if n("s") > 3.0 => format!("Throws the {what}"),
        "yank" => "Yanks a robot off its feet".into(),
        "worn" => "Worn through: the cut part comes away".into(),
        "notice" if what != "debris" && what != "robot" => {
            if b("air") {
                format!("Twists in the air to meet the {what}")
            } else if t("plan") == "chop" {
                format!("Sees the {what}, winds up to chop it")
            } else if arm == "sword" {
                format!("Sees the {what}, shield {}", t("side"))
            } else if hip(arm) {
                format!("Sees the {what} coming")
            } else {
                format!("Sees the {what}, braces")
            }
        }
        "through" => format!("{} carries on through the {}", move_name(&t("mode")), the(&what)),
        "deflected" if t("mode") != "bash" => {
            format!("{} knocked off course by the {}", move_name(&t("mode")), the(&what))
        }
        "stopped" if t("mode") != "bash" => format!("{} stopped by the {}", move_name(&t("mode")), the(&what)),
        "meet" if t("mode") != "swing" => format!("{} meets the {}", move_name(&t("mode")), the(&what)),
        "block" if what != "debris" && n("s") > 0.8 => format!("Blocks the {}", the(&what)),
        "bash" => format!("Bashes the {}", the(&what)),
        "sever" => format!("Cuts off the {what}"),
        "guarded" => "Monster guards its side".into(),
        "shove" if t("where") != "front" => {
            let mine = b("mine");
            let w = match (t("where").as_str(), mine) {
                ("back", true) => "from behind",
                ("back", false) => "Hits it from behind",
                ("side", true) => "on its open side",
                ("side", false) => "Hits its open side",
                ("guard", true) => "into its guard",
                ("guard", false) => "Runs into its guard",
                _ => return None,
            };
            format!("{}{w}", if mine { "Blast " } else { "" })
        }
        "loaded" => "Fully loaded".into(),
        "solid" => format!("Solid block, stops the {}", the(&what)),
        "broken" => {
            if b("held") {
                "Block pointed the wrong way".into()
            } else {
                "Too strong, shield knocked aside".into()
            }
        }
        "finish" => match t("kind").as_str() {
            "cut" => "Cut clean through".into(),
            "blunt" if arm == "mines" => "Blown to pieces".into(),
            "blunt" => "Smashed to pieces".into(),
            "pierce" => "Burned a hole straight through".into(),
            _ => return None,
        },
        "stagger" => "Monster staggers".into(),
        "topple" => "Monster goes down".into(),
        "fall" => {
            if b("air") {
                "Swatted out of the air".into()
            } else {
                "Thrown off its feet".into()
            }
        }
        "disarm" => "Sword torn from its hand".into(),
        "down" => "Monster destroyed. T brings a new one".into(),
        _ => return None,
    })
}

/// The sim's events since the last frame, told as lines.
fn tell(time: Res<Time<Real>>, game: Res<Game>, shared: Option<Res<Shared>>, mut story: ResMut<Story>) {
    let now = time.elapsed_secs_f64();
    story.now = now;
    story.lines.retain(|(_, at)| now - at < 4.2);
    // in someone else's game the host's events are in Game::events too (net.rs), and the rest is the mirror's
    let live = Live::of(&game, shared.as_deref());
    let me = live.me();
    let arm = live.arm();
    let held = live.held();
    let lines: Vec<String> = game.events.iter().filter_map(|e| line_for(e, me, arm, held)).collect();
    let t = live.time();
    // what the host says (who you are, a full game)
    if let Some(sh) = shared.as_deref() {
        for l in &sh.said[story.heard.min(sh.said.len())..] {
            story.say(l, t);
        }
        story.heard = sh.said.len();
    }
    for l in lines {
        story.say(&l, t);
    }
}

// ---------------------------------------------------------------- the page

fn style(ctx: &egui::Context) {
    ctx.global_style_mut(|s| {
        s.visuals.widgets.inactive.weak_bg_fill = BONE;
        s.visuals.widgets.inactive.bg_fill = BONE;
        s.visuals.widgets.inactive.fg_stroke.color = INK;
        s.visuals.widgets.hovered.weak_bg_fill = HOVER;
        s.visuals.widgets.hovered.bg_fill = HOVER;
        s.visuals.widgets.hovered.fg_stroke.color = INK;
        s.visuals.widgets.active.weak_bg_fill = INK;
        s.visuals.widgets.active.fg_stroke.color = BONE;
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.noninteractive,
        ] {
            w.corner_radius = egui::CornerRadius::ZERO;
            w.bg_stroke = egui::Stroke::NONE;
        }
        s.spacing.button_padding = egui::vec2(14.0, 8.0);
        s.spacing.item_spacing = egui::vec2(4.0, 4.0);
        for (ts, size) in [
            (egui::TextStyle::Button, 15.0),
            (egui::TextStyle::Body, 15.0),
            (egui::TextStyle::Small, 12.0),
        ] {
            if let Some(f) = s.text_styles.get_mut(&ts) {
                f.size = size;
            }
        }
    });
}

/// A flat button: ink when pressed. key: the key that does the same, shown faintly first.
fn button(ui: &mut egui::Ui, key: &str, label: &str, pressed: bool) -> bool {
    let (bg, fg) = if pressed { (INK, BONE) } else { (BONE, INK) };
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(15.0);
    if !key.is_empty() {
        job.append(
            key,
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color: fg.gamma_multiply(0.6),
                ..default()
            },
        );
    }
    job.append(
        label,
        if key.is_empty() { 0.0 } else { 9.0 },
        egui::TextFormat {
            font_id: font,
            color: fg,
            ..default()
        },
    );
    let r = ui.add(egui::Button::new(job).fill(bg).corner_radius(0));
    if r.clicked() {
        r.surrender_focus();
        return true;
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn page(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut story: ResMut<Story>,
    mut panels: ResMut<Panels>,
    mut wants: ResMut<UiWants>,
    mut flows: ResMut<Flows>,
    mut clock: ResMut<Clock>,
    mut pointer: ResMut<Pointer>,
    mut life: ResMut<Life>,
    lit: Res<Lit>,
    time: Res<Time<Real>>,
    shared: Option<Res<Shared>>,
    mut net: Option<ResMut<NetInput>>,
    seen: Res<Seen>,
    mut scale: ResMut<crate::uiscale::UiScale>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    style(ctx);
    let real = time.delta_secs_f64().min(0.05);
    let now = time.elapsed_secs_f64();
    let screen = ctx.content_rect();
    let g = &mut *game;
    let shared = shared.as_deref();
    // in someone else's game: what the host's game holds, as the mirror has it
    let joined = shared.is_some() && net.is_some();
    let (alive, hp, full, arm, stroke, map_name, t, in_ship) = {
        let live = Live::of(g, shared);
        let (alive, hp, full) = live.giant();
        (
            alive,
            hp,
            full,
            live.arm(),
            live.stroke(),
            live.map_name().to_string(),
            live.time(),
            live.map().is_some(),
        )
    };
    // ---- the lines, top left
    egui::Area::new(egui::Id::new("story"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(24.0, 20.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (l, _) in &story.lines {
                egui::Frame::new()
                    .fill(INK)
                    .inner_margin(egui::Margin {
                        left: 13,
                        right: 13,
                        top: 5,
                        bottom: 4,
                    })
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(l).color(BONE).size(23.0))
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
            }
        });
    // ---- the monster's health, top middle
    let hp = if full > 0.0 { (hp / full).max(0.0) } else { 0.0 };
    life.shown = if hp > life.shown {
        hp
    } else {
        life.shown + (hp - life.shown) * (real * 3.0).min(1.0)
    };
    if alive || life.shown >= 0.01 {
        let w = 420f32.min(screen.width() * 0.34);
        let r = egui::Rect::from_min_size(egui::pos2(screen.center().x - w / 2.0, 24.0), egui::vec2(w, 16.0));
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("life")));
        p.rect_filled(r, 0, INK);
        let inner = r.shrink(4.0);
        let bar = |k: f64| egui::Rect::from_min_size(inner.min, egui::vec2(inner.width() * k as f32, inner.height()));
        p.rect_filled(bar(life.shown.clamp(0.0, 1.0)), 0, BONE);
        p.rect_filled(bar(hp.clamp(0.0, 1.0)), 0, VIOLET);
    }
    // ---- weapons and skills, bottom left
    let mut want_arm = None;
    egui::Area::new(egui::Id::new("arms"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(24.0, -70.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, k) in GUNS.iter().enumerate() {
                    if button(ui, &format!("{}", i + 1), kit(k, "name").unwrap_or(k), *k == arm) {
                        want_arm = Some(*k);
                    }
                }
            });
        });
    if let Some(k) = want_arm {
        match net.as_deref_mut().filter(|_| joined) {
            Some(n) => input::net::equip(n, k),
            None => input::equip(g, k),
        }
    }
    let way = match stroke.as_str() {
        "across" => ", sideways",
        "down" => ", downward",
        _ => "",
    };
    egui::Area::new(egui::Id::new("skills"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(24.0, -22.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (k, key) in SKILLS {
                    let Some(label) = kit(arm, k) else { continue };
                    let on = lit.on(k, now);
                    let (bg, fg) = if on { (INK, BONE) } else { (BONE, INK) };
                    let mut job = egui::text::LayoutJob::default();
                    let font = egui::FontId::proportional(15.0);
                    let faint = egui::TextFormat {
                        font_id: font.clone(),
                        color: fg.gamma_multiply(0.6),
                        ..default()
                    };
                    let full = egui::TextFormat {
                        font_id: font.clone(),
                        color: fg,
                        ..default()
                    };
                    job.append(key, 0.0, faint.clone());
                    job.append(label, 9.0, full.clone());
                    if k == "attack" && !hip(arm) {
                        job.append(way, 0.0, full);
                        job.append("F", 6.0, faint);
                    }
                    egui::Frame::new()
                        .fill(bg)
                        .inner_margin(egui::Margin {
                            left: 14,
                            right: 14,
                            top: 9,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            ui.label(job);
                        });
                }
                // the lightning charges: what is in the rack, and whether there is air for them
                if arm == "mines"
                    && let Some(&(held, air)) = seen.rack.get(seen.me)
                {
                    let most = sim::charges::CHARGE::RACK;
                    let n = (held.floor() as usize).min(most);
                    let text = format!("Rack {n}/{most}{}", if air { "" } else { "   no air" });
                    egui::Frame::new()
                        .fill(if air { BONE } else { INK })
                        .inner_margin(egui::Margin {
                            left: 14,
                            right: 14,
                            top: 9,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(text)
                                    .color(if air { INK } else { BONE })
                                    .size(15.0),
                            );
                        });
                }
            });
        });
    // ---- what the monster answers with, top right
    egui::Area::new(egui::Id::new("foe"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-24.0, 20.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new("Monster answers with").color(INK).strong())
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
                ui.horizontal(|ui| {
                    for (k, label) in FOES {
                        if button(ui, "", label, g.sim.cfg.foe == k) {
                            // in someone else's game the host's setting changes too (main.js setFoe)
                            if let Some(n) = net.as_deref_mut().filter(|_| joined) {
                                input::net::foe(n, k);
                            }
                            g.sim.cfg.foe = k.to_string();
                        }
                    }
                });
            });
        });
    // ---- the tools, bottom right
    let mut act = None;
    egui::Area::new(egui::Id::new("tools"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -22.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if button(ui, "O", "Systems", flows.on) {
                    act = Some("systems");
                }
                if button(ui, "K", "Places", map_name != "ship") {
                    act = Some("places");
                }
                if button(ui, "", "Slow the clash", clock.slow_clash) {
                    act = Some("slow");
                }
                if button(ui, "Tab", "Tune", panels.tuning) {
                    act = Some("tune");
                }
                if button(ui, "T", "New monster", false) {
                    act = Some("respawn");
                }
                if button(ui, "R", "Reset", false) {
                    act = Some("reset");
                }
            });
        });
    if let Some(n) = net.as_deref_mut().filter(|_| joined) {
        match act {
            Some("places") => story.say("These places are for one player for now", t),
            Some("respawn") => input::net::respawn(n),
            Some("reset") => input::net::reset(n),
            _ => {}
        }
        if matches!(act, Some("places" | "respawn" | "reset")) {
            act = None;
        }
    }
    match act {
        Some("systems") => {
            flows.on = !flows.on;
            if flows.on && !in_ship {
                story.say("Systems show in the ship only", t);
            }
        }
        Some("places") => input::places(g, &mut story, &mut clock, &mut pointer, None),
        Some("slow") => clock.slow_clash = !clock.slow_clash,
        Some("tune") => panels.tuning = !panels.tuning,
        Some("respawn") => input::respawn(g, &mut story),
        Some("reset") => input::reset(g, &mut story, &mut clock, &mut pointer),
        _ => {}
    }
    // ---- the tuning panel
    if panels.tuning {
        let mut fresh_now = false;
        let mut defaults = false;
        egui::Area::new(egui::Id::new("panel"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -70.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(BONE)
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 18,
                        top: 16,
                        bottom: 14,
                    })
                    .show(ui, |ui| {
                        ui.set_width(244.0);
                        ui.visuals_mut().override_text_color = Some(INK);
                        ui.visuals_mut().selection.bg_fill = INK;
                        ui.visuals_mut().widgets.inactive.bg_fill = egui::Color32::from_rgb(0xc9, 0xc0, 0xab);
                        ui.spacing_mut().slider_width = 244.0;
                        for s in &SLIDERS {
                            let Some(mut v) = cfg_value(&mut g.sim.cfg, s.key) else {
                                continue;
                            };
                            ui.horizontal(|ui| {
                                ui.label(s.label);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label((s.fmt)(v));
                                });
                            });
                            // the host's settings rule a shared game
                            let r = ui.add_enabled(
                                !joined,
                                egui::Slider::new(&mut v, s.min..=s.max)
                                    .step_by(s.step)
                                    .show_value(false),
                            );
                            if r.changed() {
                                set_cfg(&mut g.sim.cfg, s.key, v);
                            }
                            if (r.drag_stopped() || (r.clicked() && !r.dragged())) && s.fresh {
                                fresh_now = true;
                            }
                            if r.drag_stopped() || r.clicked() {
                                r.surrender_focus();
                            }
                            ui.add_space(3.0);
                        }
                        // the interface's own size, for this session (also Ctrl+= / Ctrl+-)
                        ui.label("Interface size");
                        let mut pct = (scale.user * 100.0).round();
                        let r = ui.add(egui::Slider::new(&mut pct, 50.0..=300.0).step_by(5.0).show_value(false));
                        if r.changed() {
                            scale.user = pct / 100.0;
                        }
                        if r.drag_stopped() || r.clicked() {
                            r.surrender_focus();
                        }
                        ui.add_space(3.0);
                        let r = ui.add(
                            egui::Button::new(egui::RichText::new("Back to defaults").underline().color(INK))
                                .frame(false),
                        );
                        if r.clicked() {
                            defaults = true;
                        }
                    });
            });
        if let Some(n) = net.as_deref_mut().filter(|_| joined) {
            // main.js: the defaults, then a reset, which in someone else's game is the host's
            if defaults {
                input::net::reset(n);
            }
            defaults = false;
            fresh_now = false;
        }
        if defaults {
            let (foe, map) = (g.sim.cfg.foe.clone(), g.sim.cfg.map.clone());
            g.sim.cfg = Cfg {
                foe,
                map,
                seed: g.sim.cfg.seed,
                ..input::play_cfg()
            };
            fresh_now = true;
        }
        if fresh_now {
            input::reset(g, &mut story, &mut clock, &mut pointer);
        }
    }
    // ---- the ship's flows, while the systems overlay is on
    if flows.on {
        egui::Area::new(egui::Id::new("flows"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-24.0, 130.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(INK)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Ship systems").color(BONE));
                        ui.add_space(2.0);
                        let swatch = |ui: &mut egui::Ui, c: egui::Color32, h: f32, name: &str, look: &str| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
                                let bar = egui::Rect::from_center_size(r.center(), egui::vec2(26.0, h));
                                ui.painter().rect_filled(bar, 0, c);
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.label(egui::RichText::new(name).color(BONE));
                                    ui.label(egui::RichText::new(look).color(BONE.gamma_multiply(0.7)).small());
                                });
                            });
                        };
                        for f in &FLOWS {
                            swatch(ui, web(f.color), 5.0, f.name, f.look);
                        }
                        swatch(
                            ui,
                            web(SHIELD_COLOR).gamma_multiply(0.6),
                            12.0,
                            "Machine shield",
                            "hex lattice; gaps as it drains",
                        );
                    });
            });
    }
    wants.pointer = ctx.is_pointer_over_egui() || ctx.egui_wants_pointer_input();
    wants.keyboard = false;
    Ok(())
}

fn web(h: &str) -> egui::Color32 {
    let n = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0);
    egui::Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_reach_every_setting() {
        let mut c = Cfg::default();
        for s in &SLIDERS {
            assert!(cfg_value(&mut c, s.key).is_some(), "{} has no setting", s.key);
            set_cfg(&mut c, s.key, s.max);
            assert_eq!(cfg_value(&mut c, s.key), Some(s.max));
        }
    }

    #[test]
    fn lines_read_as_the_page_wrote_them() {
        let mut s = Story::default();
        s.say("Fully loaded", 0.0);
        s.say("Fully loaded", 0.5);
        assert_eq!(s.lines.len(), 1);
        s.say("Fully loaded", 1.5);
        assert_eq!(s.lines.len(), 2);
        for i in 0..6 {
            s.say(&format!("line {i}"), 2.0);
        }
        assert_eq!(s.lines.len(), 4);
        assert_eq!(list("pump,breaker,reactor"), "coolant pump, breaker and reactor");
    }
}
