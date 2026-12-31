//! A renderer with audio enabled serves exactly one OBS source. Register a
//! ServoMedia backend before Servo initializes the process-wide singleton.
//! No default OS playback device or microphone is opened.
mod decode;
mod media;
mod player;
mod webaudio;

use page_protocol::audio::{self, FRAMES, Packet};
use servo_base::generic_channel::GenericCallback;
use servo_media::{
    Backend, BackendMsg, ClientContextId, ServoMedia, SupportsMediaType,
    audio::{
        context::{AudioContext, AudioContextOptions},
        sink::AudioSinkError,
    },
    player::{
        Player, PlayerEvent, StreamType, audio::AudioRenderer, context::PlayerGLContext,
        video::VideoFrameRenderer,
    },
    streams::{
        MediaOutput, MediaSocket, MediaStreamType, capture::MediaTrackConstraintSet,
        device_monitor::MediaDeviceMonitor, registry::MediaStreamId,
    },
    webrtc::{WebRtcController, WebRtcSignaller},
};
use servo_media_dummy::DummyBackend;
use std::sync::{
    Arc, Mutex, OnceLock, Weak,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

trait Track: Send + Sync {
    fn mix(&self, out: &mut Packet);
}
static INPUTS: OnceLock<mpsc::Sender<Weak<dyn Track>>> = OnceLock::new();
fn register(track: Arc<dyn Track>) {
    let _ = INPUTS.get().unwrap().send(Arc::downgrade(&track));
}
fn next_id() -> usize {
    static ID: AtomicUsize = AtomicUsize::new(1);
    ID.fetch_add(1, Ordering::Relaxed)
}

pub fn init(output_enabled: bool) {
    let (tx, rx) = mpsc::channel();
    INPUTS.set(tx).unwrap();
    std::thread::Builder::new()
        .name("OBS stereo".into())
        .spawn(move || mix(rx, output_enabled))
        .expect("audio mixer");
    ServoMedia::init_with_backend(|| Box::new(ObsBackend));
    // Both initializers are asynchronous. Finish this one first.
    let _ = ServoMedia::get();
}

fn mix(rx: mpsc::Receiver<Weak<dyn Track>>, output_enabled: bool) {
    let mut tracks = Vec::new();
    let mut next = Instant::now();
    let mut tail = 0;
    let mut output = std::io::stdout();
    loop {
        if tracks.is_empty() && tail == 0 {
            let Ok(t) = rx.recv() else { return };
            tracks.push(t);
            next = Instant::now();
        }
        tracks.extend(rx.try_iter());
        let mut packet = [[0.; 2]; FRAMES];
        tracks.retain(|weak| {
            let Some(t) = weak.upgrade() else {
                return false;
            };
            t.mix(&mut packet);
            true
        });
        // Flush the final resampler/mixer buffer, then stop sending silence.
        if output_enabled && packet.as_flattened().iter().any(|&v| v != 0.) {
            tail = 5;
        }
        if tail > 0 {
            if audio::write(&mut output, &packet).is_err() {
                return;
            }
            tail -= 1;
        }
        next += Duration::from_millis(10);
        let now = Instant::now();
        if now.duration_since(next) > Duration::from_millis(30) {
            next = now;
        }
        std::thread::sleep(next.saturating_duration_since(now));
    }
}

struct ObsBackend;
impl Backend for ObsBackend {
    fn create_player(
        &self,
        _: &ClientContextId,
        _: StreamType,
        events: GenericCallback<PlayerEvent>,
        video: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        node: Option<Arc<Mutex<dyn AudioRenderer>>>,
        _: Box<dyn PlayerGLContext>,
    ) -> Arc<Mutex<dyn Player>> {
        Arc::new(Mutex::new(player::Alert::new(events, node, video)))
    }
    fn create_audio_context(
        &self,
        id: &ClientContextId,
        options: AudioContextOptions,
    ) -> Result<Arc<Mutex<AudioContext>>, AudioSinkError> {
        // Tracks are weakly held. There is no backend registry to unregister
        // from when AudioContext drops, so disconnect the shutdown sender.
        let (sender, _) = mpsc::channel::<BackendMsg>();
        let context =
            AudioContext::new::<Self>(next_id(), id, Arc::new(Mutex::new(sender)), options)?;
        Ok(Arc::new(Mutex::new(context)))
    }
    fn can_play_type(&self, ty: &str) -> SupportsMediaType {
        let lower = ty.to_ascii_lowercase();
        let mime = lower.split(';').next().unwrap_or("").trim();
        if matches!(
            mime,
            "video/webm" | "audio/webm" | "video/mp4" | "video/x-m4v"
        ) || lower.contains("opus")
        {
            return if media::available() && !lower.contains("av01") && !lower.contains("hvc1") {
                SupportsMediaType::Maybe
            } else {
                SupportsMediaType::No
            };
        }
        match mime {
            "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/mpeg" | "audio/mp3"
            | "audio/flac" => SupportsMediaType::Probably,
            "audio/ogg" | "audio/mp4" | "audio/x-m4a" | "application/ogg" => {
                SupportsMediaType::Maybe
            }
            _ => SupportsMediaType::No,
        }
    }
    fn create_audiostream(&self) -> MediaStreamId {
        DummyBackend.create_audiostream()
    }
    fn create_videostream(&self) -> MediaStreamId {
        DummyBackend.create_videostream()
    }
    fn create_stream_output(&self) -> Box<dyn MediaOutput> {
        DummyBackend.create_stream_output()
    }
    fn create_stream_and_socket(
        &self,
        ty: MediaStreamType,
    ) -> (Box<dyn MediaSocket>, MediaStreamId) {
        DummyBackend.create_stream_and_socket(ty)
    }
    fn create_audioinput_stream(&self, _: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        None
    }
    fn create_videoinput_stream(&self, _: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        None
    }
    fn create_webrtc(&self, signaller: Box<dyn WebRtcSignaller>) -> WebRtcController {
        DummyBackend.create_webrtc(signaller)
    }
    fn get_device_monitor(&self) -> Box<dyn MediaDeviceMonitor> {
        DummyBackend.get_device_monitor()
    }
}

#[cfg(test)]
mod tests;
