// A test page for the systems overlay (bundled by film-overlay.mjs, never by build.mjs): the game as usual, with the
// overlay and the room lights wired in by hand. If the simulation has no systems of its own yet, the page gives it one
// and steps it here. window.__ov: { ov, on, fresh() }.
import '../../src/main.js';
import { Overlay } from '../../src/overlay.js';
import { Systems } from '../../src/systems.js';

const wire = () => {
  const d = window.__demo;
  if (!d) {
    setTimeout(wire, 50);
    return;
  }
  const view = d.view,
    ov = new Overlay(view.scene, view.cam),
    draw = view.draw.bind(view),
    t = {
      ov,
      on: true,
      mine: null,
      // the systems graph for the next scene: the simulation's own (a reset makes a new one), or one of ours
      fresh() {
        if (!d.sim.systems && d.sim.map) d.sim.systems = t.mine = new Systems();
        return d.sim.systems;
      },
    };
  window.__ov = t;
  view.draw = (sim, a, dt, real) => {
    if (sim.map && !sim.systems) t.fresh();
    if (sim.systems && sim.systems === t.mine) sim.systems.step(dt);
    if (view.ship) view.ship.light(sim.systems, real);
    ov.draw(sim, real, t.on);
    draw(sim, a, dt, real);
  };
};
wire();
