//! The world around the fight (src/view.js constructor, `makeGround`, `level`): the arena's field with its stepped
//! disc, drawn like a poster; the sun from the upper left with hard shadows and a sky light; the background; and the
//! camera. In the deep room and the great hall the places renderer brings its own lights and haze, and the camera
//! takes the hall's lighting: tone mapping, glow (bloom), haze that changes with height, light shafts through real
//! volumetric fog, reflections and ambient occlusion (as crate::viewer sets it up).
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, VolumetricFog};
use bevy::material::OpaqueRendererMethod;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{
    DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
    ScreenSpaceReflections,
};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;

use super::cam::GameCamera;
use super::place_of;
use crate::hall::{self, Off, env::EnvCube, haze::Haze, look};
use crate::play::Start;
use crate::voxels::{VoxelMaterials, linear};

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

pub fn setup(
    mut commands: Commands,
    start: Option<Res<Start>>,
    off: Option<Res<Off>>,
    env: Option<Res<EnvCube>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let map = start.map(|s| s.0.map.clone()).unwrap_or_else(|| "arena".into());
    if place_of(&map).is_some() {
        place_camera(&mut commands, off.as_deref(), env.as_deref());
        return;
    }
    let ship = map == "ship";
    let bg = background(ship);
    // three.js light intensities times 1000 are lux at EV100 9.7 (see crate::hall::look)
    commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(bg),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 26f32.to_radians(),
            near: 0.5,
            far: 160.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 20.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        Hdr,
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
        GameCamera,
        Name::new("game camera"),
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
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(below[0], below[1], below[2]),
            illuminance: 1250.0 * 0.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -1.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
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
        Name::new("field"),
    ));
}

fn background(ship: bool) -> Color {
    srgb(if ship { tint::SHIP_SKY } else { tint::FAR })
}

/// K moves between the ship and the places, and a game can begin in the arena: between the arena and the ship the
/// field comes and goes and the background changes (view.js `level`). STAND-IN until the places renderer can be
/// built and taken down while the game runs: a switch to or from the deep room or the great hall is not followed.
pub fn follow_map(
    seen: Res<super::Seen>,
    mut last: Local<String>,
    mut cams: Query<(&mut Camera, Option<&mut DistanceFog>), With<GameCamera>>,
    mut field: Query<&mut Visibility, With<Field>>,
) {
    if *last == seen.map || !seen.ready {
        return;
    }
    let first = last.is_empty();
    last.clone_from(&seen.map);
    if first || place_of(&seen.map).is_some() {
        return;
    }
    let ship = seen.map == "ship";
    let bg = background(ship);
    for (mut cam, fog) in &mut cams {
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
fn place_camera(commands: &mut Commands, off: Option<&Off>, env: Option<&EnvCube>) {
    let on = |name: &str| off.is_none_or(|o| o.on(name));
    let low = hall::srgb(look::FOG_LOW);
    let high = hall::srgb(look::FOG_HIGH);
    let mut e = commands.spawn((
        Camera3d::default(),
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
        Transform::from_xyz(0.0, 20.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        Hdr,
        Msaa::Off,
        Tonemapping::AcesFitted,
        Exposure { ev100: look::EV100 },
        GameCamera,
        hall::view_layers(),
        Name::new("game camera"),
    ));
    if on("env")
        && let Some(env) = env
    {
        e.insert((
            GeneratedEnvironmentMapLight {
                environment_map: env.0.clone(),
                intensity: 1.1 * 1.2 * 2f32.powf(look::EV100),
                ..default()
            },
            hall::env::UsesHallEnv,
        ));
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
    if on("ssr") {
        e.insert(ScreenSpaceReflections {
            min_perceptual_roughness: 0.0..0.05,
            max_perceptual_roughness: 0.12..0.24,
            thickness: 0.6,
            linear_steps: 24,
            linear_march_exponent: 1.5,
            bisection_steps: 6,
            use_secant: true,
            edge_fadeout: 0.0..0.12,
        });
    } else {
        e.insert((
            bevy::core_pipeline::prepass::DepthPrepass,
            bevy::core_pipeline::prepass::DeferredPrepass,
        ));
    }
    if on("fog") {
        e.insert(VolumetricFog {
            ambient_intensity: 0.0,
            step_count: 96,
            jitter: 2.0,
            ..default()
        });
    }
    if on("haze") {
        e.insert(Haze {
            world_from_clip: Mat4::IDENTITY,
            cam: Vec4::new(0.0, 0.0, 0.0, look::DENSITY),
            low: Vec4::new(low.red, low.green, low.blue, look::FOG_FROM),
            high: Vec4::new(high.red, high.green, high.blue, look::FOG_TO),
            gain: Vec4::new(look::LIFT, look::LIFT, 1.0, 0.0),
        });
    }
}

/// In the places the opaque pass is deferred, whose colour buffer stops at white: the bodies' lights (seams, cut
/// faces, eyes) are drawn forward so they stay brighter than white and glow.
pub fn fix_glow(
    start: Option<Res<Start>>,
    vm: Option<Res<VoxelMaterials>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let deferred = start.is_some_and(|s| place_of(&s.0.map).is_some());
    let Some(vm) = vm else { return };
    if !deferred {
        return;
    }
    for h in std::iter::once(&vm.glow).chain(vm.flick.iter()) {
        if let Some(mut m) = mats.get_mut(h) {
            m.opaque_render_method = OpaqueRendererMethod::Forward;
        }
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
