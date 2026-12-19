//! The interface's size on any screen. The windows run with a scale factor of 1 (one logical pixel per physical
//! pixel), so without this egui draws at 1080p size on a 4K screen: a quarter of the area, too small to read or hit.
//!
//! The zoom egui draws at is `auto * user`:
//! - auto: the window's physical height against 1080 p (a 4K window is 2.0), or the OS's own scale factor if that is
//!   larger; never below 1;
//! - user: the player's own choice on top, from the slider (`slider`, in a panel) or Ctrl+= / Ctrl+- (Ctrl+0 back to
//!   1). It lives in the `UiScale` resource, so it holds for the whole session, through resets and map changes.
//!
//! Any app with egui adds `UiScalePlugin` once (the game's interface does; a tool's panels should too). Anything that
//! paints at a screen position worked out in pixels (a label over a 3D point, from `Camera::world_to_viewport`)
//! divides that position by `UiScale::zoom` (or `egui::Context::pixels_per_point`) to get egui points; a label sized in
//! points then grows with the rest of the interface.
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

/// The height (physical pixels) the interface was laid out for.
const BASE: f32 = 1080.0;
/// The player's own factor stays within these.
const LEAST: f32 = 0.5;
const MOST: f32 = 3.0;
/// One press of Ctrl+= or Ctrl+-.
const STEP: f32 = 1.1;

/// How big the interface is drawn.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct UiScale {
    /// from the screen: the window's height against 1080 p, or the OS scale factor
    pub auto: f32,
    /// the player's own factor on top (slider, Ctrl+= / Ctrl+-)
    pub user: f32,
}

impl Default for UiScale {
    fn default() -> Self {
        UiScale { auto: 1.0, user: 1.0 }
    }
}

impl UiScale {
    /// egui points to physical pixels: what egui draws at.
    pub fn zoom(&self) -> f32 {
        self.auto * self.user
    }
}

pub struct UiScalePlugin;

impl Plugin for UiScalePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        app.init_resource::<UiScale>()
            .add_systems(Update, (from_screen, keys))
            .add_systems(EguiPrimaryContextPass, apply);
    }
}

/// The screen's part: the window's physical height against 1080 p, or the OS scale factor if larger.
fn from_screen(windows: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(w) = windows.single() else { return };
    let tall = w.resolution.physical_height() as f32 / BASE;
    let os = w.resolution.base_scale_factor();
    let auto = tall.max(os).clamp(1.0, 4.0);
    // only on a real change, so the interface does not re-lay itself out every frame
    if (auto - scale.auto).abs() > 0.01 {
        scale.auto = auto;
    }
}

/// Ctrl+= bigger, Ctrl+- smaller, Ctrl+0 back to the screen's size.
fn keys(k: Res<ButtonInput<KeyCode>>, mut scale: ResMut<UiScale>) {
    if !(k.pressed(KeyCode::ControlLeft) || k.pressed(KeyCode::ControlRight)) {
        return;
    }
    let mut user = scale.user;
    if k.just_pressed(KeyCode::Equal) || k.just_pressed(KeyCode::NumpadAdd) {
        user *= STEP;
    }
    if k.just_pressed(KeyCode::Minus) || k.just_pressed(KeyCode::NumpadSubtract) {
        user /= STEP;
    }
    if k.just_pressed(KeyCode::Digit0) || k.just_pressed(KeyCode::Numpad0) {
        user = 1.0;
    }
    let user = user.clamp(LEAST, MOST);
    if user != scale.user {
        scale.user = user;
    }
}

/// Hands the zoom to egui, with controls big enough to hit comfortably.
fn apply(mut contexts: EguiContexts, scale: Res<UiScale>, mut done: Local<Option<f32>>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let z = scale.zoom();
    if *done != Some(z) || (ctx.zoom_factor() - z).abs() > 1e-4 {
        ctx.set_zoom_factor(z);
        if done.is_none() {
            ctx.global_style_mut(|s| {
                // the smallest a control is laid out at, in points (so in pixels it grows with the zoom)
                s.spacing.interact_size = egui::vec2(s.spacing.interact_size.x.max(44.0), 26.0);
                s.spacing.icon_width = s.spacing.icon_width.max(18.0);
                s.spacing.icon_width_inner = s.spacing.icon_width_inner.max(10.0);
                s.spacing.slider_width = s.spacing.slider_width.max(160.0);
                s.spacing.combo_height = s.spacing.combo_height.max(240.0);
            });
        }
        *done = Some(z);
    }
    Ok(())
}

/// The interface-size slider, for any panel: the player's factor, 50 % to 300 %, with the result shown.
pub fn slider(ui: &mut egui::Ui, scale: &mut UiScale) -> egui::Response {
    let mut pct = (scale.user * 100.0).round();
    let r = ui.add(
        egui::Slider::new(&mut pct, LEAST * 100.0..=MOST * 100.0)
            .step_by(5.0)
            .suffix(" %")
            .text("Interface size"),
    );
    if r.changed() {
        scale.user = (pct / 100.0).clamp(LEAST, MOST);
    }
    r
}
