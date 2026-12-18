//! Drawing the great hall and the deep room (src/hallview.js, src/deepview.js) with Bevy's real lighting: smooth forms
//! with soft gradients and plating in one direction, satin metal that mirrors the hall (screen-space reflections over
//! an environment map), lights that glow (emissive colours brighter than white, and bloom), haze that is dusky low and
//! bright high, light shafts from the roof's opening through real volumetric fog, shadows and ambient occlusion. A
//! look test after reference #49; nothing here touches the simulation.
//!
//! The place shown is the `Place` resource: insert it (or change it, or remove it) at any time, and the renderer
//! builds the place, or takes the old one down, at the next frame (`follow_place`). Everything it spawns for a place
//! carries `PlacePart`. The renderer's own materials choose deferred or forward themselves, so it works whatever the
//! app's `DefaultOpaqueRendererMethod`; a camera that shows a place needs a deferred prepass.

pub mod deep;
pub mod env;
pub mod haze;
pub mod shapes;

use bevy::{
    asset::embedded_asset,
    camera::visibility::RenderLayers,
    light::{CascadeShadowConfigBuilder, FogVolume, NotShadowCaster, VolumetricLight},
    material::OpaqueRendererMethod,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use shapes::{Batch, Shapes};
use sim::places::hall::{self, Kind, Shape};
use std::collections::BTreeMap;

/// The hall's colours (src/hallview.js HALL_LOOK): sRGB, or linear and brighter than white for lights.
pub mod look {
    /// three.js's ACES lifts its input by exposure / 0.6 before the curve (the JS used exposure 0.92); Bevy's fitted
    /// ACES is the same curve without the lift, so the lift goes into the exposure, and into the haze, which is drawn
    /// after exposure is applied
    pub const LIFT: f32 = 0.92 / 0.6;
    /// three.js light intensities times 1000 are Bevy's lux and candela at EV100 9.7 (exposure 1/1000), less the lift
    pub const EV100: f32 = 9.7 - 0.6165;
    /// how thick the haze is, as one over the distance it takes to rise (it rises with the cube of the distance, so
    /// dark forms keep their value to ~200 m at the walkways' height and then fade, and the far wall is a pale layer)
    pub const DENSITY: f32 = 0.0024;
    /// how much of a far form the haze may cover at most, so the farthest wall still shows faintly
    pub const COVER: f32 = 0.95;
    /// structure: olive-black slate; the large forms of #49 are near-black against the bright haze
    pub const STRUCT: u32 = 0x46453d;
    /// its darker parts
    pub const SHADE: u32 = 0x3a3932;
    /// the tower, the big hulls, keels: near black, the strong shapes of #49
    pub const DARK: u32 = 0x2a2a22;
    /// the hulls' alternate floors and the wall's ribs: olive-black, a shade lighter
    pub const HULL: u32 = 0x302f28;
    /// platform tops and floor plates: khaki, the warm tint #49 has on its decks
    pub const DECK: u32 = 0x726d56;
    /// the walkways' base, seen in the joints between the plates
    pub const WALK: u32 = 0x28271f;
    /// thin plates, lips and rails of polished metal: they take their colour from what they mirror
    pub const BLADE: u32 = 0xa4a2b4;
    /// great curved panes, nearly clear
    pub const GLASS: u32 = 0xdcdbe8;
    /// lights: brighter than white, so they bloom
    pub const GLOW: [f32; 3] = [1.9, 2.1, 2.3];
    /// AHIMSA's side lights
    pub const GREEN: [f32; 3] = [0.5, 2.4, 1.1];
    /// haze that changes with height: lavender low down, lavender-white high up
    pub const FOG_LOW: u32 = 0x857bba;
    pub const FOG_HIGH: u32 = 0xcfc8ec;
    pub const FOG_FROM: f32 = -170.0;
    pub const FOG_TO: f32 = 120.0;
    /// the haze lit by the sun: warm khaki-white towards it
    pub const FOG_SUN: u32 = 0xf2ead2;
    /// how strongly the haze is blown to white in its core behind and round the tower
    pub const CORE: f32 = 0.65;
}

/// How each kind takes light: perceptual roughness, metalness, strength of reflections. Satin, not mirror: the large
/// forms are dark lacquer (little metal), so they stay near-black face on and show the bright haze as a soft sheen
/// where they turn away (the matte reflections of #49); only the thin blades and rails are polished metal.
pub(crate) fn surf(k: Kind) -> (f32, f32, f32) {
    match k {
        Kind::Struct => (0.42, 0.05, 1.4),
        Kind::Shade => (0.38, 0.05, 1.3),
        Kind::Dark => (0.38, 0.05, 1.3),
        Kind::Hull => (0.4, 0.05, 1.3),
        Kind::Deck => (0.45, 0.3, 1.0),
        Kind::Walk => (0.4, 0.1, 1.2),
        Kind::Blade => (0.16, 0.95, 1.2),
        _ => (0.5, 0.0, 0.5),
    }
}

pub fn srgb(hex: u32) -> LinearRgba {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear()
}

/// A kind's colour as a linear vertex colour, times a piece's tone.
pub fn colour(k: Kind, tone: f32) -> [f32; 4] {
    let c = match k {
        Kind::Glow => return [look::GLOW[0] * tone, look::GLOW[1] * tone, look::GLOW[2] * tone, 1.0],
        Kind::Green => return [look::GREEN[0] * tone, look::GREEN[1] * tone, look::GREEN[2] * tone, 1.0],
        Kind::Struct => look::STRUCT,
        Kind::Shade => look::SHADE,
        Kind::Dark => look::DARK,
        Kind::Hull => look::HULL,
        Kind::Deck => look::DECK,
        Kind::Walk => look::WALK,
        Kind::Blade => look::BLADE,
        Kind::Glass => look::GLASS,
    };
    let l = srgb(c);
    [l.red * tone, l.green * tone, l.blue * tone, 1.0]
}

/// The plating (plate.wesl) on top of the standard material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(PlateKey)]
pub struct Plate {
    #[uniform(100)]
    pub settings: PlateSettings,
    /// cut away above `settings.cut` (the deep room as played). Only these discard, so every other surface keeps its
    /// early depth test; give a cut material an alpha mask, so its prepass and shadows run the cut too.
    pub cuts: bool,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy)]
pub struct PlateSettings {
    /// 0: stretched shapes, 1: turned forms, 2: none, 3: metal floor plates
    pub mode: u32,
    pub strength: f32,
    /// the height above which a cut material is cut away
    pub cut: f32,
    pub _b: f32,
}

/// The pipelines a plate needs: cut or whole.
#[repr(C)]
#[derive(Eq, PartialEq, Hash, Copy, Clone)]
pub struct PlateKey {
    cuts: bool,
}

impl From<&Plate> for PlateKey {
    fn from(p: &Plate) -> Self {
        PlateKey { cuts: p.cuts }
    }
}

impl MaterialExtension for Plate {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/hall/plate.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://game/hall/plate.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://game/hall/cut.wesl".into()
    }
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.cuts
            && let Some(f) = descriptor.fragment.as_mut()
        {
            f.shader_defs.push("PLATE_CUT".into());
        }
        Ok(())
    }
}

pub type PlateMaterial = ExtendedMaterial<StandardMaterial, Plate>;

/// Which place is shown. Insert, change or remove it to build or take down a place while the app runs.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Hall,
    Deep,
}

/// Marks everything the places renderer spawned for the place it shows: taken down together when the place changes.
#[derive(Component)]
pub struct PlacePart;

/// The place the renderer has built, if any.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Built(pub Option<Place>);

/// Lighting features turned off (to measure their cost): "shadows", "shafts".
#[derive(Resource, Clone, Default)]
pub struct Off(pub Vec<String>);

impl Off {
    pub fn on(&self, name: &str) -> bool {
        !self.0.iter().any(|o| o == name)
    }
}

/// The materials and shared shapes of the places.
pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "plate.wesl");
        embedded_asset!(app, "cut.wesl");
        app.init_resource::<Off>()
            .init_resource::<Built>()
            .init_resource::<deep::Cut>()
            .add_plugins((
                MaterialPlugin::<PlateMaterial>::default(),
                haze::HazePlugin,
                env::EnvPlugin,
            ))
            // from the first frame on, not at startup: the reflections' cameras must come after the app's own, which
            // bevy_egui takes the first of for the interface
            .add_systems(Update, (follow_place, fly_drones, deep::apply_cut).chain());
    }
}

/// A drone part, moved every frame (src/hallview.js update).
#[derive(Component)]
struct DronePart {
    drone: usize,
    off: Vec3,
    size: Vec3,
    twin: f32,
    lie: bool,
}

#[derive(Resource)]
struct Drones(Vec<hall::Drone>);

/// The materials, made once.
pub struct Mats {
    pub part: BTreeMap<Kind, Handle<PlateMaterial>>,
    pub whole: BTreeMap<Kind, Handle<PlateMaterial>>,
    pub glow: Handle<StandardMaterial>,
    pub glass_part: Handle<StandardMaterial>,
    pub glass_whole: Handle<StandardMaterial>,
}

pub fn make_mats(plates: &mut Assets<PlateMaterial>, std: &mut Assets<StandardMaterial>) -> Mats {
    let mut part = BTreeMap::new();
    let mut whole = BTreeMap::new();
    for k in Kind::ALL {
        if k.lit() || k == Kind::Glass {
            continue;
        }
        let (rough, metal, refl) = surf(k);
        for (w, map) in [(false, &mut part), (true, &mut whole)] {
            let base = StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: rough,
                metallic: metal,
                reflectance: 0.5 * refl,
                double_sided: w,
                cull_mode: if w {
                    None
                } else {
                    Some(bevy::render::render_resource::Face::Back)
                },
                opaque_render_method: OpaqueRendererMethod::Deferred,
                ..default()
            };
            // the floor plates are real plates, so they need no drawn plating; nor do the polished blades
            let mode = if k == Kind::Deck {
                3
            } else if k == Kind::Blade {
                2
            } else if w {
                1
            } else {
                0
            };
            map.insert(
                k,
                plates.add(ExtendedMaterial {
                    base,
                    extension: Plate {
                        settings: PlateSettings {
                            mode,
                            strength: 1.0,
                            cut: 0.0,
                            _b: 0.0,
                        },
                        cuts: false,
                    },
                }),
            );
        }
    }
    // lights: their own colour, brighter than white, so they bloom; drawn forward (the deferred colour buffer clips
    // at white); unlit colour skips the exposure, so it takes the lift by hand
    let glow = std.add(StandardMaterial {
        base_color: Color::linear_rgb(look::LIFT, look::LIFT, look::LIFT),
        unlit: true,
        double_sided: true,
        cull_mode: None,
        opaque_render_method: OpaqueRendererMethod::Forward,
        ..default()
    });
    let glass = |c: Color| StandardMaterial {
        base_color: c.with_alpha(0.08),
        perceptual_roughness: 0.05,
        metallic: 0.6,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        opaque_render_method: OpaqueRendererMethod::Forward,
        ..default()
    };
    let glass_part = std.add(glass(Color::WHITE));
    let glass_whole = std.add(glass(Color::WHITE));
    Mats {
        part,
        whole,
        glow,
        glass_part,
        glass_whole,
    }
}

/// Builds the place asked for when it differs from the one built: takes the old one down (its entities, the drones,
/// the deep room's materials), builds the new one, and starts capturing its reflections.
#[allow(clippy::too_many_arguments)]
fn follow_place(
    place: Option<Res<Place>>,
    mut built: ResMut<Built>,
    off: Res<Off>,
    parts: Query<Entity, With<PlacePart>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plates: ResMut<Assets<PlateMaterial>>,
    mut std: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut capture: env::Capturing,
) {
    let want = place.map(|p| *p);
    if built.0 == want {
        return;
    }
    if let Some(old) = built.0 {
        for e in &parts {
            commands.entity(e).try_despawn();
        }
        commands.remove_resource::<Drones>();
        commands.remove_resource::<deep::DeepMats>();
        info!("{old:?} taken down");
    }
    built.0 = want;
    let eye = want.map(|p| match p {
        Place::Hall => {
            let mats = make_mats(&mut plates, &mut std);
            spawn_hall(&mut commands, &mut meshes, &mut images, &mats, &off)
        }
        Place::Deep => deep::spawn_deep(&mut commands, &mut meshes, &mut plates),
    });
    capture.restart(&mut commands, &mut images, eye);
}

/// Builds the great hall; returns where its reflections are seen from.
fn spawn_hall(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    mats: &Mats,
    off: &Off,
) -> Vec3 {
    let t0 = std::time::Instant::now();
    let scene = hall::scene(49);
    let shapes = Shapes::new();
    // the stretched shapes, gathered by kind into one mesh each, tone as vertex colour
    let mut parts: BTreeMap<Kind, Batch> = BTreeMap::new();
    for b in &scene.boxes {
        parts
            .entry(b.kind)
            .or_default()
            .add_piece(&shapes, b, colour(b.kind, b.tone as f32));
    }
    // the walkways the fighter stands on, from the simulation's own solids (the ring is drawn turned): their base, a
    // little under their tops, which the scene's plates fill up flush
    for s in hall::solids() {
        if ["terrace", "pier", "bridge", "balcony", "step"].contains(&s.kind) {
            let sink = hall::FLUSH / 2.0;
            let p = hall::Piece {
                c: [s.c[0], s.c[1] - sink, s.c[2]],
                h: [s.h[0], s.h[1] - sink, s.h[2]],
                q: s.q,
                kind: Kind::Walk,
                tone: 1.0,
                shape: Shape::Box,
            };
            parts
                .entry(Kind::Walk)
                .or_default()
                .add_piece(&shapes, &p, colour(Kind::Walk, 1.0));
        }
    }
    // the turned shapes, merged into one mesh per kind
    let mut whole: BTreeMap<Kind, Batch> = BTreeMap::new();
    for l in &scene.lathes {
        whole.entry(l.kind).or_default().lathe(l, colour(l.kind, l.tone as f32));
    }
    let mut tris = 0;
    // the wall and roof cast no shadow, so the sun reaches the whole hall as the haze's light does in #49
    let wall_kind = Kind::Struct;
    for (is_whole, map) in [(false, parts), (true, whole)] {
        for (k, batch) in map {
            if batch.is_empty() {
                continue;
            }
            tris += batch.triangles();
            let mesh = meshes.add(batch.mesh());
            let mut e = commands.spawn((
                Mesh3d(mesh),
                Transform::default(),
                Name::new(format!("hall {}", k.name())),
                PlacePart,
            ));
            if k.lit() {
                e.insert((MeshMaterial3d(mats.glow.clone()), NotShadowCaster));
            } else if k == Kind::Glass {
                let m = if is_whole {
                    mats.glass_whole.clone()
                } else {
                    mats.glass_part.clone()
                };
                e.insert((MeshMaterial3d(m), NotShadowCaster));
            } else {
                let m = if is_whole {
                    mats.whole[&k].clone()
                } else {
                    mats.part[&k].clone()
                };
                e.insert(MeshMaterial3d(m));
                if is_whole && k == wall_kind {
                    e.insert(NotShadowCaster);
                }
            }
        }
    }

    // drones: a sleek body, two round pods and a light, each part its own entity, moved every frame
    let unit = |s: Shape, col: [f32; 4]| {
        let mut b = Batch::default();
        b.piece(shapes.get(s), Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY, col);
        b.mesh()
    };
    // pale satin bodies with a violet eye, as the drones of #49, so they read against the dark forms and the haze
    let body = meshes.add(unit(Shape::Lens, [0.5, 0.5, 0.55, 1.0]));
    let pod = meshes.add(unit(Shape::Cyl, [0.3, 0.3, 0.34, 1.0]));
    let lamp = meshes.add(unit(Shape::Box, [1.6, 0.9, 3.2, 1.0]));
    for (i, _) in scene.drones.iter().enumerate() {
        let parts: [(Handle<Mesh>, MeshMaterial, Vec3, Vec3, f32, bool); 4] = [
            (
                body.clone(),
                MeshMaterial::Plate(mats.part[&Kind::Struct].clone()),
                Vec3::ZERO,
                Vec3::new(1.8, 0.6, 1.0),
                0.0,
                false,
            ),
            (
                pod.clone(),
                MeshMaterial::Plate(mats.part[&Kind::Struct].clone()),
                Vec3::new(0.0, -0.1, 0.65),
                Vec3::new(0.5, 1.2, 0.5),
                -1.0,
                true,
            ),
            (
                pod.clone(),
                MeshMaterial::Plate(mats.part[&Kind::Struct].clone()),
                Vec3::new(0.0, -0.1, 0.65),
                Vec3::new(0.5, 1.2, 0.5),
                1.0,
                true,
            ),
            (
                lamp.clone(),
                MeshMaterial::Std(mats.glow.clone()),
                Vec3::new(0.8, 0.0, 0.0),
                Vec3::new(0.12, 0.14, 0.3),
                0.0,
                false,
            ),
        ];
        for (mesh, mat, off, size, twin, lie) in parts {
            let mut e = commands.spawn((
                Mesh3d(mesh),
                Transform::default(),
                DronePart {
                    drone: i,
                    off,
                    size,
                    twin,
                    lie,
                },
                Visibility::Hidden,
                env::HiddenWhileCapturing,
                PlacePart,
            ));
            match mat {
                MeshMaterial::Plate(m) => e.insert(MeshMaterial3d(m)),
                MeshMaterial::Std(m) => e.insert((MeshMaterial3d(m), NotShadowCaster)),
            };
        }
    }
    commands.insert_resource(Drones(scene.drones.clone()));

    // light falling through the roof's opening: each shaft of the scene is a column of fog (a density texture, so the
    // rest of the hall stays clear) lit by a spot light far above it, so its light comes down nearly parallel
    if off.on("shafts") {
        spawn_shafts(commands, images, &scene.shafts);
    }
    // the sun: high and from one side, reaching the whole hall (the wall and roof cast no shadow)
    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(0xff, 0xf1, 0xd8),
            illuminance: 2600.0,
            shadow_maps_enabled: off.on("shadows"),
            ..default()
        },
        Transform::from_translation(SUN_FROM).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.5,
            first_cascade_far_bound: 30.0,
            maximum_distance: 400.0,
            overlap_proportion: 0.2,
        }
        .build(),
        PlacePart,
    ));
    info!(
        "hall built in {:.0} ms: {} pieces, {} turned forms, {} triangles",
        t0.elapsed().as_secs_f64() * 1000.0,
        scene.boxes.len(),
        scene.lathes.len(),
        tris
    );
    // the reflections are seen from the open air above the bridge, halfway to the tower
    Vec3::new(scene.eye[0] as f32, scene.eye[1] as f32, scene.eye[2] as f32)
}

/// Where the sun stands, seen from the middle of the hall (only its direction counts).
pub const SUN_FROM: Vec3 = Vec3::new(-17.0, 26.0, 7.0);

/// The box of fog the shafts are drawn in: round the tower, from the roof down into the depths.
const SHAFT_BOX: (Vec3, Vec3) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(240.0, 330.0, 240.0));
/// How far above its top each shaft's light stands, so the light spreads little down the shaft.
const SHAFT_LAMP: f32 = 150.0;
/// The render layer of the lamps that light the shafts. Cameras that see the hall see this layer too (so the lamps light
/// what they see), but no mesh is on it, so the lamps cast no shadows.
pub const BEAM_LAYER: usize = 1;
/// The layers a camera of the hall sees: everything, and the shafts' lamps.
pub fn view_layers() -> RenderLayers {
    RenderLayers::from_layers(&[0, BEAM_LAYER])
}

fn spawn_shafts(commands: &mut Commands, images: &mut Assets<Image>, shafts: &[hall::Shaft]) {
    let (centre, size) = SHAFT_BOX;
    let res = UVec3::new(192, 160, 192);
    // each shaft: its top, its axis downwards, its length, its half widths across (in the shaft's own x and z) and
    // how strongly it shows
    struct Beam {
        top: Vec3,
        down: Vec3,
        len: f32,
        x: Vec3,
        z: Vec3,
        hx: f32,
        hz: f32,
        alpha: f32,
    }
    let beams: Vec<Beam> = shafts
        .iter()
        .map(|s| {
            let q = Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32);
            let up = q * Vec3::Y;
            let flip = if up.y < 0.0 { -1.0 } else { 1.0 };
            let c = Vec3::new(s.c[0] as f32, s.c[1] as f32, s.c[2] as f32);
            let len = 2.0 * s.h[1] as f32;
            Beam {
                top: c + up * flip * len / 2.0,
                down: -up * flip,
                len,
                x: q * Vec3::X,
                z: q * Vec3::Z,
                hx: s.h[0] as f32,
                hz: s.h[2] as f32,
                alpha: s.alpha as f32,
            }
        })
        .collect();
    // the density: soft at the edges, fading in below the opening and out towards the bottom
    let mut data = vec![0u8; (res.x * res.y * res.z) as usize];
    for k in 0..res.z {
        for j in 0..res.y {
            for i in 0..res.x {
                let uvw = (UVec3::new(i, j, k).as_vec3() + 0.5) / res.as_vec3();
                let p = centre + (uvw - 0.5) * size;
                let mut d = 0.0f32;
                for b in &beams {
                    let t = (p - b.top).dot(b.down);
                    if t < 0.0 || t > b.len {
                        continue;
                    }
                    let r = p - b.top - b.down * t;
                    let e = ((r.dot(b.x) / b.hx).powi(2) + (r.dot(b.z) / b.hz).powi(2)).sqrt();
                    let edge = 1.0 - smoothstep(0.55, 1.15, e);
                    // in soft from the opening, even down most of its length, fading out low down
                    let fall = smoothstep(0.0, 0.08, t / b.len) * smoothstep(0.0, 0.5, 1.0 - t / b.len);
                    d += edge * fall * b.alpha / 0.08;
                }
                data[(i + j * res.x + k * res.x * res.y) as usize] = (d.min(1.0) * 255.0) as u8;
            }
        }
    }
    let density = images.add(Image::new(
        bevy::render::render_resource::Extent3d {
            width: res.x,
            height: res.y,
            depth_or_array_layers: res.z,
        },
        bevy::render::render_resource::TextureDimension::D3,
        data,
        bevy::render::render_resource::TextureFormat::R8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ));
    commands.spawn((
        FogVolume {
            density_factor: 0.008,
            density_texture: Some(density),
            absorption: 0.0,
            scattering: 0.5,
            scattering_asymmetry: 0.4,
            fog_color: Color::srgb(0.96, 0.95, 1.0),
            light_intensity: 28.0,
            ..default()
        },
        Transform::from_translation(centre).with_scale(size),
        PlacePart,
    ));
    for b in &beams {
        // a lamp up the shaft's axis, its cone just wider than the shaft where the shaft begins (a narrower cone
        // loses Bevy's spot falloff to rounding)
        let lamp = b.top - b.down * SHAFT_LAMP;
        let reach = SHAFT_LAMP + b.len;
        let w = b.hx.max(b.hz);
        let angle = (w * 1.3 / SHAFT_LAMP).atan();
        // lux where the shaft begins, as a luminous intensity, as lumens (Bevy's spot lights take lumens over 4 pi)
        let lux = 6500.0 * b.alpha / 0.08;
        let lumens = lux * SHAFT_LAMP * SHAFT_LAMP * 4.0 * std::f32::consts::PI;
        commands.spawn((
            SpotLight {
                color: Color::srgb(1.0, 0.97, 0.92),
                intensity: lumens,
                range: reach + 150.0,
                radius: 0.0,
                // Bevy lights the fog only for lights with shadow maps; the lamps sit on their own layer, which no
                // mesh is on, so their shadow maps stay empty and cost next to nothing
                shadow_maps_enabled: true,
                inner_angle: angle * 0.7,
                outer_angle: angle,
                ..default()
            },
            Transform::from_translation(lamp).looking_to(b.down, Vec3::X),
            VolumetricLight,
            RenderLayers::layer(BEAM_LAYER),
            PlacePart,
        ));
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

enum MeshMaterial {
    Plate(Handle<PlateMaterial>),
    Std(Handle<StandardMaterial>),
}

/// Drones drifting on slow circles, bobbing.
fn fly_drones(time: Res<Time>, drones: Option<Res<Drones>>, mut q: Query<(&DronePart, &mut Transform)>) {
    let Some(drones) = drones else {
        return;
    };
    let t = time.elapsed_secs_f64();
    let lie = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    for (part, mut tf) in &mut q {
        let d = &drones.0[part.drone];
        let a = d.a + t * d.speed;
        let heading = a + if d.speed > 0.0 { 0.0 } else { std::f64::consts::PI };
        let p = Vec3::new(
            (a.cos() * d.rad) as f32,
            (d.y + (t * 0.4 + d.bob).sin() * 1.2) as f32,
            (a.sin() * d.rad) as f32,
        );
        let q = Quat::from_rotation_y(-heading as f32);
        let side = if part.twin == 0.0 { 1.0 } else { part.twin };
        let size = d.size as f32;
        let off = Vec3::new(part.off.x, part.off.y, part.off.z * side) * size;
        tf.translation = p + q * off;
        tf.rotation = if part.lie { q * lie } else { q };
        tf.scale = part.size * size;
    }
}
