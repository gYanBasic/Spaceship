// Drawing the great hall (src/hall.js) with real lighting: lit and shaded surfaces instead of flat bands, lights that
// glow (the page adds a bloom pass while the hall is shown), haze that swallows the distance, shafts of light from the
// roof, and drones drifting on slow circles. A look test after reference #49; nothing here touches the simulation.
import * as THREE from 'three';
import { ConvexGeometry } from 'three/examples/jsm/geometries/ConvexGeometry.js';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';

// the cube and its three cuts (src/hall.js), each one unit across like the cube
const P = (x, y, z) => new THREE.Vector3(x, y, z),
  SHAPES = {
    box: () => new THREE.BoxGeometry(1, 1, 1),
    wedge: () =>
      new ConvexGeometry([
        P(-0.5, -0.5, 0.5),
        P(0.5, -0.5, 0.5),
        P(0.5, -0.5, -0.5),
        P(-0.5, -0.5, -0.5),
        P(-0.5, 0.5, -0.5),
        P(0.5, 0.5, -0.5),
      ]),
    prow: () =>
      new ConvexGeometry([
        P(-0.5, -0.5, -0.5),
        P(-0.5, -0.5, 0.5),
        P(-0.5, 0.5, -0.5),
        P(-0.5, 0.5, 0.5),
        P(0.5, -0.5, 0),
        P(0.5, 0.5, 0),
      ]),
    spike: () =>
      new ConvexGeometry([
        P(-0.5, -0.5, -0.5),
        P(0.5, -0.5, -0.5),
        P(0.5, -0.5, 0.5),
        P(-0.5, -0.5, 0.5),
        P(0, 0.5, 0),
      ]),
  };

// haze that changes with height, as in #49: dusky low down, bright high up; and a little denser low down
const FOG = {
  low: new THREE.Color(0x5d5a72),
  high: new THREE.Color(0xe4e0ee),
  from: -160,
  to: 140,
};
// panels: plating drawn on every face, lined up with its block and measured in metres (rectangles 3 m by 1.5 m), each
// panel a slightly different shade, thin dark seams between them that fade out with distance before they flicker, and
// a heavier line every few panels. Big shapes read as detailed from far off at almost no cost.
const PANELS = `
  vec3 an = abs(vLN);
  vec2 pc = an.y > max(an.x, an.z) ? vLP.xz : (an.x > an.z ? vLP.zy : vLP.xy);
  vec2 g = pc / vec2(3.0, 1.5);
  vec2 cell = floor(g);
  vec2 fr = fract(g);
  vec2 dm = min(fr, 1.0 - fr) * vec2(3.0, 1.5);
  vec2 fw = fwidth(pc);
  float far = smoothstep(0.04, 0.25, max(fw.x, fw.y));
  float seam = (1.0 - smoothstep(0.02, 0.06 + fw.x, min(dm.x, dm.y))) * (1.0 - far);
  float band = min(fract(g.y / 4.0), 1.0 - fract(g.y / 4.0)) * 6.0;
  float heavy = (1.0 - smoothstep(0.05, 0.12 + fw.y, band)) * (1.0 - far * 0.6);
  float tone = fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453);
  diffuseColor.rgb *= mix(0.86, 1.1, tone) * (1.0 - 0.32 * seam) * (1.0 - 0.3 * heavy);
`;
function heightFog(m, panels = false) {
  m.onBeforeCompile = sh => {
    sh.uniforms.uFogLow = { value: FOG.low };
    sh.uniforms.uFogHigh = { value: FOG.high };
    sh.vertexShader = sh.vertexShader
      .replace('#include <common>', '#include <common>\nvarying float vWY; varying vec3 vLP; varying vec3 vLN;')
      .replace(
        '#include <project_vertex>',
        `#include <project_vertex>
        vec4 wy = vec4(transformed, 1.0);
        vec3 isc = vec3(1.0);
        #ifdef USE_INSTANCING
          wy = instanceMatrix * wy;
          isc = vec3(length(instanceMatrix[0].xyz), length(instanceMatrix[1].xyz), length(instanceMatrix[2].xyz));
        #endif
        vWY = (modelMatrix * wy).y;
        vLP = position * isc;
        vLN = normal;`,
      );
    sh.fragmentShader = sh.fragmentShader
      .replace(
        '#include <common>',
        '#include <common>\nvarying float vWY; varying vec3 vLP; varying vec3 vLN; uniform vec3 uFogLow; uniform vec3 uFogHigh;',
      )
      .replace('#include <color_fragment>', '#include <color_fragment>\n' + (panels ? PANELS : ''))
      .replace(
        '#include <fog_fragment>',
        `#ifdef USE_FOG
          float hh = smoothstep(${FOG.from.toFixed(1)}, ${FOG.to.toFixed(1)}, vWY);
          float dd = fogDensity * mix(1.35, 0.8, hh) * vFogDepth;
          float fogFactor = 1.0 - exp(-dd * dd);
          gl_FragColor.rgb = mix(gl_FragColor.rgb, mix(uFogLow, uFogHigh, hh), fogFactor);
        #endif`,
      );
  };
  m.customProgramCacheKey = () => 'hallfog' + (panels ? 'p' : '');
  return m;
}

export const HALL_LOOK = {
  haze: 0xb9b5c8, // fog and sky: pale lavender-white, as in #49
  density: 0.0033,
  struct: 0x6c6a78, // structure: mid grey with a little violet, darker than the haze so it reads against it
  shade: 0x4c4a58, // its darker parts
  dark: 0x15161f, // the tower, machinery under platforms, the big hulls: near black, the strong shapes of #49
  hull: 0x2a2c3c, // the hulls' lighter decks: dark slate with a little blue
  deck: 0x6f6b55, // platform tops: khaki grey, the warm tint #49 has on its decks
  walk: 0x3c3b44, // under the walkways' tiles: shows as the seams between them
  tile: 0x75727c, // the walkways' tiles
  blade: 0x5d5c6c, // thin sharp plates of polished metal: they take their colour from what they reflect
  glass: 0xdcdbe8, // great curved panes, nearly clear
  glow: [1.9, 2.1, 2.3], // lights: brighter than white, so they bloom
  green: [0.5, 2.4, 1.1], // AHIMSA's side lights
};

const KIND = {
  blade: 'blade',
  glass: 'glass',
  tile: 'tile',
  struct: 'struct',
  shade: 'shade',
  dark: 'dark',
  hull: 'hull',
  deck: 'deck',
  glow: 'glow',
  green: 'green',
};

export class HallView {
  constructor(scene, solids, scene3, renderer) {
    this.scene = scene;
    this.group = new THREE.Group();
    this.t = 0;
    const geos = Object.fromEntries(Object.entries(SHAPES).map(([k, f]) => [k, f()])),
      box = geos.box,
      m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      p = new THREE.Vector3(),
      sc = new THREE.Vector3(),
      col = new THREE.Color(),
      solid = (roughness, metalness, env, panels = true) =>
        heightFog(
          new THREE.MeshStandardMaterial({ color: 0xffffff, roughness, metalness, envMapIntensity: env }),
          panels,
        ),
      mats = {
        struct: solid(0.6, 0.35, 0.3),
        shade: solid(0.5, 0.5, 0.35),
        dark: solid(0.36, 0.6, 0.28), // dark metal with a sheen: the strong shapes catch the light along their edges
        hull: solid(0.4, 0.55, 0.3),
        deck: solid(0.55, 0.3, 0.3),
        tile: solid(0.32, 0.35, 0.35, false), // a light sheen underfoot
        blade: solid(0.12, 0.92, 1.1, false), // polished: thin plates that mirror the haze and the lights
        glass: heightFog(
          new THREE.MeshStandardMaterial({
            color: 0xffffff,
            roughness: 0.05,
            metalness: 0.6,
            envMapIntensity: 0.7,
            transparent: true,
            opacity: 0.07,
            depthWrite: false,
            side: THREE.DoubleSide,
          }),
        ),
        glow: heightFog(new THREE.MeshBasicMaterial({ color: 0xffffff, toneMapped: false })),
        green: heightFog(new THREE.MeshBasicMaterial({ color: 0xffffff, toneMapped: false })),
      };
    this.mats = Object.values(mats);
    const lists = {};
    for (const b of scene3.boxes) (lists[KIND[b.kind] + ' ' + (b.shape || 'box')] ||= []).push(b);
    // the walkways too, from the simulation's own solids
    lists['walk box'] = solids.filter(s => s.kind !== 'bottom' && s.kind !== 'towerwall');
    mats.walk = solid(0.7, 0.3, 0.25, false);
    this.mats.push(mats.walk);
    for (const [key, list] of Object.entries(lists)) {
      const [kind, shape] = key.split(' '),
        mesh = new THREE.InstancedMesh(geos[shape], mats[kind], list.length),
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
    // the sky: the same colours as the haze, dusky below and bright above, so far shapes fade into the right shade
    this.sky = new THREE.Mesh(
      new THREE.SphereGeometry(2000, 32, 16),
      new THREE.ShaderMaterial({
        side: THREE.BackSide,
        depthWrite: false,
        fog: false,
        uniforms: { uLow: { value: FOG.low }, uHigh: { value: FOG.high } },
        vertexShader: `varying vec3 vD; void main(){ vD = normalize(position); gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.0); }`,
        fragmentShader: `uniform vec3 uLow; uniform vec3 uHigh; varying vec3 vD;
          void main(){ gl_FragColor = vec4(mix(uLow, uHigh, smoothstep(-0.35, 0.45, vD.y)), 1.0); }`,
      }),
    );
    this.sky.renderOrder = -1;
    this.mats.push(this.sky.material);
    this.group.add(this.sky);
    // reflections: a soft studio light around everything, so faces get gradients and metal a sheen
    if (renderer) {
      const pm = new THREE.PMREMGenerator(renderer);
      this.env = pm.fromScene(new RoomEnvironment(), 0.04).texture;
      pm.dispose();
      this.oldEnv = scene.environment;
      scene.environment = this.env;
    }
    this.hemi = new THREE.HemisphereLight(0xeeeaf4, 0x22212b, 0.5);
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
    if (this.env) {
      this.scene.environment = this.oldEnv;
      this.env.dispose();
    }
    this.group.traverse(o => {
      if (o.isInstancedMesh) o.dispose();
    });
    this.sky.geometry.dispose();
    for (const m of this.mats) m.dispose();
  }
}
