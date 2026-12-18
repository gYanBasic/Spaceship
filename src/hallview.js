// Drawing the great hall (src/hall.js) with real lighting: smooth forms with soft gradients instead of flat bands,
// satin metal that softly mirrors the hall itself, lights that glow (the page adds a bloom pass while the hall is
// shown), haze that swallows the distance, shafts of light from the roof, and drones drifting on slow circles. A look
// test after reference #49; nothing here touches the simulation.
import * as THREE from 'three';
import { ConvexGeometry } from 'three/examples/jsm/geometries/ConvexGeometry.js';
import { mergeGeometries, toCreasedNormals } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

const P = (x, y, z) => new THREE.Vector3(x, y, z);
// a flat outline in x (length) and z (width), one unit across, pulled up into a prism one unit tall; its sides are
// smooth, its top and bottom edges sharp. taper: how wide the bottom is against the top (a keel narrows to an edge).
function prism(draw, taper = 1) {
  const sh = new THREE.Shape();
  draw(sh);
  const g = new THREE.ExtrudeGeometry(sh, { depth: 1, bevelEnabled: false, curveSegments: 20 });
  g.rotateX(-Math.PI / 2); // outline in x and -z, height 0 to 1 in y
  g.translate(0, -0.5, 0);
  if (taper !== 1) {
    const p = g.attributes.position;
    for (let i = 0; i < p.count; i++) {
      const k = p.getY(i) < 0 ? taper : 1;
      p.setX(i, p.getX(i) * k);
      p.setZ(i, p.getZ(i) * k);
    }
  }
  g.deleteAttribute('normal');
  return toCreasedNormals(g, 0.6);
}
// a hull seen from above: two curves meeting in a point at each end
const lens = sh => {
  sh.moveTo(-0.5, 0);
  sh.quadraticCurveTo(0, 1, 0.5, 0);
  sh.quadraticCurveTo(0, -1, -0.5, 0);
};
// one point at +x, a round stern
const drop = sh => {
  sh.moveTo(0.5, 0);
  sh.bezierCurveTo(0.15, 0.667, -0.5, 0.667, -0.5, 0);
  sh.bezierCurveTo(-0.5, -0.667, 0.15, -0.667, 0.5, 0);
};
const SHAPES = {
  box: () => new THREE.BoxGeometry(1, 1, 1),
  cyl: () => new THREE.CylinderGeometry(0.5, 0.5, 1, 28),
  cone: () => new THREE.CylinderGeometry(0, 0.5, 1, 28),
  lens: () => prism(lens),
  drop: () => prism(drop),
  keel: () => prism(lens, 0.3),
  prow: () =>
    new ConvexGeometry([
      P(-0.5, -0.5, -0.5),
      P(-0.5, -0.5, 0.5),
      P(-0.5, 0.5, -0.5),
      P(-0.5, 0.5, 0.5),
      P(0.5, -0.5, 0),
      P(0.5, 0.5, 0),
    ]),
};

// haze that changes with height, as in #49: dusky low down, bright high up; and a little denser low down
const FOG = {
  low: new THREE.Color(0x5d5a72),
  high: new THREE.Color(0xe4e0ee),
  from: -160,
  to: 140,
};
// the surface of each piece: a soft gradient, darker towards its underside as light falls from above, and faint
// plating in one direction only (no grid): strips along the length of a top, bands round a side, upright strips
// round a turned form, each strip a slightly different shade with a fine seam, fading out with distance before the
// seams could flicker. Stretched shapes measure in their own metres; turned forms by the arc round the axis.
const PLATE = `
  float pw = 1.0;
  float pc = 0.0;
  #ifdef HALL_WHOLE
    pc = atan(vWP.z, vWP.x) * length(vWP.xz);
    pw = 1.7;
  #else
    vec3 an = abs(vLN);
    if (an.y > 0.7) { pc = vLP.z; pw = 1.1; } else { pc = vLP.y; pw = 0.6; }
    diffuseColor.rgb *= mix(0.62, 1.06, smoothstep(-0.5, 0.5, vUY));
  #endif
  float pg = pc / pw;
  float pf = fract(pg);
  float pd = fwidth(pg);
  float pfar = smoothstep(0.05, 0.3, pd);
  float pseam = (1.0 - smoothstep(0.0, 0.035 + pd, min(pf, 1.0 - pf))) * (1.0 - pfar);
  float ptone = fract(sin(floor(pg) * 12.9898 + 4.1) * 43758.5453);
  diffuseColor.rgb *= mix(1.0, mix(0.9, 1.07, ptone), 1.0 - pfar * 0.7) * (1.0 - 0.3 * pseam);
`;
// plate: 'part' for the stretched shapes, 'whole' for turned forms, false for neither (lights, glass)
function heightFog(m, plate = false) {
  m.onBeforeCompile = sh => {
    sh.uniforms.uFogLow = { value: FOG.low };
    sh.uniforms.uFogHigh = { value: FOG.high };
    if (plate === 'whole') sh.defines = { ...(sh.defines || {}), HALL_WHOLE: '' };
    const vary = 'varying float vWY; varying float vUY; varying vec3 vLP; varying vec3 vLN; varying vec3 vWP;';
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\n' + vary).replace(
      '#include <project_vertex>',
      `#include <project_vertex>
        vec4 wy = vec4(transformed, 1.0);
        vec3 isc = vec3(1.0);
        #ifdef USE_INSTANCING
          wy = instanceMatrix * wy;
          isc = vec3(length(instanceMatrix[0].xyz), length(instanceMatrix[1].xyz), length(instanceMatrix[2].xyz));
        #endif
        vWP = (modelMatrix * wy).xyz;
        vWY = vWP.y;
        vUY = position.y;
        vLP = position * isc;
        vLN = normal;`,
    );
    sh.fragmentShader = sh.fragmentShader
      .replace('#include <common>', '#include <common>\n' + vary + ' uniform vec3 uFogLow; uniform vec3 uFogHigh;')
      .replace('#include <color_fragment>', '#include <color_fragment>\n' + (plate ? PLATE : ''))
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
  m.customProgramCacheKey = () => 'hallfog' + (plate || '');
  return m;
}

export const HALL_LOOK = {
  haze: 0xb9b5c8, // fog and sky: pale lavender-white, as in #49
  density: 0.0033,
  struct: 0x6c6a78, // structure: mid grey with a little violet, darker than the haze so it reads against it
  shade: 0x4c4a58, // its darker parts
  dark: 0x15161f, // the tower, the big hulls, keels: near black, the strong shapes of #49
  hull: 0x2a2c3c, // the hulls' lighter decks: dark slate with a little blue
  deck: 0x6f6b55, // platform tops: khaki grey, the warm tint #49 has on its decks
  walk: 0x6a6872, // the walkways
  blade: 0x5d5c6c, // thin plates and rails of polished metal: they take their colour from what they mirror
  glass: 0xdcdbe8, // great curved panes, nearly clear
  glow: [1.9, 2.1, 2.3], // lights: brighter than white, so they bloom
  green: [0.5, 2.4, 1.1], // AHIMSA's side lights
};
// how each kind takes light: roughness, metalness, strength of reflections. Satin, not mirror: the hall shows in
// them softly, blurred, as in #49.
const SURF = {
  struct: [0.42, 0.45, 0.8],
  shade: [0.38, 0.55, 0.8],
  dark: [0.3, 0.75, 0.9],
  hull: [0.32, 0.7, 0.9],
  deck: [0.34, 0.5, 0.9],
  walk: [0.2, 0.7, 1.1],
  blade: [0.12, 0.95, 1.2],
};
const lit = k => k === 'glow' || k === 'green';

export class HallView {
  constructor(scene, solids, scene3, renderer) {
    this.scene = scene;
    this.group = new THREE.Group();
    this.t = 0;
    this.mats = [];
    const geos = Object.fromEntries(Object.entries(SHAPES).map(([k, f]) => [k, f()])),
      box = geos.box,
      m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      p = new THREE.Vector3(),
      sc = new THREE.Vector3(),
      col = new THREE.Color(),
      keep = m => (this.mats.push(m), m),
      // one material per kind for the stretched shapes (coloured per piece) and one for the turned ones (coloured
      // whole, seen from both sides, as the wall is seen from inside)
      make = (kind, whole) => {
        if (lit(kind)) {
          const m = new THREE.MeshBasicMaterial({
            color: 0xffffff,
            toneMapped: false,
            side: whole ? THREE.DoubleSide : THREE.FrontSide,
          });
          if (whole) m.color.setRGB(...HALL_LOOK[kind]);
          return keep(heightFog(m));
        }
        if (kind === 'glass')
          return keep(
            heightFog(
              new THREE.MeshStandardMaterial({
                color: whole ? HALL_LOOK.glass : 0xffffff,
                roughness: 0.05,
                metalness: 0.6,
                envMapIntensity: 0.9,
                transparent: true,
                opacity: 0.08,
                depthWrite: false,
                side: THREE.DoubleSide,
              }),
            ),
          );
        const [roughness, metalness, envMapIntensity] = SURF[kind];
        return keep(
          heightFog(
            new THREE.MeshStandardMaterial({
              color: whole ? HALL_LOOK[kind] : 0xffffff,
              roughness,
              metalness,
              envMapIntensity,
              side: whole ? THREE.DoubleSide : THREE.FrontSide,
            }),
            kind === 'blade' ? false : whole ? 'whole' : 'part',
          ),
        );
      },
      mats = {},
      mat = (kind, whole = false) => (mats[kind + (whole ? '+' : '')] ||= make(kind, whole));

    // the stretched shapes, grouped by kind and shape, each group one instanced mesh
    const lists = {};
    for (const b of scene3.boxes) (lists[b.kind + ' ' + (b.shape || 'box')] ||= []).push(b);
    // the walkways the fighter stands on, from the simulation's own solids (the ring is drawn turned, in src/hall.js)
    lists['walk box'] = solids.filter(s => ['terrace', 'pier', 'bridge', 'balcony', 'step'].includes(s.kind));
    for (const [key, list] of Object.entries(lists)) {
      const [kind, shape] = key.split(' '),
        mesh = new THREE.InstancedMesh(geos[shape], mat(kind), list.length),
        base = lit(kind) ? null : new THREE.Color(HALL_LOOK[kind]);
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
      mesh.receiveShadow = !lit(kind);
      this.group.add(mesh);
    }
    // the turned shapes, merged into one mesh per kind
    const turned = {};
    for (const l of scene3.lathes) {
      const g = new THREE.LatheGeometry(
        l.pts.map(([x, y]) => new THREE.Vector2(x, y)),
        l.arc ? Math.max(8, Math.ceil(l.arc[1] * 40)) : 240,
        l.arc ? l.arc[0] : 0,
        l.arc ? l.arc[1] : Math.PI * 2,
      );
      m4.compose(p.set(...l.c), q.set(...l.q), sc.set(...l.s));
      g.applyMatrix4(m4);
      (turned[l.kind] ||= []).push(g);
    }
    for (const [kind, gs] of Object.entries(turned)) {
      const g = mergeGeometries(gs);
      for (const x of gs) x.dispose();
      const mesh = new THREE.Mesh(g, mat(kind, true));
      mesh.receiveShadow = !lit(kind);
      if (kind === 'glass') mesh.renderOrder = 4;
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
    keep(shaftMat);
    const shafts = [];
    for (const s of scene3.shafts) {
      const m = keep(shaftMat.clone());
      m.uniforms = { uA: { value: s.alpha } };
      const mesh = new THREE.Mesh(box, m);
      mesh.position.set(...s.c);
      mesh.quaternion.set(...s.q);
      mesh.scale.set(s.h[0] * 2, s.h[1] * 2, s.h[2] * 2);
      mesh.renderOrder = 5;
      shafts.push(mesh);
      this.group.add(mesh);
    }
    // drones: a sleek body, two round pods and a light, each part its own instanced mesh, moved every frame
    this.drones = scene3.drones;
    const n = this.drones.length;
    this.droneParts = [
      { mesh: new THREE.InstancedMesh(geos.lens, mat('dark'), n), off: [0, 0, 0], size: [1.8, 0.6, 1.0] },
      {
        mesh: new THREE.InstancedMesh(geos.cyl, mat('shade'), n * 2),
        off: [0, -0.1, 0.65],
        size: [0.5, 1.2, 0.5],
        twin: true,
        lie: true,
      },
      { mesh: new THREE.InstancedMesh(box, mat('glow'), n), off: [0.8, 0, 0], size: [0.12, 0.14, 0.3] },
    ];
    for (const d of this.droneParts) {
      d.mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      for (let i = 0; i < d.mesh.count; i++)
        d.mesh.setColorAt(
          i,
          d.mesh.material === mats.glow
            ? col.setRGB(2.2, 2.2, 2.4)
            : col.set(d.mesh.material === mats.dark ? HALL_LOOK.dark : HALL_LOOK.shade),
        );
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
    keep(this.sky.material);
    this.group.add(this.sky);
    this.hemi = new THREE.HemisphereLight(0xeeeaf4, 0x22212b, 0.5);
    scene.add(this.hemi);
    this.update(0);
    // reflections of the hall itself: the hall seen once from the open air between the terrace and the tower, then
    // blurred, so satin surfaces mirror the haze, the tower and the lights softly, as in #49. The drones and the
    // shafts are left out of it; the reflection does not move.
    if (renderer) {
      const rt = new THREE.WebGLCubeRenderTarget(256, { type: THREE.HalfFloatType }),
        cube = new THREE.CubeCamera(1, 2400, rt),
        oldEnv = scene.environment;
      scene.environment = null;
      for (const x of shafts) x.visible = false;
      for (const d of this.droneParts) d.mesh.visible = false;
      cube.position.set(...scene3.eye);
      scene.add(cube);
      cube.update(renderer, scene);
      scene.remove(cube);
      for (const x of shafts) x.visible = true;
      for (const d of this.droneParts) d.mesh.visible = true;
      const pm = new THREE.PMREMGenerator(renderer);
      this.env = pm.fromCubemap(rt.texture).texture;
      pm.dispose();
      rt.dispose();
      this.oldEnv = oldEnv;
      scene.environment = this.env;
    }
  }
  update(real) {
    this.t += real;
    const m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      ql = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), Math.PI / 2),
      qq = new THREE.Quaternion(),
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
          m4.compose(o, part.lie ? qq.copy(q).multiply(ql) : q, sc);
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
      if (o.isMesh) o.geometry.dispose();
    });
    for (const m of this.mats) m.dispose();
  }
}
