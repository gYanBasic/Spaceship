//! The environment the satin surfaces mirror, as src/hallview.js makes it: the hall rendered once into a cube from the
//! open air above the bridge (scene.eye), hazed, with no drones in it, then blurred for each roughness (here by Bevy's
//! GeneratedEnvironmentMapLight on the GPU). Six cameras render the faces for the first frames; each frame their
//! pictures are copied into the cube's layers; then the cameras go and the filtered maps stay. Screen-space
//! reflections add the live hall on top wherever it is on screen.
//!
//! Until the capture is ready (and as the light the capture cameras themselves see) there is a drawn stand-in: the
//! haze's gradient with the dark tower and the bright roof opening.
//!
//! Each time a place is built the capture starts again (`Capturing::restart`): the cameras using the place's
//! environment filter it again until the new capture is done.

use bevy::{
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::{
        prepass::{DeferredPrepass, DepthPrepass},
        schedule::camera_driver,
        tonemapping::{DebandDither, Tonemapping},
    },
    ecs::system::SystemParam,
    prelude::*,
    render::{
        RenderApp,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            Extent3d, Origin3d, TexelCopyTextureInfo, TextureAspect, TextureDimension, TextureFormat, TextureUsages,
            TextureViewDescriptor, TextureViewDimension,
        },
        renderer::RenderContext,
        texture::GpuImage,
    },
};

use super::{haze::Haze, look};

/// Size of each face of the captured cube.
const FACE: u32 = 256;
/// Frames the capture cameras run for: long enough for every pipeline to be ready and the haze to settle.
const CAPTURE_FRAMES: u32 = 150;

/// The hall's environment: the cube the satin surfaces mirror, and the drawn stand-in.
#[derive(Resource, Clone)]
pub struct EnvCube(pub Handle<Image>);

/// The drawn stand-in, lighting the capture cameras.
#[derive(Resource, Clone)]
pub struct EnvStandIn(pub Handle<Image>);

/// The capture in progress: the six face pictures and the cube they are copied into.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct EnvCapture {
    pub faces: Vec<Handle<Image>>,
    pub cube: Handle<Image>,
    pub frames: u32,
    pub done: bool,
    /// frames since it was done
    pub after: u32,
}

/// Things left out of the reflections (the drones), shown once the capture is done.
#[derive(Component)]
pub struct HiddenWhileCapturing;

/// Marks the cameras rendering the cube's faces.
#[derive(Component)]
struct FaceCamera;

/// Marks a camera whose environment comes from the capture: it loses the per-frame filtering once the capture is done.
#[derive(Component)]
pub struct UsesHallEnv;

/// How a camera of the places takes their environment: filtered from the captured cube while the capture runs (and
/// a few frames more), then kept.
pub fn env_light(cube: &EnvCube) -> GeneratedEnvironmentMapLight {
    GeneratedEnvironmentMapLight {
        environment_map: cube.0.clone(),
        intensity: 1.1 * 1.2 * 2f32.powf(look::EV100),
        ..default()
    }
}

pub struct EnvPlugin;

impl Plugin for EnvPlugin {
    fn build(&self, app: &mut App) {
        let world = app.world_mut();
        let mut images = world.resource_mut::<Assets<Image>>();
        let stand_in = images.add(drawn_cube(64));
        let mut cube = Image::new_fill(
            Extent3d {
                width: FACE,
                height: FACE,
                depth_or_array_layers: 6,
            },
            TextureDimension::D2,
            &[0; 8],
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        cube.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..default()
        });
        cube.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC;
        let cube = images.add(cube);
        world.insert_resource(EnvCube(cube.clone()));
        world.insert_resource(EnvStandIn(stand_in));
        // nothing to capture until a place is built
        world.insert_resource(EnvCapture {
            faces: Vec::new(),
            cube,
            frames: 0,
            done: true,
            after: u32::MAX,
        });
        app.add_plugins(ExtractResourcePlugin::<EnvCapture>::default())
            .add_systems(Update, end_capture);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(bevy::render::renderer::RenderGraph, copy_faces.after(camera_driver));
        }
    }
}

/// Cube faces in order +x, -x, +y, -y, +z, -z: the cube direction through (u, v) of each, u right and v down, from
/// -1 to 1.
fn face_dir(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
}

/// Bevy samples a cube with the world direction's z negated (cubes are left-handed): the world direction of a cube
/// direction.
fn world_dir(face: usize, u: f32, v: f32) -> Vec3 {
    let c = face_dir(face, u, v);
    Vec3::new(c.x, c.y, -c.z)
}

/// What a capture needs: its state, the stand-in the face cameras are lit by, the cube, and the cameras that use it.
#[derive(SystemParam)]
pub struct Capturing<'w, 's> {
    capture: ResMut<'w, EnvCapture>,
    stand_in: Res<'w, EnvStandIn>,
    cube: Res<'w, EnvCube>,
    users: Query<'w, 's, Entity, With<UsesHallEnv>>,
}

impl Capturing<'_, '_> {
    /// Starts capturing the place just built, seen from `eye` (None: no place, nothing to capture). The face cameras
    /// are the place's (`PlacePart`), so they go when it is taken down.
    pub fn restart(&mut self, commands: &mut Commands, images: &mut Assets<Image>, eye: Option<Vec3>) {
        let capture = &mut *self.capture;
        capture.frames = 0;
        capture.after = 0;
        let Some(at) = eye else {
            capture.done = true;
            return;
        };
        capture.done = false;
        for e in &self.users {
            commands.entity(e).insert(env_light(&self.cube));
        }
        spawn_faces(commands, at, &self.stand_in, capture, images);
    }
}

fn spawn_faces(
    commands: &mut Commands,
    at: Vec3,
    stand_in: &EnvStandIn,
    capture: &mut EnvCapture,
    images: &mut Assets<Image>,
) {
    let high = super::srgb(look::FOG_HIGH);
    for face in 0..6 {
        // the face pictures are made once and drawn again for each place
        if capture.faces.len() <= face {
            let mut img = Image::new_target_texture(FACE, FACE, TextureFormat::Rgba16Float, None);
            img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            capture.faces.push(images.add(img));
        }
        let handle = capture.faces[face].clone();
        // a camera looking through the middle of the face, its up and right along the face's v and u
        let fwd = world_dir(face, 0.0, 0.0);
        let up = -(world_dir(face, 0.0, 1.0) - fwd);
        commands
            .spawn((
                Camera3d::default(),
                Camera {
                    order: -10 - face as isize,
                    clear_color: ClearColorConfig::Custom(Color::from(high)),
                    ..default()
                },
                RenderTarget::Image(handle.into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: std::f32::consts::FRAC_PI_2,
                    aspect_ratio: 1.0,
                    near: 0.5,
                    far: 4000.0,
                    ..default()
                }),
                Transform::from_translation(at).looking_to(fwd, up),
                Hdr,
                Msaa::Off,
                // linear light into the cube: no tone mapping, so no debanding either (it would warn)
                Tonemapping::None,
                DebandDither::Disabled,
                super::view_layers(),
                Exposure {
                    ev100: super::look::EV100,
                },
                DepthPrepass,
                DeferredPrepass,
                EnvironmentMapLight {
                    diffuse_map: stand_in.0.clone(),
                    specular_map: stand_in.0.clone(),
                    intensity: 700.0,
                    ..default()
                },
            ))
            .insert((Haze::hall(), FaceCamera, super::PlacePart));
    }
}

/// The cameras still filtering the hall's environment every frame.
type EnvUsers = (
    With<UsesHallEnv>,
    With<GeneratedEnvironmentMapLight>,
    With<EnvironmentMapLight>,
);

/// Counts the capture's frames; when it is done, the face cameras go and the cameras using the hall's environment
/// keep their filtered maps but stop filtering them every frame.
fn end_capture(
    mut commands: Commands,
    mut capture: ResMut<EnvCapture>,
    faces: Query<Entity, With<FaceCamera>>,
    users: Query<Entity, EnvUsers>,
    mut hidden: Query<&mut Visibility, With<HiddenWhileCapturing>>,
) {
    if !capture.done {
        capture.frames += 1;
        if capture.frames >= CAPTURE_FRAMES {
            capture.done = true;
            for e in &faces {
                commands.entity(e).try_despawn();
            }
        }
        return;
    }
    // a few frames more, so the last copy is filtered
    if capture.after > 4 {
        return;
    }
    capture.after += 1;
    let after = capture.after;
    if after == 1 {
        for mut v in &mut hidden {
            *v = Visibility::Inherited;
        }
    }
    if after == 4 {
        for e in &users {
            commands.entity(e).remove::<GeneratedEnvironmentMapLight>();
        }
    }
}

/// Copies each face picture into its layer of the cube, after the cameras have drawn.
fn copy_faces(capture: Option<Res<EnvCapture>>, images: Res<RenderAssets<GpuImage>>, mut ctx: RenderContext) {
    let Some(capture) = capture else {
        return;
    };
    if capture.done || capture.faces.len() != 6 {
        return;
    }
    let Some(cube) = images.get(&capture.cube) else {
        return;
    };
    let encoder = ctx.command_encoder();
    for (i, h) in capture.faces.iter().enumerate() {
        let Some(face) = images.get(h) else {
            continue;
        };
        encoder.copy_texture_to_texture(
            TexelCopyTextureInfo {
                texture: &face.texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyTextureInfo {
                texture: &cube.texture,
                mip_level: 0,
                origin: Origin3d {
                    x: 0,
                    y: 0,
                    z: i as u32,
                },
                aspect: TextureAspect::All,
            },
            Extent3d {
                width: FACE,
                height: FACE,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The stand-in, roughly what the hall looks like from the open air between the balcony and the vehicle: haze all
/// round, dusky below and bright above, the vehicle's near-black mass ahead, light overhead.
fn radiance(d: Vec3) -> Vec3 {
    let low = super::srgb(look::FOG_LOW);
    let high = super::srgb(look::FOG_HIGH);
    let low = Vec3::new(low.red, low.green, low.blue);
    let high = Vec3::new(high.red, high.green, high.blue);
    let mut c = low.lerp(high, smooth(-0.35, 0.45, d.y));
    // the vehicle's dark mass, seen from the open air between the balcony and it
    let b = sim::places::bay::hall();
    let to = super::bay::parts::v(b.frame().shield() + b.origin) - super::bay::eye(b);
    let mid = Vec2::new(to.x, to.z).normalize_or(Vec2::NEG_Y);
    let flat = Vec2::new(d.x, d.z).normalize_or_zero();
    let tower = (1.0 - smooth(0.17, 0.22, flat.angle_to(mid).abs())) * (1.0 - smooth(0.55, 0.75, d.y));
    c = c.lerp(Vec3::splat(0.02), tower * 0.85);
    c + Vec3::splat(1.6) * smooth(0.86, 0.93, d.y)
}

/// The stand-in as a 6-layer half-float image whose view is a cube (as a prefiltered map: the same at every level).
pub fn drawn_cube(size: u32) -> Image {
    let mut data = Vec::with_capacity((size * size * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let c = radiance(world_dir(face, u, v).normalize());
                for ch in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&half::f16::from_f32(ch).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}
