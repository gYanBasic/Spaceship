// Small synthesised sounds: no audio files.
export class Sound {
  wake() {
    if (this.c || window.__mute) return;
    const c = (this.c = new AudioContext()),
      n = (this.noise = c.createBuffer(1, c.sampleRate, c.sampleRate)),
      d = n.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.out = c.createGain();
    this.out.gain.value = 0.35;
    this.out.connect(c.destination);
    const o = (this.o = c.createOscillator()),
      o2 = c.createOscillator(),
      f = (this.f = c.createBiquadFilter()),
      g = (this.g = c.createGain());
    o.type = 'sawtooth';
    o2.type = 'square';
    o.frequency.value = 62;
    o2.frequency.value = 93.4;
    f.type = 'lowpass';
    f.frequency.value = 240;
    g.gain.value = 0;
    o.connect(f);
    o2.connect(f);
    f.connect(g);
    g.connect(this.out);
    o.start();
    o2.start();
    this.last = {};
  }
  hum(power, heat, rate) {
    if (!this.c) return;
    const t = this.c.currentTime;
    this.g.gain.setTargetAtTime((0.035 + power * 0.28) * (0.3 + Math.min(1.3, heat) * 0.7), t, 0.04);
    this.f.frequency.setTargetAtTime((220 + power * 1500) * (0.4 + rate * 0.6), t, 0.04);
    this.o.frequency.setTargetAtTime((58 + power * 34) * (0.6 + rate * 0.4), t, 0.05);
  }
  burst(type, freq, q, vol, len, to) {
    const c = this.c,
      t = c.currentTime,
      s = c.createBufferSource(),
      f = c.createBiquadFilter(),
      g = c.createGain();
    s.buffer = this.noise;
    s.loop = true;
    f.type = type;
    f.Q.value = q;
    f.frequency.setValueAtTime(freq, t);
    f.frequency.exponentialRampToValueAtTime(to || freq, t + len);
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + len);
    s.connect(f);
    f.connect(g);
    g.connect(this.out);
    s.start(t, Math.random());
    s.stop(t + len);
  }
  ring(freq, vol, len, type = 'triangle') {
    const c = this.c,
      t = c.currentTime,
      o = c.createOscillator(),
      g = c.createGain();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    o.frequency.exponentialRampToValueAtTime(freq * 0.7, t + len);
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + len);
    o.connect(g);
    g.connect(this.out);
    o.start(t);
    o.stop(t + len);
  }
  play(e, rate) {
    if (!this.c) return;
    const t = this.c.currentTime,
      r = 0.55 + rate * 0.45,
      gap =
        {
          melt: 0.05,
          burn: 0.07,
          clang: 0.09,
          slice: 0.07,
          thud: 0.1,
          step: 0.08,
          zwake: 0.5,
          zswing: 0.25,
          zhit: 0.08,
          zfall: 0.1,
          zdie: 0.06,
          blast: 0.05,
          stick: 0.04,
        }[e.type] || 0;
    if (t - (this.last[e.type] || -1) < gap) return;
    this.last[e.type] = t;
    if (e.type === 'melt') this.burst('bandpass', 3800 * r, 0.8, 0.35, 0.2, 900);
    if (e.type === 'clang') {
      const v = Math.min(0.5, 0.1 + e.J * 0.01);
      for (const k of [1, 1.51, 2.37, 3.1]) this.ring(310 * k * r, v / k, 0.5 / k + 0.15);
      this.burst('highpass', 2500, 0.7, v, 0.08);
    }
    if (e.type === 'sever') {
      this.ring(120 * r, 0.6, 0.35, 'sine');
      this.burst('lowpass', 2400, 1, 0.7, 0.4, 200);
    }
    if (e.type === 'thud') {
      this.ring(80 * r, Math.min(0.9, e.s * 0.35), 0.22, 'sine');
      this.burst('lowpass', 500, 1, Math.min(0.7, e.s * 0.3), 0.14, 120);
    }
    if (e.type === 'fall' || e.type === 'down' || e.type === 'arrive') {
      this.ring(55, 0.9, 0.45, 'sine');
      this.burst('lowpass', 700, 1, 0.6, 0.5, 90);
    }
    if (e.type === 'block' || e.type === 'bash') {
      const k = e.type === 'bash' ? 1 : 0.7;
      this.ring(1240 * r, 0.22 * k, 0.3, 'sine');
      this.ring(95 * r, 0.8 * k, 0.28, 'sine');
      this.burst('bandpass', 1900, 2, 0.5 * k, 0.16, 500);
    }
    if (e.type === 'through' || e.type === 'stopped' || e.type === 'deflected') {
      this.ring(70 * r, 0.9, 0.35, 'sine');
      this.burst('lowpass', 1200, 1, 0.6, 0.25, 150);
    }
    if (e.type === 'land' && e.hard) {
      this.ring(48, 1, 0.5, 'sine');
      this.burst('lowpass', 900, 1, 0.9, 0.45, 80);
    }
    if (e.type === 'loaded') this.ring(1560, 0.3, 0.35, 'sine');
    if (e.type === 'shove') {
      const k = Math.min(1, e.J / 5000);
      this.ring(58 - k * 14, 0.5 + k * 0.5, 0.3 + k * 0.4, 'sine');
      this.burst('lowpass', 500 + k * 900, 1, 0.4 + k * 0.6, 0.2 + k * 0.4, 70);
    }
    if (e.type === 'stomp') this.ring(52, 0.22, 0.16, 'sine');
    if (['leap', 'dash', 'dodge', 'swing'].includes(e.type)) this.burst('bandpass', 450, 0.9, 0.38, 0.26, 1400);
    if (e.type === 'shot') {
      const o = this.c.createOscillator(),
        g = this.c.createGain();
      o.type = 'square';
      o.frequency.setValueAtTime(1500 * r, t);
      o.frequency.exponentialRampToValueAtTime(170, t + 0.17);
      g.gain.setValueAtTime(0.2, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.19);
      o.connect(g);
      g.connect(this.out);
      o.start(t);
      o.stop(t + 0.2);
      this.burst('highpass', 3000, 1, 0.12, 0.06);
    }
    if (e.type === 'scorch') this.burst('bandpass', 2600, 1, 0.3, 0.12, 500);
    if (e.type === 'burn') this.burst('bandpass', 1500, 1.5, 0.28, 0.14, 2600);
    if (e.type === 'beam') {
      const len = 0.45 + 1.2 * e.load;
      this.ring(210, 0.34, len, 'sawtooth');
      this.ring(424, 0.22, len, 'square');
      this.burst('bandpass', 900, 2, 0.5, 0.3, 3200);
    }
    if (e.type === 'pound') {
      this.ring(62, 1, 0.4, 'sine');
      this.ring(190 * r, 0.4, 0.25);
      this.burst('lowpass', 1500, 1, 0.9, 0.25, 110);
    }
    if (e.type === 'solid') {
      this.ring(1500 * r, 0.35, 0.5, 'sine');
      this.ring(760 * r, 0.3, 0.4);
    }
    if (e.type === 'broken') this.ring(330 * r, 0.35, 0.25, 'square');
    if (e.type === 'equip') this.ring(620, 0.2, 0.1);
    if (e.type === 'finish') {
      this.ring(40, 1, 1.1, 'sine');
      this.burst('lowpass', 3000, 1, 1, 1, 70);
      if (e.kind === 'cut') this.burst('bandpass', 5000, 1, 0.7, 0.5, 600);
    }
    if (e.type === 'lob') {
      this.ring(140 * r, 0.5, 0.14, 'sine');
      this.burst('lowpass', 1100, 1, 0.5, 0.12, 180);
    }
    if (e.type === 'stick') {
      this.burst('bandpass', 2200, 2, 0.25, 0.05);
      this.ring(1320, 0.12, 0.09, 'square');
    }
    if (e.type === 'trigger') {
      this.ring(1760, 0.14, 0.06, 'square');
      this.ring(2350, 0.1, 0.08, 'square');
    }
    if (e.type === 'blast') {
      this.ring(44, 1, 0.9, 'sine');
      this.ring(90 * r, 0.6, 0.45, 'sine');
      this.burst('lowpass', 2600, 0.8, 1, 0.9, 60);
      this.burst('bandpass', 4200, 0.7, 0.45, 0.25, 900);
    } // a deep boom under a hard crack
    if (e.type === 'step') this.burst('lowpass', 340, 1, 0.1, 0.07, 120);
    if (e.type === 'notice' && e.what !== 'robot') this.ring(880, 0.16, 0.14, 'square');
    if (e.type === 'zwake' || e.type === 'zswing') {
      const o = this.c.createOscillator(),
        l = this.c.createOscillator(),
        lg = this.c.createGain(),
        f = this.c.createBiquadFilter(),
        g = this.c.createGain(),
        len = e.type === 'zwake' ? 0.7 : 0.4;
      o.type = 'sawtooth';
      o.frequency.setValueAtTime(e.type === 'zwake' ? 70 : 95, t);
      o.frequency.exponentialRampToValueAtTime(48, t + len);
      l.frequency.value = 9;
      lg.gain.value = 9;
      l.connect(lg);
      lg.connect(o.frequency);
      f.type = 'lowpass';
      f.frequency.value = 420;
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.16, t + 0.08);
      g.gain.exponentialRampToValueAtTime(0.001, t + len);
      o.connect(f);
      f.connect(g);
      g.connect(this.out);
      o.start(t);
      l.start(t);
      o.stop(t + len);
      l.stop(t + len);
    } // a broken motor groaning
    if (e.type === 'zhit') {
      this.ring(120 * r, 0.4, 0.16, 'sine');
      this.burst('lowpass', 900, 1, 0.35, 0.12, 200);
    }
    if (e.type === 'zfall') this.burst('lowpass', 600, 1, 0.3, 0.2, 100);
    if (e.type === 'zdie') {
      this.ring(90, 0.5, 0.3, 'sine');
      this.burst('bandpass', e.kind === 'cut' ? 4200 : 1300, 1, 0.5, 0.3, 300);
      for (const k of [1, 1.7]) this.ring(420 * k * r, 0.12, 0.25, 'square');
    }
    if (e.type === 'zsever') this.burst('bandpass', 3000, 1, 0.35, 0.2, 700);
  }
}
