//! Sound: the synth from src/sound.js rendering sounds into memory for Bevy audio. Owned by the voxels agent.
//!
//! Small synthesised sounds: no audio files. The JS builds each sound live from WebAudio nodes (oscillators, a loop
//! of white noise, biquad filters, gains with exponential ramps). Here the same graph is rendered offline into a
//! sample buffer, following the WebAudio spec's formulas (its biquads, with Q in decibels for the low and high
//! passes, its exponential ramps, band-limited oscillators), and played through Bevy audio as a custom audio source.
//! Every sound is rendered once at start-up with its usual parameters; a sound asked for with other parameters is
//! rendered then and kept. The engine hum is the one live sound: a running synth whose pitch, filter and level follow
//! `Hum::set`, as the JS `hum()` does.
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The rate everything is rendered at.
pub const RATE: u32 = 44_100;
const SR: f64 = RATE as f64;
/// The master level (the JS `out.gain`).
pub const OUT: f32 = 0.35;

/// Every sound the JS `play()` knows.
pub const NAMES: &[&str] = &[
    "melt",
    "clang",
    "sever",
    "thud",
    "fall",
    "down",
    "arrive",
    "block",
    "bash",
    "through",
    "stopped",
    "deflected",
    "land",
    "loaded",
    "shove",
    "stomp",
    "leap",
    "dash",
    "dodge",
    "swing",
    "shot",
    "scorch",
    "burn",
    "beam",
    "zbeam",
    "pound",
    "solid",
    "broken",
    "equip",
    "finish",
    "lob",
    "stick",
    "trigger",
    "discharge",
    "zap",
    "fizzle",
    "dry",
    "vent",
    "lash",
    "snap",
    "crack",
    "scratch",
    "wrap",
    "saw",
    "yank",
    "unwrap",
    "pinch",
    "crushed",
    "unlocked",
    "pulse",
    "ablate",
    "punch",
    "launch",
    "overheat",
    "cooled",
    "dud",
    "step",
    "notice",
    "zwake",
    "zswing",
    "zhit",
    "zfall",
    "zdie",
    "zsever",
];

/// What an event carries that changes its sound (the JS event's fields), and the game's speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundParams {
    /// the game's speed: 1 is normal (the JS `rate`); slower lowers some pitches
    pub rate: f32,
    /// impulse (clang, shove: the JS `e.J`)
    pub j: f32,
    /// strength (thud: `e.s`)
    pub s: f32,
    /// charge (beam: `e.load`)
    pub load: f32,
    /// a hard landing (land: `e.hard`); a soft one makes no sound
    pub hard: bool,
    /// a killing cut rather than a blow (finish, zdie: `e.kind === 'cut'`)
    pub cut: bool,
    /// what was noticed was a robot (notice: `e.what === 'robot'`), which makes no sound
    pub robot: bool,
}

impl Default for SoundParams {
    fn default() -> Self {
        SoundParams {
            rate: 1.0,
            j: 20.0,
            s: 1.0,
            load: 0.5,
            hard: true,
            cut: false,
            robot: false,
        }
    }
}

/// The shortest time between two of the same sound, in seconds.
pub fn gap(name: &str) -> f64 {
    match name {
        "melt" => 0.05,
        "burn" => 0.07,
        "clang" => 0.09,
        "slice" => 0.07,
        "thud" => 0.1,
        "step" => 0.08,
        "zwake" => 0.5,
        "zswing" => 0.25,
        "zhit" => 0.08,
        "zfall" => 0.1,
        "zdie" => 0.06,
        "discharge" => 0.05,
        "zap" => 0.03,
        "fizzle" => 0.1,
        "dry" => 0.25,
        "stick" => 0.04,
        "crack" => 0.05,
        "snap" => 0.08,
        "scratch" => 0.06,
        "saw" => 0.1,
        "yank" => 0.15,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- the voices of one sound

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Lowpass,
    Highpass,
    Bandpass,
}

/// One WebAudio voice as the JS builds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice {
    /// `ring(freq, vol, len, type)`: an oscillator gliding down to 0.7 of its pitch, fading out
    Ring { freq: f32, vol: f32, len: f32, wave: Wave },
    /// `burst(type, freq, q, vol, len, to)`: filtered noise, the filter gliding from freq to `to`, fading out
    Burst {
        filter: Filter,
        freq: f32,
        q: f32,
        vol: f32,
        len: f32,
        to: f32,
    },
    /// the gun's shot: a square wave diving from `freq` to 170 Hz
    Zap { freq: f32 },
    /// a broken motor groaning: a sawtooth from `freq` down to 48 Hz, warbling at 9 Hz, through a low pass
    Motor { freq: f32, len: f32 },
}

/// The voices the JS `play()` starts for this event.
pub fn voices(name: &str, p: &SoundParams) -> Vec<Voice> {
    use Filter::*;
    use Wave::*;
    let r = 0.55 + p.rate * 0.45;
    let ring = |freq: f32, vol: f32, len: f32, wave: Wave| Voice::Ring { freq, vol, len, wave };
    let burst = |filter: Filter, freq: f32, q: f32, vol: f32, len: f32, to: f32| Voice::Burst {
        filter,
        freq,
        q,
        vol,
        len,
        to: if to != 0.0 { to } else { freq },
    };
    let mut v = Vec::new();
    match name {
        "melt" => v.push(burst(Bandpass, 3800.0 * r, 0.8, 0.35, 0.2, 900.0)),
        "clang" => {
            let vol = (0.1 + p.j * 0.01).min(0.5);
            for k in [1.0, 1.51, 2.37, 3.1] {
                v.push(ring(310.0 * k * r, vol / k, 0.5 / k + 0.15, Triangle));
            }
            v.push(burst(Highpass, 2500.0, 0.7, vol, 0.08, 0.0));
        }
        "sever" => {
            v.push(ring(120.0 * r, 0.6, 0.35, Sine));
            v.push(burst(Lowpass, 2400.0, 1.0, 0.7, 0.4, 200.0));
        }
        "thud" => {
            v.push(ring(80.0 * r, (p.s * 0.35).min(0.9), 0.22, Sine));
            v.push(burst(Lowpass, 500.0, 1.0, (p.s * 0.3).min(0.7), 0.14, 120.0));
        }
        "fall" | "down" | "arrive" => {
            v.push(ring(55.0, 0.9, 0.45, Sine));
            v.push(burst(Lowpass, 700.0, 1.0, 0.6, 0.5, 90.0));
        }
        "block" | "bash" => {
            let k = if name == "bash" { 1.0 } else { 0.7 };
            v.push(ring(1240.0 * r, 0.22 * k, 0.3, Sine));
            v.push(ring(95.0 * r, 0.8 * k, 0.28, Sine));
            v.push(burst(Bandpass, 1900.0, 2.0, 0.5 * k, 0.16, 500.0));
        }
        "through" | "stopped" | "deflected" => {
            v.push(ring(70.0 * r, 0.9, 0.35, Sine));
            v.push(burst(Lowpass, 1200.0, 1.0, 0.6, 0.25, 150.0));
        }
        "land" if p.hard => {
            v.push(ring(48.0, 1.0, 0.5, Sine));
            v.push(burst(Lowpass, 900.0, 1.0, 0.9, 0.45, 80.0));
        }
        "loaded" => v.push(ring(1560.0, 0.3, 0.35, Sine)),
        "shove" => {
            let k = (p.j / 5000.0).min(1.0);
            v.push(ring(58.0 - k * 14.0, 0.5 + k * 0.5, 0.3 + k * 0.4, Sine));
            v.push(burst(
                Lowpass,
                500.0 + k * 900.0,
                1.0,
                0.4 + k * 0.6,
                0.2 + k * 0.4,
                70.0,
            ));
        }
        "stomp" => v.push(ring(52.0, 0.22, 0.16, Sine)),
        "leap" | "dash" | "dodge" | "swing" => v.push(burst(Bandpass, 450.0, 0.9, 0.38, 0.26, 1400.0)),
        "shot" => {
            v.push(Voice::Zap { freq: 1500.0 * r });
            v.push(burst(Highpass, 3000.0, 1.0, 0.12, 0.06, 0.0));
        }
        "scorch" => v.push(burst(Bandpass, 2600.0, 1.0, 0.3, 0.12, 500.0)),
        "burn" => v.push(burst(Bandpass, 1500.0, 1.5, 0.28, 0.14, 2600.0)),
        "beam" => {
            let len = 0.45 + 1.2 * p.load;
            v.push(ring(210.0, 0.34, len, Sawtooth));
            v.push(ring(424.0, 0.22, len, Square));
            v.push(burst(Bandpass, 900.0, 2.0, 0.5, 0.3, 3200.0));
        }
        "zbeam" => {
            // a cutter's beam: thinner and higher than the fighter's, a short hard hiss of light
            v.push(ring(520.0, 0.2, 0.45, Sawtooth));
            v.push(ring(1040.0, 0.1, 0.4, Square));
            v.push(burst(Highpass, 2400.0, 1.2, 0.4, 0.3, 1800.0));
        }
        "pound" => {
            v.push(ring(62.0, 1.0, 0.4, Sine));
            v.push(ring(190.0 * r, 0.4, 0.25, Triangle));
            v.push(burst(Lowpass, 1500.0, 1.0, 0.9, 0.25, 110.0));
        }
        "solid" => {
            v.push(ring(1500.0 * r, 0.35, 0.5, Sine));
            v.push(ring(760.0 * r, 0.3, 0.4, Triangle));
        }
        "broken" => v.push(ring(330.0 * r, 0.35, 0.25, Square)),
        "equip" => v.push(ring(620.0, 0.2, 0.1, Triangle)),
        "finish" => {
            v.push(ring(40.0, 1.0, 1.1, Sine));
            v.push(burst(Lowpass, 3000.0, 1.0, 1.0, 1.0, 70.0));
            if p.cut {
                v.push(burst(Bandpass, 5000.0, 1.0, 0.7, 0.5, 600.0));
            }
        }
        "lob" => {
            v.push(ring(140.0 * r, 0.5, 0.14, Sine));
            v.push(burst(Lowpass, 1100.0, 1.0, 0.5, 0.12, 180.0));
        }
        "stick" => {
            v.push(burst(Bandpass, 2200.0, 2.0, 0.25, 0.05, 0.0));
            v.push(ring(1320.0, 0.12, 0.09, Square));
        }
        "trigger" => {
            v.push(ring(1760.0, 0.14, 0.06, Square));
            v.push(ring(2350.0, 0.1, 0.08, Square));
        }
        // lightning: a hard dry crack with a short thump under it, then the crackle of each strike
        "discharge" => {
            v.push(burst(Highpass, 2400.0, 0.7, 0.9, 0.22, 0.0));
            v.push(burst(Bandpass, 5200.0, 1.2, 0.5, 0.35, 1200.0));
            v.push(ring(70.0 * r, 0.5, 0.2, Sine));
        }
        "zap" => {
            v.push(burst(Bandpass, 3400.0, 3.0, 0.35, 0.16, 6200.0));
            v.push(ring(110.0 * r, 0.18, 0.12, Square));
        }
        "fizzle" => v.push(burst(Highpass, 5000.0, 1.0, 0.16, 0.3, 0.0)),
        "dry" => v.push(ring(1900.0, 0.08, 0.03, Square)),
        "vent" => v.push(burst(Lowpass, 1600.0, 0.7, 0.6, 1.2, 300.0)),
        // the whip: a rising swish as the line goes out, the tip's sharp dry crack, a buzz as it wraps or saws
        "lash" => v.push(burst(Bandpass, 500.0, 1.2, 0.4, 0.2, 3600.0)),
        // the tip through the sound barrier: a hard dry report
        "snap" => {
            v.push(burst(Highpass, 2600.0, 0.7, 1.0, 0.045, 0.0));
            v.push(burst(Bandpass, 1200.0, 0.9, 0.5, 0.08, 400.0));
        }
        // the tip into something: the report with a heavy thump under it
        "crack" => {
            v.push(burst(Highpass, 3000.0, 0.8, 0.9, 0.06, 0.0));
            v.push(burst(Bandpass, 1800.0, 1.0, 0.5, 0.12, 500.0));
            v.push(ring(90.0 * r, 0.6, 0.16, Sine));
        }
        "scratch" => v.push(burst(Highpass, 4200.0, 1.0, 0.25, 0.06, 0.0)),
        "wrap" => {
            v.push(burst(Bandpass, 2600.0, 2.5, 0.35, 0.14, 900.0));
            v.push(ring(520.0, 0.1, 0.1, Triangle));
        }
        "saw" => v.push(burst(Bandpass, 3800.0, 4.0, 0.25, 0.1, 3300.0)),
        "yank" => {
            v.push(burst(Lowpass, 900.0, 1.0, 0.45, 0.2, 200.0));
            v.push(ring(160.0 * r, 0.25, 0.15, Sine));
        }
        "unwrap" => v.push(burst(Highpass, 2600.0, 1.0, 0.2, 0.12, 5000.0)),
        // the pinch's coil: a magnetic slam, a deep thump with a hard electric crack on it and a ringing buzz
        "pinch" => {
            v.push(ring(55.0 * r, 0.9, 0.35, Sine));
            v.push(burst(Highpass, 2800.0, 0.8, 0.8, 0.07, 0.0));
            v.push(ring(240.0 * r, 0.25, 0.3, Square));
        }
        "crushed" => {
            v.push(burst(Lowpass, 700.0, 1.0, 0.5, 0.3, 160.0));
            v.push(ring(70.0 * r, 0.4, 0.3, Sine));
        }
        "unlocked" => {
            v.push(ring(1400.0, 0.2, 0.08, Square));
            v.push(burst(Lowpass, 900.0, 1.0, 0.4, 0.25, 200.0));
        }
        // the ablation laser: a pulse is a hard thin snap of light, lower and heavier when loaded; where it lands the
        // plate flashes to vapour with a hiss and a crack; the jet that launches you a deep whoomph
        "pulse" => {
            v.push(Voice::Zap { freq: (2600.0 - 1200.0 * p.load) * r });
            v.push(burst(Highpass, 3800.0, 1.0, 0.2 + 0.3 * p.load, 0.04 + 0.08 * p.load, 0.0));
            if p.load > 0.3 {
                v.push(ring(90.0 * r, 0.5 * p.load, 0.25, Sine));
            }
        }
        "ablate" => {
            v.push(burst(Bandpass, 3200.0, 1.4, 0.3 + 0.25 * p.load, 0.18 + 0.15 * p.load, 1400.0));
            v.push(burst(Highpass, 2600.0, 0.8, 0.35, 0.05, 0.0));
        }
        // through a body: a tearing crack and a heavy thump
        "punch" => {
            v.push(burst(Highpass, 2200.0, 0.7, 0.9, 0.09, 0.0));
            v.push(burst(Bandpass, 900.0, 1.0, 0.6, 0.2, 2600.0));
            v.push(ring(70.0 * r, 0.7, 0.22, Sine));
        }
        "launch" => {
            v.push(burst(Lowpass, 700.0, 0.8, 0.8, 0.35, 120.0));
            v.push(ring(48.0 * r, 0.8, 0.3, Sine));
        }
        // shut off by heat: a falling alarm tone and the sink venting; cool again, a short rising ping
        "overheat" => {
            v.push(ring(1250.0, 0.18, 0.12, Square));
            v.push(ring(830.0, 0.15, 0.18, Square));
            v.push(burst(Highpass, 3000.0, 0.7, 0.35, 0.9, 900.0));
        }
        "cooled" => v.push(ring(1660.0, 0.14, 0.08, Sine)),
        "dud" => v.push(ring(2100.0, 0.08, 0.025, Square)),
        "step" => v.push(burst(Lowpass, 340.0, 1.0, 0.1, 0.07, 120.0)),
        "notice" if !p.robot => v.push(ring(880.0, 0.16, 0.14, Square)),
        // a broken motor groaning
        "zwake" => v.push(Voice::Motor { freq: 70.0, len: 0.7 }),
        "zswing" => v.push(Voice::Motor { freq: 95.0, len: 0.4 }),
        "zhit" => {
            v.push(ring(120.0 * r, 0.4, 0.16, Sine));
            v.push(burst(Lowpass, 900.0, 1.0, 0.35, 0.12, 200.0));
        }
        "zfall" => v.push(burst(Lowpass, 600.0, 1.0, 0.3, 0.2, 100.0)),
        "zdie" => {
            v.push(ring(90.0, 0.5, 0.3, Sine));
            v.push(burst(
                Bandpass,
                if p.cut { 4200.0 } else { 1300.0 },
                1.0,
                0.5,
                0.3,
                300.0,
            ));
            for k in [1.0, 1.7] {
                v.push(ring(420.0 * k * r, 0.12, 0.25, Square));
            }
        }
        "zsever" => v.push(burst(Bandpass, 3000.0, 1.0, 0.35, 0.2, 700.0)),
        _ => {}
    }
    v
}

// ---------------------------------------------------------------- rendering, after the WebAudio spec

/// WebAudio's exponential ramp of a parameter from v0 at t0 to v1 at t1, held after.
fn exp_ramp(t: f64, t0: f64, v0: f64, t1: f64, v1: f64) -> f64 {
    if t <= t0 {
        v0
    } else if t >= t1 {
        v1
    } else {
        v0 * (v1 / v0).powf((t - t0) / (t1 - t0))
    }
}

/// The correction that takes the aliasing out of a jump in a wave (PolyBLEP), as WebAudio's oscillators are
/// band-limited.
fn blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// One sample of a wave at phase `ph` (0..1, starting at 0 rising, as WebAudio's do), `dt` the phase step.
fn wave(w: Wave, ph: f64, dt: f64) -> f64 {
    match w {
        Wave::Sine => (std::f64::consts::TAU * ph).sin(),
        Wave::Sawtooth => {
            let t = (ph + 0.5).fract();
            2.0 * t - 1.0 - blep(t, dt)
        }
        Wave::Square => {
            let v = if ph < 0.5 { 1.0 } else { -1.0 };
            v + blep(ph, dt) - blep((ph + 0.5).fract(), dt)
        }
        Wave::Triangle => 4.0 * ((ph + 0.75).fract() - 0.5).abs() - 1.0,
    }
}

/// WebAudio's biquad, its coefficients worked out again each sample as the frequency glides.
#[derive(Default)]
struct Biquad {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    fn step(&mut self, kind: Filter, freq: f64, q: f64, x: f64) -> f64 {
        let f = freq.clamp(1.0, SR / 2.0 - 1.0);
        let w0 = std::f64::consts::TAU * f / SR;
        let (sn, cs) = w0.sin_cos();
        let (b0, b1, b2, a0, a1, a2) = match kind {
            // the low and high passes take Q in decibels
            Filter::Lowpass | Filter::Highpass => {
                let alpha = sn / (2.0 * 10f64.powf(q / 20.0));
                if kind == Filter::Lowpass {
                    (
                        (1.0 - cs) / 2.0,
                        1.0 - cs,
                        (1.0 - cs) / 2.0,
                        1.0 + alpha,
                        -2.0 * cs,
                        1.0 - alpha,
                    )
                } else {
                    (
                        (1.0 + cs) / 2.0,
                        -(1.0 + cs),
                        (1.0 + cs) / 2.0,
                        1.0 + alpha,
                        -2.0 * cs,
                        1.0 - alpha,
                    )
                }
            }
            Filter::Bandpass => {
                let alpha = sn / (2.0 * q.max(1e-4));
                (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cs, 1.0 - alpha)
            }
        };
        let y = (b0 * x + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2) / a0;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// mulberry32: the white noise and the noise's start points, the same every run.
fn mulberry32(seed: &mut u32) -> f64 {
    *seed = seed.wrapping_add(0x6d2b79f5);
    let mut t = *seed;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    ((t ^ (t >> 14)) as f64) / 4294967296.0
}

/// One second of white noise, looped by every burst (the JS `this.noise`).
fn noise() -> &'static [f32] {
    static NOISE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    NOISE.get_or_init(|| {
        let mut seed = 0x5eed_u32;
        (0..RATE).map(|_| (mulberry32(&mut seed) * 2.0 - 1.0) as f32).collect()
    })
}

/// How long a voice sounds, and a little more for its filter to ring out.
fn voice_len(v: &Voice) -> f64 {
    match *v {
        Voice::Ring { len, .. } => len as f64,
        Voice::Burst { len, .. } => len as f64 + 0.03,
        Voice::Zap { .. } => 0.2,
        Voice::Motor { len, .. } => len as f64 + 0.03,
    }
}

/// Renders voices into one buffer of samples at RATE, after the master level. `seed` picks where each burst starts
/// in the noise (the JS picks at random).
pub fn render_voices(vs: &[Voice], seed: u32) -> Vec<f32> {
    let len = vs.iter().map(voice_len).fold(0.0, f64::max);
    let n = (len * SR).ceil() as usize;
    let mut out = vec![0f32; n];
    let mut seed = seed;
    let nz = noise();
    for v in vs {
        match *v {
            Voice::Ring {
                freq,
                vol,
                len,
                wave: w,
            } => {
                let (f0, len) = (freq as f64, len as f64);
                let mut ph = 0.0;
                let stop = (len * SR) as usize;
                for (i, o) in out.iter_mut().enumerate().take(stop) {
                    let t = i as f64 / SR;
                    let f = exp_ramp(t, 0.0, f0, len, f0 * 0.7);
                    let g = exp_ramp(t, 0.0, vol as f64, len, 0.001);
                    *o += (wave(w, ph, f / SR) * g) as f32;
                    ph = (ph + f / SR).fract();
                }
            }
            Voice::Burst {
                filter,
                freq,
                q,
                vol,
                len,
                to,
            } => {
                let len = len as f64;
                let start = (mulberry32(&mut seed) * SR) as usize;
                let stop = (len * SR) as usize;
                let mut bq = Biquad::default();
                for (i, o) in out.iter_mut().enumerate() {
                    let t = i as f64 / SR;
                    let x = if i < stop {
                        nz[(start + i) % nz.len()] as f64
                    } else {
                        0.0
                    };
                    let f = exp_ramp(t, 0.0, freq as f64, len, to as f64);
                    let y = bq.step(filter, f, q as f64, x);
                    let g = exp_ramp(t, 0.0, vol as f64, len, 0.001);
                    *o += (y * g) as f32;
                }
            }
            Voice::Zap { freq } => {
                let mut ph = 0.0;
                for (i, o) in out.iter_mut().enumerate().take((0.2 * SR) as usize) {
                    let t = i as f64 / SR;
                    let f = exp_ramp(t, 0.0, freq as f64, 0.17, 170.0);
                    let g = exp_ramp(t, 0.0, 0.2, 0.19, 0.001);
                    *o += (wave(Wave::Square, ph, f / SR) * g) as f32;
                    ph = (ph + f / SR).fract();
                }
            }
            Voice::Motor { freq, len } => {
                let len = len as f64;
                let stop = (len * SR) as usize;
                let (mut ph, mut bq) = (0.0, Biquad::default());
                for (i, o) in out.iter_mut().enumerate() {
                    let t = i as f64 / SR;
                    let x = if i < stop {
                        // the 9 Hz warble adds up to 9 Hz to the falling pitch
                        let f =
                            exp_ramp(t, 0.0, freq as f64, len, 48.0) + (std::f64::consts::TAU * 9.0 * t).sin() * 9.0;
                        let s = wave(Wave::Sawtooth, ph, f.abs() / SR);
                        ph = (ph + f / SR).rem_euclid(1.0);
                        s
                    } else {
                        0.0
                    };
                    let y = bq.step(Filter::Lowpass, 420.0, 1.0, x);
                    let g = if t < 0.08 {
                        exp_ramp(t, 0.0, 0.0001, 0.08, 0.16)
                    } else {
                        exp_ramp(t, 0.08, 0.16, len, 0.001)
                    };
                    *o += (y * g) as f32;
                }
            }
        }
    }
    for s in out.iter_mut() {
        *s *= OUT;
    }
    out
}

/// One sound, rendered.
pub fn render(name: &str, p: &SoundParams, seed: u32) -> Vec<f32> {
    render_voices(&voices(name, p), seed)
}

/// Samples as a 16-bit mono WAV file in memory.
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend(b"RIFF");
    b.extend((36 + data).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes()); // PCM
    b.extend(1u16.to_le_bytes()); // mono
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data.to_le_bytes());
    for &s in samples {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

/// Writes every sound (and the variants a field makes: a killing cut, a soft landing) to `<name>.wav` in `dir`, so
/// they can be listened to and checked. Returns the files written.
pub fn write_wavs(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut files = Vec::new();
    let mut write = |file: String, s: Vec<f32>| -> io::Result<()> {
        let path = dir.join(file);
        std::fs::write(&path, wav_bytes(&s))?;
        files.push(path);
        Ok(())
    };
    for &name in NAMES {
        write(format!("{name}.wav"), render(name, &SoundParams::default(), 1))?;
    }
    let cut = SoundParams { cut: true, ..default() };
    write("finish-cut.wav".into(), render("finish", &cut, 1))?;
    write("zdie-cut.wav".into(), render("zdie", &cut, 1))?;
    write(
        "clang-hard.wav".into(),
        render("clang", &SoundParams { j: 60.0, ..default() }, 1),
    )?;
    write(
        "shove-hard.wav".into(),
        render("shove", &SoundParams { j: 5000.0, ..default() }, 1),
    )?;
    write(
        "beam-full.wav".into(),
        render("beam", &SoundParams { load: 1.0, ..default() }, 1),
    )?;
    let mut hum = HumSynth::new(Arc::new(HumState::default()));
    hum.state.set(0.6, 0.8, 1.0);
    write(
        "hum.wav".into(),
        (0..RATE * 2).map(|_| hum.next().unwrap_or(0.0)).collect(),
    )?;
    Ok(files)
}

// ---------------------------------------------------------------- playing them in Bevy

/// A rendered sound, as a Bevy audio source.
#[derive(Asset, TypePath, Clone)]
pub struct Synth {
    pub samples: Arc<[f32]>,
}

pub struct SynthDecoder {
    samples: Arc<[f32]>,
    at: usize,
}

impl Iterator for SynthDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.samples.get(self.at).copied();
        self.at += 1;
        s
    }
}

impl Source for SynthDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.at))
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(self.samples.len() as f64 / SR))
    }
}

impl Decodable for Synth {
    type Decoder = SynthDecoder;
    fn decoder(&self) -> SynthDecoder {
        SynthDecoder {
            samples: self.samples.clone(),
            at: 0,
        }
    }
}

/// Ask for a sound: write one of these (or use `Sfx`).
#[derive(Message, Clone, Debug)]
pub struct PlaySound {
    pub name: String,
    pub params: SoundParams,
}

/// The sounds rendered so far, by their voices, and when each kind last played.
#[derive(Resource, Default)]
pub struct SoundBank {
    made: HashMap<u64, Handle<Synth>>,
    last: HashMap<String, f64>,
    seed: u32,
    /// no sound at all (the JS `window.__mute`)
    pub muted: bool,
}

/// The key a sound is kept under: its voices, rounded finer than the ear can tell.
fn key(vs: &[Voice]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let q = |v: f32, step: f32| (v / step).round() as i64;
    for v in vs {
        match *v {
            Voice::Ring { freq, vol, len, wave } => (0, q(freq.ln(), 0.004), q(vol, 0.01), q(len, 0.005), wave as u8),
            Voice::Burst {
                filter,
                freq,
                q: qq,
                vol,
                len,
                to,
            } => {
                h.write_i64(q(to.ln(), 0.004));
                (
                    1,
                    q(freq.ln(), 0.004),
                    q(vol, 0.01) * 1000 + q(qq, 0.05),
                    q(len, 0.005),
                    filter as u8,
                )
            }
            Voice::Zap { freq } => (2, q(freq.ln(), 0.004), 0, 0, 0),
            Voice::Motor { freq, len } => (3, q(freq, 1.0), 0, q(len, 0.005), 0),
        }
        .hash(&mut h);
    }
    h.finish()
}

impl SoundBank {
    /// The sound for these voices, rendered now if it has not been.
    fn get(&mut self, vs: &[Voice], assets: &mut Assets<Synth>) -> Handle<Synth> {
        let k = key(vs);
        if let Some(h) = self.made.get(&k) {
            return h.clone();
        }
        if self.made.len() > 600 {
            self.made.clear(); // a game that keeps asking for new impulses: start again rather than grow
        }
        self.seed = self.seed.wrapping_add(1);
        let h = assets.add(Synth {
            samples: render_voices(vs, self.seed).into(),
        });
        self.made.insert(k, h.clone());
        h
    }
}

/// Sends sounds to play: `sfx.play("clang", SoundParams { j: 30.0, ..default() })`.
#[derive(SystemParam)]
pub struct Sfx<'w> {
    out: MessageWriter<'w, PlaySound>,
}

impl Sfx<'_> {
    pub fn play(&mut self, name: &str, params: SoundParams) {
        self.out.write(PlaySound {
            name: name.to_string(),
            params,
        });
    }
}

/// The synthesised sounds and the engine hum.
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Synth>()
            .add_audio_source::<HumSynthSource>()
            .add_message::<PlaySound>()
            .init_resource::<SoundBank>()
            .insert_resource(Hum(Arc::new(HumState::default())))
            .add_systems(Startup, (render_all, start_hum))
            .add_systems(Update, play_sounds);
    }
}

/// Every sound with its usual parameters, rendered at start-up.
fn render_all(mut bank: ResMut<SoundBank>, mut assets: ResMut<Assets<Synth>>) {
    let p = SoundParams::default();
    for &name in NAMES {
        let vs = voices(name, &p);
        if !vs.is_empty() {
            bank.get(&vs, &mut assets);
        }
    }
}

fn play_sounds(
    mut commands: Commands,
    mut asks: MessageReader<PlaySound>,
    mut bank: ResMut<SoundBank>,
    mut assets: ResMut<Assets<Synth>>,
    time: Res<Time<Real>>,
) {
    let now = time.elapsed_secs_f64();
    for ask in asks.read() {
        if bank.muted {
            continue;
        }
        let last = bank.last.get(&ask.name).copied().unwrap_or(-1.0);
        if now - last < gap(&ask.name) {
            continue;
        }
        bank.last.insert(ask.name.clone(), now);
        let vs = voices(&ask.name, &ask.params);
        if vs.is_empty() {
            continue;
        }
        let h = bank.get(&vs, &mut assets);
        commands.spawn((AudioPlayer(h), PlaybackSettings::DESPAWN));
    }
}

// ---------------------------------------------------------------- the hum

/// The hum's targets, shared with the audio thread (f32 bits).
#[derive(Default)]
pub struct HumState {
    gain: AtomicU32,
    filter: AtomicU32,
    pitch: AtomicU32,
    set: AtomicU32,
}

impl HumState {
    /// The JS `hum(power, heat, rate)`: louder and brighter with the blade's power and heat, lower when the game
    /// is slowed.
    pub fn set(&self, power: f32, heat: f32, rate: f32) {
        let gain = (0.035 + power * 0.28) * (0.3 + heat.min(1.3) * 0.7);
        let filter = (220.0 + power * 1500.0) * (0.4 + rate * 0.6);
        let pitch = (58.0 + power * 34.0) * (0.6 + rate * 0.4);
        self.gain.store(gain.to_bits(), Ordering::Relaxed);
        self.filter.store(filter.to_bits(), Ordering::Relaxed);
        self.pitch.store(pitch.to_bits(), Ordering::Relaxed);
        self.set.store(1, Ordering::Relaxed);
    }
    fn targets(&self) -> Option<(f64, f64, f64)> {
        if self.set.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let f = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed)) as f64;
        Some((f(&self.gain), f(&self.filter), f(&self.pitch)))
    }
}

/// The blade's hum: `hum.set(power, heat, rate)` every frame, as the JS view calls `hum()`.
#[derive(Resource, Clone)]
pub struct Hum(pub Arc<HumState>);

impl Hum {
    pub fn set(&self, power: f32, heat: f32, rate: f32) {
        self.0.set(power, heat, rate);
    }
}

/// The hum as an endless Bevy audio source.
#[derive(Asset, TypePath)]
pub struct HumSynthSource {
    state: Arc<HumState>,
}

impl Decodable for HumSynthSource {
    type Decoder = HumSynth;
    fn decoder(&self) -> HumSynth {
        HumSynth::new(self.state.clone())
    }
}

/// A sawtooth at 62 Hz and a square at 93.4 Hz through a low pass, the level, cut-off and pitch gliding to their
/// targets as WebAudio's setTargetAtTime does (time constants 0.04, 0.04 and 0.05 s).
pub struct HumSynth {
    state: Arc<HumState>,
    gain: f64,
    filter: f64,
    pitch: f64,
    ph1: f64,
    ph2: f64,
    bq: Biquad,
}

impl HumSynth {
    fn new(state: Arc<HumState>) -> Self {
        HumSynth {
            state,
            gain: 0.0,
            filter: 240.0,
            pitch: 62.0,
            ph1: 0.0,
            ph2: 0.0,
            bq: Biquad::default(),
        }
    }
}

impl Iterator for HumSynth {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some((g, f, p)) = self.state.targets() {
            let k = |tau: f64| 1.0 - (-1.0 / (tau * SR)).exp();
            self.gain += (g - self.gain) * k(0.04);
            self.filter += (f - self.filter) * k(0.04);
            self.pitch += (p - self.pitch) * k(0.05);
        }
        let x = wave(Wave::Sawtooth, self.ph1, self.pitch / SR) + wave(Wave::Square, self.ph2, 93.4 / SR);
        self.ph1 = (self.ph1 + self.pitch / SR).fract();
        self.ph2 = (self.ph2 + 93.4 / SR).fract();
        let y = self.bq.step(Filter::Lowpass, self.filter, 1.0, x);
        Some((y * self.gain) as f32 * OUT)
    }
}

impl Source for HumSynth {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn start_hum(mut commands: Commands, hum: Res<Hum>, mut assets: ResMut<Assets<HumSynthSource>>) {
    let h = assets.add(HumSynthSource { state: hum.0.clone() });
    commands.spawn((AudioPlayer(h), PlaybackSettings::ONCE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |a, &b| a.max(b.abs()))
    }

    /// Every sound renders: finite, audible, no louder than the JS graph can be, and as long as its longest voice.
    #[test]
    fn every_sound_renders() {
        for &name in NAMES {
            let s = render(name, &SoundParams::default(), 1);
            assert!(!s.is_empty(), "{name} is silent");
            assert!(s.iter().all(|v| v.is_finite()), "{name} has a bad sample");
            let p = peak(&s);
            assert!(p > 0.002 && p < 1.5, "{name} peaks at {p}");
        }
        // the longest voices: finish's 1.1 s boom, the vent's 1.2 s hiss
        let n = |name: &str| render(name, &SoundParams::default(), 1).len() as f64 / SR;
        assert!((n("finish") - 1.1).abs() < 0.01);
        assert!((n("vent") - 1.23).abs() < 0.01);
        assert!((n("trigger") - 0.08).abs() < 0.01);
        // a soft landing and a noticed robot make no sound
        assert!(
            voices(
                "land",
                &SoundParams {
                    hard: false,
                    ..default()
                }
            )
            .is_empty()
        );
        assert!(
            voices(
                "notice",
                &SoundParams {
                    robot: true,
                    ..default()
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_sound() {
        assert_eq!(
            render("discharge", &SoundParams::default(), 7),
            render("discharge", &SoundParams::default(), 7)
        );
    }

    #[test]
    fn wav_is_well_formed() {
        let w = wav_bytes(&[0.0, 0.5, -1.0]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(i16::from_le_bytes([w[44 + 4], w[45 + 4]]), -32767);
    }
}
