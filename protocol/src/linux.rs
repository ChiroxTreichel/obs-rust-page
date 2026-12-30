use memmap2::MmapRaw;
use std::{
    fs::OpenOptions,
    io,
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
};
use tempfile::{Builder, NamedTempFile};

pub struct Mapping {
    view: MmapRaw,
    _owner: Option<NamedTempFile>,
}

impl Mapping {
    pub fn create(len: usize) -> io::Result<(Self, String)> {
        let file = Builder::new()
            .prefix("rust-page-")
            .rand_bytes(24)
            .tempfile_in("/dev/shm")?;
        // Reserve before mapping. A sparse tmpfs allocation can SIGBUS OBS on ENOSPC.
        let err = unsafe { libc::posix_fallocate(file.as_raw_fd(), 0, len as _) };
        if err != 0 {
            return Err(io::Error::from_raw_os_error(err));
        }
        let name = file
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let map = MmapRaw::map_raw(file.as_file())?;
        Ok((
            Self {
                view: map,
                _owner: Some(file),
            },
            name,
        ))
    }
    pub fn open(name: &str, len: usize) -> io::Result<Self> {
        if !name.starts_with("rust-page-") || name.contains('/') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(std::path::Path::new("/dev/shm").join(name))?;
        if file.metadata()?.len() != len as u64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            view: MmapRaw::map_raw(&file)?,
            _owner: None,
        })
    }
    pub fn ptr(&self) -> *mut u8 {
        self.view.as_mut_ptr()
    }
}
