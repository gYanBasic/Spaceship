// Drawing the deep room (src/deep.js): its solids as boxes, coloured by what they are, and everything more than a little
// above the fighter cut away, so the laps above never hide the lap you are on. A first pass in plain shapes; the room's
// real look waits for the visual-rules session.
import * as THREE from 'three';

const LOOK = {
  floor: { color: 0x7d8a86, edge: 0x5c6865 },
  ramp: { color: 0x6c7774, edge: 0x4b5553 },
  wall: { color: 0x3a4544, edge: 0x2b3534 },
  stone: { color: 0x9aa59f, edge: 0xbfa048 },
};
const CUT = 3.4; // metres above the fighter's ground where the room is cut away

export class DeepView {
  constructor(scene, solids, tones) {
    this.scene = scene;
    this.group = new THREE.Group();
    this.plane = new THREE.Plane(new THREE.Vector3(0, -1, 0), CUT);
    this.mats = [];
    const box = new THREE.BoxGeometry(1, 1, 1),
      byKind = new Map();
    for (const s of solids) (byKind.get(s.kind) || byKind.set(s.kind, []).get(s.kind)).push(s);
    const m4 = new THREE.Matrix4(),
      q = new THREE.Quaternion(),
      p = new THREE.Vector3(),
      sc = new THREE.Vector3(),
      col = new THREE.Color();
    for (const [kind, list] of byKind) {
      const look = LOOK[kind] || LOOK.floor,
        mat = new THREE.MeshToonMaterial({ color: 0xffffff, gradientMap: tones, side: THREE.DoubleSide });
      mat.clippingPlanes = [this.plane];
      this.mats.push(mat);
      const mesh = new THREE.InstancedMesh(box, mat, list.length);
      list.forEach((s, i) => {
        p.set(...s.c);
        q.set(...s.q);
        sc.set(s.h[0] * 2, s.h[1] * 2, s.h[2] * 2);
        m4.compose(p, q, sc);
        mesh.setMatrixAt(i, m4);
        // each lap of the ramp a shade apart, so the eye can count storeys; every eighth piece a darker band
        const lapShade = kind === 'ramp' ? 1 - Math.floor(-s.c[1] / 6) * 0.06 : 1;
        col.setHex(kind === 'ramp' && i % 8 === 0 ? look.edge : look.color).multiplyScalar(lapShade);
        mesh.setColorAt(i, col);
      });
      mesh.receiveShadow = true;
      mesh.castShadow = kind !== 'floor';
      this.group.add(mesh);
    }
    // a warm edge along the pit's rim on each lap: where the drop is
    const rim = new THREE.MeshBasicMaterial({ color: 0xbfa048 });
    rim.clippingPlanes = [this.plane];
    this.mats.push(rim);
    const rims = solids.filter(s => s.kind === 'ramp' || (s.kind === 'floor' && s.h[2] < 10)),
      rimMesh = new THREE.InstancedMesh(box, rim, rims.length);
    rims.forEach((s, i) => {
      // a piece's local +z points at the pit (see deep.js), so the rim sits on its top face at that edge
      q.set(...s.q);
      p.set(...s.c).add(new THREE.Vector3(0, s.h[1] + 0.02, s.h[2] - 0.12).applyQuaternion(q));
      sc.set(s.h[0] * 2, 0.05, 0.16);
      m4.compose(p, q, sc);
      rimMesh.setMatrixAt(i, m4);
    });
    this.group.add(rimMesh);
    scene.add(this.group);
  }
  // follow the fighter's ground: cut the room away above it
  update(gy) {
    this.plane.constant = gy + CUT;
  }
  dispose() {
    this.scene.remove(this.group);
    this.group.traverse(o => o.geometry && o.geometry.dispose());
    for (const m of this.mats) m.dispose();
  }
}
