use std::f32::consts::{PI, SQRT_2};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command as StdCommand, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use rodio::{Decoder, OutputStream, Sink, Source};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder as SymDecoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::vortex_core::find_ffmpeg;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const EQ_FREQS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub const EQ_BAND_NAMES: [&str; 10] = [
    "Subgraves",
    "Graves",
    "Graves altos",
    "Medios graves",
    "Medios",
    "Medios altos",
    "Presencia",
    "Brillo",
    "Agudos",
    "Aire",
];

pub const EQ_Q: f32 = 1.1;

/// Exact Nuvo built-in EQ presets (labels & dB curves from Nuvo `eq.ts`)
pub const EQ_PRESETS: [(&str, [f32; 10]); 12] = [
    ("Plano", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Refuerzo de graves", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Menos graves", [-6.0, -5.0, -4.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Voces", [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0]),
    ("Refuerzo de agudos", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0]),
    ("Sonoridad", [5.0, 4.0, 2.0, 0.0, -1.0, 0.0, 0.0, 1.0, 3.0, 4.0]),
    ("Electrónica", [5.0, 4.0, 1.0, 0.0, -2.0, 1.0, 0.0, 2.0, 4.0, 5.0]),
    ("Rock", [4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0, 3.0, 4.0]),
    ("Hip-hop", [5.0, 4.0, 2.0, 3.0, -1.0, -1.0, 1.0, 0.0, 2.0, 3.0]),
    ("Acústica", [3.0, 3.0, 2.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 1.0]),
    ("Podcast", [-4.0, -3.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, -1.0, -3.0]),
    ("Noche", [2.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, -3.0, -4.0, -5.0]),
];

#[derive(Debug, Clone, Copy)]
pub struct TempoPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub rate: f32,
    pub pitch_semitones: f32,
    pub pitch_linked: bool,
    pub reverb: Option<f32>,
}

/// Exact Nuvo tempo presets (from `tempo.ts`)
pub const TEMPO_PRESETS: [TempoPreset; 6] = [
    TempoPreset {
        id: "normal",
        label: "Normal",
        rate: 1.0,
        pitch_semitones: 0.0,
        pitch_linked: true,
        reverb: None,
    },
    TempoPreset {
        id: "slowed",
        label: "Slowed",
        rate: 0.85,
        pitch_semitones: -2.8,
        pitch_linked: true,
        reverb: None,
    },
    TempoPreset {
        id: "slowed_reverb",
        label: "Slowed + Reverb",
        rate: 0.85,
        pitch_semitones: -2.8,
        pitch_linked: true,
        reverb: Some(0.45),
    },
    TempoPreset {
        id: "sped_up",
        label: "Sped up",
        rate: 1.25,
        pitch_semitones: 3.9,
        pitch_linked: true,
        reverb: None,
    },
    TempoPreset {
        id: "nightcore",
        label: "Nightcore",
        rate: 1.25,
        pitch_semitones: 3.0,
        pitch_linked: false,
        reverb: None,
    },
    TempoPreset {
        id: "daycore",
        label: "Daycore",
        rate: 0.80,
        pitch_semitones: -2.0,
        pitch_linked: false,
        reverb: Some(0.30),
    },
];

pub fn linked_pitch_for_rate(rate: f32) -> f32 {
    ((12.0 * rate.max(0.25).log2()) * 10.0).round() / 10.0
}

pub fn log_frequencies(count: usize, min_hz: f32, max_hz: f32) -> Vec<f32> {
    if count <= 1 {
        return vec![min_hz];
    }
    let ratio = (max_hz / min_hz).ln();
    (0..count)
        .map(|i| min_hz * ((ratio * i as f32) / (count - 1) as f32).exp())
        .collect()
}

/// Exact Nuvo biquad magnitude response curve in dB (`eq.ts: responseDb`).
pub fn eq_response_db(gains: &[f32; 10], frequencies: &[f32], sample_rate: f32) -> Vec<f32> {
    let mut out = vec![0.0_f32; frequencies.len()];
    for (index, &freq) in EQ_FREQS.iter().enumerate() {
        let gain = gains[index];
        if gain.abs() < 1e-4 {
            continue;
        }
        let a = 10.0_f32.powf(gain / 40.0);
        let w0 = (2.0 * PI * freq) / sample_rate;
        let cos0 = w0.cos();
        let sin0 = w0.sin();
        let (b, d) = if index == 0 {
            let k = 2.0 * a.sqrt() * (sin0 * 0.5) * SQRT_2;
            (
                [
                    a * ((a + 1.0) - (a - 1.0) * cos0 + k),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos0),
                    a * ((a + 1.0) - (a - 1.0) * cos0 - k),
                ],
                [
                    (a + 1.0) + (a - 1.0) * cos0 + k,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos0),
                    (a + 1.0) + (a - 1.0) * cos0 - k,
                ],
            )
        } else if index == 9 {
            let k = 2.0 * a.sqrt() * (sin0 * 0.5) * SQRT_2;
            (
                [
                    a * ((a + 1.0) + (a - 1.0) * cos0 + k),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos0),
                    a * ((a + 1.0) + (a - 1.0) * cos0 - k),
                ],
                [
                    (a + 1.0) - (a - 1.0) * cos0 + k,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos0),
                    (a + 1.0) - (a - 1.0) * cos0 - k,
                ],
            )
        } else {
            let alpha = sin0 / (2.0 * EQ_Q);
            (
                [1.0 + alpha * a, -2.0 * cos0, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos0, 1.0 - alpha / a],
            )
        };
        for (i, &hz) in frequencies.iter().enumerate() {
            let w = (2.0 * PI * hz) / sample_rate;
            let cos1 = w.cos();
            let cos2 = (2.0 * w).cos();
            let sin1 = w.sin();
            let sin2 = (2.0 * w).sin();
            let num = (b[0] + b[1] * cos1 + b[2] * cos2).powi(2)
                + (b[1] * sin1 + b[2] * sin2).powi(2);
            let den = (d[0] + d[1] * cos1 + d[2] * cos2).powi(2)
                + (d[1] * sin1 + d[2] * sin2).powi(2);
            if den > 1e-18 && num > 1e-18 {
                out[i] += 10.0 * (num / den).log10();
            }
        }
    }
    out
}

/// Exact Nuvo auto-gain preamp calculation (`eq.ts: autoPreamp`)
pub fn eq_auto_preamp_db(gains: &[f32; 10]) -> f32 {
    let mut probe = Vec::with_capacity(74);
    probe.extend_from_slice(&EQ_FREQS);
    probe.extend(log_frequencies(64, 20.0, 20000.0));
    let resp = eq_response_db(gains, &probe, 48000.0);
    let peak = resp.into_iter().fold(0.0_f32, f32::max);
    if peak > 1.0 {
        -(peak - 1.0)
    } else {
        0.0
    }
}

pub const MOVING_4D: u8 = 0;
pub const MOVING_8D: u8 = 1;
pub const MOVING_16D: u8 = 2;

pub const SPEED_SLOW: u8 = 0;
pub const SPEED_MEDIUM: u8 = 1;
pub const SPEED_FAST: u8 = 2;

pub fn moving_preset_from_str(s: &str) -> u8 {
    match s {
        "4d" => MOVING_4D,
        "16d" => MOVING_16D,
        _ => MOVING_8D,
    }
}

pub fn moving_speed_from_str(s: &str) -> u8 {
    match s {
        "slow" => SPEED_SLOW,
        "fast" => SPEED_FAST,
        _ => SPEED_MEDIUM,
    }
}

pub struct SharedEq {
    pub enabled: AtomicBool,
    pub bypass: AtomicBool,
    pub auto_gain: AtomicBool,
    pub gains: [AtomicU32; 10],
    // Tempo / Pitch / Reverb
    pub speed_rate: AtomicU32,
    pub pitch_semitones: AtomicU32,
    pub pitch_linked: AtomicBool,
    pub reverb_enabled: AtomicBool,
    pub reverb_level: AtomicU32,
    // Spatial Moving Sound (4D / 8D / 16D)
    pub moving_enabled: AtomicBool,
    pub moving_preset: AtomicU8,
    pub moving_speed: AtomicU8,
    // Sleep timer smooth fade-out multiplier (0.0..=1.0)
    pub sleep_fade: AtomicU32,
    // Spectrum telemetry runs ONLY while the EQ curve UI is visibly open (0% CPU when closed!)
    pub spectrum_active: AtomicBool,
    spectrum: [AtomicU32; 16],
    clipping: AtomicBool,
    // Optional sub-bass envelope (<135 Hz) driving the reactive aurora shader (0% CPU when off!)
    pub bass_reactive: AtomicBool,
    bass_energy: AtomicU32,
}

impl SharedEq {
    pub fn new(enabled: bool, bands: [f32; 10]) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            bypass: AtomicBool::new(false),
            auto_gain: AtomicBool::new(true),
            gains: bands.map(|g| AtomicU32::new(g.to_bits())),
            speed_rate: AtomicU32::new(1.0_f32.to_bits()),
            pitch_semitones: AtomicU32::new(0.0_f32.to_bits()),
            pitch_linked: AtomicBool::new(true),
            reverb_enabled: AtomicBool::new(false),
            reverb_level: AtomicU32::new(0.35_f32.to_bits()),
            moving_enabled: AtomicBool::new(false),
            moving_preset: AtomicU8::new(MOVING_8D),
            moving_speed: AtomicU8::new(SPEED_MEDIUM),
            sleep_fade: AtomicU32::new(1.0_f32.to_bits()),
            spectrum_active: AtomicBool::new(false),
            spectrum: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            clipping: AtomicBool::new(false),
            bass_reactive: AtomicBool::new(true),
            bass_energy: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn set_bypass(&self, on: bool) {
        self.bypass.store(on, Ordering::Relaxed);
    }

    pub fn set_auto_gain(&self, on: bool) {
        self.auto_gain.store(on, Ordering::Relaxed);
    }

    pub fn set_band(&self, idx: usize, db: f32) {
        if idx < 10 {
            self.gains[idx].store(db.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn set_all(&self, bands: [f32; 10]) {
        for (i, db) in bands.into_iter().enumerate() {
            self.set_band(i, db);
        }
    }

    pub fn set_tempo(&self, rate: f32, pitch_semitones: f32, pitch_linked: bool) {
        self.speed_rate
            .store(rate.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
        self.pitch_semitones
            .store(pitch_semitones.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
        self.pitch_linked.store(pitch_linked, Ordering::Relaxed);
    }

    pub fn set_reverb(&self, enabled: bool, level: f32) {
        self.reverb_enabled.store(enabled, Ordering::Relaxed);
        self.reverb_level
            .store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_moving(&self, enabled: bool, preset: u8, speed: u8) {
        self.moving_enabled.store(enabled, Ordering::Relaxed);
        self.moving_preset.store(preset.min(2), Ordering::Relaxed);
        self.moving_speed.store(speed.min(2), Ordering::Relaxed);
    }

    pub fn set_sleep_fade(&self, gain: f32) {
        self.sleep_fade
            .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_spectrum_active(&self, on: bool) {
        self.spectrum_active.store(on, Ordering::Relaxed);
    }

    pub fn set_bass_reactive(&self, on: bool) {
        self.bass_reactive.store(on, Ordering::Relaxed);
        if !on {
            self.bass_energy.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn read_bass_energy(&self) -> f32 {
        f32::from_bits(self.bass_energy.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn read_spectrum(&self) -> ([f32; 16], bool) {
        let mut out = [0.0_f32; 16];
        for i in 0..16 {
            out[i] = f32::from_bits(self.spectrum[i].load(Ordering::Relaxed));
        }
        (out, self.clipping.load(Ordering::Relaxed))
    }

    fn read_gains(&self) -> [f32; 10] {
        let mut out = [0.0; 10];
        for i in 0..10 {
            out[i] = f32::from_bits(self.gains[i].load(Ordering::Relaxed));
        }
        out
    }
}

#[derive(Clone, Copy, Default)]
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
    fn passthrough() -> Self {
        Self {
            b0: 1.0,
            ..Default::default()
        }
    }

    fn peaking(freq: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::passthrough();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowshelf(freq: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::passthrough();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos0 = w0.cos();
        let k = 2.0 * a.sqrt() * (w0.sin() * 0.5) * SQRT_2;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos0 + k);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos0 - k);
        let a0 = (a + 1.0) + (a - 1.0) * cos0 + k;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos0);
        let a2 = (a + 1.0) + (a - 1.0) * cos0 - k;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highshelf(freq: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::passthrough();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos0 = w0.cos();
        let k = 2.0 * a.sqrt() * (w0.sin() * 0.5) * SQRT_2;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos0 + k);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos0 - k);
        let a0 = (a + 1.0) - (a - 1.0) * cos0 + k;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos0);
        let a2 = (a + 1.0) - (a - 1.0) * cos0 - k;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}

impl CombFilter {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filter_store = out * (1.0 - damp) + self.filter_store * damp;
        self.buf[self.idx] = input + self.filter_store * feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct AllPassFilter {
    buf: Vec<f32>,
    idx: usize,
}

impl AllPassFilter {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(4)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    ap_l: [AllPassFilter; 2],
    ap_r: [AllPassFilter; 2],
}

impl StereoReverb {
    fn new(sample_rate: f32) -> Self {
        let scale = (sample_rate / 44100.0).clamp(0.5, 4.0);
        let s = |n: usize| ((n as f32 * scale) as usize).max(16);
        Self {
            combs_l: [
                CombFilter::new(s(1116)),
                CombFilter::new(s(1188)),
                CombFilter::new(s(1277)),
                CombFilter::new(s(1356)),
            ],
            combs_r: [
                CombFilter::new(s(1139)),
                CombFilter::new(s(1211)),
                CombFilter::new(s(1300)),
                CombFilter::new(s(1379)),
            ],
            ap_l: [AllPassFilter::new(s(556)), AllPassFilter::new(s(441))],
            ap_r: [AllPassFilter::new(s(579)), AllPassFilter::new(s(464))],
        }
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, wet_amount: f32) -> (f32, f32) {
        let in_l = (l * 0.7 + r * 0.3) * 0.25;
        let in_r = (r * 0.7 + l * 0.3) * 0.25;
        let fb = 0.76 + wet_amount * 0.12;
        let damp = 0.28;
        let mut wl = 0.0_f32;
        let mut wr = 0.0_f32;
        for c in &mut self.combs_l {
            wl += c.process(in_l, fb, damp);
        }
        for c in &mut self.combs_r {
            wr += c.process(in_r, fb, damp);
        }
        for ap in &mut self.ap_l {
            wl = ap.process(wl);
        }
        for ap in &mut self.ap_r {
            wr = ap.process(wr);
        }
        (wl * 0.65, wr * 0.65)
    }
}

struct StereoPitchShifter {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    write_pos: usize,
    phase_a: f32,
    window_len: usize,
}

impl StereoPitchShifter {
    fn new(sample_rate: f32) -> Self {
        let window_len = ((sample_rate * 0.042) as usize).clamp(512, 4096);
        let cap = window_len * 4;
        Self {
            buf_l: vec![0.0; cap],
            buf_r: vec![0.0; cap],
            write_pos: 0,
            phase_a: 0.0,
            window_len,
        }
    }

    #[inline]
    fn read_interp(buf: &[f32], pos: f32) -> f32 {
        let len = buf.len() as f32;
        let mut p = pos % len;
        if p < 0.0 {
            p += len;
        }
        let i0 = p as usize % buf.len();
        let i1 = (i0 + 1) % buf.len();
        let frac = p - p.floor();
        buf[i0] * (1.0 - frac) + buf[i1] * frac
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, pitch_ratio: f32) -> (f32, f32) {
        let cap = self.buf_l.len();
        self.buf_l[self.write_pos] = l;
        self.buf_r[self.write_pos] = r;
        let w = self.window_len as f32;

        self.phase_a += (1.0 - pitch_ratio) / w;
        self.phase_a = self.phase_a.rem_euclid(1.0);
        let phase_b = (self.phase_a + 0.5).rem_euclid(1.0);

        let delay_a = 4.0 + self.phase_a * w;
        let delay_b = 4.0 + phase_b * w;

        let win_a = 0.5 * (1.0 - (2.0 * PI * self.phase_a).cos());
        let win_b = 0.5 * (1.0 - (2.0 * PI * phase_b).cos());

        let wp = self.write_pos as f32;
        let out_l = Self::read_interp(&self.buf_l, wp - delay_a) * win_a
            + Self::read_interp(&self.buf_l, wp - delay_b) * win_b;
        let out_r = Self::read_interp(&self.buf_r, wp - delay_a) * win_a
            + Self::read_interp(&self.buf_r, wp - delay_b) * win_b;

        self.write_pos = (self.write_pos + 1) % cap;
        (out_l, out_r)
    }
}

struct MovingDsp {
    sample_rate: f32,
    phase: f32,
    wet_mix: f32,
    itd_buf: [f32; 96],
    itd_pos: usize,
    shadow_l: f32,
    shadow_r: f32,
    rear_lpf: f32,
    elev_lpf: f32,
    room: Option<StereoReverb>,
}

impl MovingDsp {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            wet_mix: 0.0,
            itd_buf: [0.0; 96],
            itd_pos: 0,
            shadow_l: 0.0,
            shadow_r: 0.0,
            rear_lpf: 0.0,
            elev_lpf: 0.0,
            room: None,
        }
    }

    #[inline]
    fn read_itd(&self, delay_samples: f32) -> f32 {
        let len = self.itd_buf.len() as f32;
        let mut p = (self.itd_pos as f32) - delay_samples;
        while p < 0.0 {
            p += len;
        }
        let i0 = (p as usize) % self.itd_buf.len();
        let i1 = (i0 + 1) % self.itd_buf.len();
        let frac = p - p.floor();
        self.itd_buf[i0] * (1.0 - frac) + self.itd_buf[i1] * frac
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, enabled: bool, preset: u8, speed: u8) -> (f32, f32) {
        if !enabled && self.wet_mix < 1e-4 {
            return (l, r);
        }
        let target_mix = if enabled { 1.0 } else { 0.0 };
        let fade_coeff = 1.0 / (self.sample_rate * 0.10).max(1.0);
        self.wet_mix += (target_mix - self.wet_mix) * fade_coeff;
        if self.wet_mix < 1e-4 && !enabled {
            return (l, r);
        }

        let (width, rear_cut, tilt_boost, room_amt) = match preset {
            MOVING_4D => (0.60_f32, 0.0_f32, 0.0_f32, 0.0_f32),
            MOVING_16D => (0.90_f32, 0.55_f32, 0.45_f32, 0.55_f32),
            _ => (0.80_f32, 0.50_f32, 0.0_f32, 0.32_f32),
        };
        let turn_secs = match speed {
            SPEED_SLOW => 16.0_f32,
            SPEED_FAST => 4.0_f32,
            _ => 8.0_f32,
        };
        self.phase += (2.0 * PI) / (turn_secs * self.sample_rate);
        if self.phase >= 2.0 * PI {
            self.phase -= 2.0 * PI;
        }

        let sweep_x = self.phase.sin();
        let sweep_z = -self.phase.cos();
        let side = (sweep_x * width).clamp(-0.98, 0.98);

        let mut mono = (l + r) * 0.72;

        let rear_alpha = (2.0 * PI * 3000.0 / self.sample_rate).clamp(0.05, 0.9);
        self.rear_lpf += (mono - self.rear_lpf) * rear_alpha;
        let behind = ((1.0 - sweep_z) * 0.5).clamp(0.0, 1.0);
        if rear_cut > 0.0 {
            let hf = mono - self.rear_lpf;
            mono -= hf * (behind * rear_cut);
        }

        if tilt_boost > 0.0 {
            let elev_alpha = (2.0 * PI * 6500.0 / self.sample_rate).clamp(0.05, 0.95);
            self.elev_lpf += (mono - self.elev_lpf) * elev_alpha;
            let hf = mono - self.elev_lpf;
            mono += hf * (sweep_x * tilt_boost * 0.5);
        }

        self.itd_buf[self.itd_pos] = mono;
        let itd_half = 0.00033 * self.sample_rate;
        let delay_l = (itd_half * (1.0 + side)).clamp(0.0, 64.0);
        let delay_r = (itd_half * (1.0 - side)).clamp(0.0, 64.0);
        let dl = self.read_itd(delay_l);
        let dr = self.read_itd(delay_r);
        self.itd_pos = (self.itd_pos + 1) % self.itd_buf.len();

        let hz_l = (11000.0 - 8500.0 * side).clamp(1800.0, 19500.0);
        let hz_r = (11000.0 + 8500.0 * side).clamp(1800.0, 19500.0);
        let al = (2.0 * PI * hz_l / (2.0 * PI * hz_l + self.sample_rate)).clamp(0.05, 0.98);
        let ar = (2.0 * PI * hz_r / (2.0 * PI * hz_r + self.sample_rate)).clamp(0.05, 0.98);
        self.shadow_l += (dl - self.shadow_l) * al;
        self.shadow_r += (dr - self.shadow_r) * ar;

        let angle = (PI * 0.25) * (1.0 + side);
        let mut wl = self.shadow_l * angle.cos() * 1.18;
        let mut wr = self.shadow_r * angle.sin() * 1.18;

        if room_amt > 0.01 {
            let sr = self.sample_rate;
            let room = self.room.get_or_insert_with(|| StereoReverb::new(sr));
            let (rl, rr) = room.process(wl, wr, room_amt);
            wl += rl * room_amt;
            wr += rr * room_amt;
        }

        let m = self.wet_mix;
        (l * (1.0 - m) + wl * m, r * (1.0 - m) + wr * m)
    }
}

/// Ultra-lean streaming PCM source reading 8 KB chunks directly from ffmpeg's stdout pipe.
/// Uses < 16 KB RAM instead of 46–92 MB full-track PCM buffers, starts in ~20 ms,
/// and supports sample-accurate instant `-ss` seeking with 12 ms anti-click fade-in!
struct PipePcmSource {
    stdout: ChildStdout,
    child: Arc<Mutex<Option<Child>>>,
    buf: [u8; 8192],
    pos: usize,
    len: usize,
    fade_samples: usize,
    fade_done: usize,
    sample_rate: u32,
}

impl PipePcmSource {
    fn spawn(
        ffmpeg: &PathBuf,
        path: &PathBuf,
        start_ms: u64,
        dur_out: Option<Arc<AtomicU64>>,
    ) -> Result<(Self, Arc<Mutex<Option<Child>>>), String> {
        let mut cmd = StdCommand::new(ffmpeg);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        cmd.arg("-hide_banner");
        if start_ms > 0 {
            let secs = format!("{:.3}", start_ms as f64 / 1000.0);
            cmd.args(["-ss", &secs]);
        }
        cmd.arg("-i")
            .arg(path)
            .args([
                "-vn",
                "-f",
                "s16le",
                "-acodec",
                "pcm_s16le",
                "-ac",
                "2",
                "-ar",
                "44100",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(if dur_out.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("No se pudo iniciar ffmpeg: {e}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "ffmpeg sin stdout".to_string())?;

        // Parse exact Duration: HH:MM:SS.xx from ffmpeg's stderr header asynchronously (0 extra cost!)
        if let (Some(stderr), Some(dur_atomic)) = (child.stderr.take(), dur_out) {
            thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut chunk = [0u8; 4096];
                let mut acc = String::new();
                while let Ok(n) = reader.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    if acc.len() < 8192 {
                        acc.push_str(&String::from_utf8_lossy(&chunk[..n]));
                        if let Some(ms) = parse_ffmpeg_duration_ms(&acc) {
                            dur_atomic.store(ms, Ordering::Relaxed);
                            break;
                        }
                    }
                }
            });
        }

        let child_arc = Arc::new(Mutex::new(Some(child)));
        let sample_rate = 44100u32;
        let fade_samples = ((sample_rate as usize * 12) / 1000) * 2;
        Ok((
            Self {
                stdout,
                child: child_arc.clone(),
                buf: [0u8; 8192],
                pos: 0,
                len: 0,
                fade_samples: fade_samples.max(2),
                fade_done: 0,
                sample_rate,
            },
            child_arc,
        ))
    }
}

impl Drop for PipePcmSource {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

impl Iterator for PipePcmSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        if self.pos + 2 > self.len {
            // Keep any odd leftover byte
            let rem = self.len.saturating_sub(self.pos);
            if rem > 0 {
                self.buf.copy_within(self.pos..self.len, 0);
            }
            self.pos = 0;
            self.len = rem;
            while self.len < 2 {
                match self.stdout.read(&mut self.buf[self.len..]) {
                    Ok(0) => return None,
                    Ok(n) => self.len += n,
                    Err(_) => return None,
                }
            }
        }
        let sample_i16 = i16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        let mut f = (sample_i16 as f32) / 32768.0;
        if self.fade_done < self.fade_samples {
            f *= self.fade_done as f32 / self.fade_samples as f32;
            self.fade_done += 1;
        }
        Some(f)
    }
}

impl Source for PipePcmSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn parse_ffmpeg_duration_ms(text: &str) -> Option<u64> {
    let idx = text.find("Duration: ")?;
    let rest = &text[idx + 10..];
    let token = rest.split(',').next()?.trim();
    let mut parts = token.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    let ms = ((h * 3600.0 + m * 60.0 + s) * 1000.0).round() as u64;
    if ms > 500 && ms < 10 * 3600 * 1000 {
        Some(ms)
    } else {
        None
    }
}

/// Full Stereo Real-Time DSP Pipeline with zero-overhead fast path when effects are off!
struct SoundDspSource<S> {
    inner: S,
    eq: Arc<SharedEq>,
    src_channels: usize,
    sample_rate: f32,
    pending_r: Option<f32>,
    frame_counter: usize,
    last_gains: [f32; 10],
    auto_preamp_lin: f32,
    filters_l: [Biquad; 10],
    filters_r: [Biquad; 10],
    reverb: Option<StereoReverb>,
    pitch: Option<StereoPitchShifter>,
    moving: MovingDsp,
    // Lightweight 16-band spectrum envelope bank (runs ONLY while EQ popover is open!)
    spec_lp: [f32; 16],
    spec_alphas: [f32; 16],
    spec_acc: [f32; 16],
    clip_seen: bool,
    // Ultra-light 1-pole <135 Hz sub-bass envelope follower for reactive aurora
    bass_lp: f32,
    bass_alpha: f32,
    bass_acc: f32,
}

impl<S: Source<Item = f32>> SoundDspSource<S> {
    fn new(inner: S, eq: Arc<SharedEq>) -> Self {
        let src_channels = (inner.channels() as usize).max(1);
        let sample_rate = (inner.sample_rate() as f32).max(8000.0);
        let gains = eq.read_gains();
        let spec_freqs = log_frequencies(16, 45.0, 15000.0);
        let mut spec_alphas = [0.1_f32; 16];
        for i in 0..16 {
            let w = 2.0 * PI * spec_freqs[i];
            spec_alphas[i] = (w / (w + sample_rate)).clamp(0.002, 0.92);
        }
        let mut s = Self {
            inner,
            eq,
            src_channels,
            sample_rate,
            pending_r: None,
            frame_counter: 0,
            last_gains: gains,
            auto_preamp_lin: 10.0_f32.powf(eq_auto_preamp_db(&gains) / 20.0),
            filters_l: [Biquad::passthrough(); 10],
            filters_r: [Biquad::passthrough(); 10],
            reverb: None,
            pitch: None,
            moving: MovingDsp::new(sample_rate),
            spec_lp: [0.0; 16],
            spec_alphas,
            spec_acc: [0.0; 16],
            clip_seen: false,
            bass_lp: 0.0,
            bass_alpha: {
                let w = 2.0 * PI * 135.0;
                (w / (w + sample_rate)).clamp(0.005, 0.25)
            },
            bass_acc: 0.0,
        };
        s.rebuild_eq(gains);
        s
    }

    fn rebuild_eq(&mut self, gains: [f32; 10]) {
        for (b, &freq) in EQ_FREQS.iter().enumerate() {
            let mk = |prev: Biquad| {
                let mut f = if b == 0 {
                    Biquad::lowshelf(freq, self.sample_rate, gains[b])
                } else if b == 9 {
                    Biquad::highshelf(freq, self.sample_rate, gains[b])
                } else {
                    Biquad::peaking(freq, self.sample_rate, EQ_Q, gains[b])
                };
                f.z1 = prev.z1;
                f.z2 = prev.z2;
                f
            };
            self.filters_l[b] = mk(self.filters_l[b]);
            self.filters_r[b] = mk(self.filters_r[b]);
        }
        self.auto_preamp_lin = 10.0_f32.powf(eq_auto_preamp_db(&gains) / 20.0);
    }

    #[inline]
    fn next_stereo_frame(&mut self) -> Option<(f32, f32)> {
        if self.src_channels == 1 {
            let m = self.inner.next()?;
            Some((m, m))
        } else {
            let l = self.inner.next()?;
            let r = self.inner.next().unwrap_or(l);
            for _ in 2..self.src_channels {
                let _ = self.inner.next();
            }
            Some((l, r))
        }
    }
}

impl<S: Source<Item = f32>> Iterator for SoundDspSource<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.pending_r.take() {
            return Some(r);
        }

        let (mut l, mut r) = self.next_stereo_frame()?;

        let eq_live =
            self.eq.enabled.load(Ordering::Relaxed) && !self.eq.bypass.load(Ordering::Relaxed);
        let unlinked_pitch = !self.eq.pitch_linked.load(Ordering::Relaxed);
        let rev_on = self.eq.reverb_enabled.load(Ordering::Relaxed);
        let moving_on = self.eq.moving_enabled.load(Ordering::Relaxed);
        let fade = f32::from_bits(self.eq.sleep_fade.load(Ordering::Relaxed));
        let spec_on = self.eq.spectrum_active.load(Ordering::Relaxed);
        let bass_on = self.eq.bass_reactive.load(Ordering::Relaxed);

        // Zero-overhead fast path when all DSP effects, EQ spectrum & bass pulse are inactive!
        if !eq_live && !unlinked_pitch && !rev_on && !moving_on && self.moving.wet_mix < 1e-4 && fade >= 0.999 && !spec_on {
            if bass_on {
                let mono = (l + r) * 0.5;
                self.bass_lp += (mono - self.bass_lp) * self.bass_alpha;
                let e = self.bass_lp.abs();
                if e > self.bass_acc {
                    self.bass_acc = e;
                }
                self.frame_counter = self.frame_counter.wrapping_add(1);
                if self.frame_counter & 255 == 0 {
                    let norm = (self.bass_acc * 2.8).clamp(0.0, 1.0).powf(1.25);
                    self.eq.bass_energy.store(norm.to_bits(), Ordering::Relaxed);
                    self.bass_acc *= 0.35;
                }
            }
            self.pending_r = Some(r);
            return Some(l);
        }

        // Refresh EQ coefficients every 256 stereo frames (~5 ms) only when EQ is live
        if eq_live {
            if self.frame_counter & 255 == 0 {
                let gains = self.eq.read_gains();
                if gains != self.last_gains {
                    self.last_gains = gains;
                    self.rebuild_eq(gains);
                }
            }
            if self.eq.auto_gain.load(Ordering::Relaxed) {
                l *= self.auto_preamp_lin;
                r *= self.auto_preamp_lin;
            }
            for b in 0..10 {
                l = self.filters_l[b].process(l);
                r = self.filters_r[b].process(r);
            }
        }

        // Unlinked pitch shift (lazy-allocated only when actually enabled!)
        if unlinked_pitch {
            let rate = f32::from_bits(self.eq.speed_rate.load(Ordering::Relaxed)).clamp(0.5, 2.0);
            let semi =
                f32::from_bits(self.eq.pitch_semitones.load(Ordering::Relaxed)).clamp(-12.0, 12.0);
            let target_pitch = 2.0_f32.powf(semi / 12.0);
            let comp_ratio = (target_pitch / rate).clamp(0.45, 2.25);
            if (comp_ratio - 1.0).abs() > 0.008 {
                let sr = self.sample_rate;
                let ps = self.pitch.get_or_insert_with(|| StereoPitchShifter::new(sr));
                let (pl, pr) = ps.process(l, r, comp_ratio);
                l = pl;
                r = pr;
            }
        }

        // Tempo Reverb (lazy-allocated only when enabled!)
        if rev_on {
            let amt = f32::from_bits(self.eq.reverb_level.load(Ordering::Relaxed)).clamp(0.0, 1.0);
            if amt > 0.01 {
                let sr = self.sample_rate;
                let rv = self.reverb.get_or_insert_with(|| StereoReverb::new(sr));
                let (wl, wr) = rv.process(l, r, amt);
                let dry = 1.0 - amt * 0.35;
                l = l * dry + wl * amt * 1.15;
                r = r * dry + wr * amt * 1.15;
            }
        }

        // Spatial Moving Sound (4D / 8D / 16D)
        if moving_on || self.moving.wet_mix >= 1e-4 {
            let moving_preset = self.eq.moving_preset.load(Ordering::Relaxed);
            let moving_speed = self.eq.moving_speed.load(Ordering::Relaxed);
            let (ml, mr) = self.moving.process(l, r, moving_on, moving_preset, moving_speed);
            l = ml;
            r = mr;
        }

        // Sleep timer smooth fade-out
        if fade < 0.999 {
            l *= fade;
            r *= fade;
        }

        // 16-band spectrum & clip telemetry runs ONLY while the EQ popover is open!
        self.frame_counter = self.frame_counter.wrapping_add(1);
        if bass_on {
            let mono = (l + r) * 0.5;
            self.bass_lp += (mono - self.bass_lp) * self.bass_alpha;
            let e = self.bass_lp.abs();
            if e > self.bass_acc {
                self.bass_acc = e;
            }
            if self.frame_counter & 255 == 0 {
                let norm = (self.bass_acc * 2.8).clamp(0.0, 1.0).powf(1.25);
                self.eq.bass_energy.store(norm.to_bits(), Ordering::Relaxed);
                self.bass_acc *= 0.35;
            }
        }
        if spec_on {
            if l.abs() > 0.985 || r.abs() > 0.985 {
                self.clip_seen = true;
            }
            let mono = (l + r) * 0.5;
            let mut prev_lp = 0.0_f32;
            for i in 0..16 {
                self.spec_lp[i] += (mono - self.spec_lp[i]) * self.spec_alphas[i];
                let band_sig = if i == 0 {
                    self.spec_lp[0]
                } else {
                    self.spec_lp[i] - prev_lp
                };
                prev_lp = self.spec_lp[i];
                let e = band_sig.abs();
                if e > self.spec_acc[i] {
                    self.spec_acc[i] = e;
                }
            }
            if self.frame_counter & 511 == 0 {
                for i in 0..16 {
                    let norm = (self.spec_acc[i] * 3.8).clamp(0.0, 1.0).powf(0.75);
                    self.eq.spectrum[i].store(norm.to_bits(), Ordering::Relaxed);
                    self.spec_acc[i] *= 0.25;
                }
                self.eq.clipping.store(self.clip_seen, Ordering::Relaxed);
                self.clip_seen = false;
            }
        }

        // Warm analog soft-limiter above 0.92 to prevent harsh digital clipping when boosting EQ bands
        let soft_limit = |x: f32| -> f32 {
            let ax = x.abs();
            if ax <= 0.92 {
                x
            } else {
                x.signum() * (0.92 + 0.08 * ((ax - 0.92) / 0.08).tanh())
            }
        };
        let out_l = soft_limit(l);
        let out_r = soft_limit(r);
        self.pending_r = Some(out_r);
        Some(out_l)
    }
}

impl<S: Source<Item = f32>> Source for SoundDspSource<S> {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// 100% Pure-Rust decoupled streaming audio decoder built directly on Symphonia 0.5.
/// Decodes packets on a dedicated background thread into a ~2.0 s pre-decoded PCM buffer
/// (< 800 KB RAM) so the real-time WASAPI audio callback performs ZERO disk I/O, ZERO decoding,
/// and ZERO heap allocations — eliminating stutters, pops, and slowdowns under heavy PC load.
struct SymphoniaPcmSource {
    rx: mpsc::Receiver<Vec<f32>>,
    stop: Arc<AtomicBool>,
    sample_rate: u32,
    total_duration: Option<Duration>,
    cur: Vec<f32>,
    pos: usize,
    fade_samples: usize,
    fade_done: usize,
    eof: bool,
}

impl Drop for SymphoniaPcmSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn decode_one_symphonia_chunk(
    format: &mut Box<dyn FormatReader>,
    decoder: &mut Box<dyn SymDecoder>,
    track_id: u32,
    sbuf_slot: &mut Option<SampleBuffer<f32>>,
    sample_rate: &mut u32,
    target_samples: usize,
) -> (Vec<f32>, bool) {
    let mut out = Vec::with_capacity(target_samples + 4096);
    while out.len() < target_samples {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(_)) => return (out, true),
            Err(SymError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => return (out, true),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let frames = decoded.frames();
                if frames == 0 {
                    continue;
                }
                let spec = *decoded.spec();
                *sample_rate = spec.rate;
                let ch = spec.channels.count().max(1);

                // Reuse SampleBuffer across packets whenever capacity & spec match (zero per-packet alloc!)
                let need_new = match sbuf_slot {
                    Some(sb) => sb.capacity() < frames * ch,
                    None => true,
                };
                if need_new {
                    *sbuf_slot = Some(SampleBuffer::<f32>::new(frames as u64, spec));
                }
                let sbuf = sbuf_slot.as_mut().unwrap();
                sbuf.copy_interleaved_ref(decoded);
                let raw = sbuf.samples();
                if ch == 2 {
                    out.extend_from_slice(raw);
                } else if ch == 1 {
                    out.reserve(raw.len() * 2);
                    for &s in raw {
                        out.push(s);
                        out.push(s);
                    }
                } else {
                    out.reserve(frames * 2);
                    for frame in raw.chunks_exact(ch) {
                        out.push(frame[0]);
                        out.push(frame[1]);
                    }
                }
            }
            Err(SymError::DecodeError(_)) => continue,
            Err(SymError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => return (out, true),
        }
    }
    (out, false)
}

impl SymphoniaPcmSource {
    fn open(path: &std::path::Path, start_ms: u64) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("No se pudo abrir el archivo de audio: {e}"))?;
        let mss = MediaSourceStream::new(
            Box::new(file),
            symphonia::core::io::MediaSourceStreamOptions {
                buffer_len: 64 * 1024,
            },
        );

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("Formato de audio no soportado: {e}"))?;

        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "No se encontró pista de audio reproducible".to_string())?;
        let track_id = track.id;
        let codec_params = track.codec_params.clone();

        let mut sample_rate = codec_params.sample_rate.unwrap_or(44_100);
        let total_duration = codec_params.n_frames.and_then(|frames| {
            codec_params.time_base.map(|tb| {
                let t = tb.calc_time(frames);
                Duration::from_secs(t.seconds) + Duration::from_secs_f64(t.frac)
            })
        });

        let mut decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| format!("No se pudo inicializar el decodificador de audio: {e}"))?;

        if start_ms > 0 {
            let secs = start_ms / 1000;
            let frac = ((start_ms % 1000) as f64) / 1000.0;
            let _ = format.seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(secs, frac),
                    track_id: Some(track_id),
                },
            );
        }

        // Synchronously prime the first ~170 ms chunk so real sample_rate is locked
        // and the real-time WASAPI audio callback has audio immediately on sample #0.
        let mut sbuf_slot: Option<SampleBuffer<f32>> = None;
        let (first_chunk, first_eof) = decode_one_symphonia_chunk(
            &mut format,
            &mut decoder,
            track_id,
            &mut sbuf_slot,
            &mut sample_rate,
            16_384,
        );
        if first_chunk.is_empty() && first_eof {
            return Err("El flujo de audio no contiene muestras reproducibles".into());
        }

        // Bounded channel: 24 chunks × 8192 f32 samples (~85 ms each) ≈ 2.0 seconds buffered ahead!
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(24);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();

        if !first_eof {
            let _ = thread::Builder::new()
                .name("vortex-decoder".into())
                .spawn(move || {
                    let mut sr = sample_rate;
                    while !stop_bg.load(Ordering::Relaxed) {
                        let (chunk, hit_eof) = decode_one_symphonia_chunk(
                            &mut format,
                            &mut decoder,
                            track_id,
                            &mut sbuf_slot,
                            &mut sr,
                            8_192,
                        );
                        if !chunk.is_empty() {
                            if tx.send(chunk).is_err() {
                                break;
                            }
                        }
                        if hit_eof {
                            break;
                        }
                    }
                });
        }

        let fade_samples = ((sample_rate as usize * 8) / 1000) * 2;
        Ok(Self {
            rx,
            stop,
            sample_rate,
            total_duration,
            cur: first_chunk,
            pos: 0,
            fade_samples: fade_samples.max(2),
            fade_done: 0,
            eof: first_eof,
        })
    }
}

impl Iterator for SymphoniaPcmSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        while self.pos >= self.cur.len() {
            if self.eof {
                return None;
            }
            match self.rx.recv() {
                Ok(next_chunk) => {
                    self.cur = next_chunk;
                    self.pos = 0;
                }
                Err(_) => {
                    self.eof = true;
                    return None;
                }
            }
        }
        let mut s = self.cur[self.pos];
        self.pos += 1;
        if self.fade_done < self.fade_samples {
            s *= self.fade_done as f32 / self.fade_samples as f32;
            self.fade_done += 1;
        }
        Some(s)
    }
}

impl Source for SymphoniaPcmSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }
}

#[derive(Debug, Clone)]
pub enum AudioSource {
    File(PathBuf),
    Bytes(Vec<u8>),
}

enum Command {
    Play {
        source: AudioSource,
        volume: f32,
        speed: f32,
    },
    Pause,
    Resume,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    SetSpeed(f32),
}

#[derive(Debug, Clone, Default)]
pub struct AudioSnapshot {
    pub loading: bool,
    pub is_playing: bool,
    pub is_paused: bool,
    pub finished: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub error: Option<String>,
}

pub struct AudioEngine {
    tx: mpsc::Sender<Command>,
    pub eq: Arc<SharedEq>,
    state: Arc<Mutex<AudioSnapshot>>,
}

fn kill_child(slot: &mut Option<Arc<Mutex<Option<Child>>>>) {
    if let Some(arc) = slot.take() {
        if let Ok(mut guard) = arc.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

fn temp_audio_path() -> PathBuf {
    std::env::temp_dir().join("vortex_active_stream.bin")
}

/// Convert UI volume (0.0..=1.0) into a perceptual logarithmic/power gain curve (`v^2.3`)
/// matching human hearing (Spotify / Apple Music taper): 1% is a soft whisper, 50% feels like
/// true half-loudness (~-14 dB), and 100% is full 0 dB output.
#[inline]
fn perceptual_volume(ui_vol: f32) -> f32 {
    let v = ui_vol.clamp(0.0, 1.5);
    if v <= 0.001 {
        0.0
    } else if v <= 1.0 {
        v.powf(2.3)
    } else {
        v
    }
}

impl AudioEngine {
    pub fn new(eq_enabled: bool, eq_bands: [f32; 10]) -> Self {
        let (tx, rx) = mpsc::channel::<Command>();
        let eq = Arc::new(SharedEq::new(eq_enabled, eq_bands));
        let eq_bg = eq.clone();
        let state = Arc::new(Mutex::new(AudioSnapshot::default()));
        let state_bg = state.clone();

        thread::spawn(move || {
            let Ok((_stream, handle)) = OutputStream::try_default() else {
                if let Ok(mut st) = state_bg.lock() {
                    st.error = Some("No se encontró un dispositivo de salida de audio".into());
                }
                return;
            };
            let mut ffmpeg = find_ffmpeg();
            let mut sink: Option<Sink> = None;
            let mut active_child: Option<Arc<Mutex<Option<Child>>>> = None;
            let mut current_path: Option<PathBuf> = None;
            let current_dur_ms = Arc::new(AtomicU64::new(0));
            let mut base_offset_ms: u64 = 0;
            let mut cur_volume: f32 = perceptual_volume(0.85);
            let mut cur_speed: f32 = 1.0;
            let mut active = false;

            let start_stream = |path: &PathBuf,
                                start_ms: u64,
                                probe_dur: bool,
                                cur_volume: f32,
                                cur_speed: f32,
                                was_paused: bool,
                                eq_bg: &Arc<SharedEq>,
                                handle: &rodio::OutputStreamHandle,
                                ffmpeg: &Option<PathBuf>,
                                dur_atomic: &Arc<AtomicU64>|
             -> Result<(Sink, Option<Arc<Mutex<Option<Child>>>>), String> {
                // 1. Primary: 100% pure-Rust Symphonia streaming decoder (handles YouTube ftypdash M4A/AAC,
                // MP3, FLAC, OGG Vorbis, WAV natively with ZERO external ffmpeg.exe needed!)
                if let Ok(sym_src) = SymphoniaPcmSource::open(path, start_ms) {
                    if probe_dur {
                        if let Some(d) = sym_src.total_duration() {
                            dur_atomic.store(d.as_millis() as u64, Ordering::Relaxed);
                        }
                    }
                    let dsp = SoundDspSource::new(sym_src, eq_bg.clone());
                    let new_sink = Sink::try_new(handle)
                        .map_err(|e| format!("Error de salida de audio: {e}"))?;
                    new_sink.set_volume(cur_volume);
                    new_sink.set_speed(cur_speed);
                    new_sink.append(dsp);
                    if was_paused {
                        new_sink.pause();
                    } else {
                        new_sink.play();
                    }
                    return Ok((new_sink, None));
                }

                // 2. Fallback: ffmpeg pipe for exotic formats (e.g. WebM/Opus, WMA) if installed
                if let Some(ref ff) = ffmpeg {
                    let dur_arg = if probe_dur {
                        Some(dur_atomic.clone())
                    } else {
                        None
                    };
                    if let Ok((pipe_src, child_arc)) = PipePcmSource::spawn(ff, path, start_ms, dur_arg) {
                        let dsp = SoundDspSource::new(pipe_src, eq_bg.clone());
                        let new_sink = Sink::try_new(handle)
                            .map_err(|e| format!("Error de salida de audio: {e}"))?;
                        new_sink.set_volume(cur_volume);
                        new_sink.set_speed(cur_speed);
                        new_sink.append(dsp);
                        if was_paused {
                            new_sink.pause();
                        } else {
                            new_sink.play();
                        }
                        return Ok((new_sink, Some(child_arc)));
                    }
                }

                // 3. Final fallback: rodio default decoder
                let file = File::open(path)
                    .map_err(|e| format!("No se pudo abrir el archivo de audio: {e}"))?;
                let decoder = Decoder::new(BufReader::new(file))
                    .map_err(|e| format!("No se pudo decodificar el audio: {e}"))?;
                if probe_dur {
                    if let Some(d) = decoder.total_duration() {
                        dur_atomic.store(d.as_millis() as u64, Ordering::Relaxed);
                    }
                }
                let dsp = SoundDspSource::new(decoder.convert_samples::<f32>(), eq_bg.clone());
                let new_sink = Sink::try_new(handle)
                    .map_err(|e| format!("Error de salida de audio: {e}"))?;
                new_sink.set_volume(cur_volume);
                new_sink.set_speed(cur_speed);
                new_sink.append(dsp);
                if start_ms > 0 {
                    let _ = new_sink.try_seek(Duration::from_millis(start_ms));
                }
                if was_paused {
                    new_sink.pause();
                } else {
                    new_sink.play();
                }
                Ok((new_sink, None))
            };

            loop {
                let mut pending_seek: Option<Duration> = None;
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        Command::Play {
                            source,
                            volume,
                            speed,
                        } => {
                            pending_seek = None;
                            cur_volume = perceptual_volume(volume);
                            cur_speed = speed.clamp(0.5, 2.0);
                            if let Some(old) = sink.take() {
                                old.stop();
                            }
                            kill_child(&mut active_child);
                            current_dur_ms.store(0, Ordering::Relaxed);
                            base_offset_ms = 0;

                            if ffmpeg.is_none() {
                                ffmpeg = find_ffmpeg();
                            }
                            let path_res: Result<PathBuf, String> = match source {
                                AudioSource::File(p) => Ok(p),
                                AudioSource::Bytes(b) => {
                                    let tmp = temp_audio_path();
                                    std::fs::write(&tmp, &b)
                                        .map(|_| tmp)
                                        .map_err(|e| format!("Error escribiendo buffer de audio: {e}"))
                                }
                            };

                            match path_res.and_then(|p| {
                                let res = start_stream(
                                    &p,
                                    0,
                                    true,
                                    cur_volume,
                                    cur_speed,
                                    false,
                                    &eq_bg,
                                    &handle,
                                    &ffmpeg,
                                    &current_dur_ms,
                                );
                                res.map(|pair| (p, pair))
                            }) {
                                Ok((p, (new_sink, child_opt))) => {
                                    current_path = Some(p);
                                    sink = Some(new_sink);
                                    active_child = child_opt;
                                    active = true;
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.loading = false;
                                        st.error = None;
                                        st.finished = false;
                                        st.is_playing = true;
                                        st.is_paused = false;
                                        st.position_ms = 0;
                                        st.duration_ms = None;
                                    }
                                }
                                Err(err) => {
                                    active = false;
                                    current_path = None;
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.loading = false;
                                        st.error = Some(err);
                                        st.is_playing = false;
                                        st.is_paused = false;
                                    }
                                }
                            }
                        }
                        Command::Pause => {
                            if let Some(s) = &sink {
                                s.pause();
                            }
                        }
                        Command::Resume => {
                            if let Some(s) = &sink {
                                s.play();
                            }
                        }
                        Command::Stop => {
                            pending_seek = None;
                            if let Some(s) = sink.take() {
                                s.stop();
                            }
                            kill_child(&mut active_child);
                            current_path = None;
                            base_offset_ms = 0;
                            active = false;
                        }
                        Command::Seek(pos) => {
                            pending_seek = Some(pos);
                        }
                        Command::SetVolume(v) => {
                            cur_volume = perceptual_volume(v);
                            if let Some(s) = &sink {
                                s.set_volume(cur_volume);
                            }
                        }
                        Command::SetSpeed(sp) => {
                            cur_speed = sp.clamp(0.5, 2.0);
                            if let Some(s) = &sink {
                                s.set_speed(cur_speed);
                            }
                        }
                    }
                }

                if let Some(pos) = pending_seek {
                    if let Some(ref path) = current_path {
                        let was_paused = sink.as_ref().map(|s| s.is_paused()).unwrap_or(false);
                        let known_dur = current_dur_ms.load(Ordering::Relaxed);
                        let mut target_ms = pos.as_millis() as u64;
                        if known_dur > 500 {
                            target_ms = target_ms.min(known_dur.saturating_sub(50));
                        }
                        if let Some(old) = sink.take() {
                            old.stop();
                        }
                        kill_child(&mut active_child);
                        if let Ok((new_sink, child_opt)) = start_stream(
                            path,
                            target_ms,
                            false,
                            cur_volume,
                            cur_speed,
                            was_paused,
                            &eq_bg,
                            &handle,
                            &ffmpeg,
                            &current_dur_ms,
                        ) {
                            sink = Some(new_sink);
                            active_child = child_opt;
                            base_offset_ms = target_ms;
                            active = true;
                            if let Ok(mut st) = state_bg.lock() {
                                st.position_ms = target_ms;
                                st.finished = false;
                            }
                        }
                    }
                }

                if let Ok(mut st) = state_bg.lock() {
                    if let Some(s) = &sink {
                        let empty = s.empty();
                        if active && empty {
                            active = false;
                            kill_child(&mut active_child);
                            st.finished = true;
                            st.is_playing = false;
                            st.is_paused = false;
                        } else {
                            st.is_paused = s.is_paused();
                            st.is_playing = !empty && !s.is_paused();
                            let elapsed = s.get_pos().as_millis() as u64;
                            let dur_raw = current_dur_ms.load(Ordering::Relaxed);
                            let dur = (dur_raw > 500).then_some(dur_raw);
                            let pos = base_offset_ms.saturating_add(elapsed);
                            st.position_ms = dur.map(|d| pos.min(d)).unwrap_or(pos);
                            st.duration_ms = dur;
                        }
                    } else {
                        st.is_playing = false;
                        st.is_paused = false;
                    }
                }

                // Sleep longer when idle/paused so background thread uses 0.00% CPU
                let sleep_ms = if active { 40 } else { 100 };
                thread::sleep(Duration::from_millis(sleep_ms));
            }
        });

        Self { tx, eq, state }
    }

    pub fn play(&self, source: AudioSource, volume: f32, speed: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.loading = true;
            st.error = None;
            st.finished = false;
        }
        let _ = self.tx.send(Command::Play {
            source,
            volume,
            speed,
        });
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(Command::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Command::Stop);
    }

    pub fn seek_ms(&self, ms: u64) {
        let _ = self.tx.send(Command::Seek(Duration::from_millis(ms)));
    }

    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(Command::SetVolume(v));
    }

    pub fn set_speed(&self, sp: f32) {
        let _ = self.tx.send(Command::SetSpeed(sp));
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn acknowledge_finished(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.finished = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symphonia_decodes_cached_youtube_dash_m4a() {
        if let Some(local) = dirs::data_local_dir() {
            let sample = local.join("Vortex").join("cache").join("yt_audio").join("VJDbgtc692k.m4a");
            if sample.is_file() {
                let mut src = SymphoniaPcmSource::open(&sample, 0).expect("must open ftypdash m4a");
                assert!(src.sample_rate() >= 22050);
                let mut non_zero = 0usize;
                let mut count = 0usize;
                for s in (&mut src).take(48_000) {
                    count += 1;
                    if s.abs() > 1e-5 {
                        non_zero += 1;
                    }
                }
                assert!(count >= 40_000, "decoded too few samples: {count}");
                assert!(non_zero > 1000, "decoded audio was silent!");

                // Also test full AudioEngine playback timeline progression (at volume 0.0 so test is silent)
                let engine = AudioEngine::new(false, [0.0; 10]);
                engine.play(AudioSource::File(sample.clone()), 0.0, 1.0);
                std::thread::sleep(Duration::from_millis(900));
                let snap = engine.snapshot();
                println!("ENGINE_SNAP={snap:?}");
                assert!(snap.error.is_none(), "AudioEngine error: {:?}", snap.error);
                assert!(snap.is_playing, "AudioEngine not playing: {snap:?}");
                assert!(snap.position_ms >= 300, "AudioEngine stuck at {} ms!", snap.position_ms);
                engine.stop();
            }
        }
    }

    #[test]
    fn soundcloud_hls_aac_fetches_and_plays() {
        if std::env::var_os("RUN_SC_LIVE_TEST").is_none() {
            return;
        }
        let rt = tokio::runtime::Runtime::new().unwrap();
        let core = std::sync::Arc::new(crate::vortex_core::VortexCore::new("default").unwrap());
        let api = crate::api::CoreClient::new(core);
        let src = rt
            .block_on(api.fetch_soundcloud_audio("sc:523854087"))
            .expect("must fetch SoundCloud HLS AAC");
        let AudioSource::File(path) = src else {
            panic!("expected file path");
        };
        let bytes_len = std::fs::metadata(&path).unwrap().len();
        println!("SC_FILE={} SIZE={bytes_len}", path.display());
        assert!(bytes_len > 100_000);
        let mut dec = SymphoniaPcmSource::open(&path, 0).expect("must decode SoundCloud fMP4 m4a");
        let samples: Vec<f32> = (&mut dec).take(32_000).collect();
        let non_zero = samples.iter().filter(|s| s.abs() > 1e-5).count();
        println!("SC_DECODED={} NON_ZERO={} SR={}", samples.len(), non_zero, dec.sample_rate());
        assert!(samples.len() == 32_000 && non_zero > 1000);
    }
}
