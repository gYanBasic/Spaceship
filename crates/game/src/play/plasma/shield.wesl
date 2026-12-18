// The shield (src/plasma.js Shield): a solid pane of laser light, flat colour you can see through, with a hard bright
// frame, clipped corners narrowing to the foot, a slow scan, a ring that runs out when something hits it, and a fill
// that climbs as the bash loads. uv runs from -1 to 1 across the pane.

import bevy_pbr::render::forward_io::VertexOutput;

struct Shield {
    t: f32,
    // held up on purpose, eased
    up: f32,
    // seconds since the last hit
    hit: f32,
    // how much of the pane is lit (it grows from the middle when it comes on)
    on: f32,
    // the bash's load
    load: f32,
    gain: f32,
    _a: f32,
    _b: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sh: Shield;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var u = vec2(0.0);
@if(VERTEX_UVS_A) {
    u = in.uv;
}
    let a = abs(u);
    var cut = max(max(a.x, a.y), a.x * 0.62 + a.y * 0.72);
    if u.y < 0.0 {
        cut = max(cut, a.x + (-u.y) * 0.42);
    }
    if cut > sh.on {
        discard;
    }
    let frame = step(sh.on - 0.085, cut);
    let inner = step(0.66, cut) * step(cut, 0.69);
    let scan = step(0.82, fract(u.y * 9.0 - sh.t * 0.5)) * 0.1;
    let r = length(u * vec2(0.7, 1.0));
    let wave = step(abs(r - sh.hit * 4.2), 0.11) * step(sh.hit, 0.34);
    var flash = max(0.0, 1.0 - sh.hit * 6.0);
    let fill = step(cut, sh.load) * step(0.01, sh.load);
    var beat = 0.0;
    if sh.load >= 1.0 {
        beat = 0.5 + 0.5 * step(0.5, fract(sh.t * 7.0));
    }
    flash = max(flash, beat * 0.55);
    let al = fill * 0.34 + 0.34 + sh.up * 0.2 + scan + inner * 0.25 + wave * 0.5 + flash * 0.35;
    let bright = max(max(frame, wave), flash);
    let c = mix(mix(vec3(0.22, 0.78, 0.95), vec3(0.5, 0.95, 1.0), fill), vec3(0.86, 1.0, 1.0), bright);
    return vec4(c * (1.0 + bright * (sh.gain - 1.0)), max(frame * 0.96, min(0.9, al)));
}
