//! The outline round what the mouse marks (src/view.js `outline`): the giant (while it lives, its limbs still on) or
//! one live robot, drawn again eight times in a pale colour, each copy nudged a few pixels another way (rim.wesl).
//! What is marked comes from play::input (`Pointer::marked`).
use bevy::asset::embedded_asset;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use sim::core::Owner;

use super::Seen;
use super::parts::{Drawing, Drawn};
use crate::play::input::{Marked, Pointer};
use crate::voxels::linear;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct RimU {
    pub o: Vec2,
    pub px: Vec2,
    pub color: Vec4,
    pub back: f32,
    pub _a: f32,
    pub _b: f32,
    pub _c: f32,
}

/// One nudged copy (rim.wesl).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct RimMaterial {
    #[uniform(0)]
    pub u: RimU,
}

impl Material for RimMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/play/view/rim.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://game/play/view/rim.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(d) = descriptor.depth_stencil.as_mut() {
            d.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// The eight ways a copy is nudged.
const WAYS: [(f32, f32); 8] = [
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (0.7, 0.7),
    (-0.7, 0.7),
    (0.7, -0.7),
    (-0.7, -0.7),
];
/// The JS outline colour (1, 0.97, 0.86).
const COLOR: u32 = 0xfff7db;
/// How far back each copy is pushed so the body hides it (m).
const BACK: f32 = 0.6;

#[derive(Resource)]
pub struct Rims {
    mats: Vec<Handle<RimMaterial>>,
    size: Vec2,
}

/// On a mesh of a marked body: its eight copies.
#[derive(Component)]
pub struct Rimmed;

/// A copy.
#[derive(Component)]
pub struct RimOf;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "rim.wesl");
    app.add_plugins(MaterialPlugin::<RimMaterial>::default());
}

pub fn setup(mut commands: Commands, mut mats: ResMut<Assets<RimMaterial>>) {
    let c = linear(COLOR);
    let mats = WAYS
        .iter()
        .map(|&(x, y)| {
            mats.add(RimMaterial {
                u: RimU {
                    o: Vec2::new(x, y),
                    px: Vec2::new(5.0 / 1600.0, 5.0 / 900.0),
                    color: Vec4::new(c[0], c[1], c[2], 1.0),
                    back: BACK,
                    ..default()
                },
            })
        })
        .collect();
    commands.insert_resource(Rims {
        mats,
        size: Vec2::new(1600.0, 900.0),
    });
}

/// Puts the copies on every mesh of the marked body, and takes them off everything else. The voxel meshes are
/// rebuilt as their cut faces cool (new child entities), so this looks each frame.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    seen: Res<Seen>,
    pointer: Option<Res<Pointer>>,
    drawing: Res<Drawing>,
    mut rims: ResMut<Rims>,
    mut mats: ResMut<Assets<RimMaterial>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    parts: Query<&Children, With<Drawn>>,
    kids: Query<(&Mesh3d, Has<Rimmed>), Without<RimOf>>,
    rimmed: Query<(Entity, &ChildOf), With<Rimmed>>,
) {
    // five pixels each way, whatever the window's size
    if let Ok(w) = windows.single() {
        let size = Vec2::new(w.width().max(1.0), w.height().max(1.0));
        if size != rims.size {
            rims.size = size;
            for h in &rims.mats {
                if let Some(mut m) = mats.get_mut(h) {
                    m.u.px = Vec2::new(5.0 / size.x, 5.0 / size.y);
                }
            }
        }
    }
    let marked = pointer.and_then(|p| p.marked);
    let on = |p: &super::sync::SeenPart| match marked {
        Some(Marked::Giant) => seen.giant.alive && p.owner == Owner::M && p.whole,
        Some(Marked::Robot(z)) => p.mob == Some(z.0) && p.whole,
        None => false,
    };
    let mut want = Vec::new();
    for p in seen.parts.iter().filter(|p| on(p)) {
        let Some(&e) = drawing.by_key.get(&p.key) else { continue };
        let Ok(children) = parts.get(e) else { continue };
        for &k in children {
            let Ok((mesh, has)) = kids.get(k) else { continue };
            want.push(k);
            if has {
                continue;
            }
            commands.entity(k).insert(Rimmed).with_children(|c| {
                for m in &rims.mats {
                    c.spawn((
                        Mesh3d(mesh.0.clone()),
                        MeshMaterial3d(m.clone()),
                        Transform::IDENTITY,
                        NotShadowCaster,
                        NoFrustumCulling,
                        RimOf,
                    ));
                }
            });
        }
    }
    // off what is no longer marked
    for (k, _) in &rimmed {
        if !want.contains(&k) {
            commands.entity(k).remove::<Rimmed>().despawn_related::<Children>();
        }
    }
}
