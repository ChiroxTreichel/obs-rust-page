//! Finite HTML media player. Decode off the DOM and mixer threads.
use super::{
    Track, VideoFrameRenderer,
    decode::{self, Clip, MAX_BYTES},
    media, next_id, register,
};
use malloc_size_of::{MallocSizeOf, MallocSizeOfOps};
use page_protocol::audio::{Packet, RATE};
use servo_base::generic_channel::GenericCallback;
use servo_media::{
    MediaInstance, MediaInstanceError,
    player::{
        PlaybackState, Player, PlayerError, PlayerEvent as Event, audio::AudioRenderer,
        metadata::Metadata,
    },
    streams::registry::MediaStreamId,
};
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::time::Duration;

struct Playback {
    events: GenericCallback<Event>,
    node: Option<Arc<Mutex<dyn AudioRenderer>>>,
    clip: Option<Clip>,
    target: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
    video: Option<media::Clock>,
    video_enabled: bool,
    position: f64,
    speed: f64,
    gain: f32,
    playing: bool,
    muted: bool,
    enabled: bool,
    suspended: bool,
    stopped: bool,
    report_in: u8,
}

impl Playback {
    fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }
    fn loaded(&mut self, clip: Clip, movie: Option<media::Movie>) {
        if self.stopped {
            return;
        }
        let duration = Duration::from_secs_f64(clip.frames.len() as f64 / clip.rate as f64);
        let audio = clip.channels > 0;
        let (width, height) = movie.as_ref().map_or((0, 0), media::Movie::dimensions);
        self.video = movie.and_then(|m| m.start(self.target.clone()?, self.events.clone()));
        if width > 0 && self.video.is_none() {
            self.event(Event::Error("Unable to start video worker".into()));
            return;
        }
        self.clip = Some(clip);
        self.event(Event::MetadataUpdated(Metadata {
            duration: Some(duration),
            width,
            height,
            format: if width > 0 { "video" } else { "audio" }.into(),
            is_seekable: true,
            video_tracks: if width > 0 {
                vec!["main".into()]
            } else {
                vec![]
            },
            audio_tracks: if audio { vec!["main".into()] } else { vec![] },
            is_live: false,
            title: None,
        }));
        if let Some(video) = &self.video {
            video.update(0);
        }
        self.event(Event::StateChanged(PlaybackState::Paused));
    }
}

impl Track for Mutex<Playback> {
    fn mix(&self, out: &mut Packet) {
        let mut p = self.lock().unwrap();
        if p.stopped || p.suspended || !p.playing {
            return;
        }
        let Some(clip) = &p.clip else { return };
        let rate = clip.rate as f64;
        let end = clip.frames.len() as f64;
        // Servo pauses at EOS or seeks back to the start for a loop.
        // Wait for that decision without sending another EOS event.
        if p.position >= end {
            return;
        }
        if p.video_enabled
            && let Some(video) = &p.video
        {
            video.update(p.position as usize);
        }
        let step = p.speed * rate / RATE as f64;
        let gain = if p.muted || !p.enabled { 0. } else { p.gain };
        let mut position = p.position;
        // A media element connected to a Web Audio node must not also
        // feed the direct destination.
        let mut routed = p.node.as_ref().map(|_| [Vec::new(), Vec::new()]);
        for frame in out {
            if position >= end {
                break;
            }
            let [l, r] = clip.at(position);
            if let Some([left, right]) = &mut routed {
                left.push(l * gain);
                right.push(r * gain);
            } else {
                frame[0] += l * gain;
                frame[1] += r * gain;
            }
            position += step;
        }
        if let (Some(node), Some(samples)) = (&p.node, routed) {
            let mut node = node.lock().unwrap();
            for (i, samples) in samples.into_iter().enumerate() {
                node.render(Box::new(samples), 1 << i);
            }
        }
        p.position = position.min(end);
        if p.report_in == 0 || position >= end {
            // Match the nanosecond precision of Metadata::duration. Servo
            // compares these values when deciding to restart on play().
            let seconds = Duration::from_secs_f64(p.position / rate).as_secs_f64();
            p.event(Event::PositionChanged(seconds));
            p.report_in = 10;
        }
        p.report_in -= 1;
        if position >= end {
            p.event(Event::EndOfStream);
        }
    }
}

type Job = (Weak<Mutex<Playback>>, Vec<u8>, bool);
fn decoder() -> &'static mpsc::SyncSender<Job> {
    static DECODER: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
    DECODER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(8);
        std::thread::Builder::new()
            .name("Alert decoder".into())
            .spawn(move || {
                for (weak, data, video) in rx {
                    if weak.strong_count() == 0 {
                        continue;
                    }
                    let clip = if video && media::container(&data) {
                        media::open(&data, true)
                    } else {
                        decode::decode(data).map(|c| (c, None))
                    };
                    if let Some(track) = weak.upgrade() {
                        let mut p = track.lock().unwrap();
                        if let Some((clip, movie)) = clip {
                            p.loaded(clip, movie)
                        } else {
                            p.event(Event::Error("Unsupported or damaged alert".into()))
                        }
                    }
                }
            })
            .expect("decoder worker");
        tx
    })
}

pub struct Alert {
    id: usize,
    playback: Arc<Mutex<Playback>>,
    bytes: Mutex<Vec<u8>>,
}
impl Alert {
    pub fn new(
        events: GenericCallback<Event>,
        node: Option<Arc<Mutex<dyn AudioRenderer>>>,
        target: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
    ) -> Self {
        let playback = Arc::new(Mutex::new(Playback {
            events,
            node,
            clip: None,
            target,
            video: None,
            video_enabled: true,
            position: 0.,
            speed: 1.,
            gain: 1.,
            playing: false,
            muted: false,
            enabled: true,
            suspended: false,
            stopped: false,
            report_in: 0,
        }));
        register(playback.clone());
        Self {
            id: next_id(),
            playback,
            bytes: Mutex::default(),
        }
    }
    fn state(&self) -> std::sync::MutexGuard<'_, Playback> {
        self.playback.lock().unwrap()
    }
    fn fail(&self) -> Result<(), PlayerError> {
        self.state()
            .event(Event::Error("Alert exceeds limit or decoder busy".into()));
        Err(PlayerError::BufferPushFailed)
    }
}
impl MallocSizeOf for Alert {
    fn size_of(&self, _: &mut MallocSizeOfOps) -> usize {
        self.bytes.lock().unwrap().capacity()
            + self
                .state()
                .clip
                .as_ref()
                .map_or(0, |c| c.frames.capacity() * 8)
    }
}
impl MediaInstance for Alert {
    fn get_id(&self) -> usize {
        self.id
    }
    fn mute(&self, mute: bool) -> Result<(), MediaInstanceError> {
        self.state().muted = mute;
        Ok(())
    }
    fn suspend(&self) -> Result<(), MediaInstanceError> {
        self.state().suspended = true;
        Ok(())
    }
    fn resume(&self) -> Result<(), MediaInstanceError> {
        self.state().suspended = false;
        Ok(())
    }
}
impl Player for Alert {
    fn play(&self) -> Result<(), PlayerError> {
        let mut p = self.state();
        p.playing = true;
        p.event(Event::StateChanged(PlaybackState::Playing));
        Ok(())
    }
    fn pause(&self) -> Result<(), PlayerError> {
        let mut p = self.state();
        p.playing = false;
        p.event(Event::StateChanged(PlaybackState::Paused));
        Ok(())
    }
    fn paused(&self) -> bool {
        !self.state().playing
    }
    fn can_resume(&self) -> bool {
        !self.state().stopped
    }
    fn stop(&self) -> Result<(), PlayerError> {
        let mut p = self.state();
        p.stopped = true;
        p.playing = false;
        p.video = None;
        p.clip = None;
        Ok(())
    }
    fn seek(&self, time: f64) -> Result<(), PlayerError> {
        let mut p = self.state();
        let clip = p.clip.as_ref().ok_or(PlayerError::NonSeekableStream)?;
        if !time.is_finite() || time < 0. {
            return Err(PlayerError::SeekOutOfRange);
        }
        p.position = (time * clip.rate as f64).min(clip.frames.len() as f64);
        if let Some(video) = &p.video {
            video.update(p.position as usize);
        }
        p.event(Event::SeekDone(time));
        Ok(())
    }
    fn seekable(&self) -> Vec<Range<f64>> {
        self.buffered()
    }
    fn set_mute(&self, mute: bool) -> Result<(), PlayerError> {
        self.state().muted = mute;
        Ok(())
    }
    fn muted(&self) -> bool {
        self.state().muted
    }
    fn set_volume(&self, v: f64) -> Result<(), PlayerError> {
        self.state().gain = v.clamp(0., 1.) as f32;
        Ok(())
    }
    fn volume(&self) -> f64 {
        self.state().gain as f64
    }
    fn set_input_size(&self, size: u64) -> Result<(), PlayerError> {
        if size > MAX_BYTES as u64 {
            return self.fail();
        }
        Ok(())
    }
    fn set_seekable(&self, _: bool) -> Result<(), PlayerError> {
        // Servo creates its locked data source when the response arrives.
        self.state().event(Event::NeedData);
        Ok(())
    }
    fn set_download_buffering_enabled(&self, _: bool) -> Result<(), PlayerError> {
        Ok(())
    }
    fn set_playback_rate(&self, rate: f64) -> Result<(), PlayerError> {
        if !(0.0625..=16.).contains(&rate) {
            return Err(PlayerError::Backend("rate".into()));
        }
        self.state().speed = rate;
        Ok(())
    }
    fn playback_rate(&self) -> f64 {
        self.state().speed
    }
    fn push_data(&self, data: Vec<u8>) -> Result<(), PlayerError> {
        let mut bytes = self.bytes.lock().unwrap();
        if data.len() > MAX_BYTES - bytes.len() {
            return self.fail();
        }
        bytes.extend_from_slice(&data);
        Ok(())
    }
    fn end_of_stream(&self) -> Result<(), PlayerError> {
        let bytes = std::mem::take(&mut *self.bytes.lock().unwrap());
        let video = self.state().target.is_some();
        if decoder()
            .try_send((Arc::downgrade(&self.playback), bytes, video))
            .is_err()
        {
            return self.fail();
        }
        Ok(())
    }
    fn buffered(&self) -> Vec<Range<f64>> {
        self.state()
            .clip
            .iter()
            .map(|c| 0.0..c.frames.len() as f64 / c.rate as f64)
            .collect()
    }
    fn set_stream(&self, _: &MediaStreamId, _: bool) -> Result<(), PlayerError> {
        Err(PlayerError::SetStreamFailed)
    }
    fn render_use_gl(&self) -> bool {
        false
    }
    fn set_audio_track(&self, index: i32, enabled: bool) -> Result<(), PlayerError> {
        if index != 0 {
            return Err(PlayerError::SetTrackFailed);
        }
        self.state().enabled = enabled;
        Ok(())
    }
    fn set_video_track(&self, index: i32, enabled: bool) -> Result<(), PlayerError> {
        if index != 0 {
            return Err(PlayerError::SetTrackFailed);
        }
        self.state().video_enabled = enabled;
        Ok(())
    }
}
