// Procedural sound effects, ambience and music (all synthesized at startup).
use crate::blocks::Mat;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::mpsc::{channel, Receiver};

const SR: f32 = 44100.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Step(Mat),
    Break(Mat),
    Place(Mat),
    Land,
    Splash,
    Swim,
    Click,
    Drip,
    Whoosh,
    Hiss,
    Pop,
    Thunder,
    Hurt,
    DoorOpen,
    DoorClose,
    /// an animal call (see `voice`), variants are pitch steps
    Call(u8),
    /// villager babble, 0 = low voice, 1 = high voice
    Babble(u8),
    /// a sleeper snoring: 0 = deep, 1 = light (variants: different breaths)
    Snore(u8),
    /// eerie sounds of the deep caves: 0 a low moan, 1 a distant rockfall, 2 a breathy echo
    Cave,
    /// burning wood: soft roar with pops and snaps
    Crackle,
}

/// animal voices
pub mod voice {
    pub const COW: u8 = 0;
    pub const SHEEP: u8 = 1;
    pub const GOAT: u8 = 2;
    pub const PIG: u8 = 3;
    pub const BOAR: u8 = 4;
    pub const HEN: u8 = 5;
    pub const DUCK: u8 = 6;
    pub const HORSE: u8 = 7;
    pub const HOWL: u8 = 8;
    pub const FOX: u8 = 9;
    pub const BEAR: u8 = 10;
    pub const FROG: u8 = 11;
    pub const CROW: u8 = 12;
    pub const SQUEAK: u8 = 13;
    pub const DEER: u8 = 14;
    pub const CAMEL: u8 = 15;
    pub const PENGUIN: u8 = 16;
    pub const BARK: u8 = 17;
    pub const COUNT: u8 = 18;
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Amb {
    Wind,
    Birds,
    Crickets,
    Cave,
    Ocean,
    Glade,
    Lava,
    Underwater,
    Rain,
    RainIndoor,
}

pub const AMBS: [Amb; 10] = [Amb::Wind, Amb::Birds, Amb::Crickets, Amb::Cave, Amb::Ocean, Amb::Glade, Amb::Lava, Amb::Underwater, Amb::Rain, Amb::RainIndoor];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Sfx(Sfx, u8),
    Amb(Amb),
    Music(u8),
}

// ------------------------------------------------------------------ synthesis helpers
struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xffffff) as f32 / 16777216.0
    }
    fn u(&mut self) -> u32 {
        self.f();
        self.0
    }
    fn n(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

fn lp_coef(fc: f32) -> f32 {
    1.0 - (-TAU * fc / SR).exp()
}

struct Lp {
    y: f32,
}
impl Lp {
    fn run(&mut self, x: f32, fc: f32) -> f32 {
        self.y += lp_coef(fc) * (x - self.y);
        self.y
    }
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR) as usize]
}

fn env(t: f32, a: f32, d: f32) -> f32 {
    if t < a { t / a } else { (-(t - a) / d).exp() }
}

/// noise grain with filtering, added into `out` at time `at`
#[allow(clippy::too_many_arguments)]
fn grain(out: &mut [f32], seed: u32, at: f32, dur: f32, lp: f32, hp: f32, amp: f32, decay: f32) {
    let mut rng = Rng(seed | 1);
    let s = (at * SR) as usize;
    let n = (dur * SR) as usize;
    let mut l1 = Lp { y: 0.0 };
    let mut l2 = Lp { y: 0.0 };
    for i in 0..n {
        if s + i >= out.len() {
            break;
        }
        let t = i as f32 / SR;
        let x = rng.n();
        let a = l1.run(x, lp);
        let h = a - l2.run(a, hp);
        out[s + i] += h * amp * env(t, 0.002, decay);
    }
}

fn tone(out: &mut [f32], at: f32, dur: f32, f0: f32, f1: f32, amp: f32, decay: f32) {
    let s = (at * SR) as usize;
    let n = (dur * SR) as usize;
    let mut ph = 0.0f32;
    for i in 0..n {
        if s + i >= out.len() {
            break;
        }
        let t = i as f32 / SR;
        let f = f0 + (f1 - f0) * (t / dur);
        ph += TAU * f / SR;
        out[s + i] += ph.sin() * amp * env(t, 0.003, decay);
    }
}

fn normalize(v: &mut [f32], peak: f32) {
    let m = v.iter().fold(0.0f32, |a, &b| a.max(b.abs())).max(1e-6);
    for x in v.iter_mut() {
        *x *= peak / m;
    }
}

/// make a loop seamless by crossfading the tail into the head
fn make_loop(mut v: Vec<f32>, fade: f32) -> Vec<f32> {
    let x = (fade * SR) as usize;
    let l = v.len() - x;
    for i in 0..x {
        let k = i as f32 / x as f32;
        v[i] = v[i] * k + v[l + i] * (1.0 - k);
    }
    v.truncate(l);
    v
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let n = samples.len();
    let mut out = Vec::with_capacity(44 + n * 2);
    let data_len = (n * 2) as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&((SR as u32) * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

// ------------------------------------------------------------------ realistic material sounds
// Physically-inspired: noise grains (crumbling material) + resonant body modes + short room tail.

struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(kind: u8, f: f32, q: f32) -> Biquad {
        let w = TAU * f.min(SR * 0.45) / SR;
        let (s, c) = (w.sin(), w.cos());
        let al = s / (2.0 * q);
        let (b0, b1, b2, a0, a1, a2) = match kind {
            0 => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al), // lowpass
            1 => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al), // highpass
            _ => (al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al), // bandpass (0 dB peak)
        };
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

fn filt(v: &mut [f32], kind: u8, f: f32, q: f32) {
    let mut b = Biquad::new(kind, f, q);
    for x in v.iter_mut() {
        *x = b.run(*x);
    }
}

/// one tiny crackle: a few ms of noise with an exponential tail
fn micro(o: &mut [f32], r: &mut Rng, at: f32, len: f32, amp: f32) {
    let s = (at * SR) as usize;
    let n = (len * SR) as usize;
    for i in 0..n {
        if s + i >= o.len() {
            break;
        }
        let t = i as f32 / n as f32;
        o[s + i] += r.n() * amp * (-t * 5.0).exp();
    }
}

/// short early-reflection room so sounds sit in a space instead of a void
fn room(v: &mut Vec<f32>, wet: f32) {
    let taps = [(0.011, 0.5), (0.017, 0.38), (0.029, 0.27), (0.041, 0.2), (0.057, 0.13), (0.073, 0.08)];
    let extra = (0.12 * SR) as usize;
    let dry = v.clone();
    v.resize(dry.len() + extra, 0.0);
    for (d, g) in taps {
        let off = (d * SR) as usize;
        for i in 0..dry.len() {
            v[i + off] += dry[i] * g * wet;
        }
    }
    let mut lp = Biquad::new(0, 6000.0, 0.7);
    for x in v.iter_mut() {
        *x = lp.run(*x);
    }
}

struct MatSnd {
    grains: usize,
    spread: f32,     // seconds over which grains happen
    grain_len: f32,  // seconds
    lp: f32,
    hp: f32,
    modes: &'static [(f32, f32, f32)], // freq, Q, gain
    thud: f32,
    rustle: f32,
}

fn mat_snd(m: Mat) -> MatSnd {
    match m {
        Mat::Grass => MatSnd { grains: 16, spread: 0.09, grain_len: 0.006, lp: 3800.0, hp: 350.0, modes: &[], thud: 0.35, rustle: 0.5 },
        Mat::Dirt => MatSnd { grains: 14, spread: 0.08, grain_len: 0.008, lp: 2000.0, hp: 140.0, modes: &[], thud: 0.6, rustle: 0.1 },
        Mat::Stone => MatSnd { grains: 11, spread: 0.06, grain_len: 0.003, lp: 8000.0, hp: 1200.0, modes: &[(1150.0, 9.0, 0.5), (2300.0, 12.0, 0.35), (3400.0, 14.0, 0.2)], thud: 0.45, rustle: 0.0 },
        Mat::Wood => MatSnd { grains: 3, spread: 0.012, grain_len: 0.004, lp: 5000.0, hp: 250.0, modes: &[(185.0, 14.0, 1.0), (430.0, 16.0, 0.7), (870.0, 12.0, 0.4), (1520.0, 10.0, 0.2)], thud: 0.35, rustle: 0.0 },
        Mat::Sand => MatSnd { grains: 28, spread: 0.14, grain_len: 0.004, lp: 6500.0, hp: 1600.0, modes: &[], thud: 0.15, rustle: 0.2 },
        Mat::Snow => MatSnd { grains: 20, spread: 0.13, grain_len: 0.007, lp: 3200.0, hp: 900.0, modes: &[(1700.0, 3.0, 0.4)], thud: 0.25, rustle: 0.0 },
        Mat::Leaves => MatSnd { grains: 10, spread: 0.12, grain_len: 0.01, lp: 7000.0, hp: 1800.0, modes: &[], thud: 0.05, rustle: 1.0 },
        Mat::Glass | Mat::Crystal => MatSnd { grains: 4, spread: 0.01, grain_len: 0.002, lp: 12000.0, hp: 2500.0, modes: &[(3100.0, 40.0, 0.5), (4700.0, 50.0, 0.4), (6300.0, 45.0, 0.3)], thud: 0.1, rustle: 0.0 },
        Mat::Liquid => MatSnd { grains: 8, spread: 0.1, grain_len: 0.01, lp: 1500.0, hp: 150.0, modes: &[], thud: 0.2, rustle: 0.0 },
    }
}

/// generic material impact: grains (crumble) + body resonances + low thud + rustle
fn impact(m: Mat, seed: u32, intensity: f32, dur: f32, grain_mul: f32, spread_mul: f32, thud_mul: f32) -> Vec<f32> {
    let p = mat_snd(m);
    let mut r = Rng(seed.wrapping_mul(2654435761) | 1);
    let pitch = 0.88 + r.f() * 0.24; // natural variation
    let mut grains = buf(dur);
    let n = ((p.grains as f32) * grain_mul).max(1.0) as usize;
    for k in 0..n {
        // grains cluster at the start and thin out (like real crumbling)
        let u = r.f();
        let at = u * u * p.spread * spread_mul;
        let amp = (1.0 - k as f32 / n as f32 * 0.5) * (0.4 + r.f() * 0.6);
        let gl = p.grain_len * (0.6 + r.f() * 0.8);
        micro(&mut grains, &mut r, at, gl, amp);
    }
    filt(&mut grains, 0, p.lp * pitch, 0.7);
    filt(&mut grains, 1, p.hp * pitch, 0.7);
    let mut out = grains.clone();
    // resonant body
    for &(f, q, g) in p.modes {
        let mut v = grains.clone();
        filt(&mut v, 2, f * pitch * (0.97 + r.f() * 0.06), q);
        for i in 0..out.len() {
            out[i] += v[i] * g * 3.0;
        }
    }
    // low thud: lowpassed noise burst
    if p.thud > 0.0 {
        let mut th = buf(dur);
        let len = (0.05 * SR) as usize;
        for i in 0..len.min(th.len()) {
            let t = i as f32 / len as f32;
            th[i] = r.n() * (-t * 4.0).exp();
        }
        filt(&mut th, 0, 180.0 * pitch, 1.2);
        filt(&mut th, 0, 260.0 * pitch, 0.7);
        for i in 0..out.len() {
            out[i] += th[i] * p.thud * thud_mul * 6.0;
        }
    }
    // rustle: band-limited noise with fluttering amplitude
    if p.rustle > 0.0 {
        let mut ru = buf(dur);
        let total = (p.spread * spread_mul * 1.6 + 0.05).min(dur);
        let len = (total * SR) as usize;
        let mut flutter = 0.0f32;
        for i in 0..len.min(ru.len()) {
            let t = i as f32 / len as f32;
            if i % 220 == 0 {
                flutter = r.f().powf(2.0);
            }
            ru[i] = r.n() * flutter * (1.0 - t).powf(1.5);
        }
        filt(&mut ru, 1, 2500.0, 0.7);
        filt(&mut ru, 0, 9000.0, 0.7);
        for i in 0..out.len() {
            out[i] += ru[i] * p.rustle * 0.6;
        }
    }
    // soft clip for a little density
    for x in out.iter_mut() {
        *x = (*x * 1.5).tanh();
    }
    room(&mut out, 0.35);
    normalize(&mut out, intensity);
    out
}

fn shatter(seed: u32, crystal: bool) -> Vec<f32> {
    let mut r = Rng(seed * 7 + 3);
    let dur = if crystal { 1.1 } else { 0.7 };
    let mut o = buf(dur);
    // initial crack
    let mut crack = buf(0.03);
    micro(&mut crack, &mut r, 0.0, 0.012, 1.0);
    filt(&mut crack, 1, 1500.0, 0.7);
    for i in 0..crack.len() {
        o[i] += crack[i] * 1.2;
    }
    // falling shards: each a short click exciting a high resonance
    let shards = if crystal { 26 } else { 40 };
    for _ in 0..shards {
        let at = 0.01 + r.f().powf(1.8) * (dur * 0.55);
        let mut ex = buf(0.25);
        micro(&mut ex, &mut r, 0.0, 0.002, 1.0);
        let f = if crystal { [1760.0, 2093.0, 2349.0, 2637.0, 3136.0, 3520.0][(r.f() * 6.0) as usize % 6] } else { 2500.0 + r.f() * 6000.0 };
        let q = if crystal { 120.0 } else { 35.0 + r.f() * 40.0 };
        filt(&mut ex, 2, f, q);
        let s = (at * SR) as usize;
        let g = (0.3 + r.f() * 0.7) * if crystal { 5.0 } else { 3.0 };
        for i in 0..ex.len() {
            if s + i < o.len() {
                o[s + i] += ex[i] * g;
            }
        }
    }
    room(&mut o, 0.4);
    normalize(&mut o, 0.8);
    o
}

fn step(m: Mat, seed: u32, loud: f32) -> Vec<f32> {
    match m {
        Mat::Liquid => {
            let mut o = splash(seed + 40, false);
            for x in o.iter_mut() {
                *x *= 0.5;
            }
            o
        }
        _ => impact(m, seed + 1000, 0.42 * loud, 0.3, 0.45, 0.7, 0.6),
    }
}

fn break_snd(m: Mat, seed: u32) -> Vec<f32> {
    match m {
        Mat::Glass => shatter(seed, false),
        Mat::Crystal => shatter(seed, true),
        _ => {
            // main crunch + falling debris tail
            let mut o = impact(m, seed + 2000, 0.85, 0.6, 1.6, 1.8, 1.2);
            let tail = impact(m, seed + 2500, 0.25, 0.6, 0.6, 2.5, 0.3);
            let off = (0.09 * SR) as usize;
            for i in 0..tail.len() {
                if i + off < o.len() {
                    o[i + off] += tail[i];
                }
            }
            normalize(&mut o, 0.85);
            o
        }
    }
}

fn place_snd(m: Mat, seed: u32) -> Vec<f32> {
    match m {
        Mat::Glass | Mat::Crystal => impact(m, seed + 3000, 0.6, 0.4, 1.0, 1.0, 1.0),
        _ => impact(m, seed + 3000, 0.75, 0.35, 0.7, 0.5, 1.6),
    }
}

fn splash(seed: u32, big: bool) -> Vec<f32> {
    let mut r = Rng(seed + 991);
    let dur = if big { 1.1 } else { 0.55 };
    let mut o = buf(dur);
    // broadband splash body with a falling cutoff
    let mut l = Lp { y: 0.0 };
    for i in 0..o.len() {
        let t = i as f32 / SR;
        let fc = 4500.0 * (-t * 6.0).exp() + 400.0;
        o[i] += l.run(r.n(), fc) * env(t, 0.008, dur * 0.25);
    }
    // droplets falling back
    for _ in 0..if big { 30 } else { 10 } {
        let at = 0.05 + r.f() * dur * 0.7;
        let s = (at * SR) as usize;
        let mut ex = buf(0.06);
        micro(&mut ex, &mut r, 0.0, 0.003, 1.0);
        filt(&mut ex, 2, 1200.0 + r.f() * 2500.0, 6.0);
        for i in 0..ex.len() {
            if s + i < o.len() {
                o[s + i] += ex[i] * 0.8;
            }
        }
    }
    // bubbles: real bubbles ring with a rising pitch
    for _ in 0..if big { 12 } else { 5 } {
        let at = r.f() * dur * 0.8;
        let f = 500.0 + r.f() * 900.0;
        let s = (at * SR) as usize;
        let n = (0.04 * SR) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            if s + i >= o.len() {
                break;
            }
            let t = i as f32 / SR;
            ph += TAU * f * (1.0 + t * 12.0) / SR;
            o[s + i] += ph.sin() * (-t * 90.0).exp() * 0.12;
        }
    }
    room(&mut o, 0.3);
    normalize(&mut o, if big { 0.8 } else { 0.4 });
    o
}

fn pop() -> Vec<f32> {
    // soft "plop" for picking items up: short rising blip + tiny click
    let mut o = buf(0.12);
    let n = o.len();
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR;
        ph += TAU * (500.0 + t * 6000.0) / SR;
        o[i] = ph.sin() * (-t * 45.0).exp();
    }
    filt(&mut o, 0, 4000.0, 0.7);
    normalize(&mut o, 0.35);
    o
}

fn door_open() -> Vec<f32> {
    // latch click, then a short wooden creak from the hinge (stick-slip pulses)
    let mut r = Rng(5150);
    let mut o = buf(0.55);
    micro(&mut o, &mut r, 0.0, 0.006, 0.8);
    let n = o.len();
    let mut ph = 0.0f32;
    let mut t_next = 0.04f32;
    for i in 0..n {
        let t = i as f32 / SR;
        if t < 0.04 {
            continue;
        }
        // the creak: pulse train whose rate wanders, like wood rubbing on metal
        let rate = 95.0 + 60.0 * ((t * 7.0).sin() * 0.5 + 0.5) + 40.0 * (t * 23.0).sin();
        ph += rate / SR;
        if t >= t_next {
            t_next = t + 1.0 / rate * (0.85 + 0.3 * r.f());
        }
        let pulse = (-(ph.fract()) * 18.0).exp();
        let env = ((t - 0.04) * 20.0).min(1.0) * (1.0 - ((t - 0.04) / 0.48).clamp(0.0, 1.0)).powf(1.5);
        o[i] += pulse * env * 0.7;
    }
    filt(&mut o, 2, 900.0, 3.0);
    let mut k = impact(Mat::Wood, 311, 0.25, 0.08, 0.5, 0.5, 0.5);
    k.resize(o.len(), 0.0);
    for i in 0..o.len() {
        o[i] += k[i] * 0.4;
    }
    normalize(&mut o, 0.5);
    o
}

fn door_close() -> Vec<f32> {
    // the leaf hits the frame (wooden thud) and the latch clicks
    let mut o = impact(Mat::Wood, 733, 0.9, 0.3, 0.8, 0.6, 1.8);
    let mut r = Rng(91);
    micro(&mut o, &mut r, 0.012, 0.005, 0.9);
    micro(&mut o, &mut r, 0.05, 0.004, 0.5);
    filt(&mut o, 0, 2500.0, 0.7);
    normalize(&mut o, 0.6);
    o
}

fn hurt() -> Vec<f32> {
    // short thud plus a falling grunt-like tone
    let mut o = impact(Mat::Dirt, 51, 0.5, 0.3, 0.6, 0.5, 1.5);
    let n = o.len().min((0.22 * SR) as usize);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR;
        ph += TAU * (230.0 - t * 500.0) / SR;
        let tone = (ph.sin() + 0.4 * (ph * 2.0).sin()).tanh();
        o[i] += tone * 0.6 * (t * 60.0).min(1.0) * (-t * 14.0).exp();
    }
    filt(&mut o, 0, 1800.0, 0.7);
    normalize(&mut o, 0.6);
    o
}

fn click() -> Vec<f32> {
    let mut r = Rng(9);
    let mut o = buf(0.05);
    micro(&mut o, &mut r, 0.0, 0.004, 1.0);
    filt(&mut o, 2, 2200.0, 4.0);
    normalize(&mut o, 0.35);
    o
}

fn drip(seed: u32) -> Vec<f32> {
    let mut r = Rng(seed + 17);
    let mut o = buf(1.4);
    let f = 900.0 + r.f() * 900.0;
    // a drop is a short rising "plip"
    for (k, a) in [(0.0, 1.0), (0.23, 0.32), (0.47, 0.12), (0.71, 0.05)] {
        let s = (k * SR) as usize;
        let n = (0.05 * SR) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            if s + i >= o.len() {
                break;
            }
            let t = i as f32 / SR;
            ph += TAU * f * (1.0 + t * 18.0) / SR;
            o[s + i] += ph.sin() * (-t * 70.0).exp() * a;
        }
    }
    filt(&mut o, 0, 5000.0, 0.7);
    normalize(&mut o, 0.45);
    o
}

fn whoosh() -> Vec<f32> {
    let mut r = Rng(4242);
    let mut o = buf(0.45);
    let n = o.len();
    for i in 0..n {
        let t = i as f32 / n as f32;
        o[i] = r.n() * (t * std::f32::consts::PI).sin().powf(2.0);
    }
    let mut b = Biquad::new(2, 600.0, 1.2);
    let mut b2 = Biquad::new(2, 1400.0, 1.2);
    for i in 0..n {
        let x = o[i];
        o[i] = b.run(x) + b2.run(x) * 0.5;
    }
    normalize(&mut o, 0.3);
    o
}

/// one snore: a rattling breath in through the nose (a slow buzz of the soft palate),
/// a pause, then a soft "pfff" breathing out
fn snore(light: bool, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed * 7 + 31);
    let len = 2.9;
    let mut o = buf(len);
    let inhale = 1.05 + r.f() * 0.35;
    let base = if light { 52.0 } else { 34.0 } * (0.9 + r.f() * 0.2);
    let mut ph = 0.0f32;
    for i in 0..o.len() {
        let t = i as f32 / SR;
        if t < inhale {
            // the buzz grows and fades with the breath, wobbling a little
            let k = t / inhale;
            let amp = (k * std::f32::consts::PI).sin().powf(0.8);
            let f = base * (1.0 + 0.25 * k + 0.06 * (t * 9.0).sin());
            ph += f / SR;
            // a pulse train (each flap of the palate) with breathy noise
            let flap = (ph.fract() * std::f32::consts::TAU).cos().max(0.0).powi(6);
            o[i] = (flap * 0.9 + r.n() * 0.35) * amp;
        }
    }
    filt(&mut o, 0, if light { 900.0 } else { 600.0 }, 0.8);
    filt(&mut o, 0, 1400.0, 0.7);
    filt(&mut o, 1, 22.0, 0.7);
    // breathing out through the lips
    let mut ex = buf(len);
    let start = inhale + 0.35;
    for i in 0..ex.len() {
        let t = i as f32 / SR - start;
        if t > 0.0 && t < 1.0 {
            let amp = (t / 0.15).min(1.0) * (1.0 - t).powi(2);
            ex[i] = r.n() * amp * 0.9;
        }
    }
    filt(&mut ex, 1, 500.0, 0.7);
    filt(&mut ex, 0, if light { 2600.0 } else { 1800.0 }, 0.9);
    for i in 0..o.len() {
        o[i] += ex[i];
    }
    normalize(&mut o, 0.5);
    o
}

/// the deep caves: something moans far away, rocks tumble somewhere, a breath echoes
fn cave_sound(kind: u8) -> Vec<f32> {
    let mut r = Rng(kind as u32 * 97 + 5);
    let len = 4.5;
    let mut o = buf(len);
    match kind {
        0 => {
            // a low, slowly bending moan with a wavering tremolo
            let (mut p1, mut p2) = (0.0f32, 0.0f32);
            for i in 0..o.len() {
                let t = i as f32 / SR;
                let k = t / len;
                let f = 70.0 + 25.0 * (k * 3.1).sin() - 18.0 * k;
                p1 += f / SR;
                p2 += f * 1.505 / SR;
                let amp = (k * std::f32::consts::PI).sin().powf(1.5) * (0.7 + 0.3 * (t * 5.3).sin());
                o[i] = ((p1 * TAU).sin() * 0.7 + (p2 * TAU).sin() * 0.35 + r.n() * 0.25) * amp;
            }
            filt(&mut o, 0, 420.0, 1.2);
        }
        1 => {
            // pebbles and rocks tumbling far away, muffled
            for k in 0..22 {
                let at = 0.2 + (k as f32 / 22.0).powf(0.8) * 2.4 + r.f() * 0.15;
                let big = r.f() < 0.25;
                grain(&mut o, k + 40, at, if big { 0.25 } else { 0.08 }, if big { 500.0 } else { 1500.0 }, 60.0, if big { 1.0 } else { 0.45 }, if big { 0.12 } else { 0.03 });
            }
            filt(&mut o, 0, 900.0, 0.7);
        }
        _ => {
            // a long breath of air through the tunnels, with a faint whistle
            let mut ph = 0.0f32;
            for i in 0..o.len() {
                let t = i as f32 / SR;
                let k = t / len;
                let amp = (k * std::f32::consts::PI).sin().powi(2);
                ph += (620.0 + 80.0 * (t * 0.9).sin()) / SR;
                o[i] = (r.n() * 0.8 + (ph * TAU).sin() * 0.08) * amp;
            }
            filt(&mut o, 2, 700.0, 2.0);
        }
    }
    // a big cave echoes
    for (d, g) in [(0.21f32, 0.4f32), (0.43, 0.25), (0.77, 0.15)] {
        let n = (d * SR) as usize;
        for i in (n..o.len()).rev() {
            o[i] += o[i - n] * g;
        }
    }
    normalize(&mut o, 0.5);
    o
}

fn hiss() -> Vec<f32> {
    let mut r = Rng(555);
    let mut o = buf(1.1);
    for i in 0..o.len() {
        let t = i as f32 / SR;
        o[i] = r.n() * env(t, 0.01, 0.35);
    }
    filt(&mut o, 1, 2500.0, 0.7);
    filt(&mut o, 0, 10000.0, 0.7);
    // crackles of the cooling lava
    for _ in 0..14 {
        let at = r.f() * 0.7;
        micro(&mut o, &mut r, at, 0.004, 0.8);
    }
    normalize(&mut o, 0.55);
    o
}

fn crackle(seed: u32) -> Vec<f32> {
    let mut r = Rng(seed * 7919 + 3);
    let len = 1.6;
    let mut o = buf(len);
    // the low roar of the flames
    for i in 0..o.len() {
        let t = i as f32 / SR;
        let fade = (t / 0.25).min(1.0) * ((len - t) / 0.35).clamp(0.0, 1.0);
        o[i] = r.n() * 0.18 * fade;
    }
    filt(&mut o, 0, 700.0, 0.7);
    // snaps and pops of the wood
    for _ in 0..22 {
        let at = r.f() * (len - 0.05);
        let amp = 0.3 + r.f() * 0.9;
        let l = 0.002 + r.f() * 0.004;
        micro(&mut o, &mut r, at, l, amp);
    }
    filt(&mut o, 1, 120.0, 0.7);
    normalize(&mut o, 0.5);
    o
}

fn land() -> Vec<f32> {
    let mut o = impact(Mat::Dirt, 77, 0.7, 0.4, 0.8, 0.6, 2.0);
    filt(&mut o, 0, 1500.0, 0.7);
    normalize(&mut o, 0.6);
    o
}

// ----------- ambience loops
fn brown(r: &mut Rng, n: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(n);
    let mut y = 0.0f32;
    for _ in 0..n {
        y = (y + r.n() * 0.02) * 0.998;
        v.push(y);
    }
    v
}

fn amb_rain() -> Vec<f32> {
    // outdoor rain: a bed of fine hiss plus thousands of individual drop ticks
    let mut r = Rng(31);
    let n = (12.0 * SR) as usize;
    let mut o = vec![0.0f32; n];
    for x in o.iter_mut() {
        *x = r.n() * 0.35;
    }
    filt(&mut o, 1, 900.0, 0.7);
    filt(&mut o, 0, 7000.0, 0.7);
    let mut drops = vec![0.0f32; n];
    for _ in 0..9000 {
        let at = r.f() * 11.9;
        let amp = r.f().powf(3.0) * 0.9 + 0.05;
        let len = 0.0015 + r.f() * 0.002;
        micro(&mut drops, &mut r, at, len, amp);
    }
    filt(&mut drops, 2, 3200.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR;
        o[i] = o[i] * (0.85 + 0.15 * (t * 0.37).sin()) + drops[i] * 1.6;
    }
    normalize(&mut o, 0.55);
    make_loop(o, 1.5)
}

fn amb_rain_indoor() -> Vec<f32> {
    // rain heard from inside: muffled rumble + drops tapping on the roof above
    let mut r = Rng(37);
    let n = (12.0 * SR) as usize;
    let b = brown(&mut r, n);
    let mut o = vec![0.0f32; n];
    for i in 0..n {
        o[i] = b[i] * 5.0 + r.n() * 0.04;
    }
    filt(&mut o, 0, 420.0, 0.7);
    let mut taps = vec![0.0f32; n];
    for _ in 0..1400 {
        let at = r.f() * 11.9;
        let a = 0.3 + r.f() * 0.7;
        micro(&mut taps, &mut r, at, 0.004, a);
    }
    filt(&mut taps, 2, 700.0, 2.5);
    filt(&mut taps, 0, 1200.0, 0.7);
    for i in 0..n {
        o[i] += taps[i] * 2.2;
    }
    normalize(&mut o, 0.5);
    make_loop(o, 1.5)
}

fn thunder(seed: u32) -> Vec<f32> {
    let mut r = Rng(seed * 97 + 11);
    let dur = 6.0;
    let mut o = buf(dur);
    let n = o.len();
    let b = brown(&mut r, n);
    // rolling rumble with a few bursts
    let mut envs = vec![0.0f32; n];
    let mut bursts = vec![(0.0f32, 1.0f32)];
    for _ in 0..5 {
        bursts.push((0.2 + r.f() * 3.5, 0.3 + r.f() * 0.6));
    }
    for i in 0..n {
        let t = i as f32 / SR;
        let mut e = 0.0f32;
        for &(bt, ba) in &bursts {
            if t >= bt {
                e += ba * (-(t - bt) / 1.1).exp() * (1.0 - (-(t - bt) / 0.03).exp());
            }
        }
        envs[i] = e;
    }
    for i in 0..n {
        o[i] = b[i] * 9.0 * envs[i];
    }
    filt(&mut o, 0, 260.0, 0.7);
    // initial crack
    let mut crack = buf(0.4);
    micro(&mut crack, &mut r, 0.0, 0.25, 1.0);
    filt(&mut crack, 0, 2500.0, 0.7);
    for i in 0..crack.len() {
        o[i] += crack[i] * 0.4;
    }
    for x in o.iter_mut() {
        *x = (*x * 1.4).tanh();
    }
    normalize(&mut o, 0.95);
    o
}

fn amb_wind() -> Vec<f32> {
    let mut r = Rng(1);
    let n = (14.0 * SR) as usize;
    let b = brown(&mut r, n);
    let mut o = vec![0.0; n];
    let mut l = Lp { y: 0.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        let gust = 0.55 + 0.3 * (t * 0.45).sin() + 0.15 * (t * 1.3 + 1.0).sin();
        let fc = 300.0 + 700.0 * gust;
        o[i] = l.run(b[i] * 8.0, fc) * gust;
    }
    normalize(&mut o, 0.5);
    make_loop(o, 1.5)
}

fn amb_birds() -> Vec<f32> {
    let mut r = Rng(2);
    let mut o = buf(18.0);
    let mut t = 0.5;
    while t < 16.5 {
        let base = 2200.0 + r.f() * 2200.0;
        let notes = 2 + (r.f() * 5.0) as i32;
        let kind = r.f();
        for k in 0..notes {
            let at = t + k as f32 * (0.09 + r.f() * 0.05);
            let f0 = base * (0.85 + r.f() * 0.3);
            let f1 = if kind < 0.5 { f0 * 1.4 } else { f0 * 0.7 };
            let s = (at * SR) as usize;
            let dur = 0.06 + r.f() * 0.06;
            let mut ph = 0.0f32;
            for i in 0..(dur * SR) as usize {
                if s + i >= o.len() {
                    break;
                }
                let tt = i as f32 / SR;
                let f = f0 + (f1 - f0) * tt / dur + (tt * 70.0 * TAU).sin() * 120.0;
                ph += TAU * f / SR;
                let e = (tt / dur * std::f32::consts::PI).sin();
                o[s + i] += ph.sin() * e * 0.4;
            }
        }
        t += 0.8 + r.f() * 2.6;
    }
    normalize(&mut o, 0.35);
    make_loop(o, 0.8)
}

fn amb_crickets() -> Vec<f32> {
    let mut r = Rng(3);
    let mut o = buf(10.0);
    for (f, rate, amp) in [(4600.0, 2.6, 0.5), (5200.0, 1.9, 0.3), (3900.0, 3.3, 0.2)] {
        let mut t = r.f();
        while t < 9.5 {
            for p in 0..3 {
                let at = t + p as f32 * 0.035;
                tone(&mut o, at, 0.025, f, f, amp, 0.008);
            }
            t += 1.0 / rate * (0.85 + r.f() * 0.3);
        }
    }
    normalize(&mut o, 0.28);
    make_loop(o, 0.5)
}

fn amb_cave() -> Vec<f32> {
    let mut r = Rng(4);
    let n = (16.0 * SR) as usize;
    let b = brown(&mut r, n);
    let mut o = vec![0.0; n];
    let mut l = Lp { y: 0.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        o[i] = l.run(b[i] * 6.0, 160.0) * (0.8 + 0.2 * (t * 0.3).sin()) + (TAU * 55.0 * t).sin() * 0.03 * (0.5 + 0.5 * (t * 0.21).sin());
    }
    for _ in 0..5 {
        let at = 1.0 + r.f() * 13.0;
        let f = 1100.0 + r.f() * 900.0;
        for (k, a) in [(0.0, 0.25), (0.25, 0.1), (0.5, 0.04)] {
            tone(&mut o, at + k, 0.1, f, f * 1.5, a, 0.03);
        }
    }
    normalize(&mut o, 0.45);
    make_loop(o, 1.5)
}

fn amb_ocean() -> Vec<f32> {
    let mut r = Rng(5);
    let n = (16.0 * SR) as usize;
    let mut o = vec![0.0; n];
    let mut l = Lp { y: 0.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        let swell = ((t * TAU / 5.3).sin() * 0.5 + 0.5).powf(2.0) * 0.8 + ((t * TAU / 3.1 + 1.0).sin() * 0.5 + 0.5) * 0.2;
        o[i] = l.run(r.n(), 400.0 + 1600.0 * swell) * (0.15 + swell);
    }
    normalize(&mut o, 0.45);
    make_loop(o, 1.5)
}

fn amb_glade() -> Vec<f32> {
    let mut r = Rng(6);
    let mut o = buf(17.0);
    let chord = [220.0, 261.63, 329.63, 392.0, 493.88];
    let n = o.len();
    for (k, &f) in chord.iter().enumerate() {
        for i in 0..n {
            let t = i as f32 / SR;
            let trem = 0.6 + 0.4 * (t * TAU / (5.0 + k as f32 * 1.3) + k as f32).sin();
            o[i] += ((TAU * f * t).sin() + 0.3 * (TAU * f * 2.003 * t).sin()) * trem * 0.12;
        }
    }
    for _ in 0..22 {
        let at = r.f() * 16.0;
        let f = [1760.0, 2093.0, 2637.0, 3136.0, 3520.0][(r.f() * 5.0) as usize % 5];
        tone(&mut o, at, 1.2, f, f, 0.12, 0.4);
    }
    normalize(&mut o, 0.3);
    make_loop(o, 2.0)
}

fn amb_lava() -> Vec<f32> {
    let mut r = Rng(7);
    let n = (10.0 * SR) as usize;
    let b = brown(&mut r, n);
    let mut o = vec![0.0; n];
    let mut l = Lp { y: 0.0 };
    for i in 0..n {
        o[i] = l.run(b[i] * 8.0, 120.0);
    }
    for _ in 0..18 {
        let at = r.f() * 9.5;
        let f = 120.0 + r.f() * 200.0;
        tone(&mut o, at, 0.12, f, f * 2.5, 0.35, 0.03);
    }
    normalize(&mut o, 0.5);
    make_loop(o, 1.0)
}

fn amb_underwater() -> Vec<f32> {
    let mut r = Rng(8);
    let n = (9.0 * SR) as usize;
    let b = brown(&mut r, n);
    let mut o = vec![0.0; n];
    let mut l = Lp { y: 0.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        o[i] = l.run(b[i] * 8.0, 260.0) * (0.8 + 0.2 * (t * 0.7).sin());
    }
    for _ in 0..10 {
        let at = r.f() * 8.5;
        let f = 500.0 + r.f() * 500.0;
        tone(&mut o, at, 0.05, f, f * 1.7, 0.08, 0.015);
    }
    normalize(&mut o, 0.5);
    make_loop(o, 1.0)
}

// ----------- music: soft generative piano with reverb
fn piano(o: &mut [f32], at: f32, f: f32, amp: f32, dur: f32) {
    let s = (at * SR) as usize;
    let n = (dur * SR) as usize;
    let harm = [1.0, 0.45, 0.22, 0.12, 0.06, 0.03];
    for i in 0..n {
        if s + i >= o.len() {
            break;
        }
        let t = i as f32 / SR;
        let mut v = 0.0;
        for (h, a) in harm.iter().enumerate() {
            let hf = f * (h as f32 + 1.0) * (1.0 + 0.0004 * (h * h) as f32);
            v += (TAU * hf * t).sin() * a * (-t * (1.2 + h as f32 * 0.9)).exp();
        }
        let attack = (t / 0.004).min(1.0);
        o[s + i] += v * amp * attack;
    }
}

fn reverb(v: &mut Vec<f32>) {
    let dry = v.clone();
    let delays = [1557usize, 1617, 1491, 1422, 1277, 1356];
    let mut wet = vec![0.0f32; v.len()];
    for &d in &delays {
        let d = d * 2;
        let mut line = vec![0.0f32; d];
        let mut p = 0;
        let mut lpz = 0.0f32;
        for i in 0..v.len() {
            let out = line[p];
            lpz = lpz + 0.35 * (out - lpz);
            line[p] = dry[i] + lpz * 0.82;
            p = (p + 1) % d;
            wet[i] += out;
        }
    }
    for i in 0..v.len() {
        v[i] = dry[i] * 0.7 + wet[i] * 0.09;
    }
}

fn music(seed: u32) -> Vec<f32> {
    let mut r = Rng(seed * 31 + 5);
    let len = 56.0;
    let mut o = buf(len + 4.0);
    let midi = |m: f32| 440.0 * 2f32.powf((m - 69.0) / 12.0);
    // progressions (root midi, chord intervals)
    let progs: [[(f32, [f32; 4]); 4]; 2] = [
        [(48.0, [0.0, 7.0, 11.0, 16.0]), (45.0, [0.0, 7.0, 10.0, 15.0]), (41.0, [0.0, 7.0, 11.0, 16.0]), (43.0, [0.0, 7.0, 9.0, 14.0])],
        [(50.0, [0.0, 7.0, 10.0, 17.0]), (46.0, [0.0, 7.0, 11.0, 14.0]), (43.0, [0.0, 7.0, 10.0, 15.0]), (45.0, [0.0, 7.0, 10.0, 17.0])],
    ];
    let prog = progs[(seed % 2) as usize];
    let scale = if seed % 2 == 0 { [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0] } else { [0.0, 2.0, 3.0, 7.0, 9.0, 12.0, 14.0, 15.0] };
    let key = if seed % 2 == 0 { 60.0 } else { 62.0 };
    let bar = 3.5;
    let mut mel = 3i32;
    let mut t = 0.0;
    let mut b = 0;
    while t < len {
        let (root, ch) = prog[b % 4];
        // left hand: arpeggiated chord
        for (k, iv) in ch.iter().enumerate() {
            piano(&mut o, t + k as f32 * 0.18, midi(root + iv), 0.16, 4.0);
        }
        // right hand: sparse melody
        let notes = 2 + (r.f() * 3.0) as i32;
        for k in 0..notes {
            if r.f() < 0.25 {
                continue;
            }
            mel = (mel + (r.f() * 5.0) as i32 - 2).clamp(0, 7);
            let at = t + 0.9 + k as f32 * (bar - 1.0) / notes as f32 + r.f() * 0.1;
            piano(&mut o, at, midi(key + scale[mel as usize]), 0.13, 3.0);
        }
        t += bar;
        b += 1;
    }
    reverb(&mut o);
    // fade in/out
    let n = o.len();
    for i in 0..n {
        let tt = i as f32 / SR;
        let fi = (tt / 2.0).min(1.0);
        let fo = ((n as f32 / SR - tt) / 4.0).min(1.0);
        o[i] *= fi * fo;
    }
    normalize(&mut o, 0.6);
    o
}

/// source-filter voice: a buzzing glottal pulse (pitch contour `f0`), roughness and breath noise,
/// shaped by formant resonances (`form` gives up to 3 formant frequencies over time) and an envelope
#[allow(clippy::too_many_arguments)]
fn vox(dur: f32, seed: u32, f0: &dyn Fn(f32) -> f32, form: &dyn Fn(f32) -> [f32; 3], amp: &dyn Fn(f32) -> f32, rough: f32, breath: f32, bright: f32) -> Vec<f32> {
    let mut o = buf(dur + 0.15);
    let mut r = Rng(seed | 1);
    let n = (dur * SR) as usize;
    let mut ph = 0.0f32;
    let mut jit = 0.0f32;
    let mut fl = [Biquad::new(2, 500.0, 5.0), Biquad::new(2, 1500.0, 6.0), Biquad::new(2, 2500.0, 7.0)];
    let mut lp = Lp { y: 0.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        if i % 64 == 0 {
            let f = form(t);
            for k in 0..3 {
                let (z1, z2) = (fl[k].z1, fl[k].z2);
                fl[k] = Biquad::new(2, f[k].max(80.0), 5.0 + k as f32 * 1.5);
                fl[k].z1 = z1;
                fl[k].z2 = z2;
            }
        }
        jit += (r.n() * 0.5 - jit) * 0.02;
        let f = (f0(t) * (1.0 + jit * rough * 0.25)).max(20.0);
        ph += f / SR;
        if ph >= 1.0 {
            ph -= 1.0;
        }
        // glottal pulse: sharp closing edge, rich in harmonics
        let pulse = if ph < 0.6 { (ph / 0.6 * std::f32::consts::PI).sin() } else { -((ph - 0.6) / 0.4 * std::f32::consts::PI).sin() * 0.35 };
        let src = pulse * (1.0 + r.n() * rough * 0.5) + r.n() * breath;
        let src = lp.run(src, 3000.0 + bright * 5000.0) * 0.6 + src * 0.4 * bright;
        let y = fl[0].run(src) * 1.0 + fl[1].run(src) * 0.6 + fl[2].run(src) * 0.3;
        o[i] = y * amp(t);
    }
    filt(&mut o, 1, 60.0, 0.7);
    room(&mut o, 0.12);
    normalize(&mut o, 0.8);
    o
}

fn ease(t: f32, a: f32, d: f32, dur: f32) -> f32 {
    (t / a).min(1.0).min(((dur - t) / d).max(0.0)).clamp(0.0, 1.0)
}

/// a few short calls in a row (clucks, grunts, quacks)
#[allow(clippy::too_many_arguments)]
fn bursts(times: &[(f32, f32)], seed: u32, f0: f32, fall: f32, form: [f32; 3], rough: f32, breath: f32, bright: f32) -> Vec<f32> {
    let dur = times.iter().map(|x| x.0 + x.1).fold(0.0, f32::max) + 0.05;
    let tv: Vec<(f32, f32)> = times.to_vec();
    let tv2 = tv.clone();
    vox(
        dur,
        seed,
        &move |t| {
            let mut f = f0;
            for (s, d) in &tv {
                if t >= *s && t < s + d {
                    f = f0 * (1.0 - fall * (t - s) / d);
                }
            }
            f
        },
        &move |_| form,
        &move |t| {
            let mut a = 0.0f32;
            for (s, d) in &tv2 {
                if t >= *s && t < s + d {
                    let k = (t - s) / d;
                    a = a.max((k * 8.0).min(1.0) * (1.0 - k).powf(0.7));
                }
            }
            a
        },
        rough,
        breath,
        bright,
    )
}

/// animal call `v` at pitch step `p` (0 low .. 2 high)
pub fn animal_voice(v: u8, p: u8, seed: u32) -> Vec<f32> {
    use voice::*;
    let k = [0.88f32, 1.0, 1.14][p as usize % 3];
    let sd = seed * 31 + v as u32 * 7 + 1;
    match v {
        COW => {
            let d = 1.6;
            vox(d, sd, &|t| (98.0 + 40.0 * (t / d * 3.0).min(1.0) - 30.0 * (t / d)) * k, &|t| { let o = (t / 0.35).min(1.0); [260.0 + 180.0 * o, 650.0 + 250.0 * o, 2300.0] }, &|t| ease(t, 0.25, 0.4, d), 0.15, 0.04, 0.2)
        }
        SHEEP => {
            let d = 0.85;
            vox(d, sd, &|t| 330.0 * k * (1.0 + (t * 24.0 * std::f32::consts::TAU).sin() * 0.09) * (1.0 - t * 0.12), &|_| [620.0, 1750.0, 2700.0], &|t| ease(t, 0.04, 0.25, d) * (0.75 + 0.25 * (t * 24.0 * std::f32::consts::TAU).sin()), 0.25, 0.05, 0.5)
        }
        GOAT => {
            let d = 0.7;
            vox(d, sd, &|t| 430.0 * k * (1.0 + (t * 19.0 * std::f32::consts::TAU).sin() * 0.13), &|_| [760.0, 1300.0, 2800.0], &|t| ease(t, 0.03, 0.2, d) * (0.6 + 0.4 * (t * 19.0 * std::f32::consts::TAU).sin().abs()), 0.35, 0.06, 0.6)
        }
        PIG => bursts(&[(0.0, 0.13), (0.17, 0.11), (0.33, 0.16)], sd, 150.0 * k, 0.15, [320.0, 1050.0, 2400.0], 0.9, 0.25, 0.3),
        BOAR => bursts(&[(0.0, 0.18), (0.24, 0.14), (0.45, 0.22)], sd, 95.0 * k, 0.2, [300.0, 850.0, 2200.0], 1.1, 0.35, 0.2),
        HEN => bursts(&[(0.0, 0.06), (0.14, 0.06), (0.27, 0.06), (0.36, 0.22)], sd, 460.0 * k, 0.25, [950.0, 1900.0, 3100.0], 0.4, 0.08, 0.7),
        DUCK => bursts(&[(0.0, 0.17), (0.24, 0.15), (0.45, 0.19)], sd, 270.0 * k, 0.2, [720.0, 1550.0, 2600.0], 1.2, 0.2, 0.9),
        HORSE => {
            let d = 1.5;
            vox(d, sd, &|t| { let base = if t < 0.45 { 620.0 + t * 700.0 } else { 935.0 - (t - 0.45) * 480.0 }; base * k * (1.0 + (t * 11.0 * std::f32::consts::TAU).sin() * (0.05 + 0.12 * (t / d))) }, &|_| [820.0, 1350.0, 2600.0], &|t| ease(t, 0.06, 0.5, d), 0.3, 0.12, 0.6)
        }
        HOWL => {
            let d = 2.6;
            vox(d, sd, &|t| { let x = t / d; (if x < 0.25 { 360.0 + 960.0 * x } else { 600.0 - 300.0 * ((x - 0.25) / 0.75).powf(1.6) }) * k * (1.0 + (t * 5.0 * std::f32::consts::TAU).sin() * 0.012) }, &|t| { let o = (t / 0.5).min(1.0); [380.0 + 120.0 * o, 760.0 + 140.0 * o, 2400.0] }, &|t| ease(t, 0.4, 0.8, d), 0.03, 0.03, 0.1)
        }
        FOX => {
            let d = 0.32;
            vox(d, sd, &|t| (950.0 - t * 1200.0) * k, &|_| [1150.0, 2300.0, 3400.0], &|t| ease(t, 0.01, 0.15, d), 0.5, 0.15, 0.9)
        }
        BARK => bursts(&[(0.0, 0.12), (0.2, 0.1)], sd, 420.0 * k, 0.3, [800.0, 1500.0, 2800.0], 0.9, 0.3, 0.8),
        BEAR => {
            let d = 1.3;
            vox(d, sd, &|t| 72.0 * k * (1.0 + 0.2 * (t / d)), &|_| [330.0, 720.0, 2100.0], &|t| ease(t, 0.15, 0.35, d) * (0.6 + 0.4 * (t * 23.0 * std::f32::consts::TAU).sin().abs()), 1.6, 0.4, 0.2)
        }
        FROG => {
            let d = 0.45;
            vox(d, sd, &|_| 175.0 * k, &|_| [480.0, 1150.0, 2400.0], &|t| ease(t, 0.02, 0.06, d) * (t * 34.0 * std::f32::consts::TAU).sin().max(0.0).powf(3.0), 0.6, 0.1, 0.4)
        }
        CROW => bursts(&[(0.0, 0.3), (0.42, 0.26)], sd, 520.0 * k, 0.15, [1100.0, 1750.0, 2700.0], 1.6, 0.35, 1.0),
        SQUEAK => {
            let mut o = buf(0.4);
            for (i, at) in [0.0f32, 0.09, 0.19].iter().enumerate() {
                tone(&mut o, *at, 0.06, 2600.0 * k + i as f32 * 150.0, 3300.0 * k, 0.5, 0.03);
            }
            normalize(&mut o, 0.6);
            o
        }
        DEER => {
            let d = 0.5;
            vox(d, sd, &|t| (700.0 - t * 350.0) * k, &|_| [880.0, 1600.0, 2900.0], &|t| ease(t, 0.03, 0.2, d), 0.35, 0.18, 0.6)
        }
        CAMEL => {
            let d = 1.1;
            vox(d, sd, &|t| 115.0 * k * (1.0 + 0.15 * (t * 3.0).sin()), &|t| [480.0 + 80.0 * (t * 6.0).sin(), 900.0, 2300.0], &|t| ease(t, 0.1, 0.3, d) * (0.55 + 0.45 * (t * 12.0 * std::f32::consts::TAU).sin().abs()), 1.1, 0.3, 0.3)
        }
        _ => {
            // penguin: honking bray
            let d = 0.6;
            vox(d, sd, &|t| 310.0 * k * (1.0 - 0.2 * t), &|_| [700.0, 1250.0, 2500.0], &|t| ease(t, 0.03, 0.15, d) * (0.5 + 0.5 * (t * 10.0 * std::f32::consts::TAU).sin().abs()), 0.8, 0.15, 0.6)
        }
    }
}

/// villager "speech": a run of soft made-up syllables with a sentence melody
/// villager chatter: cute sing-song gibberish (like the little voices of cosy village games).
/// Each syllable is a short bright note on a pentatonic melody, with a tiny consonant tick in
/// front, a quick slide into the note, its own vowel colour and a soft ending; a sentence either
/// rises (a question) or settles down.
pub fn babble(high: bool, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed * 7919 + 13);
    let n = 5 + (r.u() % 5) as usize;
    // harmonic weights per vowel: a, e, i, o, u
    const VOWELS: [[f32; 5]; 5] = [
        [1.0, 0.62, 0.48, 0.3, 0.18],
        [1.0, 0.42, 0.34, 0.26, 0.12],
        [1.0, 0.18, 0.1, 0.32, 0.28],
        [1.0, 0.52, 0.16, 0.06, 0.02],
        [1.0, 0.26, 0.05, 0.02, 0.0],
    ];
    const SCALE: [f32; 6] = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0];
    let base = if high { 330.0 } else { 205.0 } * (0.95 + r.f() * 0.1);
    let question = r.f() < 0.35;
    // (start, length, pitch, vowel, consonant kind)
    let mut syl: Vec<(f32, f32, f32, usize, u8)> = Vec::new();
    let mut t = 0.03;
    let mut step = 2usize;
    for i in 0..n {
        let d = 0.055 + r.f() * 0.045;
        // a little melody: wander on the scale, end up or down
        if i + 1 == n {
            step = if question { 5 } else { 0 };
        } else {
            let mv = (r.u() % 3) as i32 - 1;
            step = (step as i32 + mv).clamp(0, 4) as usize;
        }
        let f = base * 2f32.powf(SCALE[step] / 12.0);
        let d = if i + 1 == n { d * 1.6 } else { d };
        syl.push((t, d, f, (r.u() % 5) as usize, (r.u() % 3) as u8));
        t += d + 0.022 + if r.f() < 0.15 { 0.08 } else { 0.0 };
    }
    let dur = t + 0.08;
    let mut o = buf(dur);
    let mut noise = Rng(seed + 99);
    for (s, d, f, v, cons) in syl {
        let i0 = (s * SR) as usize;
        let len = (d * SR) as usize;
        let mut ph = 0.0f32;
        let w = VOWELS[v];
        for k in 0..len {
            let tt = k as f32 / SR;
            if i0 + k >= o.len() {
                break;
            }
            // slide into the note from a little above, a light vibrato on longer notes
            let glide = 1.0 + 0.12 * (-tt / 0.018).exp();
            let vib = 1.0 + 0.012 * (tt * 34.0).sin() * (tt / d).min(1.0);
            ph += f * glide * vib / SR;
            let x = ph * TAU;
            let mut y = 0.0;
            for (h, a) in w.iter().enumerate() {
                y += a * (x * (h + 1) as f32).sin();
            }
            let env = (tt / 0.006).min(1.0) * ((d - tt) / 0.03).clamp(0.0, 1.0);
            o[i0 + k] += y * env * 0.35;
        }
        // consonant: a soft tick (b, d), a breathy t, or nothing (vowel start)
        let clen = (0.012 * SR) as usize;
        match cons {
            0 => {
                for k in 0..clen {
                    if i0 >= clen && i0 - clen + k < o.len() {
                        let e = (k as f32 / clen as f32).powi(2);
                        o[i0 - clen + k] += noise.n() * 0.18 * e;
                    }
                }
            }
            1 => {
                let n2 = (0.004 * SR) as usize;
                for k in 0..n2 {
                    if i0 + k < o.len() {
                        o[i0 + k] += (1.0 - k as f32 / n2 as f32) * 0.3 * ((k as f32 / SR) * f * 0.5 * TAU).sin();
                    }
                }
            }
            _ => {}
        }
    }
    // soften: no harsh highs, no rumble, a touch of room
    filt(&mut o, 0, 4200.0, 0.7);
    filt(&mut o, 1, 120.0, 0.7);
    let delay = (0.045 * SR) as usize;
    for i in delay..o.len() {
        o[i] += o[i - delay] * 0.16;
    }
    normalize(&mut o, 0.45);
    o
}

fn synth_all(tx: std::sync::mpsc::Sender<(Key, Vec<u8>)>) {
    let mats = [Mat::Grass, Mat::Dirt, Mat::Stone, Mat::Wood, Mat::Sand, Mat::Snow, Mat::Glass, Mat::Leaves, Mat::Crystal, Mat::Liquid];
    let send = |k: Key, v: Vec<f32>| {
        let _ = tx.send((k, wav(&v)));
    };
    send(Key::Sfx(Sfx::Click, 0), click());
    for &m in &mats {
        for v in 0..4u8 {
            send(Key::Sfx(Sfx::Step(m), v), step(m, v as u32 + m as u32 * 10, 1.0));
        }
        for v in 0..4u8 {
            send(Key::Sfx(Sfx::Break(m), v), break_snd(m, v as u32 + m as u32 * 10));
            send(Key::Sfx(Sfx::Place(m), v), place_snd(m, v as u32 + m as u32 * 10));
        }
    }
    send(Key::Sfx(Sfx::Land, 0), land());
    send(Key::Sfx(Sfx::Splash, 0), splash(1, true));
    for v in 0..3u8 {
        send(Key::Sfx(Sfx::Swim, v), splash(v as u32 + 10, false));
        send(Key::Sfx(Sfx::Drip, v), drip(v as u32));
    }
    send(Key::Sfx(Sfx::Whoosh, 0), whoosh());
    send(Key::Sfx(Sfx::Hiss, 0), hiss());
    for v in 0..3u8 {
        send(Key::Sfx(Sfx::Crackle, v), crackle(v as u32));
    }
    send(Key::Sfx(Sfx::Pop, 0), pop());
    send(Key::Sfx(Sfx::Hurt, 0), hurt());
    send(Key::Sfx(Sfx::DoorOpen, 0), door_open());
    send(Key::Sfx(Sfx::DoorClose, 0), door_close());
    for v in 0..voice::COUNT {
        for p in 0..3u8 {
            send(Key::Sfx(Sfx::Call(v), p), animal_voice(v, p, p as u32 + 1));
        }
    }
    for h in 0..2u8 {
        for k in 0..4u8 {
            send(Key::Sfx(Sfx::Babble(h), k), babble(h == 1, k as u32 * 5 + h as u32 + 1));
        }
    }
    for v in 0..3u8 {
        send(Key::Sfx(Sfx::Thunder, v), thunder(v as u32));
    }
    for h in 0..2u8 {
        for k in 0..2u8 {
            send(Key::Sfx(Sfx::Snore(h), k), snore(h == 1, k as u32 + 3 * h as u32 + 1));
        }
    }
    for k in 0..3u8 {
        send(Key::Sfx(Sfx::Cave, k), cave_sound(k));
    }
    send(Key::Amb(Amb::Rain), amb_rain());
    send(Key::Amb(Amb::RainIndoor), amb_rain_indoor());
    send(Key::Amb(Amb::Wind), amb_wind());
    send(Key::Amb(Amb::Cave), amb_cave());
    send(Key::Amb(Amb::Birds), amb_birds());
    send(Key::Amb(Amb::Crickets), amb_crickets());
    send(Key::Amb(Amb::Ocean), amb_ocean());
    send(Key::Amb(Amb::Glade), amb_glade());
    send(Key::Amb(Amb::Lava), amb_lava());
    send(Key::Amb(Amb::Underwater), amb_underwater());
    send(Key::Music(0), music(0));
    send(Key::Music(1), music(1));
}

// ------------------------------------------------------------------ playback backend
#[cfg(target_os = "linux")]
fn alsa_ok() -> bool {
    use std::os::raw::{c_char, c_int, c_void};
    unsafe extern "C" {
        fn snd_pcm_open(pcm: *mut *mut c_void, name: *const c_char, stream: c_int, mode: c_int) -> c_int;
        fn snd_pcm_close(pcm: *mut c_void) -> c_int;
    }
    // the same devices quad-snd tries; playback stream, don't wait if it is busy
    for dev in [&b"default\0"[..], &b"pipewire\0"[..]] {
        let mut h: *mut c_void = std::ptr::null_mut();
        let r = unsafe { snd_pcm_open(&mut h, dev.as_ptr() as *const c_char, 0, 1) };
        if r >= 0 && !h.is_null() {
            unsafe { snd_pcm_close(h) };
            return true;
        }
    }
    false
}

#[cfg(any(windows, target_os = "linux"))]
mod backend {
    use quad_snd::{AudioContext, Playback, PlaySoundParams, Sound};
    pub struct B {
        pub ctx: AudioContext,
    }
    pub struct S(pub Sound);
    pub struct P(pub Playback);
    impl B {
        pub fn new() -> Option<B> {
            if crate::is_server() {
                return None;
            }
            // Linux: only start the sound thread if an ALSA device opens (otherwise it dies
            // quietly and every sound would print an error)
            #[cfg(target_os = "linux")]
            if !super::alsa_ok() {
                eprintln!("no sound device: playing without sound");
                return None;
            }
            std::panic::catch_unwind(AudioContext::new).ok().map(|ctx| B { ctx })
        }
        pub fn load(&self, wav: &[u8]) -> S {
            S(Sound::load(&self.ctx, wav))
        }
        pub fn play(&self, s: &S, vol: f32, looped: bool) -> P {
            P(s.0.play(&self.ctx, PlaySoundParams { looped, volume: vol }))
        }
        pub fn set_volume(&self, p: &P, vol: f32) {
            p.0.set_volume(&self.ctx, vol);
        }
        pub fn stop(&self, p: P) {
            p.0.stop(&self.ctx);
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod backend {
    pub struct B;
    pub struct S;
    pub struct P;
    impl B {
        pub fn new() -> Option<B> {
            None
        }
        pub fn load(&self, _wav: &[u8]) -> S {
            S
        }
        pub fn play(&self, _s: &S, _vol: f32, _looped: bool) -> P {
            P
        }
        pub fn set_volume(&self, _p: &P, _vol: f32) {}
        pub fn stop(&self, _p: P) {}
    }
}

pub struct Volumes {
    pub master: f32,
    pub sfx: f32,
    pub ambient: f32,
    pub music: f32,
}

pub struct Audio {
    be: Option<backend::B>,
    rx: Option<Receiver<(Key, Vec<u8>)>>,
    sounds: HashMap<Key, backend::S>,
    loops: HashMap<Amb, (backend::P, f32)>,
    amb_target: HashMap<Amb, f32>,
    music: Option<(backend::P, f32)>,
    music_timer: f32,
    music_idx: u8,
    rng: Rng,
    pub vol: Volumes,
}

impl Audio {
    pub fn new() -> Self {
        let be = backend::B::new();
        let rx = if be.is_some() {
            let (tx, rx) = channel();
            std::thread::spawn(move || synth_all(tx));
            Some(rx)
        } else {
            None
        };
        Audio {
            be,
            rx,
            sounds: HashMap::new(),
            loops: HashMap::new(),
            amb_target: HashMap::new(),
            music: None,
            music_timer: 40.0,
            music_idx: 0,
            rng: Rng(0x1234567),
            vol: Volumes { master: 0.8, sfx: 1.0, ambient: 0.7, music: 0.5 },
        }
    }

    pub fn play(&mut self, s: Sfx, vol: f32) {
        if self.be.is_none() {
            return;
        }
        let variants = match s {
            Sfx::Step(_) => 4,
            Sfx::Break(_) | Sfx::Place(_) => 4,
            Sfx::Swim | Sfx::Drip | Sfx::Thunder | Sfx::Crackle => 3,
            Sfx::Babble(_) => 4,
            Sfx::Snore(_) => 2,
            _ => 1,
        };
        let v = (self.rng.f() * variants as f32) as u8 % variants;
        self.play_variant(s, v, vol);
    }

    /// a specific variant (animal calls: pitch step 0..2)
    pub fn play_variant(&mut self, s: Sfx, v: u8, vol: f32) {
        let Some(be) = &self.be else { return };
        if let Some(snd) = self.sounds.get(&Key::Sfx(s, v)) {
            let vv = vol * self.vol.sfx * self.vol.master;
            if vv > 0.001 {
                let _ = be.play(snd, vv.min(1.0), false);
            }
        }
    }

    pub fn ambient(&mut self, a: Amb, target: f32) {
        self.amb_target.insert(a, target);
    }

    pub fn update(&mut self, dt: f32, allow_music: bool) {
        let Some(be) = &self.be else { return };
        if let Some(rx) = &self.rx {
            // load a few finished sounds per frame
            for _ in 0..4 {
                match rx.try_recv() {
                    Ok((k, w)) => {
                        let s = be.load(&w);
                        self.sounds.insert(k, s);
                    }
                    Err(_) => break,
                }
            }
        }
        // ambience loops: start lazily, fade volumes
        for a in AMBS {
            let target = self.amb_target.get(&a).copied().unwrap_or(0.0) * self.vol.ambient * self.vol.master;
            if !self.loops.contains_key(&a) {
                if let Some(s) = self.sounds.get(&Key::Amb(a)) {
                    let p = be.play(s, 0.0, true);
                    self.loops.insert(a, (p, 0.0));
                }
            }
            if let Some((p, cur)) = self.loops.get_mut(&a) {
                let k = 1.0 - (-dt * 1.5).exp();
                let nv = *cur + (target - *cur) * k;
                if (nv - *cur).abs() > 0.0005 {
                    *cur = nv;
                    be.set_volume(p, nv.clamp(0.0, 1.0));
                }
            }
        }
        // occasional music
        let mvol = self.vol.music * self.vol.master;
        if let Some((p, _)) = &self.music {
            be.set_volume(p, mvol);
        }
        self.music_timer -= dt;
        if self.music_timer <= 0.0 {
            if let Some((p, _)) = self.music.take() {
                be.stop(p);
            }
            if allow_music && mvol > 0.01 {
                if let Some(s) = self.sounds.get(&Key::Music(self.music_idx)) {
                    let p = be.play(s, mvol, false);
                    self.music = Some((p, 0.0));
                    self.music_idx = (self.music_idx + 1) % 2;
                }
            }
            self.music_timer = 60.0 + 120.0 + self.rng.f() * 180.0;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn synth_ok() {
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::time::Instant::now();
        super::synth_all(tx);
        let mut n = 0;
        let mut bytes = 0;
        for (k, w) in rx.iter() {
            assert!(w.len() > 44, "{:?}", k);
            // check samples are not silent
            let peak = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
            assert!(peak > 1000, "{:?} too quiet {}", k, peak);
            n += 1;
            bytes += w.len();
        }
        println!("{} sounds, {} MB, {:?}", n, bytes / 1_000_000, t.elapsed());
    }
}

#[cfg(test)]
mod export {
    #[test]
    fn export_preview() {
        use super::*;
        let dir = "/tmp/sfx";
        let _ = std::fs::create_dir_all(dir);
        let mut nan = 0;
        for (name, m) in [("grass", Mat::Grass), ("dirt", Mat::Dirt), ("stone", Mat::Stone), ("wood", Mat::Wood), ("sand", Mat::Sand), ("snow", Mat::Snow), ("leaves", Mat::Leaves), ("glass", Mat::Glass), ("crystal", Mat::Crystal)] {
            for (kind, v) in [("break", break_snd(m, 1)), ("place", place_snd(m, 1)), ("step", step(m, 1, 1.0))] {
                nan += v.iter().filter(|x| !x.is_finite()).count();
                std::fs::write(format!("{}/{}_{}.wav", dir, name, kind), wav(&v)).unwrap();
            }
        }
        std::fs::write(format!("{}/splash.wav", dir), wav(&splash(1, true))).unwrap();
        std::fs::write(format!("{}/lava_water_hiss.wav", dir), wav(&hiss())).unwrap();
        for v in 0..voice::COUNT {
            let a = animal_voice(v, 1, 1);
            nan += a.iter().filter(|x| !x.is_finite()).count();
            std::fs::write(format!("{}/call_{}.wav", dir, v), wav(&a)).unwrap();
        }
        for h in 0..2 {
            std::fs::write(format!("{}/babble_{}.wav", dir, h), wav(&babble(h == 1, 1))).unwrap();
            // a little conversation: the four variants with pauses
            let mut conv = Vec::new();
            for k in 0..4u32 {
                conv.extend(babble(h == 1, k * 5 + h as u32 + 1));
                conv.extend(vec![0.0; 15000]);
            }
            std::fs::write(format!("{}/chat_{}.wav", dir, h), wav(&conv)).unwrap();
            let s = snore(h == 1, 1);
            nan += s.iter().filter(|x| !x.is_finite()).count();
            std::fs::write(format!("{}/snore_{}.wav", dir, h), wav(&s)).unwrap();
        }
        let mut caves = Vec::new();
        for k in 0..3u8 {
            caves.extend(cave_sound(k));
            caves.extend(vec![0.0; 20000]);
        }
        std::fs::write(format!("{}/caves.wav", dir), wav(&caves)).unwrap();
        assert_eq!(nan, 0);
    }
}
