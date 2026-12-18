// Walking and running, for anything on two legs. Distance drives the cycle, so planted feet never slide:
// land on the heel, hold still while the body passes over, roll off the toe, swing through, land ahead.
import { V3, clamp, wrap, yawDir } from './math.js';

const soft = t => t * t * (3 - 2 * t);
export class Gait {
  // stride(v): ground covered by one full cycle. plant(v): share of it each foot is down. lift(v): swing height.
  constructor(o, pos, yaw) {
    this.floor = 0; // the ground's height under the walker (only the deep room changes it)
    Object.assign(this, o);
    this.ph = 0;
    this.going = false;
    this.v = 0;
    this.feet = [1, -1].map(s => ({
      s,
      p: new V3(),
      from: new V3(),
      yaw,
      pitch: 0,
      down: true,
      tau: 1,
      done: false,
      air: false,
    }));
    this.place(pos, yaw, o.width, 0);
  }
  home(f, pos, yaw, width, split) {
    return pos
      .clone()
      .setY(this.floor)
      .addScaledVector(yawDir(yaw + Math.PI / 2), f.s * width)
      .addScaledVector(yawDir(yaw), f.s * split);
  }
  place(pos, yaw, width = this.width, split = 0) {
    for (const f of this.feet) {
      f.p.copy(this.home(f, pos, yaw, width, split));
      f.yaw = yaw;
      f.pitch = 0;
      f.down = f.done = true;
      f.air = false;
    }
    this.going = false;
  }
  get beta() {
    return this.plant(this.v);
  }
  get mid() {
    return Math.cos(4 * Math.PI * (this.ph - this.beta / 2)) * this.go;
  } // +1 as the body passes over a planted foot
  get side() {
    return Math.cos(2 * Math.PI * (this.ph - this.beta / 2)) * this.go;
  } // +1 over the left foot, -1 over the right
  get go() {
    return this.going ? Math.min(1, this.v / this.full) : 0;
  }

  step(dt, pos, vel, yaw, width, split, landed) {
    const raw = Math.hypot(vel.x, vel.z);
    this.v += (raw - this.v) * Math.min(1, dt * 14);
    const v = this.v,
      dir = raw > 0.05 ? new V3(vel.x / raw, 0, vel.z / raw) : yawDir(yaw),
      S = this.stride(v),
      B = this.plant(v),
      along = dir.dot(yawDir(yaw));
    if (!this.going && v > this.start) {
      this.going = true;
      const back = this.feet[0].p.clone().sub(this.feet[1].p).dot(dir) < 0 ? 0 : 1;
      this.ph = (B + (back ? 0.5 : 0)) % 1;
      for (const f of this.feet) f.done = false;
    } else if (this.going && v < this.start * 0.7) this.going = false;
    if (this.going) this.ph = (this.ph + (v * dt) / S) % 1;
    this.feet.forEach((f, i) => {
      const other = this.feet[1 - i],
        u = (this.ph + i * 0.5) % 1,
        home = this.home(f, pos, yaw, this.going ? this.narrow : width, this.going ? 0 : split),
        off = home.distanceTo(f.down ? f.p : home);
      if (u < B) f.done = false;
      if (f.down && (this.going ? (u >= B && !f.done) || off > this.reach : other.down && off > this.loose)) {
        f.down = false;
        f.tau = 0;
        f.from.copy(f.p);
        f.off = f.pitch;
        f.walk = this.going;
      }
      if (f.down) {
        // planted: only the heel moves
        const k = this.going ? u / B : 0.3;
        let want = 0;
        if (this.going && along > 0.2)
          want =
            k < 0.12
              ? -this.heel * (1 - k / 0.12) * this.go
              : k > 0.5
                ? this.toe * soft(clamp((k - 0.5) / 0.5, 0, 1)) * this.go * along
                : 0;
        f.pitch += (want - f.pitch) * Math.min(1, dt * 40);
        return;
      }
      f.tau = Math.min(1, f.tau + dt * (this.going ? Math.max(v / S / (1 - B), 0.6 / this.quick) : 1 / this.quick));
      const t = f.tau,
        to = this.going ? home.addScaledVector(dir, S * (B / 2 + (1 - t) * (1 - B))) : home,
        e = 0.45 * t + 0.55 * soft(t);
      f.p.lerpVectors(f.from, to, e);
      f.p.y = this.floor + Math.sin(Math.PI * Math.pow(t, 0.85)) * this.lift(this.going ? v : 0);
      f.yaw += wrap(yaw - f.yaw) * Math.min(1, dt * 14);
      const end = this.going && along > 0.2 ? -this.heel * this.go : 0;
      f.pitch = (f.off || 0) + (end - (f.off || 0)) * soft(clamp(t * 1.3, 0, 1));
      if (t >= 1) {
        f.down = true;
        f.done = true;
        f.p.y = this.floor;
        landed && landed(f);
      }
    });
  }
  // Where the ankle is: rolling onto the toe carries the heel up and forward, landing on the heel lifts the toe.
  ankle(f) {
    const a = f.p.clone(),
      p = f.pitch,
      L = p > 0 ? this.ball : this.back;
    a.y += this.sole * Math.cos(p) + Math.abs(Math.sin(p)) * L;
    return a.addScaledVector(yawDir(f.yaw), p > 0 ? L * (1 - Math.cos(p)) + this.sole * Math.sin(p) : 0);
  }
}
