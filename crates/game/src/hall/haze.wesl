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
        return vec4(mix(haze.low.rgb, haze.high.rgb, k) * haze.gain.x, col.a);
    }
    let w = haze.world_from_clip * vec4(ndc, d, 1.0);
    let wp = w.xyz / w.w;
    let dist = length(wp - cam);
    let hh = smoothstep(haze.low.w, haze.high.w, wp.y);
    let dd = haze.cam.w * mix(1.35, 0.8, hh) * dist;
    let f = (1.0 - exp(-dd * dd)) * haze.gain.z;
    let fog = mix(haze.low.rgb, haze.high.rgb, hh) * haze.gain.y;
    return vec4(mix(col.rgb, fog, f), col.a);
}
