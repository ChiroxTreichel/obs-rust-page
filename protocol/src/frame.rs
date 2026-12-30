use serde::{Deserialize, Serialize};
use std::io;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size(pub u32, pub u32);

impl Size {
    fn bytes(self) -> io::Result<usize> {
        if !(1..=8192).contains(&self.0)
            || !(1..=8192).contains(&self.1)
            || self.0 * self.1 > 16_777_216
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok((self.0 * self.1 * 4) as usize)
    }
}

const FREE: u32 = 0;
const READY: u32 = 1;
const BUSY: u32 = 2;

#[repr(C, align(64))]
#[derive(Default)]
pub struct Stats {
    state: AtomicU32,
    // Legacy DXGI shared handle, or 0 for RGBA. Valid only for READY frames.
    pub dxgi: AtomicU32,
    pub paints: AtomicU64,
    pub discarded: AtomicU64,
    pub paint_us: AtomicU64,
    pub load_us: AtomicU64,
    pub errors: AtomicU64,
}
const OFFSET: usize = size_of::<Stats>();

/// Single-slot mailbox. The producer may replace an unread frame, never
/// one currently in use by OBS. Mapping lifetime covers each callback.
pub struct Frame {
    map: platform::Mapping,
    len: usize,
}

impl Frame {
    pub fn create(size: Size) -> io::Result<(Self, String)> {
        let len = size.bytes()?;
        let (map, name) = platform::Mapping::create(len + OFFSET)?;
        // Both platforms return a fresh page-aligned mapping.
        unsafe {
            map.ptr().cast::<Stats>().write(Stats::default());
        }
        Ok((Self { map, len }, name))
    }

    pub fn open(size: Size, name: &str) -> io::Result<Self> {
        let len = size.bytes()?;
        Ok(Self {
            map: platform::Mapping::open(name, len + OFFSET)?,
            len,
        })
    }

    pub fn stats(&self) -> &Stats {
        // Only atomic accesses after initialization. The pixel slice starts after Stats.
        unsafe { &*self.map.ptr().cast::<Stats>() }
    }

    pub fn pending(&self) -> bool {
        self.stats().state.load(Acquire) != FREE
    }

    pub fn publish(&self, paint: impl FnOnce(&mut [u8]) -> bool) -> bool {
        let stats = self.stats();
        match stats.state.swap(BUSY, AcqRel) {
            BUSY => return false,
            READY => {
                stats.discarded.fetch_add(1, Relaxed);
            }
            _ => {}
        }
        // Exclusive access until the release store below.
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(self.map.ptr().add(OFFSET), self.len) };
        let success = paint(pixels);
        if success {
            stats.paints.fetch_add(1, Relaxed);
        } else {
            stats.errors.fetch_add(1, Relaxed);
        }
        stats
            .state
            .store(if success { READY } else { FREE }, Release);
        success
    }

    pub fn consume(&self, upload: impl FnOnce(&[u8])) -> bool {
        let state = &self.stats().state;
        if state
            .compare_exchange(READY, BUSY, Acquire, Relaxed)
            .is_err()
        {
            return false;
        }
        // No producer can replace this frame while BUSY.
        upload(unsafe { std::slice::from_raw_parts(self.map.ptr().add(OFFSET), self.len) });
        state.store(FREE, Release);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_wins_and_reader_is_exclusive() {
        let size = Size(64, 32);
        let (rx, name) = Frame::create(size).unwrap();
        let tx = Frame::open(size, &name).unwrap();
        assert!(!rx.consume(|_| panic!()));
        for value in [7, 42] {
            assert!(tx.publish(|pixels| {
                pixels.fill(value);
                true
            }));
        }
        assert!(rx.consume(|pixels| {
            assert!(!tx.publish(|_| panic!()));
            assert_eq!(pixels, vec![42; 8192]);
        }));
        assert!(!rx.consume(|_| panic!()));
        assert_eq!(rx.stats().discarded.load(Relaxed), 1);
    }
    #[test]
    fn sizes_are_bounded() {
        for size in [Size(0, 1), Size(u32::MAX, u32::MAX), Size(8192, 8192)] {
            assert!(Frame::create(size).is_err());
        }
    }
}
