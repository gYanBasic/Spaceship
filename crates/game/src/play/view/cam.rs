//! The game camera (src/view.js `draw`, its end): high and tilted, following the fighter you play but leaning toward
//! the giant when it is near (in the ship, only when nothing solid is between them), shaken by hard hits. In the great
//! hall V gives a low camera behind the fighter. `controls` takes the view's keys and mouse: the middle button turns
//! it (`turn`), the wheel zooms (`zoom`), V switches the low camera (`eye`, `eye_turn`, `eye_tilt`), L the look.
use bevy::prelude::*;

use super::{Dice, Seen};

/// Where the camera is and what it is asked to do.
#[derive(Resource, Clone, Debug)]
pub struct Cam {
    /// what it looks at, eased toward the fighter
    pub focus: Vec3,
    /// how far back it stands (m); the wheel zooms between 14 and 46 (260 in the great hall)
    pub zoom: f32,
    /// the turn about the vertical: it looks in from one corner, so facing pairs never hide each other
    pub turn: f32,
    /// the great hall's low camera (V)
    pub eye: bool,
    pub eye_turn: f32,
    pub eye_tilt: f32,
    /// how hard it shakes now, fading fast
    pub shake: f32,
    /// how clear the line to the giant is (eased; the ship only)
    pub see: Option<f32>,
    /// the focus jumps to the fighter at the next frame rather than easing there
    pub snap: bool,
}

impl Default for Cam {
    fn default() -> Self {
        Cam {
            focus: Vec3::new(0.0, 1.0, 3.0),
            zoom: 27.0,
            turn: 0.62,
            eye: false,
            eye_turn: 0.0,
            eye_tilt: 0.08,
            shake: 0.0,
            see: None,
            snap: true,
        }
    }
}

impl Cam {
    /// The farthest the wheel may zoom out: the great hall shows its size.
    pub fn zoom_limit(map: &str) -> f32 {
        if map == "hall" { 260.0 } else { 46.0 }
    }
}

/// The game's camera.
#[derive(Component)]
pub struct GameCamera;

const PITCH: f32 = 0.74;

/// The great hall's game camera: lower, farther back and wider than the arenas', looking ahead of the fighter down
/// the nave so the heat shield and the bore's glow ring sit in the top of the frame and the fighter in the bottom.
pub const HALL_ZOOM: f32 = 40.0;
const HALL_PITCH: f32 = 0.57;
const HALL_FOV: f32 = 36.0;
/// how far ahead of the fighter it looks, as a share of the zoom
const HALL_AHEAD: f32 = 0.35;

/// Where the high game camera stands and what it looks at, for a focus point, turn and zoom on a map (the viewer's
/// --shots use it too): returns the eye, the point looked at and the vertical field of view (radians).
pub fn rig(map: &str, focus: Vec3, turn: f32, d: f32) -> (Vec3, Vec3, f32) {
    let (pitch, fov, ahead) = if map == "hall" {
        (HALL_PITCH, HALL_FOV, HALL_AHEAD)
    } else {
        (PITCH, 26.0, 0.0)
    };
    let back = Vec3::new(turn.sin(), 0.0, turn.cos());
    let eye = focus + back * pitch.cos() * d + Vec3::Y * pitch.sin() * d;
    (eye, focus - back * ahead * d, fov.to_radians())
}

use super::Looks;
use crate::play::ui::{Story, UiWants};
use crate::voxels::Look;
use bevy::input::mouse::MouseWheel;
use bevy::window::PrimaryWindow;

pub fn follow(
    seen: Res<Seen>,
    mut cam: ResMut<Cam>,
    mut dice: ResMut<Dice>,
    mut q: Query<(&mut Transform, &mut Projection), With<GameCamera>>,
    mut map: Local<String>,
) {
    let Some(f) = seen.mine() else { return };
    if *map != seen.map {
        // the great hall turns the camera behind the fighter as it starts, looking down the nave
        // and stands farther back there
        let hall = seen.map == "hall";
        cam.turn = if hall { crate::hall::bay::views::game_turn() } else { 0.62 };
        if hall {
            cam.zoom = HALL_ZOOM;
        } else if map.as_str() == "hall" {
            cam.zoom = Cam::default().zoom;
        }
        *map = seen.map.clone();
    }
    let Ok((mut tf, mut proj)) = q.single_mut() else { return };
    let real = seen.real;
    let m = seen.giant.at;
    let gap = Vec2::new(f.pos.x - m.x, f.pos.z - m.z).length();
    let mut lean = if gap < 12.0 {
        0.45
    } else {
        (0.45 - (gap - 12.0) * 0.1).max(0.0)
    };
    if seen.map == "ship" {
        let see = if seen.see_giant { 1.0 } else { 0.0 };
        let s = match cam.see {
            None => see,
            Some(s) => s + (see - s) * (real * 3.0).min(1.0),
        };
        cam.see = Some(s);
        lean *= s;
    }
    let mut want = f.pos.lerp(Vec3::new(m.x, f.pos.y, m.z), lean);
    // the ground under the fighter, a little of any jump, and most of a flight higher than a jump goes
    let up = (f.air - f.gy) as f32;
    want.y = 2.1 + f.gy as f32 + up.min(1.2) * 0.3 + (up - 1.2).max(0.0) * 0.85;
    if seen.reset || cam.snap {
        cam.focus = want;
        cam.snap = false;
    } else {
        let k = 1.0 - (-real * 4.0).exp();
        cam.focus = cam.focus.lerp(want, k);
    }
    cam.shake *= (-real * 11.0).exp();
    let (d, j) = (cam.zoom, cam.shake);
    let hall = seen.map == "hall";
    let Projection::Perspective(p) = proj.as_mut() else {
        return;
    };
    if cam.eye && hall {
        // the low camera (V, great hall only): behind the fighter at head height, looking across the hall
        let g = f.gy as f32;
        let a = (-f.pos.z).atan2(-f.pos.x) + cam.eye_turn;
        let (fx, fz) = (a.cos(), a.sin());
        p.fov = 52f32.to_radians();
        tf.translation = Vec3::new(f.pos.x - fx * 6.0, g + 2.6, f.pos.z - fz * 6.0);
        let at = Vec3::new(
            f.pos.x + fx * 40.0,
            g + 2.6 + 40.0 * cam.eye_tilt.tan(),
            f.pos.z + fz * 40.0,
        );
        tf.look_at(at, Vec3::Y);
    } else {
        let (eye, at, fov) = rig(&seen.map, cam.focus, cam.turn, d);
        p.fov = fov;
        tf.translation = eye + Vec3::new(dice.r(1.0) * j, 0.0, dice.r(1.0) * j);
        tf.look_at(at, Vec3::Y);
    }
}

/// The view's own keys and mouse (main.js): L swaps the look, V the great hall's low camera; the wheel zooms, the
/// middle button dragged turns the camera round the fighter, and in the low camera the mouse looks around. Walking
/// stays relative to the camera (play::input reads the turn back from it).
#[allow(clippy::too_many_arguments)]
pub fn controls(
    seen: Res<Seen>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    mut wheel: MessageReader<MouseWheel>,
    wants: Option<Res<UiWants>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut story: Option<ResMut<Story>>,
    mut looks: ResMut<Looks>,
    mut cam: ResMut<Cam>,
    mut turning: Local<Option<f32>>,
) {
    let wants = wants.map(|w| *w).unwrap_or_default();
    let t = seen.time;
    let mut say = |s: &str| {
        if let Some(st) = story.as_deref_mut() {
            st.say(s, t);
        }
    };
    if let Some(k) = keys.as_deref()
        && !wants.keyboard
    {
        if k.just_pressed(KeyCode::KeyL) {
            looks.0 = if looks.0 == Look::Mature {
                Look::Classic
            } else {
                Look::Mature
            };
            say(if looks.0 == Look::Mature {
                "Mature look: finer, adult build; worn robots, war machine"
            } else {
                "Classic cubes"
            });
        }
        if k.just_pressed(KeyCode::KeyV) && seen.map == "hall" {
            cam.eye = !cam.eye;
            say(if cam.eye {
                "Low camera: the mouse looks around, V again for the game camera"
            } else {
                "Game camera"
            });
        }
    }
    if seen.map != "hall" {
        cam.eye = false;
    }
    let limit = Cam::zoom_limit(&seen.map);
    for w in wheel.read() {
        if wants.pointer || w.y == 0.0 {
            continue;
        }
        // the wheel's notches: down (toward you) zooms out, as the page's deltaY did
        cam.zoom = (cam.zoom * (1.0 - w.y.signum() * 0.08)).clamp(14.0, limit);
    }
    cam.zoom = cam.zoom.min(limit);
    let Ok(win) = windows.single() else { return };
    let cursor = win.cursor_position();
    let middle = buttons.as_deref().is_some_and(|b| b.pressed(MouseButton::Middle));
    match (middle, cursor) {
        (true, Some(c)) => {
            if let Some(x) = *turning {
                cam.turn -= (c.x - x) * 0.006;
            } else if wants.pointer {
                return;
            }
            *turning = Some(c.x);
        }
        _ => *turning = None,
    }
    if cam.eye
        && let Some(c) = cursor
    {
        let (w, h) = (win.width().max(1.0), win.height().max(1.0));
        cam.eye_turn = (c.x / w - 0.5) * 2.6;
        cam.eye_tilt = -(c.y / h - 0.5) * 1.3;
    }
}
