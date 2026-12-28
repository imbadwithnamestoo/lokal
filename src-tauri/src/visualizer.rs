use std::sync::{Mutex, OnceLock};

const RING_CAP: usize = 16384;
const FFT_SIZE: usize = 2048;
const MIN_BANDS: usize = 8;
const MAX_BANDS: usize = 96;
const MIN_FREQ: f32 = 30.0;
const MAX_FREQ: f32 = 16000.0;
const FLOOR_DB: f32 = -72.0;

struct Ring {
    samples: Vec<f32>,
    write: usize,
    filled: usize,
    sample_rate: u32,
}

static RING: OnceLock<Mutex<Ring>> = OnceLock::new();

fn ring() -> &'static Mutex<Ring> {
    RING.get_or_init(|| {
        Mutex::new(Ring {
            samples: vec![0.0; RING_CAP],
            write: 0,
            filled: 0,
            sample_rate: 44100,
        })
    })
}

pub fn push_chunk(chunk: &[f32], sample_rate: u32) {
    if chunk.is_empty() {
        return;
    }
    let Ok(mut ring) = ring().lock() else {
        return;
    };
    ring.sample_rate = sample_rate.max(1);
    let src = if chunk.len() > RING_CAP {
        &chunk[chunk.len() - RING_CAP..]
    } else {
        chunk
    };
    let Ring { samples, write, .. } = &mut *ring;
    let mut idx = *write;
    for &sample in src {
        samples[idx] = sample;
        idx = (idx + 1) % RING_CAP;
    }
    *write = idx;
    ring.filled = (ring.filled + src.len()).min(RING_CAP);
}

pub fn clear() {
    if let Some(ring) = RING.get() {
        if let Ok(mut ring) = ring.lock() {
            ring.samples.fill(0.0);
            ring.write = 0;
            ring.filled = 0;
        }
    }
}

pub fn spectrum(bands: usize) -> Vec<f32> {
    let bands = bands.clamp(MIN_BANDS, MAX_BANDS);
    let (mut window, sample_rate) = {
        let Ok(ring) = ring().lock() else {
            return vec![0.0; bands];
        };
        if ring.filled < FFT_SIZE / 8 {
            return vec![0.0; bands];
        }
        let mut window = vec![0.0f32; FFT_SIZE];
        let take = ring.filled.min(FFT_SIZE);
        let start = (ring.write + RING_CAP - take) % RING_CAP;
        for (i, slot) in window[FFT_SIZE - take..].iter_mut().enumerate() {
            *slot = ring.samples[(start + i) % RING_CAP];
        }
        (window, ring.sample_rate)
    };

    let denom = (FFT_SIZE - 1) as f32;
    for (i, sample) in window.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / denom).cos();
        *sample *= w;
    }

    let mut re = window;
    let mut im = vec![0.0f32; FFT_SIZE];
    fft(&mut re, &mut im);

    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    let scale = 4.0 / FFT_SIZE as f32;

    let mut out = vec![0.0f32; bands];
    let mut prev_hi = 0usize;
    for (b, slot) in out.iter_mut().enumerate() {
        let edge_lo = MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf(b as f32 / bands as f32);
        let edge_hi = MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf((b + 1) as f32 / bands as f32);
        let lo = ((edge_lo / bin_hz).floor() as usize).max(prev_hi);
        let mut hi = ((edge_hi / bin_hz).ceil() as usize).max(lo + 1);
        hi = hi.min(FFT_SIZE / 2);
        prev_hi = hi;

        let mut peak = 0.0f32;
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for k in lo..hi {
            let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
            peak = peak.max(mag);
            sum += mag;
            count += 1.0;
        }
        let mag = if count > 1.0 {
            0.6 * peak + 0.4 * (sum / count)
        } else {
            peak
        };
        let amp = mag * scale;
        let db = 20.0 * amp.max(1e-6).log10();
        *slot = ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0);
    }
    out
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let (wlen_re, wlen_im) = (angle.cos(), angle.sin());
        let half = len / 2;
        let mut i = 0usize;
        while i < n {
            let (mut w_re, mut w_im) = (1.0f32, 0.0f32);
            for k in 0..half {
                let a = i + k;
                let b = a + half;
                let v_re = re[b] * w_re - im[b] * w_im;
                let v_im = re[b] * w_im + im[b] * w_re;
                let u_re = re[a];
                let u_im = im[a];
                re[a] = u_re + v_re;
                im[a] = u_im + v_im;
                re[b] = u_re - v_re;
                im[b] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn sine(freq: f32, sample_rate: u32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|i| {
                (2.0 * std::f32::consts::PI * freq * i as f32 / sample_rate as f32).sin() * 0.8
            })
            .collect()
    }

    #[test]
    fn sine_peaks_in_matching_band() {
        let _guard = TEST_LOCK.lock().unwrap();
        clear();
        let samples = sine(1000.0, 48000, 4096);
        push_chunk(&samples, 48000);
        let bands = spectrum(48);
        let loudest = bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(i, _)| i)
            .unwrap();
        let freq_of_band =
            |b: usize| 30.0f32 * (16000.0f32 / 30.0f32).powf((b as f32 + 0.5) / 48.0);
        let low = freq_of_band(loudest.saturating_sub(1));
        let high = freq_of_band((loudest + 1).min(47));
        assert!(
            low <= 1100.0 && high >= 900.0,
            "loudest band {} covers {}..{} Hz",
            loudest,
            low,
            high
        );
        assert!(bands[loudest] > 0.6, "band level {}", bands[loudest]);
    }

    #[test]
    fn silence_is_quiet() {
        let _guard = TEST_LOCK.lock().unwrap();
        clear();
        push_chunk(&vec![0.0f32; 4096], 44100);
        let bands = spectrum(32);
        assert!(bands.iter().all(|v| *v < 0.01));
    }

    #[test]
    fn empty_buffer_returns_zeroes() {
        let _guard = TEST_LOCK.lock().unwrap();
        clear();
        let bands = spectrum(48);
        assert_eq!(bands.len(), 48);
        assert!(bands.iter().all(|v| *v == 0.0));
    }
}
