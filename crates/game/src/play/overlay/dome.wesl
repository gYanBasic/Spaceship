// The lattice round a shielded machine (src/overlay.js DOME_FRAG): hexes on whichever plane faces out most, cells
// missing as the charge drops, a flicker when hit, a rim toward the edges, fainter on its far side.

import bevy_pbr::render::forward_io::VertexOutput;

struct Dome {
    color: vec4<f32>,
    // the middle (xyz) and the charge (w)
    centre: vec4<f32>,
    // hit, gone, time, fade
    d: vec4<f32>,
    // the camera's position
    cam: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> dome: Dome;

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

fn hex(p: vec2<f32>) -> vec3<f32> {
    let q = vec2(p.x * 1.1547005, p.y + p.x * 0.5773503);
    let pi = floor(q);
    let pf = fract(q);
    let sum = pi.x + pi.y;
    let v = sum - 3.0 * floor(sum / 3.0);
    let ca = step(1.0, v);
    let cb = step(2.0, v);
    let ma = step(pf.xy, pf.yx);
    let e = dot(ma, 1.0 - pf.yx + ca * (pf.x + pf.y - 1.0) + cb * (pf.yx - 2.0 * pf.xy));
    return vec3(pi + ca - cb * ma, e);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let charge = dome.centre.w;
    let hit = dome.d.x;
    let gone = dome.d.y;
    let time = dome.d.z;
    let fade = dome.d.w;
    let vw = in.world_position.xyz;
    let vn = normalize(in.world_normal);
    let q = (vw - dome.centre.xyz) / 0.3;
    let n = abs(vn);
    var p = q.xy + 29.0 * sign(vn.z);
    if n.x > n.y && n.x > n.z {
        p = q.zy + 17.0 * sign(vn.x);
    } else if n.y > n.z {
        p = q.xz + 41.0;
    }
    let h = hex(p);
    let r = hash2(h.xy);
    let alive = step(r, 0.2 + 0.8 * charge) * step(gone, r);
    let line = 1.0 - smoothstep(0.06, 0.13, h.z);
    let view = normalize(dome.cam.xyz - vw);
    let rim = pow(1.0 - abs(dot(vn, view)), 2.0);
    let flash = hit * step(0.55, fract(r * 7.0 + time * 11.0));
    var a = (line * (0.32 + 0.5 * flash) + 0.035 + rim * 0.22) * alive;
    if !front {
        a = a * 0.4;
    }
    return vec4(dome.color.rgb * (1.0 + 0.35 * flash), a * clamp(charge * 3.0, 0.0, 1.0) * fade);
}
