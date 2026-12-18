// One flow of the ship's systems drawn along its conduit (src/overlay.js LINK_FRAG): a dark tinted strip with a core
// line and two rails, dashed when dead; pulses on top, each with its head forward, in the flow's own pattern. The strip
// carries its length along it in uv.x (metres) and its side in uv.y (-1 left .. 1 right).

import bevy_pbr::render::forward_io::VertexOutput;

struct Flow {
    color: vec4<f32>,
    // amount shown, live (0..1), phase (metres), gap between pulses (metres)
    a: vec4<f32>,
    // half width, seed, fade, pattern (0 arrow, 1 bead, 2 chunk, 3 chevron, 4 diamond, 5 dotted hold)
    b: vec4<f32>,
    // density of pulses
    c: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> flow: Flow;

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + flow.b.y * 78.233) * 43758.5453);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let vU = in.uv.x;
    let vV = in.uv.y;
    let live = flow.a.y;
    let phase = flow.a.z;
    let gap = flow.a.w;
    let hw = flow.b.x;
    let fade = flow.b.z;
    let pat = flow.b.w;
    let den = flow.c.x;
    let av = abs(vV);
    let w = av * hw;
    // the track: a thin core line with a dark edge (shield: two thin rails; lock hold: the whole strip, dotted)
    var core = 0.0;
    var edge = 0.0;
    if pat > 4.5 {
        core = step(0.5, fract(vU / 0.3));
    } else if pat > 3.5 {
        core = step(0.5, av) * (1.0 - step(0.7, av));
        edge = step(0.7, av) * (1.0 - step(0.85, av));
    } else {
        core = 1.0 - step(0.22, av);
        edge = step(0.22, av) * (1.0 - step(0.36, av));
    }
    let dash = step(0.45, fract(vU / 0.5));
    var c = mix(vec3(0.05), flow.color.rgb * mix(0.5, 0.78, live), core);
    var a = core * mix(0.5 * dash, 0.8, live) + edge * 0.3 * mix(dash, 1.0, live);
    // pulses, each with its head forward
    let x = vU - phase;
    let k = floor(x / gap);
    let s = x - k * gap;
    let on = step(hash(k), den) * step(0.5, live);
    var p = 0.0;
    if pat < 0.5 {
        // an arrow: a short shaft, a wide head
        let t = s / 0.6;
        if t < 0.5 {
            p = step(w, hw * 0.28);
        } else {
            p = step(w, hw * (1.0 - t) / 0.5);
        }
        p = p * step(t, 1.0);
    } else if pat < 1.5 {
        // a bead with a short trail
        let r = hw * 0.62;
        let cx = 0.45;
        let d = length(vec2(s - cx, w));
        p = step(d, r);
        if s < cx && w < r * 0.35 {
            p = max(p, s / cx * 0.75);
        }
    } else if pat < 2.5 {
        // a square chunk
        let side = hw * 1.3;
        p = step(s, side) * step(w, side * 0.5);
    } else if pat < 3.5 {
        // a chevron
        let d = 0.4 - s - w * 0.85;
        p = step(0.0, d) * step(d, 0.11) * step(w, hw * 0.9);
    } else if pat < 4.5 {
        // a diamond between the rails
        let d = abs(s - 0.25) / 0.16 + w / (hw * 0.42);
        p = step(d, 1.0);
    }
    p = p * on;
    c = mix(c, flow.color.rgb, step(0.01, p));
    a = max(a, p * 0.95);
    return vec4(c, a * fade);
}
