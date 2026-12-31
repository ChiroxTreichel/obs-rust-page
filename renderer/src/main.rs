//! One Servo instance per compatible group. Winit owns the platform main
//! thread. The invisible window only establishes GL, never supplies pixels.
mod audio;
mod input;
#[cfg(any(windows, test))]
mod interop;
mod view;

use page_protocol::{Command, Profile};
use servo::{
    EventLoopWaker, Opts, Preferences, RenderingContext, Servo, ServoBuilder,
    WindowRenderingContext,
};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Instant;
use view::View;
use winit::{
    application::ApplicationHandler,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    raw_window_handle::{HasDisplayHandle, HasWindowHandle},
    window::{Window, WindowId},
};

#[derive(Clone)]
struct Wake(EventLoopProxy<()>, Arc<AtomicBool>);
impl EventLoopWaker for Wake {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        if !self.1.swap(true, Ordering::AcqRel) {
            let _ = self.0.send_event(());
        }
    }
}

struct Runtime {
    views: BTreeMap<u64, View>,
    servo: Servo,
    #[cfg(any(windows, test))]
    device: Option<Rc<interop::Device>>,
    parent: Option<Rc<WindowRenderingContext>>,
    _window: Option<Window>,
    disk_cache: bool,
}

impl Runtime {
    fn new(el: &ActiveEventLoop, profile: Profile, wake: Wake) -> Self {
        let (window, parent) = if profile.software {
            (None, None)
        } else {
            let w = el
                .create_window(
                    Window::default_attributes()
                        .with_visible(false)
                        .with_inner_size(winit::dpi::PhysicalSize::new(32, 32)),
                )
                .expect("GL host");
            let gl = WindowRenderingContext::new(
                el.display_handle().unwrap(),
                w.window_handle().unwrap(),
                w.inner_size(),
            )
            .expect("GL context");
            gl.make_current().expect("GL activation");
            (Some(w), Some(Rc::new(gl)))
        };
        let mut prefs = Preferences {
            shell_background_color_rgba: [0.; 4],
            dom_indexeddb_enabled: true,
            ..Default::default()
        };
        if !profile.agent.is_empty() {
            prefs.user_agent = profile.agent;
        }
        let mut opts = Opts::default();
        if let Some(dir) = profile.storage {
            std::fs::create_dir_all(&dir).expect("profile directory");
            if profile.disk_cache {
                prefs.network_http_disk_cache =
                    dir.join("http.sqlite3").to_string_lossy().into_owned();
            }
            opts.config_dir = Some(dir);
        }
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(prefs)
            .event_loop_waker(Box::new(wake))
            .build();
        Self {
            views: BTreeMap::new(),
            #[cfg(any(windows, test))]
            device: None,
            servo,
            parent,
            _window: window,
            disk_cache: profile.disk_cache,
        }
    }

    fn handle(&mut self, msg: Command) {
        match msg {
            Command::Open(id, name, page, activity) => {
                self.views.remove(&id);
                #[cfg(any(windows, test))]
                if page.d3d && self.parent.is_some() && self.device.is_none() {
                    self.device = interop::Device::open();
                }
                if let Some(view) = View::open(
                    &self.servo,
                    self.parent.as_ref(),
                    #[cfg(any(windows, test))]
                    self.device.clone(),
                    name,
                    page,
                    activity,
                ) {
                    self.views.insert(id, view);
                }
            }
            Command::State(id, state) => {
                if let Some(v) = self.views.get_mut(&id) {
                    v.update(state)
                }
            }
            Command::Input(id, event) => {
                if let Some(v) = self.views.get_mut(&id) {
                    v.input(event, &self.servo)
                }
            }
            Command::Close(id) => {
                self.views.remove(&id);
            }
            _ => {}
        }
    }
}

struct App {
    init: Option<Profile>,
    wake: Wake,
    rx: mpsc::Receiver<Command>,
    runtime: Option<Runtime>,
}

impl ApplicationHandler<()> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Some(profile) = self.init.take() {
            self.runtime = Some(Runtime::new(el, profile, self.wake.clone()));
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: winit::event::WindowEvent) {}
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {}
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(rt) = self.runtime.as_mut() else {
            return;
        };
        self.wake.1.store(false, Ordering::Release);
        for i in 0..128 {
            let Ok(msg) = self.rx.try_recv() else { break };
            if i == 127 {
                self.wake.wake();
            }
            if matches!(msg, Command::Stop) {
                el.exit();
                return;
            }
            rt.handle(msg);
        }
        // Drain more than one batch without starving WebRender.
        rt.servo.spin_event_loop();
        let mut deadline = None;
        for v in rt.views.values_mut() {
            if let Some(next) = v.paint_if_due(Instant::now()) {
                deadline = Some(deadline.map_or(next, |d: Instant| d.min(next)));
            }
        }
        el.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(rt) = self.runtime.take()
            && rt.disk_cache
        {
            rt.servo.network_manager().store_http_cache_to_disk();
        }
    }
}

fn main() {
    // Drop diagnostics that could include private URLs. Do not initialize a
    // console logger for arbitrary page content.
    let mut input = std::io::stdin();
    let Ok(Command::Init(profile)) = Command::read(&mut input) else {
        return;
    };
    let audio_enabled = std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--obs-audio");
    // Video must also play on silent overlays. Only dedicated audio
    // renderers are permitted to send PCM to the parent.
    audio::init(audio_enabled);
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("TLS provider");
    let el = EventLoop::<()>::with_user_event()
        .build()
        .expect("event loop");
    let wake = Wake(el.create_proxy(), Arc::default());
    let (tx, rx) = mpsc::sync_channel(128);
    let notifier = wake.clone();
    std::thread::spawn(move || {
        loop {
            let msg = Command::read(&mut input).unwrap_or(Command::Stop);
            let stop = matches!(msg, Command::Stop);
            if tx.send(msg).is_err() {
                break;
            }
            notifier.wake();
            if stop {
                break;
            }
        }
    });
    let mut app = App {
        init: Some(profile),
        wake,
        rx,
        runtime: None,
    };
    el.run_app(&mut app).expect("event loop");
}
