// The surface of each piece of the hall (src/hallview.js PLATE): a soft gradient, darker towards its underside as light
// falls from above, and faint plating in one direction only (no grid): strips along the length of a top, bands round a
// side, upright strips round a turned form, each strip a slightly different shade with a fine seam, fading out with
// distance before the seams could flicker. Stretched shapes carry their plating coordinate in uv.x (in their own
// metres, worked out when the batch is built) and their height in the unit shape in uv.y; turned forms measure the arc
// round the axis here. Works for both the forward and the deferred pass. A cut material (PLATE_CUT: the deep room as
// played) is cut away above a height, as src/deepview.js's clipping plane does; its prepass is cut.wesl. An unlit
// material (the deep room's rim) shows its own colour.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct Plate {
    // 0: stretched shapes, 1: turned forms, 2: none, 3: metal floor plates (a broad variation of the tint)
    mode: u32,
    // how strong the plating is, 0 to 1
    strength: f32,
    // the height above which a cut material is cut away
    cut: f32,
    _b: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> plate: Plate;

fn plating(in: VertexOutput, base: vec3<f32>) -> vec3<f32> {
    var c = base;
    var pg = 0.0;
    if plate.mode == 3u {
        // metal plates: a slow, broad variation of the tint across the floor, and of its hue from olive to khaki, so
        // the floor is never one flat tone
        let wp = in.world_position.xyz;
        let n = 0.5 + 0.25 * (sin(wp.x * 0.11 + wp.z * 0.05) + sin(wp.z * 0.09 - wp.x * 0.04 + 1.3));
        let m = 0.5 + 0.25 * (sin(wp.x * 0.031 - wp.z * 0.023 + 0.7) + sin(wp.z * 0.027 + wp.x * 0.019 + 2.1));
        let hue = mix(vec3(0.9, 1.0, 0.78), vec3(1.07, 1.0, 0.95), m);
        return base * hue * mix(0.86, 1.1, n);
    }
@if(VERTEX_UVS_A) {
    if plate.mode == 1u {
        let wp = in.world_position.xyz;
        pg = atan2(wp.z, wp.x) * length(wp.xz) / 1.7;
    } else {
        pg = in.uv.x;
        c = c * mix(0.62, 1.06, smoothstep(-0.5, 0.5, in.uv.y));
    }
}
    if plate.mode == 2u {
        return base;
    }
    let pf = fract(pg);
    let pd = fwidth(pg);
    let pfar = smoothstep(0.05, 0.3, pd);
    let pseam = (1.0 - smoothstep(0.0, 0.035 + pd, min(pf, 1.0 - pf))) * (1.0 - pfar);
    let ptone = fract(sin(floor(pg) * 12.9898 + 4.1) * 43758.5453);
    let k = mix(1.0, mix(0.9, 1.07, ptone), 1.0 - pfar * 0.7) * (1.0 - 0.3 * pseam);
    return c * mix(1.0, k, plate.strength);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
@if(PLATE_CUT) {
    if in.world_position.y > plate.cut {
        discard;
    }
}
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4(
        plating(in, pbr_input.material.base_color.rgb),
        pbr_input.material.base_color.a,
    );
    // wear, carried in the vertex colour's alpha: soot and grime are duller than the clean satin round them
@if(VERTEX_COLORS) {
    let wear = 1.0 - in.color.a;
    pbr_input.material.perceptual_roughness = clamp(pbr_input.material.perceptual_roughness + wear * 0.5, 0.04, 1.0);
    pbr_input.material.base_color.a = 1.0;
}
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE) {
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
}
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
