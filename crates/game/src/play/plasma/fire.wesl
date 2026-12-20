// Flat painted fire (src/plasma.js NOISE and FIRE): one shape cut into solid colours, not a soft glow. White where it
// is hottest, in the middle, then red, then deep red at the edges. The same fire draws the blade's flame, the wake
// behind a fast swing, puffs, a mine's fireball and the arc of a killing cut; `kind` says which. The colours are
// raised by `gain` (white most) so the hottest parts glow.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct Fire {
    // 0: the blade's flame, 1: its wake, 2: a puff, 3: a fireball, 4: the arc of a killing cut, 5: a jet's flame,
    // 6: smoke
    kind: u32,
    // how far through its life (puff, fireball, arc)
    k: f32,
    t: f32,
    heat: f32,
    pow: f32,
    seed: f32,
    gain: f32,
    _p: f32,
    // the fireball's middle (xyz) and size (w)
    c: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fire_u: Fire;

fn h(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
fn n2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h(i), h(i + vec2(1.0, 0.0)), f.x), mix(h(i + vec2(0.0, 1.0)), h(i + vec2(1.0, 1.0)), f.x), f.y);
}
fn fbm(p: vec2<f32>) -> f32 {
    return n2(p) * 0.55 + n2(p * 2.1 + 7.3) * 0.3 + n2(p * 4.3 + 3.1) * 0.15;
}
// below 0.3 there is no fire: alpha 0, and the caller discards
fn fire(f: f32) -> vec4<f32> {
    let g = fire_u.gain;
    if f < 0.30 {
        return vec4(0.0);
    }
    if f > 0.64 {
        return vec4(vec3(1.0, 0.98, 0.96) * 3.0 * g, 1.0);
    }
    if f > 0.575 {
        return vec4(vec3(1.0, 0.6, 0.52) * 2.0 * g, 1.0);
    }
    if f > 0.45 {
        return vec4(vec3(1.0, 0.13, 0.06) * 1.6 * g, 1.0);
    }
    return vec4(vec3(0.66, 0.02, 0.02) * g, 0.92);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var u = vec2(0.0);
@if(VERTEX_UVS_A) {
    u = in.uv;
}
    var a = 1.0;
@if(VERTEX_COLORS) {
    a = in.color.r;
}
    let t = fire_u.t;
    let k = fire_u.k;
    var c = vec4(0.0);
    if fire_u.kind == 0u {
        // the blade's flame: u.x runs along the blade, u.y across the flame: 0.22 is the blade, 1 the tip of the tongue
        let up = (u.y - 0.22) / 0.78;
        let d = select(-up * 3.6, up, up > 0.0);
        let n = fbm(vec2(u.x * 9.0 - t * 1.6, u.y * 2.6 - t * 5.5));
        let tongue = fbm(vec2(u.x * 5.0 + 3.0 - t * 0.7, t * 1.7));
        let reach = (0.28 + 0.75 * tongue) * (0.45 + 0.4 * fire_u.heat + 0.3 * fire_u.pow);
        let ends = smoothstep(0.0, 0.07, u.x) * smoothstep(1.0, 0.86, u.x + up * 0.12);
        let f = (1.0 - d / reach) * 0.75 + (n - 0.42) * 0.85;
        c = fire(f * ends);
        if d < 0.055 && up < 0.0 {
            discard;
        }
    } else if fire_u.kind == 1u {
        // the wake: u.x is its age, u.y across from the hilt side to the tip
        let n = fbm(vec2(u.x * 5.0 - t * 2.0, u.y * 5.0));
        let body = smoothstep(0.0, 0.55, u.y) * (1.08 - u.x * 1.05);
        c = fire((body * 0.85 + (n - 0.5) * (0.35 + u.x * 1.1)) * a);
    } else if fire_u.kind == 2u {
        // a puff, facing the camera
        let p = u * 2.0 - 1.0;
        let ang = atan2(p.y, p.x);
        let r = length(p);
        let s = fire_u.seed;
        let n = fbm(vec2(ang * 2.2 + s, r * 3.0 - k * 2.5 + s));
        var f = 1.05 - r * (0.85 + 0.5 * n) / (0.45 + 0.55 * sqrt(k)) + (n - 0.5) * 0.5;
        f *= 1.0 - smoothstep(0.35, 1.0, k) * 0.8;
        if r < k * 0.75 - 0.15 {
            discard;
        }
        c = fire(f);
    } else if fire_u.kind == 3u {
        // a fireball: white where it faces you, broken up by noise as it burns out
        let wp = in.world_position.xyz;
        let face = abs(dot(normalize(in.world_normal), normalize(view.world_position - wp)));
        let vp = (wp - fire_u.c.xyz) / max(fire_u.c.w, 0.001);
        let n = fbm(vp.xy * 2.6 + vp.z * 1.7 + fire_u.seed + t * 2.5);
        let f = 0.22 + face * 0.62 + (n - 0.5) * (0.45 + k * 0.5) - k * 0.8;
        c = fire(f);
    } else if fire_u.kind == 5u {
        // a jet's flame: u.y from the nozzle (0) out to the tip (1), u.x across. A short rounded bulb of fire, white
        // at the nozzle, its end torn into flickering tongues; `pow` is the thrust
        let along = u.y;
        let across = abs(u.x - 0.5) * 2.0;
        let s = fire_u.seed;
        let n = fbm(vec2(u.x * 6.0 + s, along * 5.0 - t * 18.0));
        let m = fbm(vec2(u.x * 11.0 - s, along * 9.0 - t * 26.0));
        let width = sqrt(max(0.0, 1.0 - along * along)) * (0.8 + 0.2 * sin(along * 3.0)) * (0.75 + 0.35 * n);
        var f = (1.0 - across / max(width, 0.05)) * (1.25 - along * 0.85) + (n - 0.5) * 0.55 + (m - 0.5) * 0.3;
        f -= smoothstep(0.45, 1.0, along) * (1.0 - m) * 0.65;
        c = fire(f * (0.65 + 0.45 * fire_u.pow));
    } else if fire_u.kind == 6u {
        // smoke, facing the camera: a soft ragged puff, warm and thin as it leaves the flame, then grey; k is how far
        // through its life
        let p = u * 2.0 - 1.0;
        let r = length(p);
        let n = fbm(p * 2.3 + vec2(fire_u.seed, fire_u.seed * 0.7 - t * 0.6));
        let d = 1.0 - r * (0.8 + 0.55 * n);
        if d <= 0.0 {
            discard;
        }
        let a = smoothstep(0.0, 0.4, d) * smoothstep(0.0, 0.12, k) * (1.0 - k) * 0.6 * (0.7 + 0.6 * n);
        let col = mix(vec3(0.6, 0.36, 0.24), vec3(0.2, 0.2, 0.22), smoothstep(0.0, 0.3, k)) * (0.65 + 0.45 * n);
        c = vec4(col, a);
    } else {
        // the arc of a killing cut: a blade of fire swept across the plane, its head running ahead
        let head = k * 2.6;
        let lag = head - u.x;
        if lag < 0.0 {
            discard;
        }
        let n = fbm(vec2(u.x * 7.0, u.y * 4.0 - t * 2.0));
        let edge = smoothstep(0.35, 1.0, u.y);
        let f = (0.25 + edge * 0.95) * (1.0 - lag * 0.62) + (n - 0.5) * (0.4 + lag * 0.6);
        c = fire(f * (1.0 - smoothstep(0.6, 1.0, k) * 0.9));
    }
    if c.a <= 0.0 {
        discard;
    }
    return c;
}
