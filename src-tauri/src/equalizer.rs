use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub const BAND_COUNT: usize = 10;
pub const BAND_FREQS_HZ: [f32; BAND_COUNT] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const MAX_GAIN_DB: f32 = 12.0;
const Q: f32 = 1.4;

#[derive(Clone)]
struct Config {
    enabled: bool,
    gains: [f32; BAND_COUNT],
}

static CONFIG: OnceLock<Mutex<Config>> = OnceLock::new();
static REVISION: AtomicU64 = AtomicU64::new(0);

fn config_lock() -> &'static Mutex<Config> {
    CONFIG.get_or_init(|| {
        Mutex::new(Config {
            enabled: false,
            gains: [0.0; BAND_COUNT],
        })
    })
}

fn normalize_gains(gains: &[f32]) -> [f32; BAND_COUNT] {
    let mut out = [0.0f32; BAND_COUNT];
    for (i, value) in gains.iter().take(BAND_COUNT).enumerate() {
        if value.is_finite() {
            out[i] = value.clamp(-MAX_GAIN_DB, MAX_GAIN_DB);
        }
    }
    out
}

pub fn normalize_gains_vec(gains: &[f32]) -> Vec<f32> {
    normalize_gains(gains).to_vec()
}

pub fn set_config(enabled: bool, gains: &[f32]) {
    let mut cfg = config_lock().lock().unwrap_or_else(|e| e.into_inner());
    cfg.enabled = enabled;
    cfg.gains = normalize_gains(gains);
    drop(cfg);
    REVISION.fetch_add(1, Ordering::SeqCst);
}

fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

fn snapshot() -> (bool, [f32; BAND_COUNT]) {
    let cfg = config_lock().lock().unwrap_or_else(|e| e.into_inner());
    (cfg.enabled, cfg.gains)
}

#[derive(Clone)]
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_peaking(&mut self, sample_rate: f32, freq: f32, gain_db: f32) {
        if gain_db.abs() < 0.01 || freq >= sample_rate * 0.49 || sample_rate <= 0.0 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * Q);
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w0) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

pub struct EqProcessor {
    sample_rate: f32,
    channels: usize,
    revision: u64,
    filters: Vec<Biquad>,
    enabled: bool,
    preamp: f32,
}

impl EqProcessor {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let ch = channels.max(1) as usize;
        Self {
            sample_rate: sample_rate as f32,
            channels: ch,
            revision: u64::MAX,
            filters: vec![Biquad::identity(); ch * BAND_COUNT],
            enabled: false,
            preamp: 1.0,
        }
    }

    pub fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
    }

    fn refresh(&mut self) {
        let rev = revision();
        if rev == self.revision {
            return;
        }
        self.revision = rev;
        let (enabled, gains) = snapshot();
        self.enabled = enabled;
        let max_boost = gains.iter().copied().fold(0.0f32, f32::max);
        // Automatic headroom so boosted bands do not clip the output.
        self.preamp = if max_boost > 0.0 {
            10f32.powf(-max_boost / 20.0)
        } else {
            1.0
        };
        if enabled {
            for ch in 0..self.channels {
                for band in 0..BAND_COUNT {
                    let filter = &mut self.filters[ch * BAND_COUNT + band];
                    filter.set_peaking(self.sample_rate, BAND_FREQS_HZ[band], gains[band]);
                }
            }
        }
    }

    #[inline]
    pub fn process(&mut self, channel: usize, sample: f32) -> f32 {
        self.refresh();
        if !self.enabled {
            return sample;
        }
        let ch = channel % self.channels;
        let base = ch * BAND_COUNT;
        let mut value = sample * self.preamp;
        for band in 0..BAND_COUNT {
            value = self.filters[base + band].process(value);
        }
        if value.is_finite() { value } else { 0.0 }
    }
}
