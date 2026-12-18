// Drawing the great hall (src/hall.js) with real lighting: lit and shaded surfaces instead of flat bands, lights that
// glow (the page adds a bloom pass while the hall is shown), haze that swallows the distance, shafts of light from the
// roof, and drones drifting on slow circles. A look test after reference #49; nothing here touches the simulation.
import * as THREE from 'three';

export const HALL_LOOK = {
  haze: 0xc9c5d4, // fog and sky: pale lavender-white, as in #49
  density: 0.0042,
  struct: 0x8e8b97, // structure: mid grey with a little violet, so it reads against the haze
  shade: 0x5e5b69, // its darker parts
  dark: 0x1f1e26, // the tower, machinery under platforms: near black, the strong shapes of #49
  walk: 0x55535d, // under the walkways' tiles: shows as the seams between them
  tile: 0x96939d, // the walkways' tiles
  glow: [1.9, 2.1, 2.3], // lights: brighter than white, so they bloom
  green: [0.5, 2.4, 1.1], // AHIMSA's side lights
};

const KIND = {
  tile: 'tile',
  struct: 'struct',
  shade: 'shade',
  dark: 'dark',
  glow: 'glow',
  green: 'green',
};

export class HallView {
  constructor(scene, solids, scene3) {
    this.scene = scene;
    this.group = new THREE.Group();
    this.t = 0;
    const box = new THREE.BoxGeometry(1, 1, 1),
      m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      p = new THREE.Vector3(),
      sc = new THREE.Vector3(),
      col = new THREE.Color(),
      solid = () => new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.78, metalness: 0.22 }),
      mats = {
        struct: solid(),
        shade: solid(),
        dark: solid(),
        tile: solid(),
        glow: new THREE.MeshBasicMaterial({ color: 0xffffff, toneMapped: false }),
        green: new THREE.MeshBasicMaterial({ color: 0xffffff, toneMapped: false }),
      };
    mats.dark.roughness = 0.55;
    mats.dark.metalness = 0.5;
    this.mats = Object.values(mats);
    const lists = {};
    for (const b of scene3.boxes) (lists[KIND[b.kind]] ||= []).push(b);
    // the walkways too, from the simulation's own solids
    lists.walk = solids.filter(s => s.kind !== 'bottom' && s.kind !== 'towerwall');
    mats.walk = solid();
    this.mats.push(mats.walk);
    for (const [kind, list] of Object.entries(lists)) {
      const mesh = new THREE.InstancedMesh(box, mats[kind], list.length),
        base = kind === 'glow' || kind === 'green' ? null : new THREE.Color(HALL_LOOK[kind]);
      list.forEach((b, i) => {
        p.set(...b.c);
        q.set(...b.q);
        sc.set(b.h[0] * 2, b.h[1] * 2, b.h[2] * 2);
        m4.compose(p, q, sc);
        mesh.setMatrixAt(i, m4);
        if (base) col.copy(base).multiplyScalar(b.tone || 1);
        else col.setRGB(...HALL_LOOK[kind]).multiplyScalar(b.tone || 1);
        mesh.setColorAt(i, col);
      });
      mesh.receiveShadow = kind !== 'glow' && kind !== 'green';
      this.group.add(mesh);
    }
    // shafts of light from the roof: soft at the edges and fading towards the bottom, added on top of what is behind
    const shaftMat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      uniforms: { uA: { value: 0.08 } },
      vertexShader: `varying vec2 vU; varying vec3 vN; varying vec3 vV;
        void main(){ vU = uv; vN = normalize(normalMatrix * normal); vec4 mv = modelViewMatrix * vec4(position,1.0); vV = normalize(-mv.xyz); gl_Position = projectionMatrix * mv; }`,
      fragmentShader: `uniform float uA; varying vec2 vU; varying vec3 vN; varying vec3 vV;
        void main(){ float face = pow(abs(dot(vN, vV)), 1.5); float fall = smoothstep(0.0, 0.85, vU.y);
          gl_FragColor = vec4(vec3(1.0, 0.98, 0.94) * uA * face * fall, 1.0); }`,
    });
    this.mats.push(shaftMat);
    for (const s of scene3.shafts) {
      const m = shaftMat.clone();
      m.uniforms = { uA: { value: s.alpha } };
      this.mats.push(m);
      const mesh = new THREE.Mesh(box, m);
      mesh.position.set(...s.c);
      mesh.quaternion.set(...s.q);
      mesh.scale.set(s.h[0] * 2, s.h[1] * 2, s.h[2] * 2);
      mesh.renderOrder = 5;
      this.group.add(mesh);
    }
    // drones: a body, two pods and a light, each part its own instanced mesh, moved every frame
    this.drones = scene3.drones;
    const n = this.drones.length;
    this.droneParts = [
      { mesh: new THREE.InstancedMesh(box, mats.dark, n), off: [0, 0, 0], size: [1.4, 0.6, 0.9] },
      {
        mesh: new THREE.InstancedMesh(box, mats.shade, n * 2),
        off: [0, -0.1, 0.75],
        size: [0.9, 0.4, 0.5],
        twin: true,
      },
      { mesh: new THREE.InstancedMesh(box, mats.glow, n), off: [0.72, 0, 0], size: [0.12, 0.18, 0.4] },
    ];
    for (const d of this.droneParts) {
      d.mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      if (d.mesh.material === mats.glow) for (let i = 0; i < n; i++) d.mesh.setColorAt(i, col.setRGB(2.2, 2.2, 2.4));
      else
        for (let i = 0; i < d.mesh.count; i++)
          d.mesh.setColorAt(i, col.set(d.mesh.material === mats.dark ? HALL_LOOK.dark : HALL_LOOK.shade));
      this.group.add(d.mesh);
    }
    this.scene.add(this.group);
    this.fog = new THREE.FogExp2(HALL_LOOK.haze, HALL_LOOK.density);
    this.oldFog = scene.fog;
    scene.fog = this.fog;
    this.hemi = new THREE.HemisphereLight(0xeeeaf4, 0x2a2830, 0.7);
    scene.add(this.hemi);
    this.update(0);
  }
  update(real) {
    this.t += real;
    const m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      p = new THREE.Vector3(),
      o = new THREE.Vector3(),
      sc = new THREE.Vector3(),
      up = new THREE.Vector3(0, 1, 0);
    this.drones.forEach((d, i) => {
      const a = d.a + this.t * d.speed,
        heading = a + (d.speed > 0 ? 0 : Math.PI);
      p.set(Math.cos(a) * d.rad, d.y + Math.sin(this.t * 0.4 + d.bob) * 1.2, Math.sin(a) * d.rad);
      q.setFromAxisAngle(up, -heading);
      for (const part of this.droneParts) {
        for (const side of part.twin ? [-1, 1] : [1]) {
          o.set(part.off[0], part.off[1], part.off[2] * side)
            .multiplyScalar(d.size)
            .applyQuaternion(q)
            .add(p);
          sc.set(...part.size).multiplyScalar(d.size);
          m4.compose(o, q, sc);
          part.mesh.setMatrixAt(part.twin ? i * 2 + (side > 0 ? 1 : 0) : i, m4);
        }
        part.mesh.instanceMatrix.needsUpdate = true;
      }
    });
  }
  dispose() {
    this.scene.remove(this.group, this.hemi);
    this.scene.fog = this.oldFog;
    this.group.traverse(o => {
      if (o.isInstancedMesh) o.dispose();
    });
    for (const m of this.mats) m.dispose();
  }
}
