// Haze that changes with height, as in #49 (src/hallview.js FOG and the sky): dusky low down, bright high up, and a
// little denser low down; where nothing was drawn, the sky in the same colours, so far shapes fade into the right shade.
// A pass over the whole picture after the lighting, reading the depth to find each pixel's place in the world.

struct Haze {
    world_from_clip: mat4x4<f32>,
    // camera position, and the haze's density
    cam: vec4<f32>,
    // the colour low down, and the height where the haze is lowest
    low: vec4<f32>,
    // the colour high up, and the height where it is highest
    high: vec4<f32>,
    // x: brightness of the sky, y: brightness of the haze, z: how far it may cover (0 to 1)
    gain: vec4<f32>,
    // the way towards the sun, and how much the haze warms towards it
    sun: vec4<f32>,
    // the haze's colour lit by the sun, and how bright its core of light is
    warm: vec4<f32>,
    // the core's centre, and its radius across (its radius up is gain.w)
    core: vec4<f32>,
    // the colour the core is blown towards
    glow: vec4<f32>,
}

// the bright core of the haze, as in #49, blown white round the place's heart (the deep room's middle, the air before
// the great hall's bore): how close the ray from the camera over the vector d passes to the core's upright axis, and
// at what height against its centre
fn core(cam: vec3<f32>, d: vec3<f32>) -> f32 {
    let c = haze.core.xyz;
    let rel = cam.xz - c.xz;
    let dd = max(dot(d.xz, d.xz), 1e-4);
    let t = clamp(-dot(rel, d.xz) / dd, 0.0, 1.0);
    let q = rel + d.xz * t;
    let y = cam.y + d.y * t;
    let r = haze.core.w;
    let up = (y - c.y) / haze.gain.w;
    return exp(-dot(q, q) / (r * r)) * exp(-up * up) * haze.warm.w;
}

// the haze's colour, brightened towards white in the core
fn lift(c: vec3<f32>, k: f32) -> vec3<f32> {
    return mix(c, haze.glow.rgb, k);
}

// the haze's colour seen along dir at height y: the height gradient, warmed towards the sun
fn tint(dir: vec3<f32>, k: f32) -> vec3<f32> {
    let c = mix(haze.low.rgb, haze.high.rgb, k);
    let s = pow(max(dot(dir, haze.sun.xyz), 0.0), 3.0) * haze.sun.w;
    return mix(c, haze.warm.rgb, s * (0.4 + 0.6 * k));
}

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var<uniform> haze: Haze;

@fragment
fn fragment(@builtin(position) frag: vec4<f32>, @location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let col = textureSample(screen, samp, uv);
    let d = textureLoad(depth, vec2<i32>(floor(frag.xy)), 0);
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let cam = haze.cam.xyz;
    if d <= 0.0 {
        // the sky: nothing here but haze, dusky below and bright above
        let n = haze.world_from_clip * vec4(ndc, 1.0, 1.0);
        let dir = normalize(n.xyz / n.w - cam);
        let k = smoothstep(-0.35, 0.45, dir.y);
        return vec4(lift(tint(dir, k) * haze.gain.x, core(cam, dir * 700.0)), col.a);
    }
    let w = haze.world_from_clip * vec4(ndc, d, 1.0);
    let wp = w.xyz / w.w;
    let dist = length(wp - cam);
    let hh = smoothstep(haze.low.w, haze.high.w, wp.y);
    // the haze rises with the cube of the distance: dark forms keep their value well out, then fade quickly into
    // the bright haze, so the hall falls into distinct planes; it is thicker low down, thinner high up
    let dd = haze.cam.w * mix(1.6, 0.85, hh) * dist;
    let f = (1.0 - exp(-dd * dd * dd)) * haze.gain.z;
    let fog = lift(tint((wp - cam) / dist, hh) * haze.gain.y, core(cam, wp - cam));
    return vec4(mix(col.rgb, fog, f), col.a);
}
