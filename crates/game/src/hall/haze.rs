//! Haze that changes with height (src/hallview.js FOG and its sky sphere), as a pass over the finished picture: Bevy's
//! own distance fog has one colour, and the hall needs dusky haze low down and bright haze high up. The pass reads the
//! depth prepass, finds each pixel's height and distance, and mixes in the haze; where nothing was drawn it paints the
//! sky in the same colours. It runs after the lighting and the volumetric light shafts, before temporal
//! antialiasing, bloom and tone mapping.

use bevy::{
    anti_alias::taa::temporal_anti_alias,
    asset::{embedded_asset, load_embedded_asset},
    camera::CameraUpdateSystems,
    core_pipeline::{Core3dSystems, FullscreenShader, prepass::ViewPrepassTextures, schedule::Core3d},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::ViewTarget,
    },
    transform::TransformSystems,
};

/// Put on a camera to haze its picture. Colours are linear and already exposed (what reaches the tone mapper). Taken
/// off a camera, its bind groups and uniform index go with it in the render world, so the pass stops (a camera of the
/// game loses its haze when it moves from a place to an open map).
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
#[extract_component_sync_target((Self, HazeBindGroups, DynamicUniformIndex<Haze>))]
pub struct Haze {
    /// filled in every frame from the camera
    pub world_from_clip: Mat4,
    /// camera position (filled in), and the haze's density (w)
    pub cam: Vec4,
    /// the colour low down, and the height where the haze is lowest (w)
    pub low: Vec4,
    /// the colour high up, and the height where it is highest (w)
    pub high: Vec4,
    /// x: brightness of the sky, y: brightness of the haze, z: how much it may cover (0 to 1)
    pub gain: Vec4,
    /// the way towards the sun (xyz), and how much the haze warms towards it (w)
    pub sun: Vec4,
    /// the haze's colour lit by the sun, and how bright its core is (w)
    pub warm: Vec4,
    /// the core's centre (xyz) and its radius across (w); its radius up is in gain.w
    pub core: Vec4,
    /// the colour the core is blown towards (w unused)
    pub glow: Vec4,
}

/// The shape of the place's haze: where its bright core is, the heights its colour runs between, the way towards the
/// sun. The places renderer sets it for the place it builds; every hazed camera follows it.
#[derive(Resource, Clone, Copy, Debug)]
pub struct HazeShape {
    pub core: Vec4,
    pub core_up: f32,
    pub from: f32,
    pub to: f32,
    pub sun: Vec3,
    /// how thick the haze is (see look::DENSITY)
    pub density: f32,
    /// the haze's colours low and high (linear), and the colour its core is blown towards
    pub low: Vec3,
    pub high: Vec3,
    pub glow: Vec3,
    /// how strongly the core is blown towards its colour (see look::CORE)
    pub core_gain: f32,
}

fn lin(hex: u32) -> Vec3 {
    let c = super::srgb(hex);
    Vec3::new(c.red, c.green, c.blue)
}

impl Default for HazeShape {
    /// The deep room's (and the old hall's): the core round the upright axis, just under the walkways' height.
    fn default() -> Self {
        HazeShape {
            core: Vec4::new(0.0, -10.0, 0.0, 64.0),
            core_up: 120.0,
            from: super::look::FOG_FROM,
            to: super::look::FOG_TO,
            sun: super::SUN_FROM.normalize(),
            density: super::look::DENSITY,
            low: lin(super::look::FOG_LOW),
            high: lin(super::look::FOG_HIGH),
            glow: Vec3::new(0.93, 0.9, 1.0) * 2.1,
            core_gain: super::look::CORE,
        }
    }
}

impl Haze {
    /// The hall's haze, as both the view and the reflections' capture see it.
    pub fn hall() -> Haze {
        use super::look;
        let low = super::srgb(look::FOG_LOW);
        let high = super::srgb(look::FOG_HIGH);
        let warm = super::srgb(look::FOG_SUN);
        let shape = HazeShape::default();
        let sun = shape.sun;
        Haze {
            world_from_clip: Mat4::IDENTITY,
            cam: Vec4::new(0.0, 0.0, 0.0, look::DENSITY),
            low: Vec4::new(low.red, low.green, low.blue, look::FOG_FROM),
            high: Vec4::new(high.red, high.green, high.blue, look::FOG_TO),
            gain: Vec4::new(look::LIFT, look::LIFT, look::COVER, shape.core_up),
            sun: sun.extend(0.3),
            warm: Vec4::new(warm.red, warm.green, warm.blue, look::CORE),
            core: shape.core,
            glow: shape.glow.extend(0.0),
        }
    }
}

pub struct HazePlugin;

impl Plugin for HazePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "haze.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<Haze>::default(),
            UniformComponentPlugin::<Haze>::default(),
        ))
        .add_systems(
            PostUpdate,
            follow_camera
                .after(CameraUpdateSystems)
                .after(TransformSystems::Propagate),
        );
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(
                Core3d,
                haze_pass
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .before(temporal_anti_alias),
            );
    }
}

/// The haze needs the camera's place and lens each frame, to find each pixel in the world.
fn follow_camera(shape: Option<Res<HazeShape>>, mut q: Query<(&Camera, &GlobalTransform, &mut Haze)>) {
    let shape = shape.map(|s| *s).unwrap_or_default();
    for (cam, gt, mut h) in &mut q {
        h.core = shape.core;
        h.gain.w = shape.core_up;
        h.low.w = shape.from;
        h.high.w = shape.to;
        h.sun = shape.sun.extend(h.sun.w);
        h.low = shape.low.extend(shape.from);
        h.high = shape.high.extend(shape.to);
        h.glow = shape.glow.extend(0.0);
        h.warm.w = shape.core_gain;
        let clip_from_view = cam.clip_from_view();
        h.world_from_clip = gt.to_matrix() * clip_from_view.inverse();
        let p = gt.translation();
        h.cam = Vec4::new(p.x, p.y, p.z, shape.density);
    }
}

#[derive(Resource)]
struct HazePipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline_id: CachedRenderPipelineId,
}

fn init_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "hall_haze_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d(),
                uniform_buffer::<Haze>(true),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor::default());
    let pipeline_id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("hall_haze_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen_shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: load_embedded_asset!(asset_server.as_ref(), "haze.wesl"),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(HazePipeline {
        layout,
        sampler,
        pipeline_id,
    });
}

/// One bind group for each of the view's two main textures (the pass reads one and writes the other), remade when
/// either texture or the depth changes.
#[derive(Component)]
pub struct HazeBindGroups {
    a: (TextureViewId, TextureViewId, BindGroup),
    b: (TextureViewId, TextureViewId, BindGroup),
}

fn prepare_bind_groups(
    mut commands: Commands,
    views: Query<(Entity, &ViewTarget, &ViewPrepassTextures), With<Haze>>,
    pipeline: Option<Res<HazePipeline>>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Haze>>,
    render_device: Res<RenderDevice>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let Some(binding) = uniforms.uniforms().binding() else {
        return;
    };
    for (entity, target, prepass) in &views {
        let Some(depth) = prepass.depth_only_view() else {
            continue;
        };
        let make = |tex: &TextureView| {
            (
                tex.id(),
                depth.id(),
                render_device.create_bind_group(
                    "hall_haze_bind_group",
                    &pipeline_cache.get_bind_group_layout(&pipeline.layout),
                    &BindGroupEntries::sequential((tex, &pipeline.sampler, depth, binding.clone())),
                ),
            )
        };
        // the uniform buffer may have been reallocated, so the bind groups are made afresh each frame
        commands.entity(entity).insert(HazeBindGroups {
            a: make(target.main_texture_view()),
            b: make(target.main_texture_other_view()),
        });
    }
}

fn haze_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<Haze>, &HazeBindGroups)>,
    pipeline: Option<Res<HazePipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let (target, index, groups) = view.into_inner();
    let Some(rp) = pipeline_cache.get_render_pipeline(pipeline.pipeline_id) else {
        return;
    };
    let post = target.post_process_write();
    let group = if groups.a.0 == post.source.id() {
        &groups.a.2
    } else {
        &groups.b.2
    };
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("hall_haze_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(rp);
    pass.set_bind_group(0, group, &[index.index()]);
    pass.draw(0..3, 0..1);
}
