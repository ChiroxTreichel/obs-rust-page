//! The pipe reader must not hold an OBS source or the manager registry alive
//! while it waits on the renderer. Upgrade the OBS weak reference per packet.
use crate::{Ptr, manager::Source};
use page_protocol::audio;
use std::process::ChildStdout;
use std::sync::{Weak, atomic::Ordering};
use std::thread::{self, JoinHandle};

unsafe extern "C" {
    fn obs_source_get_weak_source(owner: Ptr) -> Ptr;
    fn obs_weak_source_release(weak: Ptr);
    fn rp_audio(weak: Ptr, samples: *const f32, frames: u32, rate: u32);
}

pub struct Output(Ptr);
// OBS weak references are thread-safe. No raw owner pointer is retained.
unsafe impl Send for Output {}
unsafe impl Sync for Output {}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe { obs_weak_source_release(self.0) }
    }
}

impl Output {
    pub unsafe fn new(owner: Ptr) -> Self {
        Self(unsafe { obs_source_get_weak_source(owner) })
    }

    pub fn listen(
        mut pipe: ChildStdout,
        source: Weak<Source>,
        generation: u64,
    ) -> std::io::Result<JoinHandle<()>> {
        thread::Builder::new()
            .name("Rust Browser Audio".into())
            .spawn(move || {
                let mut packet = [[0.; 2]; audio::FRAMES];
                while audio::read(&mut pipe, &mut packet).is_ok() {
                    let Some(src) = source.upgrade() else { break };
                    if src.generation.load(Ordering::Acquire) != generation {
                        break;
                    }
                    unsafe {
                        rp_audio(
                            src.output.0,
                            packet.as_flattened().as_ptr(),
                            audio::FRAMES as u32,
                            audio::RATE as u32,
                        )
                    };
                }
            })
    }
}
