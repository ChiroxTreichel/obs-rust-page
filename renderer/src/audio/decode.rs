//! Short, finite alert clips. Servo owns network requests, redirects, file
//! permissions and CORS. This decoder only sees bytes supplied by Servo.
use page_protocol::audio::RATE;
use servo_media::audio::decoder::{
    AudioDecoder, AudioDecoderCallbacks, AudioDecoderError, AudioDecoderOptions,
};
use std::io::{Cursor, ErrorKind};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
    io::MediaSourceStream, probe::Hint,
};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FRAMES: usize = RATE * 120;
pub struct Clip {
    pub frames: Vec<[f32; 2]>,
    pub rate: u32,
    pub channels: usize,
}

pub fn decode(bytes: Vec<u8>) -> Option<Clip> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    if super::media::container(&bytes)
        && let Some((clip, _)) = super::media::open(&bytes, false)
    {
        return Some(clip);
    }
    // A bad media file must not take down the worker for later alerts.
    std::panic::catch_unwind(|| decode_inner(bytes))
        .ok()
        .flatten()
}

fn decode_inner(bytes: Vec<u8>) -> Option<Clip> {
    let input = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut demux = symphonia::default::get_probe()
        .format(
            &Hint::new(),
            input,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &Default::default(),
        )
        .ok()?
        .format;
    let track = demux.default_track()?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .ok()?;
    let mut clip = Clip {
        frames: Vec::new(),
        rate: 0,
        channels: 0,
    };
    loop {
        let packet = match demux.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(_) => return None,
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = decoder.decode(&packet).ok()?;
        // Vorbis priming packets can legitimately produce zero samples.
        if decoded.frames() == 0 {
            continue;
        }
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if !(1..=2).contains(&channels)
            || !(8000..=192000).contains(&spec.rate)
            || (clip.rate != 0 && (clip.rate != spec.rate || clip.channels != channels))
            || decoded.capacity() > MAX_FRAMES
            || clip.frames.len() + decoded.frames() > MAX_FRAMES.min(spec.rate as usize * 120)
        {
            return None;
        }
        clip.rate = spec.rate;
        clip.channels = channels;
        let mut buf = SampleBuffer::<f32>::new(decoded.frames() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        clip.frames.extend(
            buf.samples()
                .chunks_exact(channels)
                .map(|p| [p[0], p[channels - 1]]),
        );
    }
    (!clip.frames.is_empty()).then_some(clip)
}

pub fn interpolate(a: [f32; 2], b: [f32; 2], fraction: f32) -> [f32; 2] {
    [
        a[0] + (b[0] - a[0]) * fraction,
        a[1] + (b[1] - a[1]) * fraction,
    ]
}

impl Clip {
    pub fn at(&self, index: f64) -> [f32; 2] {
        let i = index as usize;
        let a = self.frames[i];
        interpolate(
            a,
            self.frames.get(i + 1).copied().unwrap_or(a),
            index.fract() as f32,
        )
    }
}

pub struct Decoder;
impl AudioDecoder for Decoder {
    fn decode(
        &self,
        data: Vec<u8>,
        callbacks: AudioDecoderCallbacks,
        options: Option<AudioDecoderOptions>,
    ) {
        let Some(clip) = decode(data) else {
            callbacks.error(AudioDecoderError::InvalidMediaFormat);
            return;
        };
        let rate = options.unwrap_or_default().sample_rate as f64;
        let step = clip.rate as f64 / rate;
        let len = (clip.frames.len() as f64 / step).round() as usize;
        if !(8000.0..=192000.0).contains(&rate) || len == 0 || len > MAX_FRAMES {
            callbacks.error(AudioDecoderError::InvalidSample);
            return;
        }
        callbacks.ready(clip.channels as u32);
        for channel in 0..clip.channels {
            let samples: Vec<_> = (0..len)
                .map(|i| clip.at(i as f64 * step)[channel])
                .collect();
            callbacks.progress(Box::new(samples), 1 << channel);
        }
        callbacks.eos();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_audio() {
        assert!(decode(vec![0; 128]).is_none());
        assert!(decode(vec![0; MAX_BYTES + 1]).is_none());
    }
    #[test]
    fn resampling_does_not_mix_channels() {
        let clip = Clip {
            frames: vec![[1., 0.], [0., -1.]],
            rate: 24000,
            channels: 2,
        };
        assert_eq!(clip.at(0.5), [0.5, -0.5]);
        assert_eq!(clip.at(1.5), [0., -1.]);
    }
}
