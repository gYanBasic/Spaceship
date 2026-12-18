// The outline round what the mouse marks (src/view.js `makeOutline`): the body drawn again in one pale colour,
// nudged a few pixels one way (eight copies, eight ways). The JS kept the copies off the body itself with the
// stencil; here each copy is pushed back from the camera a little, so the body's own surface hides it and only the
// rim past its edge shows.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Rim {
    // which way this copy is nudged, and a pixel in clip units (x, y)
    o: vec2<f32>,
    px: vec2<f32>,
    color: vec4<f32>,
    // how far back from the camera (m)
    back: f32,
    _a: f32,
    _b: f32,
    _c: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rim: Rim;

struct Out {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let u = decompress_vertex(v, v.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(u.position, 1.0)).xyz;
    p += normalize(p - view.world_position) * rim.back;
    var c = position_world_to_clip(p);
    c = vec4(c.xy + rim.o * rim.px * c.w, c.z, c.w);
    var out: Out;
    out.clip = c;
    return out;
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return rim.color;
}
