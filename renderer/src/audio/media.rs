//! FFmpeg adapter for finite WebM/MP4 clips. A single decoder thread owns
//! the compressed video and follows the audio sample cursor. No frame queue
//! grows when decoding is slower than playback.
use super::{GenericCallback, PlayerEvent, VideoFrameRenderer, decode::Clip};
use libloading::Library;
use malloc_size_of::{MallocSizeOf, MallocSizeOfOps};
use page_protocol::audio::RATE;
use servo_media::player::video::{Buffer, VideoFrame, VideoFrameData};
use std::ffi::c_void;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};

#[repr(C)]
#[derive(Default)]
struct Info {
    width: i32,
    height: i32,
    duration: i32,
    audio: i32,
}

type Pcm = unsafe extern "C" fn(*mut c_void, i32, *const f32, i32) -> i32;
type Open = unsafe extern "C" fn(*const u8, i32, i32, *mut Info, Pcm, *mut c_void) -> *mut c_void;
type Frame = unsafe extern "C" fn(*mut c_void, i32, *mut u8, i32) -> i32;
type Close = unsafe extern "C" fn(*mut c_void);

struct Api {
    _lib: Library,
    open: Open,
    frame: Frame,
    close: Close,
}

fn library() -> Option<Library> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    #[cfg(windows)]
    {
        // data/obs-plugins/obs-rust-page -> OBS root. Resolve dependencies
        // only in the trusted OBS runtime and the system directory.
        let path = dir
            .ancestors()
            .nth(3)?
            .join("bin/64bit/rust-page-media.dll");
        unsafe {
            libloading::os::windows::Library::load_with_flags(path, 0x100 | 0x800)
                .ok()
                .map(Into::into)
        }
    }
    #[cfg(not(windows))]
    {
        // The helper has no unversioned FFmpeg imports. Pick a compatible ABI.
        (60..=62).rev().find_map(|abi| unsafe {
            Library::new(dir.join(format!("rust-page-media-{abi}.so"))).ok()
        })
    }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        let lib = library()?;
        // These entry points have the exact C ABI defined in media.c.
        unsafe {
            Some(Api {
                open: *lib.get::<Open>(b"rp_media_open").ok()?,
                frame: *lib.get::<Frame>(b"rp_media_frame").ok()?,
                close: *lib.get::<Close>(b"rp_media_close").ok()?,
                _lib: lib,
            })
        }
    })
    .as_ref()
}

pub fn available() -> bool {
    api().is_some()
}

pub fn container(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x1a\x45\xdf\xa3")
        || bytes.get(4..8) == Some(b"ftyp")
        || bytes.starts_with(b"OggS")
}

// Only called synchronously from rp_media_open. The callback cannot outlive
// the vector or retain any buffers allocated by libswresample.
unsafe extern "C" fn pcm(user: *mut c_void, pos: i32, src: *const f32, count: i32) -> i32 {
    if pos < 0 || count <= 0 || count > 8192 || pos as usize + count as usize > RATE * 120 {
        return 0;
    }
    let frames = unsafe { &mut *user.cast::<Vec<[f32; 2]>>() };
    let samples = unsafe { std::slice::from_raw_parts(src.cast::<[f32; 2]>(), count as usize) };
    let end = pos as usize + samples.len();
    if end > frames.len() {
        frames.resize(end, [0.; 2]);
    }
    frames[pos as usize..end].copy_from_slice(samples);
    1
}

pub struct Movie {
    api: &'static Api,
    ptr: *mut c_void,
    info: Info,
}
// Ownership moves once, from the demuxer to the video worker. All subsequent
// decoder calls, including destruction, run on that single thread.
unsafe impl Send for Movie {}
impl Drop for Movie {
    fn drop(&mut self) {
        unsafe { (self.api.close)(self.ptr) }
    }
}

pub fn open(data: &[u8], video: bool) -> Option<(Clip, Option<Movie>)> {
    let api = api()?;
    let mut info = Info::default();
    let mut frames = Vec::<[f32; 2]>::new();
    let ptr = unsafe {
        (api.open)(
            data.as_ptr(),
            data.len().try_into().ok()?,
            video as i32,
            &mut info,
            pcm,
            std::ptr::from_mut(&mut frames).cast(),
        )
    };
    if ptr.is_null() {
        return None;
    }
    let movie = Movie { api, ptr, info };
    if !(1..=120 * RATE as i32).contains(&movie.info.duration) {
        return None;
    }
    let has_video = movie.info.width > 0 && movie.info.height > 0;
    if has_video {
        // An audio track may be shorter than the video, or absent.
        frames.resize(movie.info.duration as usize, [0.; 2]);
    }
    let clip = Clip {
        frames,
        rate: RATE as u32,
        channels: if movie.info.audio != 0 { 2 } else { 0 },
    };
    Some((clip, has_video.then_some(movie)))
}

struct Pixels(Arc<Vec<u8>>);
impl MallocSizeOf for Pixels {
    fn size_of(&self, _: &mut MallocSizeOfOps) -> usize {
        self.0.capacity()
    }
}
impl Buffer for Pixels {
    fn to_vec(&self) -> Option<VideoFrameData> {
        Some(VideoFrameData::Raw(self.0.clone()))
    }
}

pub struct Clock {
    position: Arc<AtomicUsize>,
    notify: mpsc::SyncSender<()>,
}
impl Clock {
    pub fn update(&self, sample: usize) {
        self.position.store(sample, Ordering::Release);
        let _ = self.notify.try_send(());
    }
}

impl Movie {
    pub fn dimensions(&self) -> (u32, u32) {
        (self.info.width as u32, self.info.height as u32)
    }

    pub fn start(
        mut self,
        target: Arc<Mutex<dyn VideoFrameRenderer>>,
        events: GenericCallback<PlayerEvent>,
    ) -> Option<Clock> {
        let (notify, rx) = mpsc::sync_channel(1);
        let position = Arc::new(AtomicUsize::new(0));
        let cursor = position.clone();
        let size = (self.info.width * self.info.height * 4) as usize;
        std::thread::Builder::new()
            .name("Video frames".into())
            .spawn(move || {
                let mut pixels = vec![0; size];
                while rx.recv().is_ok() {
                    let time = cursor.load(Ordering::Acquire);
                    match self.draw(time, &mut pixels) {
                        0 => continue,
                        1 => {
                            let buffer = Arc::new(Pixels(Arc::new(pixels)));
                            let Some(frame) =
                                VideoFrame::new(self.info.width, self.info.height, buffer)
                            else {
                                break;
                            };
                            target.lock().unwrap().render(frame);
                            let _ = events.send(PlayerEvent::VideoFrameUpdated);
                            pixels = vec![0; size];
                        }
                        _ => {
                            let _ = events.send(PlayerEvent::Error("Video decode failed".into()));
                            break;
                        }
                    }
                }
            })
            .ok()?;
        Some(Clock { position, notify })
    }

    fn draw(&mut self, time: usize, pixels: &mut [u8]) -> i32 {
        unsafe {
            (self.api.frame)(
                self.ptr,
                time as i32,
                pixels.as_mut_ptr(),
                pixels.len() as i32,
            )
        }
    }
}
