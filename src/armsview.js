// How the mallet, the gun, its light and the killing blows look. Steel is solid; laser light is heat: red with a white core. Cyan is the shield only.
import * as THREE from 'three';
import { ARMS } from './arms.js';
import { MINE } from './mines.js';
import { NOISE, FIRE, TAIL } from './plasma.js';
import { aimQ, yawDir, UP } from './math.js';
const C = {
  steel: 0xc3cbd6,
  dark: 0x77808f,
  ink: 0x20222e,
  ink2: 0x343848,
  bone: 0xf3e9d2,
  bone2: 0xcdbf9f,
  laser: 0xff2a1a,
  core: 0xfffaf8,
  shield: 0x49d8f5,
  ice: 0xf2ffff,
};
const toon = (color, glow) => new THREE.MeshToonMaterial({ color, ...(glow ? { emissive: glow } : {}) }),
  cyl = (a, b, h, n) => new THREE.CylinderGeometry(a, b, h, n).rotateX(Math.PI / 2);
// A box with its corners cut off: sides is the outline in x y, drawn out along z.
const bar = (w, h, l, cut) => {
  const s = new THREE.Shape(),
    x = w / 2,
    y = h / 2;
  s.moveTo(-x + cut, -y);
  s.lineTo(x - cut, -y);
  s.lineTo(x, -y + cut);
  s.lineTo(x, y - cut);
  s.lineTo(x - cut, y);
  s.lineTo(-x + cut, y);
  s.lineTo(-x, y - cut);
  s.lineTo(-x, -y + cut);
  const g = new THREE.ExtrudeGeometry(s, { depth: l, bevelEnabled: false });
  g.translate(0, 0, -l / 2);
  return g;
};

export class Arms {
  constructor(scene) {
    this.scene = scene;
    const add = (g, geo, color, x = 0, y = 0, z = 0, glow) => {
      const m = new THREE.Mesh(geo, toon(color, glow));
      m.position.set(x, y, z);
      m.castShadow = true;
      g.add(m);
      return m;
    };
    // mallet: a long dark haft and one big eight-sided steel head, bound in bone
    const M = (this.mallet = new THREE.Group()),
      h = ARMS.mallet.head;
    add(M, cyl(0.036, 0.042, 1.62, 6), C.ink, 0, 0, -0.16);
    for (const z of [-0.84, -0.4]) add(M, cyl(0.052, 0.052, 0.24, 6), C.bone2, 0, 0, z);
    add(M, cyl(0.062, 0.05, 0.09, 6), C.dark, 0, 0, -1.0);
    const head = (this.head = new THREE.Group());
    head.position.z = h;
    M.add(head);
    const lie = g => g.rotateY(Math.PI / 2);
    add(head, lie(bar(0.4, 0.4, 0.5, 0.11)), C.dark);
    for (const s of [-1, 1]) {
      add(head, lie(bar(0.48, 0.48, 0.12, 0.13)), C.steel, s * 0.3);
      add(head, lie(bar(0.43, 0.43, 0.05, 0.12)), C.bone, s * 0.215);
    }
    add(head, bar(0.15, 0.15, 0.56, 0.04), C.ink2);
    this.glow = add(head, lie(bar(0.425, 0.425, 0.09, 0.115)), C.laser, 0, 0, 0, C.laser);
    // gun: heavy stock, boxed body, a long barrel in a cage with the light showing through
    const G = (this.gun = new THREE.Group());
    add(G, bar(0.17, 0.24, 0.66, 0.05), C.bone, 0, 0.02, -0.02);
    add(G, bar(0.19, 0.12, 0.5, 0.03), C.ink, 0, -0.09, 0.02);
    add(G, bar(0.11, 0.2, 0.3, 0.03), C.ink2, 0, -0.04, -0.48);
    add(G, bar(0.13, 0.25, 0.07, 0.03), C.bone2, 0, -0.04, -0.64);
    add(G, bar(0.07, 0.07, 0.5, 0.02), C.ink, 0, 0.2, 0.0);
    add(G, bar(0.09, 0.1, 0.18, 0.03), C.dark, 0, 0.25, 0.06);
    add(G, cyl(0.048, 0.048, 0.62, 8), C.steel, 0, 0.02, 0.6);
    for (const z of [0.4, 0.56, 0.72]) add(G, cyl(0.1, 0.1, 0.06, 8), C.ink2, 0, 0.02, z);
    add(G, cyl(0.12, 0.085, 0.14, 8), C.dark, 0, 0.02, 0.9);
    add(G, bar(0.06, 0.2, 0.08, 0.02), C.ink, 0, -0.2, -0.36);
    add(G, bar(0.06, 0.2, 0.08, 0.02), C.ink, 0, -0.17, 0.2);
    this.cells = [-0.17, -0.03, 0.11].map(z => add(G, bar(0.185, 0.1, 0.09, 0.03), C.laser, 0, 0.05, z, C.laser));
    G.scale.set(1.75, 1.6, 1.22); // mine launcher: a stubby wide barrel over a revolving drum of mines, bone stock
    const L = (this.launcher = new THREE.Group());
    add(L, bar(0.16, 0.2, 0.5, 0.05), C.bone, 0, 0, -0.18);
    add(L, bar(0.11, 0.2, 0.08, 0.03), C.bone2, 0, -0.03, -0.46);
    add(L, bar(0.06, 0.18, 0.08, 0.02), C.ink, 0, -0.17, -0.2);
    add(L, cyl(0.15, 0.15, 0.22, 6), C.ink2, 0, 0.02, 0.06);
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2;
      add(L, cyl(0.045, 0.045, 0.23, 6), C.dark, Math.cos(a) * 0.1, 0.02 + Math.sin(a) * 0.1, 0.06);
    }
    add(L, cyl(0.105, 0.115, 0.5, 8), C.steel, 0, 0.06, 0.4);
    add(L, cyl(0.125, 0.125, 0.07, 8), C.ink, 0, 0.06, 0.62);
    this.lip = add(L, cyl(0.127, 0.127, 0.025, 8), C.laser, 0, 0.06, 0.58, C.laser);
    L.scale.set(1.3, 1.3, 1.25);
    for (const g of [M, G, L]) {
      g.visible = false;
      scene.add(g);
    }
    this.roll = 0;
    // a sticky mine: a dark puck on four claws, bone band, one light that blinks faster as it is about to go
    this.mines = Array.from({ length: 12 }, () => {
      const g = new THREE.Group();
      add(g, cyl(0.11, 0.12, 0.07, 8), C.ink2, 0, 0, 0.035);
      add(g, cyl(0.122, 0.122, 0.025, 8), C.bone2, 0, 0, 0.03);
      add(g, cyl(0.05, 0.06, 0.03, 8), C.dark, 0, 0, 0.08);
      for (let i = 0; i < 4; i++) {
        const a = (i / 4) * Math.PI * 2 + 0.78,
          c = add(g, bar(0.025, 0.025, 0.09, 0.005), C.ink, Math.cos(a) * 0.12, Math.sin(a) * 0.12, 0.0);
        c.rotation.set(Math.sin(a) * 0.9, -Math.cos(a) * 0.9, 0);
      }
      g.userData.light = add(g, cyl(0.03, 0.03, 0.03, 6), C.laser, 0, 0, 0.1, C.laser);
      g.visible = false;
      scene.add(g);
      return g;
    });
    this.blasts = [];
    // laser light: a hard white core in a flat red shell
    const light = (r, color, op) =>
      new THREE.Mesh(
        cyl(r, r, 1, 8),
        new THREE.MeshBasicMaterial({ color, transparent: true, opacity: op, depthWrite: false }),
      );
    this.pool = Array.from({ length: 16 }, () => {
      const g = new THREE.Group(),
        a = light(0.05, C.core, 1),
        b = light(0.1, C.laser, 0.55);
      b.scale.z = 1.12;
      b.renderOrder = 4;
      a.renderOrder = 5;
      g.add(a, b);
      g.visible = false;
      g.children.forEach(m => {
        m.frustumCulled = false;
      });
      scene.add(g);
      return g;
    });
    const B = (this.beam = new THREE.Group());
    this.core = light(1, C.core, 1);
    this.shell = light(1, C.laser, 0.5);
    this.shell.renderOrder = 4;
    this.core.renderOrder = 5;
    this.ball = new THREE.Mesh(new THREE.IcosahedronGeometry(1, 1), new THREE.MeshBasicMaterial({ color: C.core }));
    B.add(this.core, this.shell);
    for (const m of B.children) m.frustumCulled = false;
    B.visible = false;
    this.ball.visible = false;
    scene.add(B, this.ball);
    // pale smear behind the mallet head
    this.N = 26;
    const r = (this.ribbon = new THREE.BufferGeometry()),
      idx = [];
    r.setAttribute('position', new THREE.BufferAttribute(new Float32Array(this.N * 6), 3));
    for (let i = 0; i + 1 < this.N; i++) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    r.setIndex(idx);
    this.smear = new THREE.Mesh(
      r,
      new THREE.MeshBasicMaterial({
        color: 0xfffaf0,
        transparent: true,
        opacity: 0.42,
        side: THREE.DoubleSide,
        depthWrite: false,
      }),
    );
    this.smear.frustumCulled = false;
    this.smear.renderOrder = 2;
    scene.add(this.smear);
    this.trail = [];
    this.arcs = [];
  }
  clear() {
    for (const b of this.blasts) for (const m of b.m) this.scene.remove(m);
    this.blasts.length = 0;
    this.trail.length = 0;
    for (const a of this.arcs) this.scene.remove(a.m);
    this.arcs.length = 0;
  }

  draw(sim, a, dt, now, fx) {
    const S = sim.S,
      F = sim.F,
      V3 = THREE.Vector3,
      p = new V3().lerpVectors(S.pp, S.p, a),
      q = new THREE.Quaternion().slerpQuaternions(S.pq, S.q, a),
      d = new V3(0, 0, 1).applyQuaternion(q),
      M = this.mallet,
      G = this.gun,
      Lc = this.launcher;
    M.visible = F.arm === 'mallet';
    G.visible = F.arm === 'gun';
    Lc.visible = F.arm === 'mines';
    if (Lc.visible) {
      Lc.position.copy(p);
      Lc.quaternion.copy(aimQ(d, UP));
      this.lip.material.emissiveIntensity = F.mode === 'fire' ? 1.6 : 0.6;
    }
    if (M.visible) {
      // the striking face leads the way the head is travelling
      const flat = ['windup', 'swing', 'charge', 'recover'].includes(F.mode) && !F.over ? 1 : 0;
      this.roll += (flat - this.roll) * Math.min(1, dt * 14);
      M.position.copy(p);
      const side = new V3().crossVectors(UP, d);
      if (side.lengthSq() < 0.02) side.copy(yawDir(F.facing + Math.PI / 2));
      M.quaternion.copy(aimQ(d, Math.abs(d.y) > 0.98 ? yawDir(F.facing + Math.PI) : UP));
      this.head.rotation.z = ((1 - this.roll) * Math.PI) / 2;
      const load = F.mode === 'charge' || F.mode === 'swing' || F.mode === 'leap' ? F.load : 0,
        on = load >= 1 ? 0.75 + 0.25 * Math.sin(now * 40) : load;
      this.glow.visible = on > 0.02;
      this.glow.scale.set(0.4 + on * 1.5, 1.01 + on * 0.05, 1.01 + on * 0.05);
    }
    if (dt > 0) {
      if (M.visible && sim.striking())
        this.trail.unshift({ a: p.clone().addScaledVector(d, 0.45), b: p.clone().addScaledVector(d, 0.98), t: now });
      while (this.trail.length > this.N || (this.trail.length && now - this.trail.at(-1).t > 0.13)) this.trail.pop();
    }
    const P = this.ribbon.attributes.position;
    this.trail.forEach((s, i) => {
      const k = (now - s.t) / 0.13,
        m = s.a.clone().lerp(s.b, 0.5),
        x = s.a.clone().lerp(m, k),
        y = s.b.clone().lerp(m, k);
      P.setXYZ(i * 2, x.x, x.y, x.z);
      P.setXYZ(i * 2 + 1, y.x, y.y, y.z);
    });
    this.ribbon.setDrawRange(0, Math.max(0, this.trail.length - 1) * 6);
    P.needsUpdate = true;
    const load = F.mode === 'charge' && G.visible ? F.load : 0,
      beam = F.mode === 'beam' && F.beam && F.beam.b;
    if (G.visible) {
      G.position.copy(p);
      G.quaternion.copy(aimQ(d, UP));
      this.cells.forEach((c, i) => {
        const lit =
          beam || F.mode !== 'charge' ? 1 : F.load * 3 > i ? (F.load >= 1 ? 0.7 + 0.3 * Math.sin(now * 45) : 1) : 0.12;
        c.material.emissiveIntensity = lit;
        c.material.color.setHex(lit < 0.3 ? C.ink2 : C.laser);
      });
    }
    const mz = p.clone().addScaledVector(d, ARMS.gun.muzzle);
    this.ball.visible = load > 0.03 || !!beam;
    if (this.ball.visible) {
      this.ball.position.copy(mz);
      this.ball.scale.setScalar(
        beam ? F.beam.r * 1.25 : 0.04 + load * 0.13 + (load >= 1 ? Math.sin(now * 50) * 0.02 : 0),
      );
      if (load && Math.random() < dt * 40) {
        const o = new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5).setLength(0.7);
        fx.spark(mz.clone().add(o), o.multiplyScalar(-4), C.laser);
      }
    }
    this.beam.visible = !!beam;
    if (beam) {
      const dir = F.beam.b.clone().sub(mz),
        L = dir.length(),
        w = 1 + 0.1 * Math.sin(now * 70);
      this.beam.position.copy(mz).addScaledVector(dir, 0.5);
      this.beam.quaternion.setFromUnitVectors(new V3(0, 0, 1), dir.normalize());
      const t = Math.min(1, F.t / 0.06),
        r = F.beam.r * t;
      this.core.scale.set(r * 0.55 * w, r * 0.55 * w, L);
      this.shell.scale.set(r * 1.15 * w, r * 1.15 * w, L);
    }
    this.pool.forEach((g, i) => {
      const b = sim.bolts[i];
      g.visible = !!b;
      if (!b) return;
      const dir = b.v.clone().normalize();
      g.position.lerpVectors(b.pp || b.p, b.p, a);
      const len = Math.min(1.15, b.t * 42 + 0.15);
      g.position.addScaledVector(dir, -len / 2);
      g.quaternion.setFromUnitVectors(new V3(0, 0, 1), dir);
      g.scale.set(1, 1, len);
    });
    this.mines.forEach((g, i) => {
      const m = sim.mines[i];
      g.visible = !!m;
      if (!m) return;
      g.position.lerpVectors(m.pp, m.p, a);
      if (m.n) g.quaternion.setFromUnitVectors(new V3(0, 0, 1), m.n);
      else g.quaternion.setFromEuler(new THREE.Euler(m.t * 9, m.t * 4, 0));
      const stuck = m.part || m.ground,
        left = Math.max(0, m.fuse),
        on = !stuck || Math.sin(now * (9 + (MINE.fuse - left) * 34)) > 0,
        l = g.userData.light;
      l.material.color.setHex(on && left < 0.4 && stuck ? C.core : C.laser);
      l.material.emissive.setHex(on ? (left < 0.4 && stuck ? C.core : C.laser) : 0x000000);
      l.scale.setScalar(on ? 1.3 : 0.8);
    });
    this.blasts = this.blasts.filter(b => {
      b.t += dt;
      const t = b.t,
        [fire, ring, shell] = b.m,
        r = Math.min(MINE.R, t * MINE.wave);
      if (t > 0.6) {
        for (const m of b.m) {
          this.scene.remove(m);
          m.geometry.dispose();
          m.material.dispose();
        }
        return false;
      }
      fire.scale.setScalar(0.3 + 0.62 * Math.sqrt(Math.min(1, t / 0.1)) + t * 0.4);
      fire.material.uniforms.k.value = Math.min(1, t / 0.45);
      fire.material.uniforms.t.value = now;
      fire.visible = t < 0.45;
      ring.scale.setScalar(Math.max(0.05, r));
      ring.material.opacity = Math.max(0, 0.85 * (1 - Math.max(0, t - MINE.R / MINE.wave) * 3));
      shell.scale.setScalar(Math.max(0.05, r));
      shell.material.opacity = r < MINE.R ? 0.1 * (1 - r / MINE.R) : 0;
      return true;
    });
    this.arcs = this.arcs.filter(x => {
      x.t += dt;
      const k = x.t / x.life;
      if (k >= 1) {
        this.scene.remove(x.m);
        x.m.geometry.dispose();
        x.m.material.dispose();
        return false;
      }
      x.m.material.uniforms.k.value = k;
      x.m.material.uniforms.t.value = now;
      return true;
    });
  }

  react(e, fx, view) {
    const V3 = THREE.Vector3,
      R = k => (Math.random() - 0.5) * k,
      N = (x, y, z) => new V3(x, y, z),
      kick = k => {
        view.shake = Math.max(view.shake, k);
      };
    if (e.type === 'shot') {
      fx.ring(e.p.clone(), e.d, 0.34, C.laser);
      for (let i = 0; i < 5; i++)
        fx.spark(
          e.p,
          e.d
            .clone()
            .multiplyScalar(8)
            .add(N(R(6), R(6) + 1, R(6))),
          C.laser,
        );
      kick(0.05);
    }
    if (e.type === 'beam') kick(0.2);
    if (e.type === 'burn') {
      for (let i = 0; i < 5; i++)
        fx.spark(
          e.p,
          e.n
            .clone()
            .multiplyScalar(6)
            .add(N(R(13), R(11) + 3, R(13))),
          i % 2 ? C.laser : undefined,
        );
      fx.puff(e.p, 0.4, 0.14);
      kick(0.07);
    }
    if (e.type === 'scorch') {
      fx.puff(e.p, e.ground ? 0.3 : 0.42, 0.16);
      fx.ring(e.p, e.n, 0.4, C.laser);
      for (let i = 0; i < 8; i++)
        fx.spark(
          e.p,
          e.n
            .clone()
            .multiplyScalar(5)
            .add(N(R(10), R(9) + 3, R(10))),
          i % 3 ? undefined : C.laser,
        );
      kick(0.06);
    }
    if (e.type === 'pound') {
      fx.ring(e.p, e.dir, 0.7 + e.power * 0.7, 0xfffaf0);
      if (e.power > 1.6) fx.ring(e.p, e.dir, 1 + e.power, C.laser);
      view.dust(e.p, 14, 6);
      kick(0.2 + e.power * 0.12);
    }
    if (e.type === 'solid') {
      view.shield.ripple();
      fx.ring(e.p, e.n, 1.7, C.ice);
      fx.ring(e.p, e.n, 1.1, C.shield);
      for (let i = 0; i < 18; i++)
        fx.spark(
          e.p,
          e.n
            .clone()
            .multiplyScalar(7)
            .add(N(R(13), R(11) + 2, R(13))),
          C.shield,
        );
      kick(0.2);
    }
    if (e.type === 'broken') {
      for (let i = 0; i < 10; i++) fx.spark(e.p, N(R(9), R(7) + 3, R(9)), C.shield);
      kick(0.14);
    }
    if (e.type === 'chips') view.chips(e.pts, e.dir, e.s, e.rust);
    if (e.type === 'equip') fx.ring(e.p, UP, 0.8, 0xf3e9d2);
    if (e.type === 'lob') {
      fx.ring(e.p, e.d, 0.4, 0xfffaf0);
      fx.puff(e.p, 0.35, 0.2);
      kick(0.06);
    }
    if (e.type === 'stick') {
      fx.ring(e.p, e.n, 0.3, C.laser);
      for (let i = 0; i < 4; i++)
        fx.spark(
          e.p,
          e.n
            .clone()
            .multiplyScalar(3)
            .add(N(R(4), R(4) + 1, R(4))),
          C.laser,
        );
    }
    if (e.type === 'trigger') fx.ring(e.p, UP, 0.6, C.laser);
    if (e.type === 'blast') {
      // white-hot in the middle, red outside, and a pale shockwave running out along the ground and through the air at the speed the physics uses
      const ball = (color, op) => {
        const m = new THREE.Mesh(
          new THREE.IcosahedronGeometry(1, 2),
          new THREE.MeshBasicMaterial({ color, transparent: true, opacity: op, depthWrite: false }),
        );
        m.position.copy(e.p);
        m.renderOrder = 6;
        m.frustumCulled = false;
        this.scene.add(m);
        return m;
      };
      const fire = new THREE.Mesh(
        new THREE.IcosahedronGeometry(1, 3),
        new THREE.ShaderMaterial({
          uniforms: { k: { value: 0 }, t: { value: 0 }, seed: { value: Math.random() * 40 } },
          vertexShader: `varying vec3 vN, vP; void main() { vP = position; vN = normalize(normalMatrix * normal); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
          fragmentShader: `${NOISE}${FIRE} varying vec3 vN, vP; uniform float k, t, seed; void main() { float face = abs(normalize(vN).z), n = fbm(vP.xy * 2.6 + vP.z * 1.7 + seed + t * 2.5), f = 0.22 + face * 0.62 + (n - 0.5) * (0.45 + k * 0.5) - k * 0.8; gl_FragColor = fire(f); ${TAIL} }`,
        }),
      );
      fire.position.copy(e.p);
      fire.renderOrder = 6;
      fire.frustumCulled = false;
      this.scene.add(fire);
      const shell = ball(0xfffaf0, 0.1),
        ring = new THREE.Mesh(
          new THREE.RingGeometry(0.92, 1, 64),
          new THREE.MeshBasicMaterial({
            color: 0xfffaf0,
            side: THREE.DoubleSide,
            transparent: true,
            depthWrite: false,
          }),
        );
      shell.renderOrder = 4;
      shell.material.side = THREE.DoubleSide;
      ring.position.copy(e.p).setY(Math.min(e.p.y, 0.06) + 0.02);
      ring.quaternion.setFromUnitVectors(new V3(0, 0, 1), UP);
      ring.renderOrder = 5;
      ring.frustumCulled = false;
      this.scene.add(ring);
      this.blasts.push({ t: 0, m: [fire, ring, shell] });
      for (let i = 0; i < 34; i++) {
        const v = N(R(2), R(2) + 0.45, R(2))
          .normalize()
          .multiplyScalar(7 + Math.random() * 12);
        fx.spark(e.p, v, i % 3 === 0 ? C.core : i % 3 === 1 ? C.laser : 0xb80d08);
      }
      if (e.p.y < 1.2) view.dust(e.p.clone().setY(0), 26, 10);
      const near = view.cam ? Math.max(0, 1 - view.focus.distanceTo(e.p) / 14) : 0.5;
      kick(0.25 + 0.35 * near);
    }
    if (e.type === 'zdie') {
      kick(0.14);
      if (e.kind === 'cut') this.arc(e, 0.3);
      else if (e.kind === 'blunt') {
        fx.ring(e.at, e.dir, 1.1, 0xfffaf0);
        view.dust(e.at, 18, 6);
      } else {
        fx.ring(e.at, e.dir, 0.45, C.laser);
        fx.ring(e.at.clone().addScaledVector(e.dir, 0.5), e.dir, 0.3, C.core);
        for (let i = 0; i < 14; i++)
          fx.spark(
            e.at,
            e.dir
              .clone()
              .multiplyScalar(9 + Math.random() * 8)
              .add(N(R(6), R(6) + 2, R(6))),
          );
      }
    } // a robot's end, the same three ways as the giant's, smaller
    if (e.type === 'finish') {
      kick(0.6);
      if (e.kind === 'cut') this.arc(e);
      if (e.kind === 'blunt') {
        for (let i = 0; i < 3; i++) fx.ring(e.p, i ? UP : e.dir, e.R * (1.4 + i * 0.9), 0xfffaf0);
        view.dust(e.p, 60, 14);
      }
      if (e.kind === 'pierce') {
        for (let i = 0; i < 4; i++)
          fx.ring(e.p.clone().addScaledVector(e.dir, i * 0.8), e.dir, 0.9 + i * 0.45, i % 2 ? C.core : C.laser);
        for (let i = 0; i < 50; i++)
          fx.spark(
            e.p.clone().addScaledVector(e.dir, 2),
            e.dir
              .clone()
              .multiplyScalar(12 + Math.random() * 12)
              .add(N(R(9), R(9) + 2, R(9))),
          );
        fx.puff(e.p, 1.5, 0.3);
      }
    }
  }
  arc(e, life = 0.42) {
    // the cut itself: a blade of fire swept across the whole plane
    const n = 40,
      pos = [],
      uv = [],
      idx = [],
      span = 1.35,
      way = e.way || e.dir;
    for (let i = 0; i <= n; i++)
      for (const r of [1.1, e.R]) {
        const u = i / n,
          th = (u * 2 - 1) * span * way,
          reach = r > 2 ? r * (1 - 0.35 * Math.abs(u * 2 - 1) ** 2) : r,
          v = e.p
            .clone()
            .addScaledVector(e.e, Math.cos(th) * reach)
            .addScaledVector(e.side, Math.sin(th) * reach);
        pos.push(v.x, v.y, v.z);
        uv.push(u, r > 2 ? 1 : 0);
      }
    for (let i = 0; i < n; i++) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    const m = new THREE.Mesh(
      g,
      new THREE.ShaderMaterial({
        transparent: true,
        depthWrite: false,
        side: THREE.DoubleSide,
        uniforms: { k: { value: 0 }, t: { value: 0 } },
        vertexShader: `varying vec2 u; void main() { u = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
        fragmentShader: `${NOISE}${FIRE} varying vec2 u; uniform float k, t; void main() { float head = k * 2.6, lag = head - u.x; if (lag < 0.0) discard; float n = fbm(vec2(u.x * 7.0, u.y * 4.0 - t * 2.0)), edge = smoothstep(0.35, 1.0, u.y), f = (0.25 + edge * 0.95) * (1.0 - lag * 0.62) + (n - 0.5) * (0.4 + lag * 0.6); gl_FragColor = fire(f * (1.0 - smoothstep(0.6, 1.0, k) * 0.9)); ${TAIL} }`,
      }),
    );
    m.frustumCulled = false;
    m.renderOrder = 5;
    this.scene.add(m);
    this.arcs.push({ m, t: 0, life });
  }
}
