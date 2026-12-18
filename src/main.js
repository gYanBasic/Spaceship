import * as THREE from 'three';
import { Sim, ready, DT, DEFAULTS } from './sim.js';
import { View } from './view.js';
import { Sound } from './sound.js';
import { Driver, HIP, Q } from './drive.js';
import { Mirror } from './net.js';
import { FLOWS, SHIELD_COLOR } from './overlay.js';

// Served by the host (tools/host.mjs), the page joins a shared game: the host runs the fight and this page only shows it.
const NET = !!window.VC_NET;

const $ = s => document.querySelector(s),
  pct = v => Math.round(v * 100) + '%';
const SLIDERS = [
  ['force', 'Slam and bash power', 0.1, 2.5, 0.1, pct],
  ['heat', 'Blade heat', 0, 2, 0.05, pct],
  ['swordMass', 'Sword weight', 3, 16, 0.5, v => v + ' kg', true],
  ['footing', 'Footing', 0.2, 2, 0.05, pct],
  ['reaction', 'Reaction time', 0, 0.8, 0.01, v => Math.round(v * 1000) + ' ms'],
  ['mobs', 'Small robots', 0, 16, 1, v => String(v)],
  ['life', 'Monster health', 0.1, 5, 0.1, pct, true],
  ['speed', 'Monster speed', 0.5, 1.5, 0.05, pct],
  ['limbMass', 'Monster limb weight', 0.4, 4, 0.1, pct, true],
  ['toughness', 'Monster armour', 0.3, 4, 0.1, pct],
  ['poise', 'Monster balance', 0.3, 3, 0.1, pct],
];
const FOES = [
  ['any', 'Anything'],
  ['tail', 'Tail'],
  ['claw', 'Claw'],
  ['wing', 'Wing'],
  ['leg', 'Raised leg'],
  ['none', 'Nothing'],
];
const SKILLS = [
    ['attack', 'LMB'],
    ['block', 'RMB'],
    ['q', 'Q'],
    ['bash', 'E'],
    ['jump', 'Space'],
    ['dodge', 'C'],
  ],
  KIT = {
    // what each button does with each weapon; a missing one does nothing
    sword: {
      name: 'Sword and shield',
      attack: 'Sword',
      block: 'Block',
      q: 'Thrust',
      bash: 'Shield bash (hold to load)',
      dodge: 'Dodge',
      jump: 'Jump',
    },
    mallet: {
      name: 'Mallet',
      attack: 'Mallet',
      block: 'Block with the haft',
      q: 'Leap slam',
      bash: 'Crushing blow (hold to load)',
      dodge: 'Dodge',
      jump: 'Jump',
    },
    gun: { name: 'Laser gun', attack: 'Laser bolts', bash: 'Laser beam (hold to load)', dodge: 'Dodge', jump: 'Jump' },
    mines: { name: 'Sticky mines', attack: 'Throw a mine', bash: 'Set them all off', dodge: 'Dodge', jump: 'Jump' },
  },
  PLAY = { mobs: 6, map: 'ship' }; // the page starts in the ship with a pack of small robots; the checks start in the arena without

async function start() {
  if (!NET) await ready();
  const sim = NET ? new Mirror() : new Sim(PLAY),
    drive = new Driver(),
    view = new View($('#c')),
    snd = new Sound(),
    keys = new Set();
  if (NET) document.body.classList.add('net');
  let acc = 0,
    last = performance.now(),
    scale = 1,
    slowClash = true,
    hold = 0,
    paused = false,
    manual = false,
    freeze = 0,
    after = 0,
    shown = 1;

  // ---- panels
  const rows = {},
    tabs = {};
  for (const [k, label, a, b, st, fmt, fresh] of SLIDERS) {
    const row = document.createElement('label');
    row.innerHTML = `<span>${label}</span><output></output><input type="range" min="${a}" max="${b}" step="${st}">`;
    const inp = row.querySelector('input'),
      out = row.querySelector('output');
    inp.disabled = NET; // the host's settings rule a shared game
    rows[k] = v => {
      inp.value = v;
      out.textContent = fmt(+v);
    };
    inp.oninput = () => {
      sim.cfg[k] = +inp.value;
      out.textContent = fmt(+inp.value);
    };
    inp.onchange = () => {
      inp.blur();
      if (fresh) reset();
    };
    $('#sliders').append(row);
  }
  for (const [k, label] of FOES) {
    const b = document.createElement('button');
    b.textContent = label;
    b.onclick = () => {
      setFoe(k);
      b.blur();
    };
    $('#foes').append(b);
    tabs[k] = b;
  }
  const guns = Object.keys(KIT),
    strokeNow = () => (sim.F && sim.F.stroke) || sim.cfg.stroke,
    labels = () => {
      const arm = sim.arm || 'sword';
      for (const [k, key] of SKILLS) {
        const d = $(`.skill[data-k=${k}]`),
          way =
            k === 'attack' && !HIP[arm] ? { auto: '', across: ', sideways', down: ', downward' }[strokeNow()] : null;
        d.hidden = !KIT[arm][k];
        d.innerHTML = `<kbd>${key}</kbd>${KIT[arm][k] || ''}${way === null ? '' : way + ' <kbd>F</kbd>'}`;
      }
      for (const b of $('#arms').children) b.setAttribute('aria-pressed', b.dataset.k === arm);
      shownArm = arm + strokeNow();
    },
    equip = k => {
      if (NET) return send({ t: 'cmd', k: 'equip', v: k });
      sim.equip(k);
      labels();
    };
  let shownArm = '';
  guns.forEach((k, i) => {
    const b = document.createElement('button');
    b.dataset.k = k;
    b.innerHTML = `<kbd>${i + 1}</kbd>${KIT[k].name}`;
    b.onclick = () => {
      equip(k);
      b.blur();
    };
    $('#arms').append(b);
  });
  for (const [k] of SKILLS) {
    const d = document.createElement('div');
    d.className = 'skill';
    d.dataset.k = k;
    $('#skills').append(d);
  }
  labels();
  const lit = (k, on) => {
      const d = $(`.skill[data-k=${k}]`);
      if (d) d.classList.toggle('on', on);
    },
    setFoe = k => {
      if (NET) send({ t: 'cmd', k: 'foe', v: k });
      sim.cfg.foe = k;
      for (const n in tabs) tabs[n].setAttribute('aria-pressed', n === k);
    };
  function reset() {
    if (NET) return send({ t: 'cmd', k: 'reset' });
    sim.reset();
    view.clear();
    $('#story').replaceChildren();
    acc = 0;
    scale = 1;
    hold = 0;
  }
  // K: the ship, then the deep room (a pit with a spiral ramp, the test of ground at any height), then the great hall
  // (the look test after reference #49), then the ship again. Or straight to one: deep('hall')
  const PLACE_LINE = {
    deep: 'The deep room: walk the ramp down, or jump from stone to stone',
    hall: 'The great hall: walk the bridge to the tower. V: the low camera (the mouse looks around); wheel: zoom far out',
    ship: 'Back in the ship',
  };
  const deep = to => {
    if (NET) return say('These places are for one player for now');
    to ||= { ship: 'deep', deep: 'hall' }[sim.cfg.map] || 'ship';
    sim.cfg.map = PLAY.map = to;
    sim.cfg.mobs = to === 'ship' ? 6 : 0;
    reset();
    $('#deep').setAttribute('aria-pressed', to !== 'ship');
    say(PLACE_LINE[to]);
  };
  $('#deep').onclick = e => {
    deep();
    e.currentTarget.blur();
  };
  let gWant = 1; // the gravity asked for last (a shared game cannot read the host's throttle setting directly)
  const respawn = () => {
    if (NET) return send({ t: 'cmd', k: 'respawn' });
    sim.respawnMonster();
    $('#story').replaceChildren();
  };
  $('#respawn').onclick = e => {
    respawn();
    e.currentTarget.blur();
  };
  // O: the ship's flows (power, coolant, scrap, gravity, shields, what holds each door shut), with a legend
  $('#flows').innerHTML =
    '<p>Ship systems</p><ul>' +
    Object.values(FLOWS)
      .map(f => `<li><i style="background:${f.color}"></i>${f.name}<small>${f.look}</small></li>`)
      .join('') +
    `<li><i style="background:${SHIELD_COLOR};height:12px;opacity:.6"></i>Machine shield<small>hex lattice; gaps as it drains</small></li></ul>`;
  const flows = (on = !view.flows) => {
    view.flows = on;
    $('#flows').classList.toggle('on', on);
    $('#systems').setAttribute('aria-pressed', on);
    if (on && !sim.map) say('Systems show in the ship only');
  };
  $('#systems').onclick = e => {
    flows();
    e.currentTarget.blur();
  };
  const sync = () => {
    for (const k in rows) rows[k](sim.cfg[k]);
  };
  $('#defaults').onclick = e => {
    const foe = sim.cfg.foe;
    Object.assign(sim.cfg, DEFAULTS, PLAY, { foe });
    sync();
    reset();
    e.currentTarget.blur();
  };
  $('#reset').onclick = e => {
    reset();
    e.currentTarget.blur();
  };
  $('#tune').onclick = e => {
    document.body.classList.toggle('tuning');
    e.currentTarget.blur();
  };
  $('#slow').onclick = e => {
    slowClash = !slowClash;
    e.currentTarget.setAttribute('aria-pressed', slowClash);
    e.currentTarget.blur();
  };

  // ---- controls: WASD moves, the mouse aims, buttons and keys use skills
  const ray = new THREE.Raycaster(),
    plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.6),
    mouse = new THREE.Vector2(0, 0.3),
    aim = new THREE.Vector3(),
    wish = new THREE.Vector3(),
    up = new THREE.Vector3(0, 1, 0);
  let lmb = false,
    rmb = false;
  const stroke = () => {
    const all = ['auto', 'across', 'down'],
      k = all[(all.indexOf(strokeNow()) + 1) % 3];
    if (NET) send({ t: 'cmd', k: 'stroke', v: k });
    else sim.cfg.stroke = k;
    labels();
    say({ auto: 'Picks the swing by itself', across: 'Always swings sideways', down: 'Always swings downward' }[k]);
  };
  const use = k => {
    const skill = k === 'q' ? Q[sim.arm] : k;
    if (!skill) return;
    if (hover && k !== 'dodge' && k !== 'jump') {
      lock = hover;
      lockEnd = sim.time + 0.25;
    }
    if (NET) send({ t: 'press', k, rmb });
    else drive.press(sim, k, rmb);
    lit(k, true);
    setTimeout(() => lit(k, false), 160);
  };
  addEventListener('keydown', e => {
    snd.wake();
    if (e.repeat) {
      if (e.code === 'Space') e.preventDefault();
      return;
    }
    keys.add(e.code);
    if (e.code === 'Space') {
      e.preventDefault();
      use('jump');
    }
    if (e.code === 'KeyC') use('dodge');
    if (e.code === 'KeyG') {
      // a test of gravity: 100%, 50%, 20%, none, 150%, and round again (in the ship, through the engine throttle)
      const now = NET ? gWant : sim.gravityWanted(),
        steps = [1, 0.5, 0.2, 0, 1.5],
        next = steps[(steps.findIndex(g => Math.abs(g - now) < 0.01) + 1) % steps.length];
      gWant = next;
      if (NET) send({ t: 'cmd', k: 'gravity', v: next });
      else sim.setGravity(next);
      say(
        `Gravity ${Math.round(next * 100)}%` +
          ((NET ? sim.systems : sim.systems) ? ': the engine throttle moves, the field follows' : ''),
      );
    }
    if (e.code === 'KeyQ') use('q');
    if (e.code === 'KeyE') use('bash');
    if (e.code === 'KeyF') stroke();
    if (/^Digit[1-4]$/.test(e.code)) equip(guns[e.code[5] - 1]);
    if (e.code === 'KeyX') equip(guns[(guns.indexOf(sim.arm) + 1) % guns.length]);
    if (e.code === 'KeyR') reset();
    if (e.code === 'KeyT') respawn();
    if (e.code === 'KeyL') {
      view.look = view.look === 'mature' ? 'classic' : 'mature';
      say(view.look === 'mature' ? 'Mature look: finer, adult build; worn robots, war machine' : 'Classic cubes');
    }
    if (e.code === 'KeyP' && !NET) paused = !paused;
    if (e.code === 'KeyO') flows();
    if (e.code === 'KeyK') deep();
    if (e.code === 'KeyV' && view.hall) {
      view.eye = !view.eye;
      say(view.eye ? 'Low camera: the mouse looks around, V again for the game camera' : 'Game camera');
    }

    if (e.code === 'Tab') {
      e.preventDefault();
      $('#tune').click();
    }
  });
  addEventListener('keyup', e => keys.delete(e.code));
  addEventListener('blur', () => {
    keys.clear();
    lmb = rmb = false;
    lit('block', false);
  });
  addEventListener('pointermove', e => mouse.set((e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2));
  addEventListener('contextmenu', e => e.preventDefault());
  // the middle button turns the camera round the fighter: hold it and drag (walking stays relative to the camera)
  let turning = null;
  $('#c').addEventListener('mousedown', e => {
    if (e.button !== 1) return;
    e.preventDefault(); // no autoscroll
    turning = e.clientX;
  });
  addEventListener('mousemove', e => {
    if (turning === null) return;
    view.turn -= (e.clientX - turning) * 0.006;
    turning = e.clientX;
  });
  addEventListener('mouseup', e => {
    if (e.button === 1) turning = null;
  });
  // mousedown, not pointerdown: pressing a second button while the first is held fires no second pointerdown
  $('#c').addEventListener('mousedown', e => {
    snd.wake();
    if (e.button === 0) {
      lmb = true;
      use('attack');
    }
    if (e.button === 2) {
      rmb = true;
      lit('block', !HIP[sim.arm]);
    }
  });
  addEventListener('mouseup', e => {
    if (e.button === 0) lmb = false;
    if (e.button === 2) {
      rmb = false;
      lit('block', false);
    }
  });
  addEventListener('resize', () => view.resize());
  // in the great hall's low camera the mouse looks around: left and right turn, up and down tilt
  addEventListener('mousemove', e => {
    if (!view.eye) return;
    view.eyeTurn = (e.clientX / innerWidth - 0.5) * 2.6;
    view.eyeTilt = -(e.clientY / innerHeight - 0.5) * 1.3;
  });
  addEventListener(
    'wheel',
    e => {
      view.zoom = Math.max(14, Math.min(view.hall ? 260 : 46, view.zoom * (1 + Math.sign(e.deltaY) * 0.08))); // the hall: zoom far out to see its size
    },
    { passive: true },
  );
  // The part of the monster under the mouse. Attacking locks onto it: the blow follows that part even if the mouse slides off.
  let hover = null,
    lock = null,
    lockEnd = 0;
  const inv = new THREE.Quaternion(),
    lr = new THREE.Ray(),
    box = new THREE.Box3(),
    hitAt = new THREE.Vector3();
  let at = null;
  function pick() {
    let best = null,
      bd = 1e9;
    for (const p of sim.parts) {
      if (
        p.z
          ? !p.z.alive || p.z.parts[p.role] !== p
          : p.owner !== 'M' || !sim.M.alive || !p.on || (p.limb && !p.attached)
      )
        continue;
      inv.copy(p.q).invert();
      lr.origin.copy(ray.ray.origin).sub(p.p).applyQuaternion(inv);
      lr.direction.copy(ray.ray.direction).applyQuaternion(inv);
      const { half: h, mid: m } = p.b,
        g = p.z ? 0.2 : 0.12;
      box.min.set(m[0] - h[0] - g, m[1] - h[1] - g, m[2] - h[2] - g);
      box.max.set(m[0] + h[0] + g, m[1] + h[1] + g, m[2] + h[2] + g);
      if (lr.intersectBox(box, hitAt)) {
        const d = hitAt.distanceTo(lr.origin);
        if (d < bd) {
          bd = d;
          best = p;
        }
      }
    }
    at = null;
    if (best) {
      const h = sim.cast && sim.cast(ray.ray.origin, ray.ray.direction, 90); // the mirror has no physics: the middle of the part will do
      at =
        h && (best.z ? h.part.z === best.z : h.part.owner === 'M') ? h.p : best.world(new THREE.Vector3(...best.b.mid));
    }
    return best;
  }
  const marked = () => {
      const p = lock || hover;
      return p && (p.z || (p.limb && p.world(new THREE.Vector3(...p.b.mid)).y < 3.4) ? p : sim.M.body);
    },
    live = p => (p.z ? p.z.alive && p.z.parts[p.role] === p : sim.M.alive && p.on && !(p.limb && !p.attached));
  function steer() {
    const k = (a, b) => (keys.has(a) || keys.has(b) ? 1 : 0);
    wish.set(k('KeyD', 'ArrowRight') - k('KeyA', 'ArrowLeft'), 0, k('KeyS', 'ArrowDown') - k('KeyW', 'ArrowUp'));
    if (wish.lengthSq() > 1) wish.normalize();
    wish.applyAxisAngle(up, view.turn);
    if (!sim.map && !sim.deep && sim.F.pos.length() > 22 && wish.dot(sim.F.pos) > 0) wish.set(0, 0, 0); // the arena's edge; in the ship the walls do this, the deep room and the great hall have their own edges
    ray.setFromCamera(mouse, view.cam);
    plane.constant = -(0.6 + (sim.F.gy || 0)); // the mouse points at the floor the fighter stands on
    ray.ray.intersectPlane(plane, aim);
    if (sim.M.alive || sim.mobs.length) {
      const h = pick();
      if (
        lock &&
        ((lmb && !rmb) ||
          sim.time < lockEnd ||
          ['windup', 'swing', 'crouch', 'leap', 'brace', 'bash', 'charge', 'draw', 'thrust'].includes(sim.F.mode))
      ) {
        if (!live(lock)) lock = lock.z || !sim.M.alive ? null : sim.M.body;
      } else lock = null;
      hover = h;
    } else hover = lock = null;
    const t = lock || hover,
      on = sim.arm === 'gun' ? hover : t;
    view.marked = t ? t.z || 'M' : null;
    const held = keys.has('KeyE') || (lmb && rmb && sim.arm === 'sword'),
      mark = marked();
    if (NET) {
      const v = x => x && [x.x, x.y, x.z],
        id = p => (p ? p.id : 0);
      send({
        t: 'in',
        wish: v(wish),
        aim: v(aim),
        at: v(at),
        on: id(on),
        mark: id(mark),
        hover: id(hover),
        rmb,
        lmb,
        held,
      });
    } else drive.steer(sim, { wish, aim, on, at, mark, hover, rmb, lmb, held });
    lit('bash', held);
  }

  // ---- one line of plain words for each thing the two machines decide or suffer
  let lastLine = '',
    lastAt = -9;
  const say = text => {
    if (text === lastLine && sim.time - lastAt < 1) return;
    lastLine = text;
    lastAt = sim.time;
    const li = document.createElement('li');
    li.textContent = text;
    $('#story').append(li);
    while ($('#story').children.length > 4) $('#story').firstChild.remove();
    setTimeout(() => li.remove(), 4200);
  };
  const MOVE = { leap: 'Slam', bash: 'Bash', dodge: 'Dodge', swing: 'Swing', chop: 'Chop', thrust: 'Thrust' },
    the = w => (w === 'body' ? 'monster' : w);
  // the ship's machines and rooms in plain words
  const NAME = {
      reactor: 'reactor',
      pump: 'coolant pump',
      breaker: 'breaker',
      throttle: 'engine throttle',
      shield_reactor: 'reactor shield',
      shield_shaft: 'shaft shield',
      lock_chamber: 'chamber lock',
      chamber_door: 'chamber door',
      cage_door: 'cage door',
      fabricator: 'fabricator',
      charger_bay: 'bay charger',
      charger_hold: 'hold charger',
      station: 'station',
      gravity_device: 'gravity device',
      bypass_hold: 'bypass valve',
      scrap_hold: 'scrap pile',
    },
    ROOM = { reactor_room: 'reactor room', fab_bay: 'fabrication bay', shaft: 'shaft', cargo_hold: 'cargo hold' },
    nm = id => NAME[id] || id.replace(/_/g, ' '),
    cap = t => t[0].toUpperCase() + t.slice(1),
    list = ids =>
      ids
        .map(nm)
        .join(', ')
        .replace(/, ([^,]*)$/, ' and $1');
  const shipLine = e => {
    if (e.type === 'machine') {
      if (e.who !== sim.me) return;
      if (e.sealed) say(`The ${nm(e.id)} is sealed: nothing gets through`);
      else if (e.shield > 0 && !e.dealt) say(`The ${nm(e.id)}'s shield takes the blow`);
      else if (e.armor) say(`Too light for the ${nm(e.id)}'s armour`);
      return;
    }
    if (e.type === 'door') return say(`${cap(nm(e.id))} ${e.locked ? 'shuts' : 'opens'}`);
    if (e.type !== 'sys') return;
    const w = e.what;
    if (w === 'broken') say(`${cap(nm(e.id))} broken`);
    if (w === 'damaged' && e.health <= 0.5) say(`${cap(nm(e.id))} badly damaged`);
    if (w === 'repaired') say(`${cap(nm(e.id))} repaired`);
    if (w === 'patched') say(`A stopgap on the ${nm(e.id)}`);
    if (w === 'shield_down') say(`${cap(nm(e.id))} down: the ${list(e.covers)} are open`);
    if (w === 'shield_up') say(`${cap(nm(e.id))} back up`);
    if (w === 'overheating') say('The reactor runs hot');
    if (w === 'throttled') say(`The reactor throttles down to ${Math.round(e.output * 100)}%`);
    if (w === 'cooled') say('The reactor cools');
    if (w === 'shed') say(`The ${ROOM[e.id] || e.id} goes dark`);
    if (w === 'restored') say(`Power back in the ${ROOM[e.id] || e.id}`);
    if (w === 'gravity_lost') say('Gravity in the shaft swings back down');
    if (w === 'gravity_restored') say('The shaft wall holds you again');
    if (w === 'starved') say('The fabricator runs out of scrap');
    if (w === 'rerouted') say('Coolant rerouted through the cargo hold');
    if (w === 'robot_out') say('A new robot walks out of the fabricator');
    if (w === 'gravity') say(`Gravity holds at ${Math.round(e.strength * 100)}%`);
  };
  const story = e => {
    shipLine(e);
    // worded by what moved what, never by which limb it was
    if (e.type === 'zwake') say('The small robots stir');
    if (e.type === 'dragged') say('Dragged down by robots');
    if (e.type === 'zhit' && sim.F.held === 1) say('A robot grabs hold');
    if (e.type === 'zsever') say(`Cuts off a robot's ${e.what}`);
    if (e.type === 'zdie')
      say(
        {
          cut: 'Robot cut in half',
          blunt: sim.arm === 'mines' ? 'Robot blown apart' : 'Robot smashed to pieces',
          pierce: 'Robot burned through',
        }[e.kind],
      );
    if (e.type === 'stick' && e.what !== 'ground' && e.what !== 'debris') say(`Mine sticks to the ${e.what}`);
    if (e.type === 'trigger') say(e.n > 1 ? `Sets off ${e.n} mines` : 'Sets off the mine');
    if (e.type === 'notice' && e.what !== 'debris' && e.what !== 'robot')
      say(
        e.air
          ? `Twists in the air to meet the ${e.what}`
          : e.plan === 'chop'
            ? `Sees the ${e.what}, winds up to chop it`
            : sim.arm === 'sword'
              ? `Sees the ${e.what}, shield ${e.side}`
              : HIP[sim.arm]
                ? `Sees the ${e.what} coming`
                : `Sees the ${e.what}, braces`,
      );
    if (e.type === 'through') say(`${MOVE[e.mode]} carries on through the ${the(e.what)}`);
    if (e.type === 'deflected' && e.mode !== 'bash') say(`${MOVE[e.mode]} knocked off course by the ${the(e.what)}`);
    if (e.type === 'stopped' && e.mode !== 'bash') say(`${MOVE[e.mode]} stopped by the ${the(e.what)}`);
    if (e.type === 'meet' && e.mode !== 'swing') say(`${MOVE[e.mode]} meets the ${the(e.what)}`);
    if (e.type === 'block' && e.what !== 'debris' && e.s > 0.8) say(`Blocks the ${the(e.what)}`);
    if (e.type === 'bash') say(`Bashes the ${the(e.what)}`);
    if (e.type === 'sever') say(`Cuts off the ${e.what}`);
    if (e.type === 'guarded') say('Monster guards its side');
    if (e.type === 'shove' && e.where !== 'front')
      say(
        (e.mine ? 'Blast ' : '') +
          {
            back: e.mine ? 'from behind' : 'Hits it from behind',
            side: e.mine ? 'on its open side' : 'Hits its open side',
            guard: e.mine ? 'into its guard' : 'Runs into its guard',
          }[e.where],
      );
    if (e.type === 'loaded') say('Fully loaded');
    if (e.type === 'solid') say(`Solid block, stops the ${the(e.what)}`);
    if (e.type === 'broken') say(e.held ? 'Block pointed the wrong way' : 'Too strong, shield knocked aside');
    if (e.type === 'finish')
      say(
        {
          cut: 'Cut clean through',
          blunt: sim.arm === 'mines' ? 'Blown to pieces' : 'Smashed to pieces',
          pierce: 'Burned a hole straight through',
        }[e.kind],
      );
    if (e.type === 'stagger') say('Monster staggers');
    if (e.type === 'topple') say('Monster goes down');
    if (e.type === 'fall') say(e.air ? 'Swatted out of the air' : 'Thrown off its feet');
    if (e.type === 'disarm') say('Sword torn from its hand');
    if (e.type === 'down') say('Monster destroyed. T brings a new one');
  };

  function tick(real) {
    if (NET) return show(real);
    if (!manual) steer();
    const F = sim.F,
      close = (F.coming && F.coming.t < 0.14 && F.pos.distanceTo(sim.M.pos) < 8) || F.contact > 0 || F.sh.hit > 0.2;
    if (close && hold <= -0.5) hold = 0.26;
    else hold -= real; // a short beat of slow motion as they meet
    after -= real;
    const goal = keys.has('ShiftLeft') ? 0.2 : slowClash && after > 0 ? 0.28 : slowClash && hold > 0 ? 0.3 : 1;
    scale += (goal - scale) * Math.min(1, real * (goal < scale ? 16 : 7));
    const still = freeze > 0 && slowClash && !manual;
    freeze -= real;
    const dt = paused ? 0 : still ? real * 0.05 : real * (manual ? 1 : scale);
    acc += dt;
    while (acc >= DT) {
      sim.step();
      acc -= DT;
      for (const e of sim.events) {
        if (e.type === 'meet') freeze = 0.06;
        if (e.type === 'zdie') freeze = Math.max(freeze, 0.035);
        if (e.type === 'finish') {
          freeze = 0.16;
          after = 1.1;
        }
        if (e.type === 'shove' && e.J > 3000) freeze = 0.09;
        view.react(e);
        story(e);
        snd.play(e, scale);
      }
      sim.events.length = 0;
    }
    snd.hum(view.power || 0, sim.cfg.heat, scale);
    view.draw(sim, acc / DT, dt, real);
    life(real);
  }
  // ---- a shared game: send what this player wants, draw what the host sends back
  let sock = null,
    got = 0,
    gap = 4 * DT;
  const send = o => {
    if (sock && sock.readyState === 1) sock.send(JSON.stringify(o));
  };
  function connect() {
    sock = new WebSocket(`ws://${location.host}`);
    sock.binaryType = 'arraybuffer';
    sock.onmessage = m => {
      if (typeof m.data === 'string') {
        const o = JSON.parse(m.data);
        if (o.say) say(o.say);
        return;
      }
      const now = performance.now();
      if (sim.ready) gap += (Math.min(0.2, (now - got) / 1000) - gap) * 0.1;
      got = now;
      sim.apply(m.data);
    };
    sock.onclose = () => {
      say('Lost the host, trying again');
      setTimeout(connect, 1000);
    };
  }
  function show(real) {
    if (!sim.ready) return;
    steer();
    if (sim.arm + strokeNow() !== shownArm) labels();
    const a = Math.min(1, (performance.now() - got) / 1000 / gap);
    sim.at(a);
    for (const e of sim.events) {
      view.react(e);
      story(e);
      snd.play(e, 1);
    }
    sim.events.length = 0;
    snd.hum(view.power || 0, sim.cfg.heat, 1);
    view.draw(sim, a, real, real);
    life(real);
  }
  function life(real) {
    const m = sim.M,
      hp = Math.max(0, m.hp / m.full);
    shown = hp > shown ? hp : shown + (hp - shown) * Math.min(1, real * 3);
    $('#life b').style.transform = `scaleX(${hp})`;
    $('#life i').style.transform = `scaleX(${shown})`;
    $('#life').classList.toggle('off', !m.alive && shown < 0.01);
  }
  if (NET) connect();
  window.__demo = {
    sim,
    view,
    reset,
    setFoe,
    stop() {
      manual = true;
    },
    step: tick,
  };
  const frame = now => {
    const real = Math.min(0.05, (now - last) / 1000);
    last = now;
    if (!manual) tick(real);
    requestAnimationFrame(frame);
  };
  sync();
  setFoe('any');
  if (location.hash === '#deep' || location.hash === '#hall') deep(location.hash.slice(1)); // index.html#deep or #hall opens straight there
  document.body.classList.add('ready');
  requestAnimationFrame(frame);
}
start().catch(e => {
  document.querySelector('#story').innerHTML = '<li></li>';
  document.querySelector('#story li').textContent = 'Could not start: ' + e.message;
  console.error(e);
});
