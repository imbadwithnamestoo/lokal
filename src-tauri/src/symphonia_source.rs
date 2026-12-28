use crate::equalizer::EqProcessor;
use rodio::Source;
use std::fs::File;
use std::path::Path;
use std::time::Duration;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub struct SymphoniaSource {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    total_duration: Option<Duration>,
    current_buf: Vec<f32>,
    buf_idx: usize,
    finished: bool,
    gain: f32,
    viz_buf: Vec<f32>,
    viz_sum: f32,
    viz_ch: u16,
    eq: EqProcessor,
    eq_channel: usize,
}

const VIZ_CHUNK: usize = 1024;

impl SymphoniaSource {
    pub fn new(path: &Path, gain: f32) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| e.to_string())?;

        let reader = probed.format;
        let track = reader
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "no supported audio track".to_string())?;

        let track_id = track.id;
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track
            .codec_params
            .channels
            .map(|c| c.count() as u16)
            .unwrap_or(2);

        let total_duration = track
            .codec_params
            .n_frames
            .map(|n| Duration::from_secs_f64(n as f64 / sample_rate as f64));

        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;

        Ok(Self {
            reader,
            decoder,
            track_id,
            sample_rate,
            channels,
            total_duration,
            current_buf: Vec::new(),
            buf_idx: 0,
            finished: false,
            gain,
            viz_buf: Vec::with_capacity(VIZ_CHUNK),
            viz_sum: 0.0,
            viz_ch: 0,
            eq: EqProcessor::new(sample_rate, channels),
            eq_channel: 0,
        })
    }

    fn fill_buffer(&mut self) {
        if self.finished {
            return;
        }
        loop {
            let packet = match self.reader.next_packet() {
                Ok(p) => p,
                Err(_) => {
                    self.finished = true;
                    return;
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let duration = decoded.capacity() as u64;
                    let mut sample_buf =
                        symphonia::core::audio::SampleBuffer::<f32>::new(duration, spec);
                    sample_buf.copy_interleaved_ref(decoded);
                    self.current_buf = sample_buf.samples().to_vec();
                    self.buf_idx = 0;
                    return;
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(_) => {
                    self.finished = true;
                    return;
                }
            }
        }
    }
}

impl Iterator for SymphoniaSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.buf_idx >= self.current_buf.len() {
            self.fill_buffer();
            if self.buf_idx >= self.current_buf.len() {
                return None;
            }
        }
        let raw = self.current_buf[self.buf_idx];
        self.buf_idx += 1;

        let channel = self.eq_channel;
        let channels = self.channels.max(1);
        self.eq_channel = (channel + 1) % channels as usize;
        let gained = if self.gain == 1.0 {
            raw
        } else {
            raw * self.gain
        };
        let sample = self.eq.process(channel, gained);

        self.viz_sum += sample;
        self.viz_ch += 1;
        if self.viz_ch >= channels {
            self.viz_buf.push(self.viz_sum / channels as f32);
            self.viz_sum = 0.0;
            self.viz_ch = 0;
            if self.viz_buf.len() >= VIZ_CHUNK {
                crate::visualizer::push_chunk(&self.viz_buf, self.sample_rate);
                self.viz_buf.clear();
            }
        }

        Some(sample)
    }
}

impl Source for SymphoniaSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let time = Time::from(pos);
        self.reader
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|_| rodio::source::SeekError::NotSupported {
                underlying_source: "symphonia",
            })?;
        self.decoder.reset();
        self.current_buf.clear();
        self.buf_idx = 0;
        self.finished = false;
        self.viz_buf.clear();
        self.viz_sum = 0.0;
        self.viz_ch = 0;
        self.eq.reset();
        self.eq_channel = 0;
        crate::visualizer::clear();
        self.fill_buffer();
        Ok(())
    }
}
