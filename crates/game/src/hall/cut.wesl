// The prepass of the places' plated surfaces (depth, normals and motion for whatever is drawn forward, and the
// shadows): as Bevy's own, except that a room cut away above a height (src/deepview.js, its clipping plane) is cut here
// too, so what is cut away leaves no depth and casts no shadow. Only cut materials (PLATE_CUT) discard.

import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};

@if(MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

struct Plate {
    mode: u32,
    strength: f32,
    // the height above which the surface is cut away
    cut: f32,
    _b: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> plate: Plate;

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(PLATE_CUT) {
    if in.world_position.y > plate.cut {
        discard;
    }
}
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    // the plates have no normal maps: the face's own normal, turned towards the eye on a back face
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * select(-1.0, 1.0, is_front) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
@if(PLATE_CUT) {
    if in.world_position.y > plate.cut {
        discard;
    }
}
}
