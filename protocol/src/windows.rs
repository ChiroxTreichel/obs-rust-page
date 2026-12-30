use std::{io, ptr::null};
use windows_sys::Win32::{Foundation::*, System::Memory::*};

pub struct Mapping(HANDLE, MEMORY_MAPPED_VIEW_ADDRESS);
// The handles are process-wide. The mailbox synchronizes all shared data.
unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}

impl Mapping {
    pub fn create(len: usize) -> io::Result<(Self, String)> {
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| io::ErrorKind::Other)?;
        let name = format!("Local\\rust-page-{:032x}", u128::from_le_bytes(random));
        Ok((Self::map(&name, len, true)?, name))
    }
    pub fn open(name: &str, len: usize) -> io::Result<Self> {
        Self::map(name, len, false)
    }
    fn map(name: &str, len: usize, create: bool) -> io::Result<Self> {
        let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
        unsafe {
            let handle = if create {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    null(),
                    PAGE_READWRITE,
                    0,
                    len as u32,
                    wide.as_ptr(),
                )
            } else {
                OpenFileMappingW(FILE_MAP_WRITE, 0, wide.as_ptr())
            };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            if create && GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, len);
            if view.Value.is_null() {
                let err = io::Error::last_os_error();
                CloseHandle(handle);
                return Err(err);
            }
            Ok(Self(handle, view))
        }
    }
    pub fn ptr(&self) -> *mut u8 {
        self.1.Value.cast()
    }
}
impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.1);
            CloseHandle(self.0);
        }
    }
}
