// One player's wishes for this moment, turned into orders for their fighter. The page uses this when it plays alone,
// and the host uses it for every player in a shared game, so both make exactly the same decisions.
export const HIP = { gun: true, mines: true }, // held at the hip: no block, no leap
  Q = { sword: 'thrust', mallet: 'slam' }; // what Q does with each weapon; a missing one does nothing

export class Driver {
  constructor() {
    this.wantBash = false; // a bash or loaded blow asked for, waiting for the fighter to be ready
    this.rmb = false;
  }
  // A key or button pressed once: attack | q | bash | dodge, and whether the right button is down. The fighter must already be bound (sim.bind).
  press(sim, k, rmb = this.rmb) {
    const F = sim.F;
    if (k === 'bash') this.wantBash = F.arm !== 'mines';
    if (k === 'attack') this.wantBash = rmb && F.arm === 'sword';
    const skill = k === 'q' ? Q[F.arm] : k;
    if (skill) sim.use(skill);
  }
  // What is held down this moment. o: { wish, aim, on, at, mark, hover, rmb, lmb, held }
  //   wish: where to walk; aim: where the mouse meets the floor; on: the part the next blow goes for;
  //   at: the exact point under the mouse on what it hovers; mark: the part to keep in mind; held: E (or both buttons with the sword)
  steer(sim, o) {
    const F = sim.F,
      aim = o.aim.clone();
    this.rmb = o.rmb;
    if (o.on) aim.copy(F.arm === 'gun' ? o.at || aim : sim.spotOn(o.on));
    sim.steer(o.wish, aim, o.rmb, o.held, o.mark, HIP[F.arm] && o.hover && o.at ? o.at.clone() : null);
    if (o.held && this.wantBash && !F.queued) {
      if (F.mode === 'guard') sim.use('bash');
      if (F.mode === 'brace' || F.mode === 'charge') this.wantBash = false;
    } else if (!o.held) this.wantBash = false;
    if (o.lmb && !o.rmb && !F.queued && (F.mode === 'recover' || (HIP[F.arm] && F.mode === 'guard'))) sim.use('attack');
  }
}
