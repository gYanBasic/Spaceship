//! The world around the fight (src/view.js constructor, `makeGround`, `level`): the arena's field with its stepped
//! disc, drawn like a poster; the sun from the upper left with hard shadows and a sky light; the background; and the
//! camera. In the deep room and the great hall the places renderer brings its own lights and haze, and the camera
//! takes the hall's lighting: tone mapping, glow (bloom), haze that changes with height, light shafts through real
//! volumetric fog, reflections and ambient occlusion (as crate::viewer sets it up).
//!
//! K moves between the maps while the game runs, and the scene follows (`follow_map`): between the arena and the ship
//! only the field and the background change; to or from a place, the scene is built again for the new map (lights,
//! field, and the camera's dress: its lens, exposure, tone mapping and effects), and the places renderer builds or
//! takes down its place, as the `Place` resource says. The camera itself stays the same entity all game long (the
//! interface's egui context lives on it).
//!
//! Deferred or forward: the game keeps Bevy's default, forward, for everything of its own. The places renderer's
//! surfaces ask for deferred themselves, and the camera in a place has a deferred prepass, so they get screen-space
//! reflections; the fight's bodies and effects are drawn forward over them, the same in every map. The cost: the
//! reflections on the hall's satin surfaces show the hall and not the fight (they do not catch the fighters), and the
//! first frames after a switch between a place and an open map compile pipelines.
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::prepass::{DeferredPrepass, DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, VolumetricFog};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{
    DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
    ScreenSpaceReflections,
};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};

use super::cam::GameCamera;
use super::place_of;
use crate::hall::{self, Off, Place, env::EnvCube, haze::Haze, look};
use crate::play::Start;
use crate::play::plasma::Gain;
use crate::voxels::linear;

/// The arena's colours (sRGB): the field, the disc, its ring, the far background, the sun and the sky.
pub mod tint {
    pub const GROUND: u32 = 0x6f8c8a;
    pub const DISC: u32 = 0x86a29d;
    pub const RING: u32 = 0x5d7876;
    pub const FAR: u32 = 0x6f8c8a;
    pub const SUN: u32 = 0xfff1d8;
    pub const SKY: u32 = 0xa9c0cf;
    /// the hemisphere light's ground colour
    pub const BELOW: u32 = 0x54604f;
    /// the ship's darkness outside the rooms
    pub use crate::play::ship::SHIP_SKY;
}

fn srgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The field: plain ground with one stepped disc, the arena.
#[derive(Component)]
pub struct Field;

/// The sun of the arena and the ship.
#[derive(Component)]
pub struct Sun;

/// Marks what the scene spawned for the map shown (lights, field): taken down when it is built again.
#[derive(Component)]
pub struct ScenePart;

/// Everything a map puts on the camera, taken off before it is dressed for another (with what those bring along).
type Dress = (
    (
        DistanceFog,
        Bloom,
        TemporalAntiAliasing,
        TemporalJitter,
        MipBias,
        ScreenSpaceAmbientOcclusion,
        ScreenSpaceReflections,
        VolumetricFog,
        Haze,
    ),
    (
        GeneratedEnvironmentMapLight,
        EnvironmentMapLight,
        hall::env::UsesHallEnv,
        DepthPrepass,
        DeferredPrepass,
        NormalPrepass,
        MotionVectorPrepass,
        RenderLayers,
    ),
);

/// The map the scene was built for.
#[derive(Resource, Clone, Default, Debug)]
pub struct Shown(pub String);

pub fn setup(
    mut commands: Commands,
    start: Option<Res<Start>>,
    off: Option<Res<Off>>,
    env: Option<Res<EnvCube>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let map = start.map(|s| s.0.map.clone()).unwrap_or_else(|| "arena".into());
    let cam = commands
        .spawn((
            Camera3d::default(),
            Transform::from_xyz(0.0, 20.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
            Hdr,
            GameCamera,
            // the interface draws on this camera, all game long (it is dressed again for each map, never replaced)
            bevy_egui::PrimaryEguiContext,
            Name::new("game camera"),
        ))
        .id();
    build(
        &mut commands,
        cam,
        &map,
        off.as_deref(),
        env.as_deref(),
        &mut meshes,
        &mut mats,
    );
}

/// Builds the scene for a map: in a place, the camera dressed in the hall's lighting (the places renderer brings the
/// place); in the open maps, the camera's poster look, the sun, the sky light and the field.
fn build(
    commands: &mut Commands,
    cam: Entity,
    map: &str,
    off: Option<&Off>,
    env: Option<&EnvCube>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) {
    commands.insert_resource(Shown(map.to_string()));
    commands.entity(cam).remove::<Dress>();
    if let Some(place) = place_of(map) {
        commands.insert_resource(place);
        // the places' lights and haze are their own: no sky light of the arena's, and the flame's colours lifted as
        // the hall's exposure is
        commands.insert_resource(GlobalAmbientLight::default());
        commands.insert_resource(Gain(look::LIFT));
        place_camera(commands, cam, off, env, map != "hall");
        return;
    }
    commands.remove_resource::<Place>();
    commands.insert_resource(Gain(1.0));
    let ship = map == "ship";
    let bg = background(ship);
    // three.js light intensities times 1000 are lux at EV100 9.7 (see crate::hall::look)
    commands.entity(cam).insert((
        Camera {
            clear_color: ClearColorConfig::Custom(bg),
            ..default()
        },
        Msaa::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 26f32.to_radians(),
            near: 0.5,
            far: 160.0,
            ..default()
        }),
        // view.js draws arena and ship with NoToneMapping: flat poster colours.
        Tonemapping::Linear,
        Exposure { ev100: 9.7 },
        Bloom {
            intensity: 0.22,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.35,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        // the field fades into the background far off, instead of ending at the far plane
        DistanceFog {
            color: bg,
            directional_light_color: Color::NONE,
            directional_light_exponent: 8.0,
            falloff: FogFalloff::Linear {
                start: 70.0,
                end: 150.0,
            },
        },
    ));
    // the sun from the upper left, hard shadows
    commands.spawn((
        DirectionalLight {
            color: srgb(tint::SUN),
            illuminance: 2700.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-17.0, 26.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 0.5,
            first_cascade_far_bound: 36.0,
            maximum_distance: 80.0,
            overlap_proportion: 0.2,
        }
        .build(),
        Sun,
        ScenePart,
    ));
    // the sky light (a hemisphere light in the JS): sky colour from above, the ground's from below, and between them
    // an even fill
    let sky = linear(tint::SKY);
    let below = linear(tint::BELOW);
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(sky[0], sky[1], sky[2]),
            illuminance: 1250.0 * 0.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 1.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        ScenePart,
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(below[0], below[1], below[2]),
            illuminance: 1250.0 * 0.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -1.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        ScenePart,
    ));
    let mid = [
        (sky[0] + below[0]) / 2.0,
        (sky[1] + below[1]) / 2.0,
        (sky[2] + below[2]) / 2.0,
    ];
    commands.insert_resource(GlobalAmbientLight {
        color: Color::linear_rgb(mid[0], mid[1], mid[2]),
        brightness: 300.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(field())),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.82,
            metallic: 0.0,
            reflectance: 0.3,
            ..default()
        })),
        Transform::IDENTITY,
        if ship {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        },
        Field,
        ScenePart,
        Name::new("field"),
    ));
}

fn background(ship: bool) -> Color {
    srgb(if ship { tint::SHIP_SKY } else { tint::FAR })
}

/// K moves between the ship and the places, and a game can begin in the arena. Between the arena and the ship the
/// field comes and goes and the background changes (view.js `level`); between the deep room and the great hall the
/// places renderer changes place under the same camera; to or from a place the scene is built again.
#[allow(clippy::too_many_arguments)]
pub fn follow_map(
    mut commands: Commands,
    seen: Res<super::Seen>,
    mut shown: ResMut<Shown>,
    off: Option<Res<Off>>,
    env: Option<Res<EnvCube>>,
    parts: Query<Entity, With<ScenePart>>,
    mut cams: Query<(Entity, &mut Camera, Option<&mut DistanceFog>), With<GameCamera>>,
    mut field: Query<&mut Visibility, With<Field>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    if shown.0 == seen.map || !seen.ready || seen.map.is_empty() {
        return;
    }
    let (from, to) = (place_of(&shown.0), place_of(&seen.map));
    if from.is_some() != to.is_some() {
        let Ok((cam, _, _)) = cams.single() else { return };
        info!("the scene rebuilt for {} (was {})", seen.map, shown.0);
        for e in &parts {
            commands.entity(e).try_despawn();
        }
        build(
            &mut commands,
            cam,
            &seen.map,
            off.as_deref(),
            env.as_deref(),
            &mut meshes,
            &mut mats,
        );
        return;
    }
    shown.0.clone_from(&seen.map);
    if let Some(place) = to {
        commands.insert_resource(place);
        return;
    }
    let ship = seen.map == "ship";
    let bg = background(ship);
    for (_, mut cam, fog) in &mut cams {
        cam.clear_color = ClearColorConfig::Custom(bg);
        if let Some(mut fog) = fog {
            fog.color = bg;
        }
    }
    for mut v in &mut field {
        *v = if ship {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// The camera in the deep room and the great hall: the hall's lighting, as crate::viewer sets it up.
/// `mirrors`: screen-space reflections; the great hall has no surface smooth enough to take them (its metal is
/// brushed), and at 4K they cost a fifth of the frame for nothing.
fn place_camera(commands: &mut Commands, cam: Entity, off: Option<&Off>, env: Option<&EnvCube>, mirrors: bool) {
    let on = |name: &str| off.is_none_or(|o| o.on(name));
    let high = hall::srgb(look::FOG_HIGH);
    let mut e = commands.entity(cam);
    e.insert((
        Camera {
            clear_color: ClearColorConfig::Custom(Color::from(high)),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 26f32.to_radians(),
            near: 0.1,
            far: 4000.0,
            ..default()
        }),
        Msaa::Off,
        Tonemapping::AcesFitted,
        Exposure { ev100: look::EV100 },
        hall::view_layers(),
    ));
    if on("env")
        && let Some(env) = env
    {
        e.insert((hall::env::env_light(env), hall::env::UsesHallEnv));
    }
    if on("bloom") {
        e.insert(Bloom {
            intensity: 0.35,
            prefilter: BloomPrefilter {
                threshold: look::LIFT,
                threshold_softness: 0.3,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        });
    }
    if on("taa") {
        e.insert(TemporalAntiAliasing::default());
    }
    if on("ssao") {
        e.insert(ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
            radius: 1.2,
            ..default()
        });
    }
    // the places' surfaces are deferred: their camera needs the deferred prepass, with or without reflections
    e.insert((DepthPrepass, DeferredPrepass));
    e.remove::<ScreenSpaceReflections>();
    if on("ssr") && mirrors {
        e.insert(ScreenSpaceReflections {
            min_perceptual_roughness: 0.0..0.05,
            max_perceptual_roughness: 0.12..0.24,
            thickness: 0.6,
            linear_steps: 16,
            linear_march_exponent: 1.5,
            bisection_steps: 4,
            use_secant: true,
            edge_fadeout: 0.0..0.12,
        });
    }
    if on("fog") {
        e.insert(VolumetricFog {
            ambient_intensity: 0.0,
            step_count: 48,
            jitter: 2.0,
            ..default()
        });
    }
    if on("haze") {
        // the same haze as the look test's viewer
        e.insert(Haze::hall());
    }
}

/// The arena's field: a plain field with one stepped disc (cells 0.6 m across, 52 a side, inside a big plain floor).
fn field() -> Mesh {
    const S: f32 = 0.6;
    const R: i32 = 26;
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let a = linear(tint::GROUND);
    let b = linear(tint::DISC);
    let k = linear(tint::RING);
    let mut quad = |x0: f32, z0: f32, x1: f32, z1: f32, c: [f32; 3]| {
        let n = pos.len() as u32;
        for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
            pos.push([x, 0.0, z]);
            col.push([c[0], c[1], c[2], 1.0]);
        }
        idx.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    };
    let ring = |x: f32, z: f32| {
        let d = x.hypot(z);
        if d < 13.6 {
            if d > 12.3 && d < 12.9 { 2 } else { 1 }
        } else if d < 15.0 {
            2
        } else {
            0
        }
    };
    let e = R as f32 * S;
    quad(-90.0, -90.0, 90.0, -e, a);
    quad(-90.0, e, 90.0, 90.0, a);
    quad(-90.0, -e, -e, e, a);
    quad(e, -e, 90.0, e, a);
    for i in -R..R {
        for j in -R..R {
            let t = ring((i as f32 + 0.5) * S, (j as f32 + 0.5) * S);
            let c = match t {
                2 => k,
                1 => b,
                _ => a,
            };
            quad(i as f32 * S, j as f32 * S, (i + 1) as f32 * S, (j + 1) as f32 * S, c);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}
