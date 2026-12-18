// Drawing the ship's rooms: floors, walls, doors, machines and props, each room in the style of its kind of area
// (styles in data/rooms.json: floor colours and pattern, wall fittings, trim, wear, light tint). Same rules as the rest of
// the game: few flat colours, hard shadows, toon shading; never red with white (heat), cyan (shield) or violet (the giant).
// Cutaway: the camera looks in from one corner, high up. Every wall on the camera's side of the player's fighter, and the walls
// of the player's own room that face the camera, sink to a low stub, so walls never hide the fight. Locked doors are striped
// slabs that sink into the floor when they open.
import * as THREE from 'three';
import { machineGrid, CUBE_SCALE } from './machines.js';

const LOW = 0.45, // height of a cut-down wall
  SILL = 1.0, // glass walls: solid up to here
  DOOR_H = 3.6, // a shut door's height
  VOID = 0x1b2022, // outside the hull
  PLAIN = {
    floor: ['#555c5a', '#505755'],
    seam: '#3b4140',
    pattern: 'plates',
    plate: 2,
    wall: ['#5c6461', '#565e5b'],
    low: '#3f4644',
    trim: '#ad8c48',
    accent: '#67716d',
    mark: '#ad8c48',
    walls: 'ribs',
    wear: 0.2,
    light: '#ffffff',
  };
export const SHIP_SKY = 0x15191b;

// small fixed dice, so a room looks the same every time
const dice = seed => {
  let s = seed * 9301 + 49297;
  return () => {
    s = (s * 9301 + 49297) % 233280;
    return s / 233280;
  };
};

export class ShipView {
  constructor(scene, map, { floorMat, partMat, tones, partGeometry }) {
    this.scene = scene;
    this.map = map;
    this.group = new THREE.Group();
    scene.add(this.group);
    this.solid = new THREE.MeshToonMaterial({ vertexColors: true, gradientMap: tones });
    this.glassMat = new THREE.MeshBasicMaterial({
      color: 0xe8e5d8,
      transparent: true,
      opacity: 0.2,
      depthWrite: false,
    });
    this.look = r => {
      const s = (r && r.style) || PLAIN,
        light = new THREE.Color(s.light || '#ffffff');
      return { ...PLAIN, ...s, tint: c => new THREE.Color(c).multiply(light) };
    };
    this.makeFloor(floorMat);
    this.makeWalls();
    for (const m of [...map.machines.values(), ...map.props]) {
      const mesh = new THREE.Mesh(partGeometry(machineGrid(m.kind, m.size)), partMat);
      mesh.scale.setScalar(CUBE_SCALE);
      mesh.rotation.y = m.yaw;
      mesh.position.set(m.p.x, 0, m.p.z);
      mesh.castShadow = mesh.receiveShadow = true;
      this.group.add(mesh);
    }
  }
  dispose() {
    this.scene.remove(this.group);
    this.group.traverse(o => o.geometry && o.geometry.dispose());
  }

  // ---------------------------------------------------------------- floors
  makeFloor(mat) {
    const pos = [],
      nor = [],
      col = [],
      idx = [];
    let n = 0;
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
    const m = this.map,
      v = new THREE.Color(VOID);
    quad(m.gx - 40, m.gz - 40, m.gx + m.nx * m.cell + 40, m.gz + m.nz * m.cell + 40, 0, v);
    const Y = [0.004, 0.007, 0.01, 0.013]; // layers: base, seams, wear, markings
    for (const r of m.rooms) {
      const s = this.look(r),
        rnd = dice(r.i + 3),
        A = s.tint(s.floor[0]),
        B = s.tint(s.floor[1]),
        seam = s.tint(s.seam),
        mark = s.tint(s.mark),
        trim = s.tint(s.trim),
        P = s.plate,
        W = r.x1 - r.x0,
        D = r.z1 - r.z0;
      if (s.pattern === 'grates') {
        // dark gaps, light bars across, a solid frame every plate
        quad(r.x0, r.z0, r.x1, r.z1, Y[0], B);
        for (let z = r.z0 + 0.06; z < r.z1; z += 0.25) quad(r.x0, z, r.x1, Math.min(r.z1, z + 0.13), Y[1], A);
        for (let x = r.x0; x <= r.x1 + 0.01; x += P)
          quad(Math.max(r.x0, x - 0.1), r.z0, Math.min(r.x1, x + 0.1), r.z1, Y[2], A.clone().multiplyScalar(0.9));
        for (let z = r.z0; z <= r.z1 + 0.01; z += P)
          quad(r.x0, Math.max(r.z0, z - 0.1), r.x1, Math.min(r.z1, z + 0.1), Y[2], A.clone().multiplyScalar(0.9));
      } else {
        // plates or tiles: two tones (rough floors mix them at random), thin seams between
        for (let x = r.x0, i = 0; x < r.x1 - 0.01; x += P, i++)
          for (let z = r.z0, j = 0; z < r.z1 - 0.01; z += P, j++) {
            const c =
              s.pattern === 'rough'
                ? A.clone()
                    .lerp(B, rnd())
                    .multiplyScalar(0.92 + rnd() * 0.12)
                : ((i + j) % 2 ? A : B).clone().multiplyScalar(0.98 + rnd() * 0.04);
            quad(x, z, Math.min(r.x1, x + P), Math.min(r.z1, z + P), Y[0], c);
          }
        const sw = s.pattern === 'tiles' ? 0.03 : 0.06;
        for (let x = r.x0 + P; x < r.x1 - 0.01; x += P) quad(x - sw, r.z0, x + sw, r.z1, Y[1], seam);
        for (let z = r.z0 + P; z < r.z1 - 0.01; z += P) quad(r.x0, z - sw, r.x1, z + sw, Y[1], seam);
        if (s.pattern === 'plates')
          for (let x = r.x0 + P; x < r.x1 - 0.01; x += P)
            for (let z = r.z0 + P; z < r.z1 - 0.01; z += P) quad(x - 0.14, z - 0.14, x + 0.14, z + 0.14, Y[2], seam);
      }
      // wear: stains and scuffs, more the dirtier the area
      const stains = Math.round((s.wear * W * D) / 5);
      for (let k = 0; k < stains; k++) {
        const x = r.x0 + rnd() * W,
          z = r.z0 + rnd() * D,
          w = 0.4 + rnd() * 1.6,
          d = 0.4 + rnd() * 1.4,
          dark = A.clone().multiplyScalar(0.8 + rnd() * 0.08);
        quad(
          Math.max(r.x0, x - w / 2),
          Math.max(r.z0, z - d / 2),
          Math.min(r.x1, x + w / 2),
          Math.min(r.z1, z + d / 2),
          Y[2],
          dark,
        );
        if (rnd() < 0.5)
          quad(
            Math.max(r.x0, x - w / 5),
            Math.max(r.z0, z - d / 5),
            Math.min(r.x1, x + w / 5),
            Math.min(r.z1, z + d / 5),
            Y[3],
            dark.clone().multiplyScalar(0.88),
          );
        if (rnd() < s.wear) {
          const L = 1 + rnd() * 2.5,
            along = rnd() < 0.5;
          quad(
            Math.max(r.x0, x),
            Math.max(r.z0, z),
            Math.min(r.x1, x + (along ? L : 0.07)),
            Math.min(r.z1, z + (along ? 0.07 : L)),
            Y[3],
            A.clone().multiplyScalar(0.84),
          );
        }
      }
      // markings: a lane round the room a metre in, and a box round each machine (the orderly spaces only)
      if (s.pattern === 'tiles') {
        const e = 1,
          t = 0.12;
        quad(r.x0 + e, r.z0 + e, r.x1 - e, r.z0 + e + t, Y[3], mark);
        quad(r.x0 + e, r.z1 - e - t, r.x1 - e, r.z1 - e, Y[3], mark);
        quad(r.x0 + e, r.z0 + e, r.x0 + e + t, r.z1 - e, Y[3], mark);
        quad(r.x1 - e - t, r.z0 + e, r.x1 - e, r.z1 - e, Y[3], mark);
        for (const q of m.machines.values()) {
          if (q.room !== r.id) continue;
          const b = q.box,
            o = 0.45,
            u = 0.1;
          quad(b.x0 - o, b.z0 - o, b.x1 + o, b.z0 - o + u, Y[3], trim);
          quad(b.x0 - o, b.z1 + o - u, b.x1 + o, b.z1 + o, Y[3], trim);
          quad(b.x0 - o, b.z0 - o, b.x0 - o + u, b.z1 + o, Y[3], trim);
          quad(b.x1 + o - u, b.z0 - o, b.x1 + o, b.z1 + o, Y[3], trim);
        }
      }
    }
    // doorways: the floor of the room on one side, striped across in warning trim
    for (const d of m.doors) {
      const s = this.look(d.rooms[0]),
        [x0, z0, x1, z1] = d.rect,
        across = d.n.x !== 0; // the stripes run along the opening
      quad(x0, z0, x1, z1, Y[0], s.tint(s.floor[0]));
      const L = across ? z1 - z0 : x1 - x0;
      for (let k = 0, a = 0; a < L - 0.01; a += 0.4, k++)
        if (k % 2 === 0)
          if (across) quad(x0, z0 + a, x1, Math.min(z1, z0 + a + 0.4), Y[1], s.tint(s.trim));
          else quad(x0 + a, z0, Math.min(x1, x0 + a + 0.4), z1, Y[1], s.tint(s.trim));
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3));
    g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3));
    g.setIndex(idx);
    const mesh = new THREE.Mesh(g, mat);
    mesh.receiveShadow = true;
    this.group.add(mesh);
  }

  // ---------------------------------------------------------------- walls, fittings, glass, doors
  // Everything on a wall is a box tied to a panel; a panel's height (cut down or not) caps every box on it.
  makeWalls() {
    const m = this.map,
      boxes = (this.boxes = []),
      panes = (this.panes = []),
      panels = (this.panels = []);
    const add = (panel, b, color, list = boxes) => list.push({ panel, ...b, color: new THREE.Color(color) });
    // a doorway's two rooms, each with the way from that room toward the doorway
    const sided = (p, rooms, n) =>
      rooms.map(r => ({ room: r, nx: n.x * (r === rooms[0] ? 1 : -1), nz: n.z * (r === rooms[0] ? 1 : -1) }));
    for (const w of m.panels) {
      const p = { ...w, cur: w.h, glass: w.sides.some(s => s.room.glass) };
      panels.push(p);
      const main = w.sides.find(s => !s.room.glass) || w.sides[0],
        s = this.look(main && main.room),
        k = Math.round(w.x0 * 2 + w.z0 * 3) % 2 ? 0 : 1;
      add(p, { x0: w.x0, x1: w.x1, z0: w.z0, z1: w.z1, y0: 0, y1: p.glass ? SILL : Infinity }, s.tint(s.wall[k]));
      if (p.glass) {
        // see-through above the sill, with dark posts at each panel end
        const thin = (w.x1 - w.x0 < w.z1 - w.z0 ? 'x' : 'z') === 'x';
        add(
          p,
          thin
            ? { x0: w.x0 + 0.42, x1: w.x1 - 0.42, z0: w.z0, z1: w.z1, y0: SILL, y1: Infinity }
            : { x0: w.x0, x1: w.x1, z0: w.z0 + 0.42, z1: w.z1 - 0.42, y0: SILL, y1: Infinity },
          0xffffff,
          panes,
        );
        add(
          p,
          thin
            ? { x0: w.x0, x1: w.x1, z0: w.z0, z1: w.z0 + 0.12, y0: SILL, y1: Infinity }
            : { x0: w.x0, x1: w.x0 + 0.12, z0: w.z0, z1: w.z1, y0: SILL, y1: Infinity },
          s.tint(s.low),
        );
        continue;
      }
      for (const side of w.sides) {
        if (Math.abs(side.nx) < 0.9 && Math.abs(side.nz) < 0.9) continue; // corners get no fittings
        this.fit(p, side, this.look(side.room), add);
      }
    }
    // doors: frame posts in the trim colour, and for a locked door a striped slab
    for (const d of m.doors) {
      const [x0, z0, x1, z1] = d.rect,
        alongX = d.n.z !== 0,
        sides = sided(null, d.rooms, d.n),
        s = this.look(d.rooms[0]);
      for (const end of [0, 1]) {
        const e = alongX ? (end ? x1 : x0) : end ? z1 : z0,
          b = alongX
            ? { x0: end ? e : e - 0.3, x1: end ? e + 0.3 : e, z0: z0 - 0.12, z1: z1 + 0.12 }
            : { z0: end ? e : e - 0.3, z1: end ? e + 0.3 : e, x0: x0 - 0.12, x1: x1 + 0.12 },
          post = { ...b, h: Math.min(4.2, d.box.y1), cur: 4.2, sides };
        panels.push(post);
        add(post, { ...b, y0: 0, y1: Infinity }, s.tint(s.low));
        add(post, { ...b, y0: 0, y1: 0.5 }, s.tint(s.trim)); // a warning kick plate at the foot
        add(post, { ...b, y0: 3.9, y1: Infinity }, s.tint(s.trim));
      }
      if (!d.lock) continue;
      const slab = { x0, x1, z0, z1, h: DOOR_H, cur: DOOR_H, sides, door: d.id };
      panels.push(slab);
      const inset = alongX ? { z0: z0 + 0.3, z1: z1 - 0.3 } : { x0: x0 + 0.3, x1: x1 - 0.3 };
      add(slab, { x0, x1, z0, z1, ...inset, y0: 0, y1: Infinity }, 0x30363a);
      // bars across the opening, ivory on dark: shut, but not hot and not a shield
      const L = alongX ? x1 - x0 : z1 - z0;
      for (let a = 0.1; a < L - 0.1; a += 0.34) {
        const bar = alongX
          ? { x0: x0 + a, x1: x0 + a + 0.16, z0: z0 + 0.22, z1: z1 - 0.22 }
          : { z0: z0 + a, z1: z0 + a + 0.16, x0: x0 + 0.22, x1: x1 - 0.22 };
        add(slab, { ...bar, y0: 0.15, y1: Infinity }, 0xe3d9bc);
      }
      const lamp = alongX
        ? { x0: x0 + L / 2 - 0.2, x1: x0 + L / 2 + 0.2, z0: z0 + 0.12, z1: z1 - 0.12 }
        : { z0: z0 + L / 2 - 0.2, z1: z0 + L / 2 + 0.2, x0: x0 + 0.12, x1: x1 - 0.12 };
      add(slab, { ...lamp, y0: 2.2, y1: 2.6 }, 0xd8b45e);
    }
    const unit = new THREE.BoxGeometry(1, 1, 1),
      shade = [];
    // the top of every box darker: a cut-down wall shows its cut face
    const ny = unit.attributes.normal;
    for (let i = 0; i < ny.count; i++) {
      const k = ny.getY(i) > 0.5 ? 0.62 : 1;
      shade.push(k, k, k);
    }
    unit.setAttribute('color', new THREE.Float32BufferAttribute(shade, 3));
    this.walls = new THREE.InstancedMesh(unit, this.solid, boxes.length);
    this.walls.castShadow = this.walls.receiveShadow = true;
    this.walls.frustumCulled = false;
    boxes.forEach((b, i) => this.walls.setColorAt(i, b.color));
    this.glass = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), this.glassMat, Math.max(1, panes.length));
    this.glass.frustumCulled = false;
    this.glass.renderOrder = 3;
    this.group.add(this.walls, this.glass);
    this.placeBoxes();
  }
  // a wall's fittings on the side that faces one room, by that room's style
  fit(p, side, s, add) {
    const alongX = Math.abs(side.nz) > 0.9, // the panel runs along x, its face looks along z
      sg = alongX ? Math.sign(side.nz) : Math.sign(side.nx),
      face = alongX ? (sg > 0 ? p.z0 : p.z1) : sg > 0 ? p.x0 : p.x1,
      a0 = alongX ? p.x0 : p.z0,
      a1 = alongX ? p.x1 : p.z1,
      box = (t, y0, y1, f0 = a0, f1 = a1) => {
        const n0 = face - sg * t,
          lo = Math.min(n0, face),
          hi = Math.max(n0, face);
        return alongX ? { x0: f0, x1: f1, z0: lo, z1: hi, y0, y1 } : { z0: f0, z1: f1, x0: lo, x1: hi, y0, y1 };
      },
      T = c => s.tint(c),
      top = Infinity;
    if (s.walls === 'pipes') {
      // engineering: warning stripes along the foot, two thick pipe runs, a bracket at each panel
      for (let a = a0, k = Math.round(a0 / 0.4); a < a1 - 0.01; a += 0.4, k++)
        add(p, box(0.06, 0, 0.3, a, Math.min(a1, a + 0.4)), T(k % 2 ? s.trim : s.low));
      add(p, box(0.26, 1.0, 1.26), T(s.accent));
      add(p, box(0.26, 1.55, 1.81), T(s.accent));
      add(p, box(0.32, 0.9, 1.95, a0, a0 + 0.14), T(s.low));
      add(p, box(0.08, 3.2, 3.5), T(s.low));
    } else if (s.walls === 'panels') {
      // production: a clean skirting, one trim line, neat seams
      add(p, box(0.05, 0, 0.22), T(s.low));
      add(p, box(0.03, 1.05, 1.13), T(s.trim));
      add(p, box(0.04, 0, top, a0, a0 + 0.05), T(s.low));
    } else if (s.walls === 'trays') {
      // maintenance: bare struts, cable trays with the cables showing
      add(p, box(0.22, 0, top, a0, a0 + 0.14), T(s.low));
      add(p, box(0.45, 2.4, 2.56), T(s.accent));
      add(p, box(0.36, 2.56, 2.64), T('#2a2e30'));
      add(p, box(0.3, 1.4, 1.52), T(s.accent));
      add(p, box(0.24, 1.52, 1.58), T('#3a3226'));
    } else {
      // storage: heavy ribs and a grimy foot
      add(p, box(0.24, 0, top, a0, a0 + 0.3), T(s.low));
      add(p, box(0.04, 0, 0.55), T(s.low));
    }
  }
  // set every box's matrix from its panel's current height
  placeBoxes() {
    const M = new THREE.Matrix4(),
      Q = new THREE.Quaternion(),
      P = new THREE.Vector3(),
      S = new THREE.Vector3();
    const put = (mesh, list) => {
      list.forEach((b, i) => {
        const y1 = Math.min(b.y1, b.panel.cur),
          h = y1 - b.y0;
        if (h <= 0.01) S.set(0, 0, 0);
        else S.set(b.x1 - b.x0, h, b.z1 - b.z0);
        P.set((b.x0 + b.x1) / 2, b.y0 + Math.max(0, h) / 2, (b.z0 + b.z1) / 2);
        mesh.setMatrixAt(i, M.compose(P, Q, S));
      });
      mesh.count = list.length;
      mesh.instanceMatrix.needsUpdate = true;
    };
    put(this.walls, this.boxes);
    put(this.glass, this.panes);
  }

  // Each frame: which walls sink (the cutaway) and which doors are shut. me: the local fighter's position; turn: the camera's.
  update(me, turn, dt) {
    const cx = Math.sin(turn),
      cz = Math.cos(turn),
      here = this.map.nearRoom(me.x, me.z),
      k = Math.min(1, dt * 7);
    let moved = false;
    for (const p of this.panels) {
      const mx = (p.x0 + p.x1) / 2,
        mz = (p.z0 + p.z1) / 2,
        near = (mx - me.x) * cx + (mz - me.z) * cz > 0.6,
        own = p.sides.some(s => s.room.id === here.id && s.nx * cx + s.nz * cz > 0.3); // by id: every game has its own map
      let goal = p.door ? (this.map.doors.find(d => d.id === p.door).locked ? p.h : 0) : p.h;
      if (near || own) goal = Math.min(goal, LOW);
      if (p.first === undefined) {
        p.first = false;
        p.cur = goal;
        moved = true;
      }
      if (Math.abs(goal - p.cur) > 0.003) {
        p.cur += (goal - p.cur) * k;
        moved = true;
      } else if (p.cur !== goal) {
        p.cur = goal;
        moved = true;
      }
    }
    if (moved) this.placeBoxes();
  }
}
