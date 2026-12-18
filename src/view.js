// Everything you see. Rules: few flat colours, hard shadows; red with a white core means heat (fire, plasma, laser), cyan is the shield, nothing else.
import * as THREE from 'three';
import { V, COLOR, MAT, matureGrids, SHOULDER } from './voxels.js';
import { Weapon, Shield, Flares } from './plasma.js';
import { Arms } from './armsview.js';
import { ShipView, SHIP_SKY } from './shipview.js';
import { Overlay } from './overlay.js';
import { DeepView } from './deepview.js';
import { HallView, HALL_LOOK } from './hallview.js';
import { hallScene } from './hall.js';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { skinOf, dress } from './skins.js';

const C = { ground: 0x6f8c8a, disc: 0x86a29d, ring: 0x5d7876, far: 0x6f8c8a, sun: 0xfff1d8, sky: 0xa9c0cf };
const HOT = [
  new THREE.Color(0xfffaf8),
  new THREE.Color(0xff2a1a),
  new THREE.Color(0xb80d08),
  new THREE.Color(0x5a0806),
];

const CHIP = [new THREE.Color(0x6f5fb0), new THREE.Color(0xb9bec6), new THREE.Color(0x54478c)],
  CHIP_M = [MAT.G_ARMOR, MAT.G_VIOLET, MAT.G_STEEL_D].map(m => new THREE.Color(COLOR[m])),
  RUSTY = [new THREE.Color(0x8c4c35), new THREE.Color(0x2b2422), new THREE.Color(0x5e3328)]; // the giant's broken armour, and a robot's

const FACES = [
  // normal, then the two in-face axes
  [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
  ],
  [
    [-1, 0, 0],
    [0, 0, 1],
    [0, 1, 0],
  ],
  [
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 0],
  ],
  [
    [0, -1, 0],
    [1, 0, 0],
    [0, 0, 1],
  ],
  [
    [0, 0, 1],
    [1, 0, 0],
    [0, 1, 0],
  ],
  [
    [0, 0, -1],
    [0, 1, 0],
    [1, 0, 0],
  ],
];
const LIN = COLOR.map(c => new THREE.Color(c));
const GLOW = -1e6, // a heat time no cut can have: the shader draws these faces as a thin line of light
  LIT = -2e6, // the same, in the cube's own colour (the giant's violet optics and vents)
  FLICK = -3e6, // the same, failing: it flickers (a small robot's last working seam)
  LIGHT = new Float32Array(COLOR.length);
LIGHT[MAT.SEAM] = GLOW;
LIGHT[MAT.G_GLOW] = LIT;
LIGHT[MAT.R_LIGHT] = FLICK;

// The fighter's finer body for the mature look, made once; drawing only.
let fine = null;
const fineGrid = role => (fine ||= matureGrids())[role];

// The mature look draws each shoulder closer in than the simulation's joint, as on an adult, and bends the arm again
// from there to the same hand. The shoulder slides back out only as far as a stretched arm needs to reach. Drawing only.
const UPPER = 0.47,
  LOWER = 0.6,
  WIDE = 0.47,
  B = [0, 1, 2, 3, 4, 5].map(() => new THREE.Vector3()),
  BQ = new THREE.Quaternion(),
  YUP = new THREE.Vector3(0, 1, 0);
function bendArm(T, U, A, side) {
  const [near, out, hand, s, e, v] = B,
    reach = UPPER + LOWER - 0.002;
  near
    .set(side * SHOULDER, 0.56, 0)
    .applyQuaternion(T.quaternion)
    .add(T.position);
  out
    .set(side * WIDE, 0.56, 0)
    .applyQuaternion(T.quaternion)
    .add(T.position)
    .sub(near);
  hand.set(0, -LOWER, 0).applyQuaternion(A.quaternion).add(A.position);
  // the nearest shoulder on the line from near to the joint that still reaches the hand: solve |near + t out - hand| = reach
  s.copy(near).sub(hand);
  const a = out.lengthSq(),
    b = 2 * out.dot(s),
    c = s.lengthSq() - reach * reach;
  let t = 0;
  if (c > 0) {
    const disc = b * b - 4 * a * c;
    t = disc < 0 ? 1 : Math.min(1, Math.max(0, (-b - Math.sqrt(disc)) / (2 * a)));
  }
  s.copy(near).addScaledVector(out, t);
  // the elbow: same lengths, bent the same way as before
  const d = Math.min(reach, Math.max(LOWER - UPPER + 0.01, s.distanceTo(hand))),
    x = (UPPER * UPPER - LOWER * LOWER + d * d) / (2 * d),
    h = Math.sqrt(Math.max(0, UPPER * UPPER - x * x));
  hand.sub(s).normalize();
  v.copy(A.position).sub(s);
  v.addScaledVector(hand, -v.dot(hand));
  if (v.lengthSq() < 1e-8) v.set(0, 0, 1).applyQuaternion(T.quaternion);
  v.normalize();
  e.copy(s).addScaledVector(hand, x).addScaledVector(v, h);
  // turn each piece by the least turn that points it the new way
  const hd = B[2].set(0, -LOWER, 0).applyQuaternion(A.quaternion).add(A.position);
  v.copy(YUP).applyQuaternion(U.quaternion);
  U.quaternion.premultiply(BQ.setFromUnitVectors(v, out.copy(s).sub(e).normalize()));
  U.position.copy(s);
  v.copy(YUP).applyQuaternion(A.quaternion);
  A.quaternion.premultiply(BQ.setFromUnitVectors(v, out.copy(e).sub(hd).normalize()));
  A.position.copy(e);
}

// Is this arm still joined to this torso at the shoulder, and the forearm to it at the elbow (as the simulation places them)?
const J = new THREE.Vector3();
function joined(T, U, A, side) {
  J.set(side * WIDE, 0.56, 0)
    .applyQuaternion(T.quaternion)
    .add(T.position);
  if (J.distanceTo(U.position) > 0.12) return false;
  J.set(0, -UPPER, 0).applyQuaternion(U.quaternion).add(U.position);
  return J.distanceTo(A.position) < 0.12;
}

function partGeometry(g) {
  const S = g.s || V, // cube size: drawing-only grids may be finer
    pos = [],
    nor = [],
    col = [],
    heat = [],
    idx = [];
  let n = 0;
  g.each((x, y, z, m, i) => {
    if (g.parted[i]) return;
    const c = LIN[m],
      jit = 1 + ((((x * 73) ^ (y * 19) ^ (z * 37)) % 7) / 7 - 0.5) * 0.05;
    for (const [N, U, W] of FACES) {
      if (g.seen(x + N[0], y + N[1], z + N[2])) continue;
      const ao = [];
      for (const [a, b] of [
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1],
      ]) {
        const cx = x + 0.5 + N[0] * 0.5 + (U[0] * a + W[0] * b) * 0.5,
          cy = y + 0.5 + N[1] * 0.5 + (U[1] * a + W[1] * b) * 0.5,
          cz = z + 0.5 + N[2] * 0.5 + (U[2] * a + W[2] * b) * 0.5;
        pos.push((cx - g.ox) * S, (cy - g.oy) * S, (cz - g.oz) * S);
        nor.push(...N);
        heat.push(LIGHT[m] || g.heat[i]);
        const q = (u, w) =>
          g.seen(x + N[0] + U[0] * u + W[0] * w, y + N[1] + U[1] * u + W[1] * w, z + N[2] + U[2] * u + W[2] * w)
            ? 1
            : 0;
        const s1 = q(a, 0),
          s2 = q(0, b),
          k = s1 && s2 ? 3 : s1 + s2 + q(a, b),
          s = jit * (1 - k * 0.13);
        ao.push(k);
        col.push(c.r * s, c.g * s, c.b * s);
      }
      if (ao[0] + ao[2] > ao[1] + ao[3]) idx.push(n + 1, n + 2, n + 3, n + 1, n + 3, n);
      else idx.push(n, n + 1, n + 2, n, n + 2, n + 3);
      n += 4;
    }
  });
  const b = new THREE.BufferGeometry();
  b.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  b.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
  b.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
  b.setAttribute('heatT', new THREE.Float32BufferAttribute(heat, 1));
  b.setIndex(idx);
  return b;
}

export class View {
  constructor(canvas) {
    const r = (this.r = new THREE.WebGLRenderer({ canvas, antialias: true, stencil: true }));
    r.localClippingEnabled = true; // the deep room cuts itself away above the fighter
    r.shadowMap.enabled = true;
    r.shadowMap.type = THREE.PCFShadowMap;
    r.outputColorSpace = THREE.SRGBColorSpace;
    const s = (this.scene = new THREE.Scene());
    s.background = new THREE.Color(C.far);
    this.cam = new THREE.PerspectiveCamera(26, 1, 1, 120);
    this.focus = new THREE.Vector3(0, 1, 3);
    this.zoom = 27;
    this.eye = false; // the great hall's low camera (V)
    this.eyeTurn = 0;
    this.eyeTilt = 0.08;
    this.turn = 0.62; // the camera looks in from one corner, so facing pairs never hide each other
    this.shake = 0;
    this.look = 'mature'; // how the fighter is drawn: 'mature' (finer, adult proportions) or 'classic' (its own cubes). L switches

    s.add((this.hemi = new THREE.HemisphereLight(C.sky, 0x54604f, 1.25)));
    const sun = (this.sun = new THREE.DirectionalLight(C.sun, 2.7));
    sun.castShadow = true; // sun from the upper left
    sun.shadow.mapSize.set(4096, 4096);
    const k = sun.shadow.camera;
    k.left = k.bottom = -17;
    k.right = k.top = 17;
    k.near = 1;
    k.far = 80;
    sun.shadow.bias = -0.0006;
    sun.shadow.normalBias = 0.02;
    sun.shadow.radius = 1;
    s.add(sun, sun.target);
    this.uni = {
      uTime: { value: 0 },
      uA: { value: new THREE.Vector3() },
      uB: { value: new THREE.Vector3(0, 1, 0) },
      uGlow: { value: 1 },
    };
    const tones = new THREE.DataTexture(new Uint8Array([96, 150, 222, 255]), 4, 1, THREE.RedFormat);
    tones.minFilter = tones.magFilter = THREE.NearestFilter;
    tones.needsUpdate = true;
    this.tones = tones;
    this.mat = this.lit(new THREE.MeshToonMaterial({ vertexColors: true, gradientMap: tones }), true);
    this.floorMat = this.lit(new THREE.MeshToonMaterial({ vertexColors: true, gradientMap: tones }), false);
    this.makeGhost();
    this.makeOutline();
    this.meshes = new Map();
    this.dressed = new WeakMap(); // part: its drawn body in the mature look, and the version it was made for
    this.makeGround();
    this.kits = [];
    this.kit(0);
    this.fx = new Flares(this.scene);
    this.makeBits();
    this.makeMarks();
    this.overlay = new Overlay(this.scene, this.cam); // the ship's flows and machine markers (src/overlay.js)
    this.flows = false; // O shows every flow; markers on machines in trouble show anyway
    this.resize();
  }

  // Adds two things to a flat material: cut faces that cool from white to dark, and hard-edged light from the blade.
  lit(m, heat) {
    m.onBeforeCompile = sh => {
      Object.assign(sh.uniforms, this.uni);
      sh.vertexShader = sh.vertexShader
        .replace(
          '#include <common>',
          `#include <common>\n${heat ? 'attribute float heatT;' : ''} varying float vHeat; varying vec3 vW; varying vec3 vN;`,
        )
        .replace(
          '#include <project_vertex>',
          `#include <project_vertex>\n vHeat = ${heat ? 'heatT' : '-1000.0'}; vW = (modelMatrix * vec4(transformed, 1.0)).xyz; vN = normalize(mat3(modelMatrix) * normal);`,
        );
      sh.fragmentShader = sh.fragmentShader
        .replace(
          '#include <common>',
          `#include <common>\n varying float vHeat; varying vec3 vW; varying vec3 vN; uniform float uTime; uniform float uGlow; uniform vec3 uA; uniform vec3 uB;`,
        )
        .replace(
          '#include <opaque_fragment>',
          `
          vec3 ab = uB - uA; float bt = clamp(dot(vW - uA, ab) / dot(ab, ab), 0.0, 1.0); vec3 toB = uA + ab * bt - vW; float bd = length(toB);
          float bl = uGlow * max(0.0, dot(normalize(vN), toB / bd) * 0.8 + 0.2) / (0.25 + bd * bd * ${heat ? '1.6' : '2.2'});
          float band = bl > 1.1 ? 0.85 : bl > 0.5 ? 0.5 : bl > 0.24 ? 0.2 : 0.0;
          outgoingLight = mix(outgoingLight, vec3(1.0, 0.1, 0.05) * (0.35 + diffuseColor.rgb * 1.1), band);
          float age = uTime - vHeat;
          if (age < 0.16) outgoingLight = vec3(1.0, 0.98, 0.96); else if (age < 0.75) outgoingLight = vec3(1.0, 0.13, 0.05);
          else if (age < 1.7) outgoingLight = vec3(0.6, 0.03, 0.02); else if (age < 3.2) outgoingLight = mix(outgoingLight, vec3(0.2, 0.01, 0.01), 0.75);
          if (vHeat < -2.5e6) {
            float cell = fract(sin(dot(floor(vW * 1.7), vec3(12.9898, 78.233, 37.719))) * 43758.5453);
            float f = fract(sin(floor(uTime * 8.0 + cell * 17.0) * 91.7 + cell * 47.0) * 43758.5453);
            float burst = step(0.55, fract(sin(floor(uTime * 0.9 + cell * 5.0) * 12.3) * 4375.85));
            outgoingLight = diffuseColor.rgb * (f > 0.45 && burst > 0.5 ? 1.5 : 0.22);
          } else if (vHeat < -1.5e6) outgoingLight = diffuseColor.rgb * 1.4;
          else if (vHeat < -5.0e5) outgoingLight = vec3(1.0, 0.95, 0.84);
          #include <opaque_fragment>`,
        );
    };
    m.customProgramCacheKey = () => (heat ? 'cut' : 'floor');
    return m;
  }

  makeGround() {
    // a plain field with one stepped disc: the arena, drawn like a poster
    const S = 0.6,
      R = 26,
      pos = [],
      nor = [],
      col = [],
      idx = [];
    let n = 0;
    const A = new THREE.Color(C.ground),
      B = new THREE.Color(C.disc),
      K = new THREE.Color(C.ring);
    const quad = (x0, z0, x1, z1, y, c) => {
      for (const [x, z] of [
        [x0, z0],
        [x0, z1],
        [x1, z1],
        [x1, z0],
      ]) {
        pos.push(x, y, z);
        nor.push(0, 1, 0);
        col.push(c.r, c.g, c.b);
      }
      idx.push(n, n + 1, n + 2, n, n + 2, n + 3);
      n += 4;
    };
    const ring = (x, z) => {
      const d = Math.hypot(x, z);
      return d < 13.6 ? (d > 12.3 && d < 12.9 ? 2 : 1) : d < 15 ? 2 : 0;
    };
    quad(-90, -90, 90, -R * S, 0, A);
    quad(-90, R * S, 90, 90, 0, A);
    quad(-90, -R * S, -R * S, R * S, 0, A);
    quad(R * S, -R * S, 90, R * S, 0, A);
    for (let i = -R; i < R; i++)
      for (let j = -R; j < R; j++) {
        const t = ring((i + 0.5) * S, (j + 0.5) * S);
        quad(i * S, j * S, (i + 1) * S, (j + 1) * S, 0, t === 2 ? K : t ? B : A);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
    g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
    g.setIndex(idx);
    const m = (this.field = new THREE.Mesh(g, this.floorMat));
    m.receiveShadow = true;
    this.scene.add(m);
  }
  // The arena's field, or the ship's rooms (built once per map name; a reset only hands over the new game's doors).
  level(sim) {
    const map = sim.map || null,
      name = map ? map.name : sim.deep ? sim.cfg.map : null;
    if (name !== this.levelName) {
      if (this.ship) this.ship.dispose();
      if (this.deep) this.deep.dispose();
      if (this.hall) this.hall.dispose();
      this.ship = this.deep = this.hall = null;
      this.levelName = name;
      this.field.visible = !name;
      this.scene.background.set(name === 'hall' ? HALL_LOOK.haze : name ? SHIP_SKY : C.far);
      if (name === 'deep' && sim.deepSolids) this.deep = new DeepView(this.scene, sim.deepSolids, this.tones);
      if (name === 'hall' && sim.deepSolids) this.hall = new HallView(this.scene, sim.deepSolids, hallScene(), this.r);
      // the hall is the test of real lighting: tone mapping, glow (a bloom pass) and a far view; elsewhere as before
      this.r.toneMapping = this.hall ? THREE.ACESFilmicToneMapping : THREE.NoToneMapping;
      this.r.toneMappingExposure = 0.92;
      this.hemi.intensity = this.hall ? 0.45 : 1.25; // the hall brings its own sky light
      this.cam.far = this.hall ? 2400 : 120;
      this.cam.updateProjectionMatrix();
      if (this.hall && !this.composer) this.makeComposer();
      if (!this.hall) this.eye = false;
      if (map)
        this.ship = new ShipView(this.scene, map, {
          floorMat: this.floorMat,
          partMat: this.mat,
          tones: this.tones,
          partGeometry,
        });
    }
    if (this.ship) this.ship.map = map;
  }

  makeGhost() {
    // where the giant stands in front of the fighter, the fighter still shows through as a flat shape
    this.own = this.mat.clone();
    this.own.onBeforeCompile = this.mat.onBeforeCompile;
    this.own.customProgramCacheKey = this.mat.customProgramCacheKey;
    Object.assign(this.own, { stencilWrite: true, stencilRef: 1, stencilZPass: THREE.ReplaceStencilOp });
    this.ghost = new THREE.MeshBasicMaterial({
      color: 0xf3e9d2,
      transparent: true,
      opacity: 0.6,
      depthFunc: THREE.GreaterDepth,
      depthWrite: false,
      stencilWrite: true,
      stencilRef: 1,
      stencilFunc: THREE.NotEqualStencilFunc,
      stencilZPass: THREE.ReplaceStencilOp,
    });
  }
  // Outline: the monster's flat shape drawn again, nudged a few pixels each way, everywhere the monster itself is not.
  makeOutline() {
    this.foe = this.mat.clone();
    this.foe.onBeforeCompile = this.mat.onBeforeCompile;
    this.foe.customProgramCacheKey = this.mat.customProgramCacheKey;
    Object.assign(this.foe, { stencilWrite: true, stencilRef: 2, stencilZPass: THREE.ReplaceStencilOp });
    this.px = { value: new THREE.Vector2() };
    this.rim = [
      [1, 0],
      [-1, 0],
      [0, 1],
      [0, -1],
      [0.7, 0.7],
      [-0.7, 0.7],
      [0.7, -0.7],
      [-0.7, -0.7],
    ].map(
      ([x, y]) =>
        new THREE.ShaderMaterial({
          side: THREE.DoubleSide,
          depthWrite: false,
          stencilWrite: true,
          stencilRef: 2,
          stencilFunc: THREE.NotEqualStencilFunc,
          uniforms: { px: this.px, o: { value: new THREE.Vector2(x, y) } },
          vertexShader:
            'uniform vec2 px, o; void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); gl_Position.xy += o * px * gl_Position.w; }',
          fragmentShader: 'void main() { gl_FragColor = vec4(1.0, 0.97, 0.86, 1.0); }',
        }),
    );
  }
  outline(on) {
    // on: 'M' for the giant, one robot, or nothing
    if (on) this.px.value.set(5 / innerWidth, 5 / innerHeight);
    for (const [p, m] of this.meshes) {
      if (p.owner !== 'M' && p.owner !== 'Z') continue;
      const show =
        !!on &&
        (on === 'M' ? p.owner === 'M' && (!p.limb || p.attached) : p.z === on && p.z.alive && p.z.parts[p.role] === p);
      if (show && !m.rim) {
        m.rim = this.rim.map(mat => {
          const k = new THREE.Mesh(m.geometry, mat);
          k.renderOrder = 1;
          k.frustumCulled = false;
          m.add(k);
          return k;
        });
      }
      if (m.rim)
        for (const k of m.rim) {
          k.visible = show;
          k.geometry = m.geometry;
        }
    }
  }
  // What one fighter carries: sword, shield, other weapons and their shots, and the eye. Only the first lights the world with its blade.
  kit(i) {
    if (!this.kits[i]) {
      const uni = i
          ? {
              uTime: this.uni.uTime,
              uA: { value: new THREE.Vector3() },
              uB: { value: new THREE.Vector3() },
              uGlow: { value: 0 },
            }
          : this.uni,
        eye = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial({ color: 0xfffdf0 }));
      this.scene.add(eye);
      this.kits[i] = {
        weapon: new Weapon(this.scene, uni),
        shield: new Shield(this.scene),
        arms: new Arms(this.scene),
        eye,
      };
    }
    return this.kits[i];
  }
  get weapon() {
    return this.kits[0].weapon;
  }
  get shield() {
    return this.kits[0].shield;
  }
  get arms() {
    return this.kits[0].arms;
  }
  makeBits() {
    this.MAXB = 900;
    this.bits = [];
    const m = (this.bitMesh = new THREE.InstancedMesh(
      new THREE.BoxGeometry(1, 1, 1),
      new THREE.MeshBasicMaterial(),
      this.MAXB,
    ));
    m.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(this.MAXB * 3), 3);
    m.frustumCulled = false;
    m.count = 0;
    this.scene.add(m);
  }
  makeMarks() {
    const box = new THREE.BoxGeometry(1, 1, 1); // a fighter's eye (in its kit): where it looks, and when it notices
    this.zeyes = [];
    this.zbox = box; // each robot's one eye: sickly yellow-green, and it never holds steady
  }
  robotEyes(sim) {
    let i = 0;
    const on = new THREE.Color(0xd8ff3a),
      off = new THREE.Color(0x3b4214);
    for (const z of sim.mobs) {
      const h = z.alive && z.parts.head && this.meshes.get(z.parts.head);
      if (!h) continue;
      let e = this.zeyes[i];
      if (!e) {
        e = this.zeyes[i] = new THREE.Mesh(this.zbox, new THREE.MeshBasicMaterial({ color: 0xd8ff3a }));
        this.scene.add(e);
      }
      i++;
      e.visible = true;
      e.quaternion.copy(h.quaternion);
      if (h.src.s) {
        // the finer head: what is left of the sensor line, at one end of the cracked visor
        e.scale.set(0.05, 0.016, 0.02);
        e.position.set(0.035, 0.235, 0.122).applyQuaternion(h.quaternion).add(h.position);
      } else {
        e.scale.set(V * 1.25, V * 0.95, V * 0.5);
        e.position
          .set(V * 0.6, V * 3.5, V * 2.85)
          .applyQuaternion(h.quaternion)
          .add(h.position);
      }
      e.material.color.copy(off).lerp(on, Math.max(0, Math.min(1, z.eye)));
    }
    for (; i < this.zeyes.length; i++) this.zeyes[i].visible = false;
  }

  spawn(p, v, size, life, kind) {
    if (this.bits.length < this.MAXB) this.bits.push({ p: p.clone(), v, size, life, t: 0, kind });
  }
  react(e) {
    // turn simulation events into visible hits
    const R = k => (Math.random() - 0.5) * k,
      N = (x, y, z) => new THREE.Vector3(x, y, z),
      fx = this.fx,
      kick = k => {
        this.shake = Math.max(this.shake, k);
      };
    const k = this.kits[this.slot(e.who)] || this.kits[0];
    const view = this;
    k.arms.react(e, fx, {
      shield: k.shield,
      get shake() {
        return view.shake;
      },
      set shake(v) {
        view.shake = v;
      },
      dust: (...a) => this.dust(...a),
      chips: (...a) => this.chips(...a),
    });
    if (e.type === 'melt')
      for (const p of e.pts) {
        if (Math.random() > 34 / e.pts.length) continue;
        if (Math.random() < 0.55)
          this.spawn(
            p,
            e.v
              .clone()
              .multiplyScalar(0.35)
              .addScaledVector(e.dir, Math.min(9, e.s * 0.3))
              .add(N(R(4), 1.5 + Math.random() * 3.5, R(4))),
            V * (0.5 + Math.random() * 0.4),
            0.5 + Math.random() * 0.7,
            'hot',
          );
        if (Math.random() < 0.5)
          fx.spark(
            p,
            e.dir
              .clone()
              .multiplyScalar(4 + Math.random() * 9)
              .add(N(R(8), R(8) + 2, R(8))),
          );
        if (Math.random() < 0.3) fx.puff(p, 0.25 + Math.random() * 0.3, 0.22);
      }
    if (e.type === 'clang') {
      for (let i = 0; i < Math.min(40, 6 + e.J * 0.4); i++) fx.spark(e.p, N(R(18), R(12) + 4, R(18)));
      fx.puff(e.p, Math.min(1.2, 0.35 + e.J * 0.006), 0.18);
      kick(Math.min(0.26, e.J * 0.002));
    }
    if (e.type === 'slice') kick(Math.min(0.12, e.J * 0.002));
    if (e.type === 'meet') kick(0.2);
    if (e.type === 'sever') {
      kick(0.18);
      fx.puff(e.p, 1, 0.25);
    }
    if (e.type === 'block' || e.type === 'bash') {
      k.shield.ripple();
      fx.ring(e.p, e.n, e.type === 'bash' ? 1.5 : 1, 0x9af4ff);
      for (let i = 0; i < 14; i++)
        fx.spark(
          e.p,
          e.n
            .clone()
            .multiplyScalar(4)
            .add(N(R(9), R(9) + 2, R(9))),
          0x9af4ff,
        );
      kick(e.type === 'bash' ? 0.22 : 0.12);
    }
    if (e.type === 'thud') kick(Math.min(0.25, e.s * 0.07));
    if (e.type === 'stomp') {
      kick(0.07);
      this.dust(e.p, 16, 4);
    }
    if (e.type === 'topple') kick(0.35);
    if (e.type === 'loaded') {
      k.shield.ripple();
      fx.ring(e.p, e.n, 1.1, 0x9af4ff);
    }
    if (e.type === 'shove') {
      const k = Math.min(1.6, e.J / 4000);
      kick(0.12 + k * 0.28);
      if (k > 0.7 && !e.mine) {
        fx.ring(e.p, N(0, 1, 0), 2 + k * 2, 0x9af4ff);
        this.dust(e.p, 30, 9);
      }
    }
    if (e.type === 'arrive') {
      kick(0.2);
      this.dust(e.p, 40, 9);
    }
    if (e.type === 'zarrive' && !e.asleep) this.dust(e.p, 12, 4);
    if (e.type === 'zfall') this.dust(e.p, 10, 4);
    if (e.type === 'zhit') kick(0.08);
    if (e.type === 'zsever') {
      kick(0.06);
      fx.puff(e.p, 0.35, 0.18);
    }
    if (e.type === 'fall' || e.type === 'down') {
      kick(0.25);
      this.dust(e.p, 22, 7);
    }
    if (e.type === 'land') {
      this.dust(e.p, e.hard ? 34 : 10, e.hard ? 10 : 5);
      if (e.hard) {
        kick(0.24);
        fx.ring(e.p.clone().setY(0.03), N(0, 1, 0), 2.6, 0xfffaf0);
      }
    }
    if (e.type === 'leap' || e.type === 'dash' || e.type === 'dodge') this.dust(e.p, 10, 4);
    if (e.type === 'step' && e.v > 2) this.dust(e.p, 2, 1.4);
  }
  chips(pts, dir, s, rust) {
    const N = Math.min(70, pts.length);
    for (let i = 0; i < N; i++) {
      const p = pts[(Math.random() * pts.length) | 0];
      this.spawn(
        p,
        dir
          .clone()
          .multiplyScalar(s * (0.3 + Math.random() * 0.7))
          .add(new THREE.Vector3((Math.random() - 0.5) * 6, 1.5 + Math.random() * 4, (Math.random() - 0.5) * 6)),
        V * (0.6 + Math.random() * 0.5),
        0.7 + Math.random() * 0.8,
        rust ? 'rust' : 'chip',
      );
    }
  } // broken armour: violet and pale, not hot
  dust(p, n, k) {
    for (let i = 0; i < n; i++) {
      const a = Math.random() * 6.28,
        s = (0.5 + Math.random() * 0.5) * k * 0.5;
      this.spawn(
        p.clone().setY(0.07),
        new THREE.Vector3(Math.cos(a) * s, 0.4 + Math.random() * 0.8, Math.sin(a) * s),
        V * (0.7 + Math.random() * 0.7),
        0.25 + Math.random() * 0.3,
        'dust',
      );
    }
  }

  // The cubes a part is drawn from. In the mature look a whole fighter part uses the finer body; a robot's or the giant's part,
  // whole or cut, its drawn body (skins.js), rebuilt whenever its own cubes change. Anything else, and the classic look: its own cubes.
  shape(p) {
    if (this.look !== 'mature') return p.grid;
    if (p.owner === 'F') return p.grid.count !== p.start ? p.grid : fineGrid(p.role) || p.grid;
    const d = skinOf(p);
    if (!d) return p.grid;
    let c = this.dressed.get(p);
    if (!c || c.ver !== p.version || c.grid !== p.grid)
      this.dressed.set(p, (c = { ver: p.version, grid: p.grid, out: dress(p.grid, d) }));
    return c.out;
  }
  // The kit that draws fighter i: the one you play always uses the first, which lights the world.
  slot(i) {
    i = i || 0;
    const me = this.me || 0;
    return i === me ? 0 : i < me ? i + 1 : i;
  }
  hide(k) {
    k.eye.visible = false;
    k.weapon.group.visible = k.weapon.wake.visible = k.weapon.fire.visible = false;
    k.shield.mesh.visible = false;
    for (const m of [
      k.arms.mallet,
      k.arms.gun,
      k.arms.launcher,
      k.arms.ball,
      k.arms.beam,
      ...k.arms.pool,
      ...k.arms.mines,
    ])
      m.visible = false;
  }
  resize() {
    const w = innerWidth,
      h = innerHeight;
    this.r.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.r.setSize(w, h, false);
    this.cam.aspect = w / h;
    this.cam.updateProjectionMatrix();
    if (this.composer) {
      this.composer.setPixelRatio(Math.min(devicePixelRatio, 2));
      this.composer.setSize(w, h);
    }
  }
  // glow for the great hall: lights brighter than white bloom; then tone mapping and colour space (OutputPass)
  makeComposer() {
    const c = (this.composer = new EffectComposer(this.r));
    c.addPass(new RenderPass(this.scene, this.cam));
    c.addPass((this.bloom = new UnrealBloomPass(new THREE.Vector2(innerWidth, innerHeight), 0.85, 0.55, 1.0)));
    c.addPass(new OutputPass());
    this.resize();
  }
  clear() {
    for (const m of this.meshes.values()) {
      this.scene.remove(m);
      m.geometry.dispose();
    }
    this.meshes.clear();
    this.bits.length = 0;
    for (const k of this.kits) {
      k.weapon.clear();
      k.arms.clear();
    }
    this.fx.clear();
  }

  draw(sim, a, dt, real) {
    const P = new THREE.Vector3(),
      Q = new THREE.Quaternion(),
      now = sim.time;
    this.uni.uTime.value = now;
    this.level(sim);
    for (const [p, m] of this.meshes)
      if (!sim.parts.has(p)) {
        this.scene.remove(m);
        m.geometry.dispose();
        this.meshes.delete(p);
      }
    this.ghost.color.setHex(this.look === 'mature' ? COLOR[MAT.SHELL] : 0xf3e9d2);
    for (const p of sim.parts) {
      let m = this.meshes.get(p);
      const src = this.shape(p);
      if (!m) {
        m = new THREE.Mesh(partGeometry(src), this.mat);
        m.castShadow = m.receiveShadow = true;
        m.frustumCulled = false;
        m.ver = p.version;
        m.src = src;
        this.meshes.set(p, m);
        this.scene.add(m);
        if (p.owner === 'F') {
          m.material = this.own;
          m.renderOrder = 2;
          const g = new THREE.Mesh(m.geometry, this.ghost);
          g.renderOrder = 6;
          g.frustumCulled = false;
          m.add(g);
        } else if (p.owner === 'M' || p.owner === 'Z') m.material = this.foe;
      } else if (m.ver !== p.version || m.src !== src) {
        m.geometry.dispose();
        m.geometry = partGeometry(src);
        m.ver = p.version;
        m.src = src;
        for (const k of m.children) k.geometry = m.geometry; // the see-through copy
      }
      m.position.lerpVectors(p.pp, p.p, a);
      m.quaternion.slerpQuaternions(p.pq, p.q, a);
    }
    for (const c of sim.crew || [{ F: sim.F }]) {
      const P = c.F.parts,
        T = this.meshes.get(P.torso);
      if (!T || !T.src.s) continue;
      for (const n of 'LR') {
        const U = this.meshes.get(P['uarm' + n]),
          A = this.meshes.get(P['farm' + n]);
        if (U && A && U.src.s && A.src.s) bendArm(T, U, A, n === 'L' ? 1 : -1);
      }
    }
    // the robots are the same frame: the same narrower shoulders, for every arm still joined at shoulder and elbow
    for (const z of sim.mobs || []) {
      const P = z.parts,
        T = P && this.meshes.get(P.torso);
      if (!T || !T.src.s) continue;
      for (const n of 'LR') {
        const U = this.meshes.get(P['uarm' + n]),
          A = this.meshes.get(P['farm' + n]),
          side = n === 'L' ? 1 : -1;
        if (U && A && U.src.s && A.src.s && joined(T, U, A, side)) bendArm(T, U, A, side);
      }
    }
    this.outline(this.marked === 'M' ? sim.M.alive && 'M' : this.marked);
    // each fighter's kit, drawn as if it were the only one: its own weapon, its own shots. The one you play comes first.
    const F = sim.F,
      crew = sim.crew || [{ i: 0, F, S: sim.S }];
    this.me = F.i || 0;
    crew.forEach(c => {
      const k = this.kit(this.slot(c.i)),
        own = Object.create(sim);
      own.F = c.F;
      own.S = c.S;
      own.arm = c.F.arm;
      own.bolts = sim.bolts.filter(b => (b.by || 0) === c.i);
      own.mines = sim.mines.filter(m => (m.by || 0) === c.i);
      const power = k.weapon.draw(own, a, dt, now, this.cam);
      if (c.F === F) this.power = power;
      k.shield.draw(own, a, dt, now);
      k.arms.draw(own, a, dt, now, this.fx);
      const H = this.meshes.get(c.F.parts.head),
        alert = c.F.threat ? 1 : 0;
      k.eye.visible = !!H;
      if (H && H.src.s) {
        // the finer head: a narrow sensor line across the visor, a little wider when it notices something
        k.eye.quaternion.copy(H.quaternion);
        k.eye.scale.set(alert ? 0.12 : 0.09, alert ? 0.02 : 0.014, 0.02);
        k.eye.position.set(0, 0.235, 0.122).applyQuaternion(H.quaternion).add(H.position);
      } else if (H) {
        k.eye.quaternion.copy(H.quaternion);
        k.eye.scale.set(V * (alert ? 3.2 : 1.1), V * (alert ? 0.75 : 0.5), V * 0.5);
        k.eye.position
          .set(0, V * 3.5, V * 2.85)
          .applyQuaternion(H.quaternion)
          .add(H.position);
      }
    });
    for (let i = crew.length; i < this.kits.length; i++) this.hide(this.kits[i]);
    this.fx.draw(dt, this.cam);
    const M4 = new THREE.Matrix4(),
      SC = new THREE.Vector3();
    // flying cubes
    const keep = [];
    let k = 0;
    const dust = new THREE.Color(0xa7bdb6);
    for (const b of this.bits) {
      b.t += dt;
      if (b.t > b.life) continue;
      keep.push(b);
      const u = b.t / b.life;
      if (b.kind !== 'dust') b.v.y -= 13 * dt;
      else b.v.multiplyScalar(Math.exp(-dt * 5));
      b.p.addScaledVector(b.v, dt);
      if (b.p.y < b.size / 2) {
        b.p.y = b.size / 2;
        b.v.y *= -0.35;
        b.v.x *= 0.6;
        b.v.z *= 0.6;
      }
      const s = b.size * (u > 0.6 ? (1 - u) / 0.4 : 1);
      Q.identity();
      SC.set(s, s, s);
      this.bitMesh.setMatrixAt(k, M4.compose(b.p, Q, SC));
      this.bitMesh.setColorAt(
        k++,
        b.kind === 'dust'
          ? dust
          : b.kind === 'chip'
            ? (this.look === 'mature' ? CHIP_M : CHIP)[((b.size * 1e5) | 0) % 3]
            : b.kind === 'rust'
              ? RUSTY[((b.size * 1e5) | 0) % 3]
              : u < 0.18
                ? HOT[0]
                : u < 0.55
                  ? HOT[1]
                  : HOT[2],
      );
    }
    this.bits = keep;
    this.bitMesh.count = k;
    this.bitMesh.instanceMatrix.needsUpdate = true;
    this.bitMesh.instanceColor.needsUpdate = true;
    this.robotEyes(sim);
    // camera: high, tilted, following the fighter but leaning toward the monster (in the ship, only when nothing solid is between)
    const m = sim.M.alive || !sim.M.body ? sim.M.pos : sim.M.body.p,
      gap = Math.hypot(F.pos.x - m.x, F.pos.z - m.z);
    let lean = gap < 12 ? 0.45 : Math.max(0, 0.45 - (gap - 12) * 0.1);
    if (sim.map) {
      const see = sim.map.clear(F.pos, m, 0) ? 1 : 0;
      this.see = this.see === undefined ? see : this.see + (see - this.see) * Math.min(1, real * 3);
      lean *= this.see;
    }
    const want = P.copy(F.pos).lerp(m, lean);
    want.y = 2.1 + (F.gy || 0) + (F.air - (F.gy || 0)) * 0.3; // the ground under the fighter, and a little of any jump
    this.focus.lerp(want, 1 - Math.exp(-real * 4));
    this.shake *= Math.exp(-real * 11);
    const pitch = 0.74,
      d = this.zoom,
      j = this.shake;
    if (this.eye && this.hall) {
      // the low camera (V, great hall only): behind the fighter at head height, looking across the hall
      const g = F.gy || 0,
        a = Math.atan2(-F.pos.z, -F.pos.x) + this.eyeTurn,
        fx = Math.cos(a),
        fz = Math.sin(a);
      this.cam.fov = 52;
      this.cam.position.set(F.pos.x - fx * 6, g + 2.6, F.pos.z - fz * 6);
      this.cam.lookAt(F.pos.x + fx * 40, g + 2.6 + 40 * Math.tan(this.eyeTilt), F.pos.z + fz * 40);
    } else {
      this.cam.fov = 26;
      this.cam.position.set(
        this.focus.x + Math.sin(this.turn) * Math.cos(pitch) * d + (Math.random() - 0.5) * j,
        this.focus.y + Math.sin(pitch) * d,
        this.focus.z + Math.cos(this.turn) * Math.cos(pitch) * d + (Math.random() - 0.5) * j,
      );
      this.cam.lookAt(this.focus.x, this.focus.y, this.focus.z);
    }
    this.cam.updateProjectionMatrix();
    if (this.ship) this.ship.light(sim.systems, real);
    this.overlay.draw(sim, real, this.flows);
    if (this.ship) this.ship.update(F.pos, this.turn, real);
    if (this.deep) this.deep.update(F.gy || 0);
    if (this.hall) this.hall.update(real);
    this.sun.position.set(this.focus.x - 17, 26, this.focus.z + 7);
    this.sun.target.position.copy(this.focus);
    if (this.hall) this.composer.render();
    else this.r.render(this.scene, this.cam);
  }
}
