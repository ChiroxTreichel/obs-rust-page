mod audio;
mod manager;

use manager::{Manager, Settings, Source};
use page_protocol::{Event, Page, Profile, Size};
use std::ffi::{CStr, CString, c_char, c_void};
use std::hash::{Hash, Hasher};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicPtr, Ordering::*},
};

type Ptr = *mut c_void;
type Str = *const c_char;
static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static MANAGER: Mutex<Option<Manager>> = Mutex::new(None);
unsafe extern "C" {
    fn rp_version() -> u32;
    fn rp_register(module: Ptr) -> bool;
    #[cfg(windows)]
    fn rp_copy_shared(texture: Ptr, handle: u32, w: u32, h: u32) -> bool;
    fn rp_upload(texture: Ptr, bytes: *const u8, w: u32, h: u32);
    fn rp_log(msg: Str);
    fn obs_data_get_string(data: Ptr, key: Str) -> Str;
    fn obs_data_get_int(data: Ptr, key: Str) -> i64;
    fn obs_data_get_bool(data: Ptr, key: Str) -> bool;
}

fn log(msg: &str) {
    if let Ok(msg) = CString::new(msg) {
        unsafe { rp_log(msg.as_ptr()) }
    }
}
fn string(ptr: Str) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

// Only called with the Arc retained by create. OBS keeps the source alive
// during callbacks and calls destroy once after its last use.
unsafe fn source<'a>(ptr: Ptr) -> &'a Source {
    unsafe { &*ptr.cast::<Source>() }
}

macro_rules! callback {
    (fn $name:ident($($arg:ident:$ty:ty),*) $(-> $result:ty)? $body:block) => {
        #[unsafe(no_mangle)]
        extern "C" fn $name($($arg:$ty),*) $(-> $result)? {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| $body)).unwrap_or_default()
        }
    }
}

callback!(
    fn obs_module_set_pointer(module: Ptr) {
        MODULE.store(module, Release);
    }
);
callback!(
    fn obs_module_ver() -> u32 {
        unsafe { rp_version() }
    }
);
callback!(
    fn obs_module_name() -> Str {
        c"Rust Browser".as_ptr()
    }
);
callback!(
    fn obs_module_load() -> bool {
        unsafe { rp_register(MODULE.load(Acquire)) }
    }
);
callback!(
    fn obs_module_unload() {
        if let Some(manager) = MANAGER.lock().unwrap().take() {
            manager.stop();
        }
    }
);
callback!(
    fn rp_start(helper: Str, profiles: Str) -> bool {
        let mut slot = MANAGER.lock().unwrap();
        if slot.is_some() {
            return false;
        }
        *slot = Manager::start(string(helper).into(), string(profiles).into()).ok();
        slot.is_some()
    }
);
callback!(
    fn rp_create(uuid: Str, owner: Ptr) -> Ptr {
        let slot = MANAGER.lock().unwrap();
        let Some(m) = slot.as_ref() else {
            return std::ptr::null_mut();
        };
        Arc::into_raw(m.create(string(uuid), unsafe { audio::Output::new(owner) }))
            .cast_mut()
            .cast()
    }
);
callback!(
    fn rp_destroy(ptr: Ptr) {
        let s = unsafe { Arc::from_raw(ptr.cast::<Source>()) };
        let wake = s.wake.clone();
        drop(s);
        wake.unpark();
    }
);

fn rate(mode: i64, custom: i64, obs: f64) -> f64 {
    let obs = if obs.is_finite() && obs > 0. {
        obs.clamp(1., 240.)
    } else {
        60.
    };
    match mode {
        -2 => custom.clamp(1, 240) as f64,
        -1 => obs,
        0 => obs.min(60.),
        n => n.clamp(1, 240) as f64,
    }
}

callback!(
    fn rp_update(ptr: Ptr, data: Ptr, obs: f64) {
        let s = unsafe { source(ptr) };
        let flag = |name: &CStr| unsafe { obs_data_get_bool(data, name.as_ptr()) };
        let num = |name: &CStr| unsafe { obs_data_get_int(data, name.as_ptr()) };
        let text = |name: &CStr| unsafe { string(obs_data_get_string(data, name.as_ptr())) };
        let local = flag(c"local");
        let size = Size(
            num(c"width").clamp(1, 4096) as u32,
            num(c"height").clamp(1, 4096) as u32,
        );
        let mut page = Page {
            address: if local { text(c"file") } else { text(c"url") },
            size,
            local,
            d3d: cfg!(windows) && num(c"software") == 2,
            zoom: num(c"zoom").clamp(25, 500) as u32,
            css: text(c"css"),
            background: (!flag(c"transparent")).then(|| num(c"color") as u32),
            events: flag(c"events"),
        };
        if page.address.len() > 16384 || page.css.len() > 131072 {
            page.address.clear();
            page.css.clear();
            log("URL oder CSS zu lang.");
        }
        if !page.address.is_empty() && page.url().is_none() {
            page.address.clear();
            log("Ungültige Adresse. HTTP(S) oder eine lokale Datei auswählen.");
        }
        let audio = flag(c"audio");
        let mut profile = Profile {
            isolated: (audio || flag(c"isolated")).then(|| {
                if s.uuid.is_empty() {
                    format!("session-{}", s.id)
                } else {
                    s.uuid.clone()
                }
            }),
            agent: text(c"agent"),
            software: num(c"software") == 1,
            storage: None,
            disk_cache: flag(c"persist") && flag(c"disk"),
        };
        if profile.agent.len() > 512 || profile.agent.contains(['\n', '\r']) {
            profile.agent.clear();
        }
        if flag(c"persist") {
            // Never allow path components from user settings or imported scene UUIDs.
            let mut h = std::collections::hash_map::DefaultHasher::new();
            profile.hash(&mut h);
            profile.storage = Some(s.profiles.join(format!("{:016x}", h.finish())));
        }
        let cfg = Settings {
            audio,
            profile,
            page,
            fps: rate(num(c"fps"), num(c"custom_fps"), obs),
            background: if flag(c"pause") {
                0.
            } else {
                num(c"background_fps").clamp(1, 30) as f64
            },
            dirty: flag(c"dirty"),
            unload: flag(c"unload"),
            refresh: flag(c"refresh"),
            recover: flag(c"recover"),
            diagnostics: flag(c"diagnostics"),
        };
        s.size
            .store(((size.0 as u64) << 32) | size.1 as u64, Release);
        s.change(|d| {
            if d.config.as_ref().is_none_or(|old| {
                old.audio != cfg.audio
                    || old.page != cfg.page
                    || old.profile != cfg.profile
                    || old.unload != cfg.unload
            }) {
                d.events.clear();
                s.reset();
            }
            d.config = Some(Arc::new(cfg));
        });
    }
);
callback!(
    fn rp_flag(ptr: Ptr, kind: i32, on: bool) {
        let s = unsafe { source(ptr) };
        s.change(|d| {
            if kind == 0 {
                if d.visible != on && d.config.as_ref().is_some_and(|c| c.unload) {
                    s.reset();
                }
                d.visible = on;
            } else {
                if on && !d.active && d.config.as_ref().is_some_and(|c| c.refresh) {
                    d.push(Event::Reload);
                }
                d.active = on;
            }
        });
    }
);
callback!(
    fn rp_input(ptr: Ptr, kind: i32, x: i32, y: i32, a: i32, b: i32, flags: u32, text: Str) {
        let e = match kind {
            0 => Event::Focus(a != 0),
            1 => Event::Move(x, y, a != 0),
            2 => Event::Button(x, y, a, b != 0),
            3 => Event::Wheel(x, y, a, b, flags),
            4 => Event::Key(
                a as u32,
                flags,
                string(text).chars().take(128).collect(),
                b != 0,
            ),
            _ => return,
        };
        unsafe { source(ptr) }.change(|d| d.push(e));
    }
);
callback!(
    fn rp_action(ptr: Ptr, name: Str) {
        let s = unsafe { source(ptr) };
        s.change(|d| match string(name).as_str() {
            "reload" => d.push(Event::Reload),
            "clear" => d.push(Event::ClearCache),
            "cookies" => d.push(Event::ClearCookies),
            "restart" => s.reset(),
            "stats" => s.report.store(true, Release),
            _ => {}
        });
    }
);
callback!(
    fn rp_size(ptr: Ptr, height: bool) -> u32 {
        let packed = unsafe { source(ptr) }.size.load(Acquire);
        if height {
            packed as u32
        } else {
            (packed >> 32) as u32
        }
    }
);
callback!(
    fn rp_generation(ptr: Ptr) -> u64 {
        unsafe { source(ptr) }.generation.load(Acquire)
    }
);
callback!(
    fn rp_frame(ptr: Ptr, texture: Ptr, expected: u64) {
        let s = unsafe { source(ptr) };
        let Ok(lock) = s.frame.try_lock() else { return };
        let Some((generation, size, frame)) = lock.as_ref() else {
            return;
        };
        if *generation != expected {
            return;
        }
        let uploaded = frame.consume(|rgba| {
            #[cfg(windows)]
            {
                let handle = frame.stats().dxgi.load(Relaxed);
                if handle != 0 {
                    if !unsafe { rp_copy_shared(texture, handle, size.0, size.1) } {
                        s.fallback.store(expected, Release);
                        s.wake.unpark();
                    }
                    return;
                }
            }
            unsafe { rp_upload(texture, rgba.as_ptr(), size.0, size.1) }
        });
        if uploaded && s.fallback.load(Acquire) == 0 {
            if s.uploads.fetch_add(1, Relaxed) == 0 {
                s.first_us
                    .store(s.since.elapsed().as_micros() as u64, Relaxed);
            }
        } else {
            s.reused.fetch_add(1, Relaxed);
        }
    }
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates() {
        assert_eq!(rate(-1, 5, 59.94), 59.94);
        assert_eq!(rate(-2, 17, 60.), 17.);
        assert_eq!(rate(0, 0, 120.), 60.);
        assert_eq!(rate(0, 0, 25.), 25.);
        assert_eq!(rate(120, 1, 30.), 120.);
    }
}
