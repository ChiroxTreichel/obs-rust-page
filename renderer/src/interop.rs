//! Optional WGL_NV_DX_interop2 bridge. Never send pointers across processes.
use gleam::gl::{self, Gl};
use page_protocol::Size;
use std::{ffi::c_void, ptr::NonNull, rc::Rc};

type Handle = *mut c_void;
unsafe extern "C" {
    fn dx_open() -> Handle;
    fn dx_close(device: Handle);
    fn dx_create(device: Handle, w: u32, h: u32, texture: u32) -> Handle;
    fn dx_destroy(output: Handle);
    fn dx_lock(output: Handle) -> i32;
    fn dx_finish(output: Handle, valid: i32) -> u32;
}

pub struct Device(NonNull<c_void>);
impl Device {
    pub fn open() -> Option<Rc<Self>> {
        NonNull::new(unsafe { dx_open() }).map(|ptr| Rc::new(Self(ptr)))
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe { dx_close(self.0.as_ptr()) }
    }
}

pub struct Target {
    _device: Rc<Device>,
    object: NonNull<c_void>,
    gl: Rc<dyn Gl>,
    fbo: u32,
    texture: u32,
}

impl Target {
    pub fn new(device: Rc<Device>, gl: Rc<dyn Gl>, Size(w, h): Size) -> Option<Self> {
        let texture = gl.gen_textures(1)[0];
        let fbo = gl.gen_framebuffers(1)[0];
        let object = NonNull::new(unsafe { dx_create(device.0.as_ptr(), w, h, texture) });
        if let Some(object) = object {
            Some(Self {
                _device: device,
                object,
                gl,
                fbo,
                texture,
            })
        } else {
            gl.delete_framebuffers(&[fbo]);
            gl.delete_textures(&[texture]);
            None
        }
    }

    /// The caller has bound Servo's offscreen FBO for reading. A GPU blit
    /// preserves GL row order, so the compositor uses the same flip as RGBA.
    pub fn copy(&self, w: i32, h: i32) -> u32 {
        let obj = self.object.as_ptr();
        if unsafe { dx_lock(obj) } == 0 {
            return 0;
        }
        let gl = &self.gl;
        let scissor = gl.is_enabled(gl::SCISSOR_TEST) != 0;
        let srgb = gl.is_enabled(gl::FRAMEBUFFER_SRGB) != 0;
        gl.disable(gl::SCISSOR_TEST);
        gl.disable(gl::FRAMEBUFFER_SRGB);
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, self.fbo);
        gl.framebuffer_texture_2d(
            gl::DRAW_FRAMEBUFFER,
            gl::COLOR_ATTACHMENT0,
            gl::TEXTURE_2D,
            self.texture,
            0,
        );
        let complete =
            gl.check_frame_buffer_status(gl::DRAW_FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
        if complete {
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST);
        }
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, 0);
        if scissor {
            gl.enable(gl::SCISSOR_TEST);
        }
        if srgb {
            gl.enable(gl::FRAMEBUFFER_SRGB);
        }
        let valid = gl.get_error() == gl::NO_ERROR && complete;
        unsafe { dx_finish(obj, i32::from(valid)) }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        self.gl.delete_framebuffers(&[self.fbo]);
        unsafe { dx_destroy(self.object.as_ptr()) }
        self.gl.delete_textures(&[self.texture]);
    }
}
