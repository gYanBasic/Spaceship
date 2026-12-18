// Plasma, shield light, sparks and flares. None of it is made of cubes: it is all shader and streaks around solid things.
import * as THREE from 'three';
export const NOISE = `
  float h(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
  float n2(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f); return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), f.x), f.y); }
  float fbm(vec2 p) { return n2(p) * 0.55 + n2(p * 2.1 + 7.3) * 0.3 + n2(p * 4.3 + 3.1) * 0.15; }`;
// Flat painted fire: one shape cut into solid colours, not a soft glow. White where it is hottest, in the middle, then red, then deep red at the edges.
export const FIRE = `vec4 fire(float f) { if (f < 0.30) discard; return f > 0.64 ? vec4(1.0, 0.98, 0.96, 1.0) : f > 0.575 ? vec4(1.0, 0.6, 0.52, 1.0) : f > 0.45 ? vec4(1.0, 0.13, 0.06, 1.0) : vec4(0.66, 0.02, 0.02, 0.92); }`;
export const TAIL = `
#include <tonemapping_fragment>
#include <colorspace_fragment>
`;

export class Weapon {
  constructor(scene, uni) {
    this.uni = uni;
    this.group = new THREE.Group();
    scene.add(this.group);
    const g = this.group;
    // a real blade: diamond section, long taper, steel so hot it is near white, the edges white
    const st = [
        [-0.5, 0.115, 0.045],
        [-0.36, 0.095, 0.042],
        [0.3, 0.088, 0.036],
        [0.74, 0.075, 0.028],
        [0.99, 0.0, 0.0],
      ],
      pos = [],
      col = [],
      steel = new THREE.Color(0xf4e2dd),
      dark = new THREE.Color(0xc0847c),
      edge = new THREE.Color(0xffffff);
    const ring = ([z, w, t]) => [
        [w, 0, z, 1],
        [0, t, z, 0],
        [-w, 0, z, 1],
        [0, -t, z, 0],
      ],
      put = (v, c) => {
        pos.push(v[0], v[1], v[2]);
        const k = v[3] ? edge : c;
        col.push(k.r, k.g, k.b);
      };
    for (let i = 0; i + 1 < st.length; i++) {
      const a = ring(st[i]),
        b = ring(st[i + 1]);
      for (let k = 0; k < 4; k++) {
        const l = (k + 1) % 4,
          c = k < 2 ? steel : dark;
        for (const v of [a[k], a[l], b[l], a[k], b[l], b[k]]) put(v, c);
      }
    }
    const blade = new THREE.BufferGeometry();
    blade.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    blade.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
    blade.computeVertexNormals();
    const m = (geo, color, x = 0, y = 0, z = 0) => {
      const k = new THREE.Mesh(
        geo,
        new THREE.MeshToonMaterial(
          color === null ? { vertexColors: true, side: THREE.DoubleSide, emissive: 0x3a0806 } : { color },
        ),
      );
      k.position.set(x, y, z);
      k.castShadow = true;
      g.add(k);
      return k;
    };
    m(blade, null);
    const grip = m(new THREE.CylinderGeometry(0.03, 0.036, 0.42, 6), 0x20222e, 0, 0, -0.78);
    grip.rotation.x = Math.PI / 2;
    const guard = m(new THREE.CylinderGeometry(0.045, 0.03, 0.34, 4), 0x8d94a0, 0, 0, -0.53);
    guard.rotation.z = Math.PI / 2;
    m(new THREE.OctahedronGeometry(0.065), 0x8d94a0, 0, 0, -1.0);
    // flame: two crossed sheets facing the camera axis, streaming opposite to the motion
    this.fireMat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms: { t: { value: 0 }, heat: { value: 1 }, pow: { value: 0 } },
      vertexShader: `varying vec2 u; void main() { u = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `${NOISE}${FIRE} varying vec2 u; uniform float t, heat, pow;
        void main() { // u.x runs along the blade, u.y across the flame: 0.22 is the blade, 1 is the tip of the tongue
          float up = (u.y - 0.22) / 0.78, d = up > 0.0 ? up : -up * 3.6; float n = fbm(vec2(u.x * 9.0 - t * 1.6, u.y * 2.6 - t * 5.5)), tongue = fbm(vec2(u.x * 5.0 + 3.0 - t * 0.7, t * 1.7));
          float reach = (0.28 + 0.75 * tongue) * (0.45 + 0.4 * heat + 0.3 * pow), ends = smoothstep(0.0, 0.07, u.x) * smoothstep(1.0, 0.86, u.x + up * 0.12);
          float f = (1.0 - d / reach) * 0.75 + (n - 0.42) * 0.85; vec4 c = fire(f * ends); if (d < 0.055 && up < 0.0) discard; gl_FragColor = c; ${TAIL} }`,
    });
    this.fire = new THREE.Mesh(new THREE.PlaneGeometry(1, 1, 1, 1), this.fireMat);
    this.fire.frustumCulled = false;
    this.fire.matrixAutoUpdate = false;
    this.fire.renderOrder = 3;
    scene.add(this.fire);
    // the burning wake left behind a fast swing
    this.TN = 40;
    const r = (this.ribbon = new THREE.BufferGeometry()),
      nv = this.TN * 2,
      idx = [];
    r.setAttribute('position', new THREE.BufferAttribute(new Float32Array(nv * 3), 3));
    r.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(nv * 2), 2));
    r.setAttribute('amt', new THREE.BufferAttribute(new Float32Array(nv), 1));
    for (let i = 0; i + 1 < this.TN; i++) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    r.setIndex(idx);
    this.wakeMat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms: { t: { value: 0 } },
      vertexShader: `attribute float amt; varying vec2 u; varying float a; void main() { u = uv; a = amt; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `${NOISE}${FIRE} varying vec2 u; varying float a; uniform float t; void main() { float n = fbm(vec2(u.x * 5.0 - t * 2.0, u.y * 5.0)); float body = smoothstep(0.0, 0.55, u.y) * (1.08 - u.x * 1.05); gl_FragColor = fire((body * 0.85 + (n - 0.5) * (0.35 + u.x * 1.1)) * a); ${TAIL} }`,
    });
    const w = (this.wake = new THREE.Mesh(r, this.wakeMat));
    w.frustumCulled = false;
    w.renderOrder = 2;
    scene.add(w);
    this.trail = [];
    this.flow = new THREE.Vector3(0, 1, 0);
    this.power = 0;
  }
  clear() {
    this.trail.length = 0;
    this.last = null;
    this.power = 0;
  }
  draw(sim, a, dt, now, cam) {
    const S = sim.S,
      g = this.group,
      V = THREE.Vector3;
    g.position.lerpVectors(S.pp, S.p, a);
    g.quaternion.slerpQuaternions(S.pq, S.q, a);
    const [A, B] = sim.blade(g.position, g.quaternion),
      heat = Math.max(0.08, sim.cfg.heat),
      dir = B.clone().sub(A).normalize(),
      mid = A.clone().lerp(B, 0.7);
    const has = sim.F.arm === 'sword';
    g.visible = has;
    this.wake.visible = has;
    if (!has) {
      this.uni.uGlow.value = 0;
      this.fire.visible = false;
      this.trail.length = 0;
      this.last = null;
      return (this.power = 0);
    }
    this.uni.uA.value.copy(A);
    this.uni.uB.value.copy(B);
    if (dt > 0 && this.last) {
      const v = mid.clone().sub(this.last).divideScalar(dt),
        sp = v.length();
      this.power += (Math.min(1, sp / 13) - this.power) * Math.min(1, dt * 20);
      this.flow.lerp(v.multiplyScalar(-0.16).add(new V(0, 1, 0)), Math.min(1, dt * 16));
    }
    if (dt > 0) this.last = mid;
    this.uni.uGlow.value = 0.25 + 0.4 * Math.min(1.5, heat) + this.power * 0.5;
    this.fireMat.uniforms.t.value = this.wakeMat.uniforms.t.value = now;
    this.fireMat.uniforms.heat.value = Math.min(1.7, heat);
    this.fireMat.uniforms.pow.value = this.power;
    // the flame sheet contains the blade and leans the way the air drags it, kept visible to the camera
    const eye = cam.position.clone().sub(mid).normalize(),
      side = this.flow.clone().addScaledVector(dir, -this.flow.dot(dir));
    side.addScaledVector(eye, -side.dot(eye) * 0.75);
    if (side.lengthSq() < 0.02) side.crossVectors(dir, eye);
    side.normalize();
    const L = 1.62,
      W = 0.62,
      c = A.clone()
        .lerp(B, 0.5)
        .addScaledVector(side, W * 0.28)
        .addScaledVector(eye, -0.1);
    this.fire.matrix
      .makeBasis(dir.clone().multiplyScalar(L), side.clone().multiplyScalar(W), dir.clone().cross(side))
      .setPosition(c);
    this.fire.visible = true;
    // wake
    if (dt > 0) this.trail.unshift({ a: A, b: B, t: now, k: this.power });
    const life = 0.2;
    while (this.trail.length > this.TN || (this.trail.length && now - this.trail.at(-1).t > life)) this.trail.pop();
    const P = this.ribbon.attributes.position,
      U = this.ribbon.attributes.uv,
      K = this.ribbon.attributes.amt,
      n = this.trail.length;
    for (let i = 0; i < n; i++) {
      const s = this.trail[i],
        k = (now - s.t) / life,
        amt = Math.max(0, Math.min(1, (s.k - 0.35) * 2.2)) * (0.6 + 0.4 * Math.min(1.4, heat)),
        inner = s.a.clone().lerp(s.b, 0.12);
      P.setXYZ(i * 2, inner.x, inner.y, inner.z);
      P.setXYZ(i * 2 + 1, s.b.x, s.b.y, s.b.z);
      U.setXY(i * 2, k, 0);
      U.setXY(i * 2 + 1, k, 1);
      K.setX(i * 2, amt);
      K.setX(i * 2 + 1, amt);
    }
    this.ribbon.setDrawRange(0, Math.max(0, n - 1) * 6);
    P.needsUpdate = U.needsUpdate = K.needsUpdate = true;
    return this.power;
  }
}

export class Shield {
  // a solid pane of laser light: flat colour you can see through, with a hard bright frame
  constructor(scene) {
    const w = 0.46,
      h = 0.68,
      NX = 10,
      NY = 14,
      pos = [],
      uv = [],
      idx = [];
    for (let j = 0; j <= NY; j++)
      for (let i = 0; i <= NX; i++) {
        const u = (i / NX) * 2 - 1,
          v = (j / NY) * 2 - 1;
        pos.push(u * w, v * h, -0.17 * u * u - 0.03 * v * v);
        uv.push(u, v);
      }
    for (let j = 0; j < NY; j++)
      for (let i = 0; i < NX; i++) {
        const k = j * (NX + 1) + i;
        idx.push(k, k + 1, k + NX + 2, k, k + NX + 2, k + NX + 1);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    this.mat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms: { t: { value: 0 }, up: { value: 0 }, hit: { value: 9 }, on: { value: 1 }, load: { value: 0 } },
      vertexShader: `varying vec2 u; void main() { u = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `varying vec2 u; uniform float t, up, hit, on, load; void main() { vec2 a = abs(u); float cut = max(max(a.x, a.y), a.x * 0.62 + a.y * 0.72); // clipped corners, narrowing to the foot
          if (u.y < 0.0) cut = max(cut, a.x + (-u.y) * 0.42); if (cut > on) discard; float frame = step(on - 0.085, cut), inner = step(0.66, cut) * step(cut, 0.69);
          float scan = step(0.82, fract(u.y * 9.0 - t * 0.5)) * 0.1, r = length(u * vec2(0.7, 1.0)), wave = step(abs(r - hit * 4.2), 0.11) * step(hit, 0.34), flash = max(0.0, 1.0 - hit * 6.0);
          float fill = step(cut, load) * step(0.01, load), beat = load >= 1.0 ? 0.5 + 0.5 * step(0.5, fract(t * 7.0)) : 0.0; flash = max(flash, beat * 0.55); float al = fill * 0.34 + 0.34 + up * 0.2 + scan + inner * 0.25 + wave * 0.5 + flash * 0.35; vec3 c = mix(mix(vec3(0.22, 0.78, 0.95), vec3(0.5, 0.95, 1.0), fill), vec3(0.86, 1.0, 1.0), max(max(frame, wave), flash)); gl_FragColor = vec4(c, max(frame * 0.96, min(0.9, al))); ${TAIL} }`,
    });
    this.mesh = new THREE.Mesh(g, this.mat);
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 4;
    scene.add(this.mesh);
    const hub = (this.hub = new THREE.Mesh(
      new THREE.CylinderGeometry(0.085, 0.085, 0.07, 6),
      new THREE.MeshToonMaterial({ color: 0x8d94a0 }),
    ));
    hub.rotation.x = Math.PI / 2;
    hub.position.z = -0.05;
    hub.castShadow = true;
    this.mesh.add(hub);
    this.hit = 9;
    this.on = 1;
    this.up = 0;
  }
  ripple() {
    this.hit = 0;
  }
  draw(sim, a, dt, now) {
    const sh = sim.F.sh,
      u = this.mat.uniforms;
    this.hit += dt;
    this.on += ((sim.F.up && sim.F.rise > 0.6 && sim.F.arm === 'sword' ? 1 : 0) - this.on) * Math.min(1, dt * 14);
    this.up += ((sh.up ? 1 : 0) - this.up) * Math.min(1, dt * 18);
    this.mesh.visible = this.on > 0.05;
    this.mesh.position.lerpVectors(sh.pp, sh.p, a);
    this.mesh.quaternion.slerpQuaternions(sh.pq, sh.q, a);
    u.t.value = now;
    u.up.value = this.up;
    u.hit.value = this.hit;
    u.on.value = this.on;
    u.load.value = sim.F.mode === 'brace' ? sim.F.load : 0;
  }
}

export class Flares {
  // sparks are thin streaks; bursts are flat painted flame shapes; impacts throw a ring
  constructor(scene) {
    this.MAX = 420;
    this.s = [];
    const g = (this.geo = new THREE.BufferGeometry());
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(this.MAX * 9), 3));
    g.setAttribute('color', new THREE.BufferAttribute(new Float32Array(this.MAX * 9), 3));
    this.mesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide }));
    this.mesh.frustumCulled = false;
    scene.add(this.mesh);
    this.scene = scene;
    this.p = [];
    this.r = [];
    this.puffMat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      uniforms: { k: { value: 0 }, seed: { value: 0 } },
      vertexShader: `varying vec2 u; void main() { u = uv * 2.0 - 1.0; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `${NOISE}${FIRE} varying vec2 u; uniform float k, seed; void main() { float a = atan(u.y, u.x), r = length(u), n = fbm(vec2(a * 2.2 + seed, r * 3.0 - k * 2.5 + seed)); float f = 1.05 - r * (0.85 + 0.5 * n) / (0.45 + 0.55 * sqrt(k)) + (n - 0.5) * 0.5; f *= 1.0 - smoothstep(0.35, 1.0, k) * 0.8; if (r < k * 0.75 - 0.15) discard; gl_FragColor = fire(f); ${TAIL} }`,
    });
    this.quad = new THREE.PlaneGeometry(2, 2);
  }
  clear() {
    this.s.length = 0;
    for (const x of [...this.p, ...this.r]) this.scene.remove(x.m);
    this.p = [];
    this.r = [];
  }
  spark(p, v, tint) {
    if (this.s.length < this.MAX)
      this.s.push({
        p: p.clone(),
        v,
        t: 0,
        life: 0.16 + Math.random() * 0.28,
        tint: tint ? new THREE.Color(tint) : null,
      });
  }
  puff(p, size, life) {
    if (this.p.length > 26) return;
    const mat = this.puffMat.clone();
    mat.uniforms.seed.value = Math.random() * 50;
    const m = new THREE.Mesh(this.quad, mat);
    m.position.copy(p);
    m.scale.setScalar(size);
    m.renderOrder = 5;
    this.scene.add(m);
    this.p.push({ m, t: 0, life, size });
  }
  ring(p, n, size, color) {
    const m = new THREE.Mesh(
      new THREE.RingGeometry(0.9, 1, 40),
      new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide, transparent: true, depthWrite: false }),
    );
    m.position.copy(p);
    m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), n.clone().normalize());
    m.renderOrder = 5;
    this.scene.add(m);
    this.r.push({ m, t: 0, size });
  }
  draw(dt, cam) {
    const P = this.geo.attributes.position,
      C = this.geo.attributes.color,
      hot = [new THREE.Color(0xfffaf8), new THREE.Color(0xff2a1a), new THREE.Color(0xb80d08)];
    let n = 0;
    const put = (v, c) => {
      P.setXYZ(n, v.x, v.y, v.z);
      C.setXYZ(n++, c.r, c.g, c.b);
    };
    this.s = this.s.filter(s => {
      s.t += dt;
      if (s.t > s.life) return false;
      s.v.y -= 16 * dt;
      s.p.addScaledVector(s.v, dt);
      if (s.p.y < 0.02) {
        s.p.y = 0.02;
        s.v.y *= -0.4;
      }
      const u = s.t / s.life,
        back = s.p.clone().addScaledVector(s.v, -0.035 * (1 - u * 0.5)),
        w = s.v
          .clone()
          .cross(cam.position.clone().sub(s.p))
          .normalize()
          .multiplyScalar(0.022 * (1 - u)),
        c = s.tint || hot[u < 0.3 ? 0 : u < 0.65 ? 1 : 2];
      put(s.p.clone().add(w), c);
      put(s.p.clone().sub(w), c);
      put(back, c);
      return true;
    });
    this.geo.setDrawRange(0, n);
    P.needsUpdate = C.needsUpdate = true;
    this.p = this.p.filter(x => {
      x.t += dt;
      const k = x.t / x.life;
      if (k >= 1) {
        this.scene.remove(x.m);
        x.m.material.dispose();
        return false;
      }
      x.m.material.uniforms.k.value = k;
      x.m.quaternion.copy(cam.quaternion);
      x.m.position.y += dt * 0.6;
      return true;
    });
    this.r = this.r.filter(x => {
      x.t += dt;
      const k = x.t / 0.28;
      if (k >= 1) {
        this.scene.remove(x.m);
        x.m.geometry.dispose();
        x.m.material.dispose();
        return false;
      }
      const s = x.size * (0.25 + 0.75 * Math.sqrt(k));
      x.m.scale.set(s, s, s);
      x.m.material.opacity = k < 0.6 ? 0.95 : 0.95 * (1 - (k - 0.6) / 0.4);
      return true;
    });
  }
}
