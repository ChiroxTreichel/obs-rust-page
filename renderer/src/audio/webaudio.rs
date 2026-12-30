use super::{ObsBackend, Track, decode, register};
use page_protocol::audio::{Packet, RATE};
use servo_media::{
    audio::{
        AudioBackend, AudioStreamReader,
        block::{Chunk, FRAMES_PER_BLOCK_USIZE},
        decoder::AudioDecoder,
        render_thread::{AudioRenderThreadMsg, SinkEosCallback},
        sink::{AudioSink, AudioSinkError},
    },
    streams::{MediaSocket, registry::MediaStreamId},
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc::Sender};

impl AudioBackend for ObsBackend {
    type Sink = Sink;
    fn make_decoder() -> Box<dyn AudioDecoder> {
        Box::new(decode::Decoder)
    }
    fn make_sink() -> Result<Sink, AudioSinkError> {
        Ok(Sink::default())
    }
    fn make_streamreader(
        _: MediaStreamId,
        _: f32,
    ) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
        Err(AudioSinkError::Backend("MediaStream not supported".into()))
    }
}

#[derive(Default)]
pub(super) struct Sink(Arc<Mutex<Queue>>);
#[derive(Default)]
struct Queue {
    pcm: VecDeque<[f32; 2]>,
    phase: f64,
    rate: f64,
    active: bool,
    wake: Option<Sender<AudioRenderThreadMsg>>,
}

impl Queue {
    fn full(&self) -> bool {
        self.pcm.len() >= (self.rate * 0.030) as usize
    }
}

impl Track for Mutex<Queue> {
    fn mix(&self, out: &mut Packet) {
        let mut q = self.lock().unwrap();
        if !q.active {
            return;
        }
        let full = q.full();
        let step = q.rate / RATE as f64;
        for frame in out {
            if q.pcm.len() < 2 {
                break;
            }
            let [l, r] = decode::interpolate(q.pcm[0], q.pcm[1], q.phase as f32);
            frame[0] += l;
            frame[1] += r;
            q.phase += step;
            let discard = (q.phase as usize).min(q.pcm.len());
            q.pcm.drain(..discard);
            q.phase = q.phase.fract();
        }
        if full
            && !q.full()
            && let Some(wake) = &q.wake
        {
            let _ = wake.send(AudioRenderThreadMsg::SinkNeedData);
        }
    }
}

impl AudioSink for Sink {
    fn init(&self, rate: f32, sender: Sender<AudioRenderThreadMsg>) -> Result<(), AudioSinkError> {
        if !(8000.0..=192000.0).contains(&rate) {
            return Err(AudioSinkError::StateChangeFailed);
        }
        let mut q = self.0.lock().unwrap();
        q.rate = rate as f64;
        q.wake = Some(sender);
        register(self.0.clone());
        Ok(())
    }
    fn init_stream(&self, _: u8, _: f32, _: Box<dyn MediaSocket>) -> Result<(), AudioSinkError> {
        Err(AudioSinkError::Backend("MediaStream not supported".into()))
    }
    fn play(&self) -> Result<(), AudioSinkError> {
        self.0.lock().unwrap().active = true;
        Ok(())
    }
    fn stop(&self) -> Result<(), AudioSinkError> {
        self.0.lock().unwrap().active = false;
        Ok(())
    }
    fn has_enough_data(&self) -> bool {
        self.0.lock().unwrap().full()
    }
    fn push_data(&self, chunk: Chunk) -> Result<(), AudioSinkError> {
        let mut q = self.0.lock().unwrap();
        if q.full() {
            return Err(AudioSinkError::BufferPushFailed);
        }
        let block = chunk.blocks.first().filter(|b| b.chan_count() > 0);
        for i in 0..FRAMES_PER_BLOCK_USIZE {
            q.pcm.push_back(match block {
                None => [0.; 2],
                Some(b) => [
                    b.data_chan_frame(i, 0),
                    b.data_chan_frame(i, 1.min(b.chan_count() - 1)),
                ],
            });
        }
        Ok(())
    }
    fn set_eos_callback(&self, _: SinkEosCallback) {}
}
