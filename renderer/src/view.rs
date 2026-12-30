use crate::input;
use gleam::gl;
use page_protocol::{Activity, Event, Frame, Page, Size};
use servo::{
    LoadStatus, NavigationRequest, PermissionRequest, RenderingContext, Servo,
    SoftwareRenderingContext, UserContentManager, UserScript, WebResourceLoad, WebResourceResponse,
    WebView, WebViewBuilder, WebViewDelegate, WindowRenderingContext,
    user_contents::UserStyleSheet,
};
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};
use url::Url;
use winit::dpi::PhysicalSize;

struct Delegate {
    dirty: Cell<bool>,
    started: Cell<Instant>,
    mailbox: Frame,
    root: Option<PathBuf>,
}

impl Delegate {
    fn allowed(&self, url: &Url) -> bool {
        if url.scheme() != "file" {
            return true;
        }
        if url.has_host() {
            return false;
        }
        self.root.as_ref().is_some_and(|root| {
            url.to_file_path()
                .ok()
                .and_then(|path| path.canonicalize().ok())
                .is_some_and(|p| p.starts_with(root) && p.is_file())
        })
    }
}
impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.dirty.set(true);
    }
    fn notify_crashed(&self, _: WebView, _: String, _: Option<String>) {
        self.mailbox.stats().errors.fetch_add(1, Relaxed);
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        if matches!(status, LoadStatus::Complete) {
            self.mailbox
                .stats()
                .load_us
                .store(self.started.get().elapsed().as_micros() as u64, Relaxed);
        }
    }
    fn request_navigation(&self, _: WebView, req: NavigationRequest) {
        if !self.allowed(&req.url) {
            req.deny();
        }
    }
    fn request_permission(&self, _: WebView, req: PermissionRequest) {
        req.deny();
    }
    fn load_web_resource(&self, _: WebView, load: WebResourceLoad) {
        let url = load.request().url.as_url();
        if !self.allowed(url) {
            let response = WebResourceResponse::new(url.clone());
            load.intercept(response).cancel();
        }
    }
}

pub struct View {
    #[cfg(any(windows, test))]
    gpu: Option<crate::interop::Target>,
    web: WebView,
    delegate: Rc<Delegate>,
    state: Activity,
    events: bool,
    next: Instant,
    size: Size,
}

impl View {
    pub fn open(
        servo: &Servo,
        parent: Option<&Rc<WindowRenderingContext>>,
        #[cfg(any(windows, test))] device: Option<Rc<crate::interop::Device>>,
        name: String,
        page: Page,
        state: Activity,
    ) -> Option<Self> {
        let mailbox = Frame::open(page.size, &name).ok()?;
        let url = page.url()?;
        let root = if page.local {
            Some(
                url.to_file_path()
                    .ok()?
                    .canonicalize()
                    .ok()?
                    .parent()?
                    .to_owned(),
            )
        } else {
            None
        };
        let Size(w, h) = page.size;
        let size = PhysicalSize::new(w, h);
        let context: Rc<dyn RenderingContext> = if let Some(gl) = parent {
            gl.make_current().ok()?;
            Rc::new(gl.offscreen_context(size))
        } else {
            Rc::new(SoftwareRenderingContext::new(size).ok()?)
        };
        context.make_current().ok()?;
        let delegate = Rc::new(Delegate {
            dirty: Cell::new(false),
            started: Cell::new(Instant::now()),
            mailbox,
            root,
        });
        let content = Rc::new(UserContentManager::new(servo));
        let color = match page.background {
            None => "transparent".to_owned(),
            Some(c) => format!("rgb({},{},{})", c & 255, (c >> 8) & 255, (c >> 16) & 255),
        };
        let css = format!(
            "html {{background-color: {color} !important}}\nbody {{margin:0; background-color:transparent !important; overflow:hidden}}\n{}",
            page.css
        );
        content.add_stylesheet(Rc::new(UserStyleSheet::new(css, url.clone())));
        if page.events {
            content.add_script(Rc::new(UserScript::new(
                format!(
                    "window.obsstudio={{pluginVersion:'{}',getControlLevel: cb=>cb(0),visible:{},active:{}}};",
                    env!("CARGO_PKG_VERSION"), state.visible, state.active
                ),
                None,
            )));
        }
        #[cfg(any(windows, test))]
        let gpu = device
            .filter(|_| page.d3d)
            .and_then(|d| crate::interop::Target::new(d, context.gleam_gl_api(), page.size));
        let web = WebViewBuilder::new(servo, context)
            .url(url)
            .user_content_manager(content)
            .delegate(delegate.clone())
            .build();
        web.set_page_zoom(page.zoom.clamp(25, 500) as f32 / 100.);
        if state.fps > 0. {
            web.show()
        } else {
            web.hide()
        }
        Some(Self {
            #[cfg(any(windows, test))]
            gpu,
            web,
            delegate,
            state,
            events: page.events,
            next: Instant::now(),
            size: page.size,
        })
    }

    pub fn update(&mut self, state: Activity) {
        if self.events {
            for (changed, prop, event, value) in [
                (
                    state.visible != self.state.visible,
                    "visible",
                    "obsSourceVisibleChanged",
                    state.visible,
                ),
                (
                    state.active != self.state.active,
                    "active",
                    "obsSourceActiveChanged",
                    state.active,
                ),
            ] {
                if changed {
                    self.web.evaluate_javascript(format!(
                        "if(window.obsstudio) window.obsstudio.{prop}={value};window.dispatchEvent(new CustomEvent('{event}',{{detail:{{{prop}:{value}}}}}));"
                    ), |_|{});
                }
            }
        }
        if state.fps > 0. && self.state.fps == 0. {
            self.web.show();
            self.delegate.dirty.set(true);
        }
        if state.fps == 0. && self.state.fps > 0. {
            self.web.hide();
        }
        self.state = state;
    }

    pub fn input(&mut self, event: Event, servo: &Servo) {
        match event {
            Event::Fallback => {
                #[cfg(any(windows, test))]
                {
                    self.gpu = None;
                }
                self.delegate.dirty.set(true);
            }
            Event::Focus(on) => self.web.set_focused(on),
            Event::ClearCookies => servo.site_data_manager().clear_cookies(None),
            Event::Reload | Event::ClearCache => {
                if matches!(event, Event::ClearCache) {
                    servo.network_manager().clear_cache();
                }
                self.delegate.started.set(Instant::now());
                self.web.reload();
            }
            e => {
                if let Some(event) = input::convert(e) {
                    self.web.notify_input_event(event);
                }
            }
        }
    }

    pub fn paint_if_due(&mut self, now: Instant) -> Option<Instant> {
        if self.state.fps <= 0. || (self.state.dirty_only && !self.delegate.dirty.get()) {
            return None;
        }
        if now < self.next {
            return Some(self.next);
        }
        self.next = now + Duration::from_secs_f64(1. / self.state.fps.clamp(1., 240.));
        // The producer cannot retake key 0 before OBS releases the slot.
        #[cfg(any(windows, test))]
        if self.gpu.is_some() && self.delegate.mailbox.pending() {
            return Some(self.next);
        }
        self.delegate.dirty.set(false);
        let ctx = self.web.rendering_context();
        let Size(w, h) = self.size;
        let ok = self.delegate.mailbox.publish(|buffer| {
            if ctx.make_current().is_err() {
                return false;
            }
            self.web.paint();
            // Bind this view's FBO even when sharing the parent GL context.
            ctx.prepare_for_rendering();
            let stats = self.delegate.mailbox.stats();
            stats.dxgi.store(0, Relaxed);
            #[cfg(any(windows, test))]
            if let Some(target) = &self.gpu {
                let handle = target.copy(w as i32, h as i32);
                ctx.prepare_for_rendering();
                if handle != 0 {
                    stats.dxgi.store(handle, Relaxed);
                    return true;
                }
                self.gpu = None;
                stats.errors.fetch_add(1, Relaxed);
            }
            let gl = ctx.gleam_gl_api();
            gl.bind_vertex_array(0);
            gl.pixel_store_i(gl::PACK_ROW_LENGTH, 0);
            gl.read_pixels_into_buffer(
                0,
                0,
                w as i32,
                h as i32,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                buffer,
            );
            gl.get_error() == gl::NO_ERROR
        });
        if !ok {
            self.delegate.dirty.set(true);
        }
        self.delegate
            .mailbox
            .stats()
            .paint_us
            .fetch_add(now.elapsed().as_micros() as u64, Relaxed);
        (!self.state.dirty_only || self.delegate.dirty.get()).then_some(self.next)
    }
}
