import { V3, Q4 } from './math.js';
export const DT = 1 / 120;
export const GROUP = { ground: 1, fighter: 2, limb: 4, monster: 8, debris: 16, rag: 32, mob: 64 };
export const groups = (me, hits) => (me << 16) | hits;
let nextId = 1;
export class Part {
  // one rigid piece made of cubes
  constructor(grid, owner, role) {
    this.id = nextId++;
    this.grid = grid;
    this.owner = owner;
    this.role = role;
    this.on = true;
    this.p = new V3();
    this.q = new Q4();
    this.pp = new V3();
    this.pq = new Q4();
    this.rb = null;
    this.version = 0;
    this.start = grid.count;
    this.refresh();
  }
  refresh() {
    const b = (this.b = this.grid.bounds());
    this.rad = Math.hypot(...b.half) + Math.hypot(...b.mid);
    this.version++;
  }
  place(p, q) {
    this.p.copy(p);
    this.q.copy(q);
  }
  save() {
    this.pp.copy(this.p);
    this.pq.copy(this.q);
  }
  world(v) {
    return v.applyQuaternion(this.q).add(this.p);
  }
}
