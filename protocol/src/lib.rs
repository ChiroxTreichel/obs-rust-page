//! Private stdin control stream. Pixels never travel over this channel.
pub mod audio;
mod frame;
pub use frame::*;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use url::Url;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Profile {
    pub isolated: Option<String>,
    pub storage: Option<PathBuf>,
    pub disk_cache: bool,
    pub software: bool,
    pub agent: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub address: String,
    pub local: bool,
    pub size: Size,
    pub zoom: u32,
    pub d3d: bool,
    pub css: String,
    pub background: Option<u32>,
    pub events: bool,
}

impl Page {
    pub fn url(&self) -> Option<Url> {
        if self.local {
            let path = std::path::Path::new(&self.address);
            if self.address.starts_with("\\\\") || self.address.starts_with("//") {
                return None;
            }
            return Url::from_file_path(path).ok().filter(|url| !url.has_host());
        }
        let url = Url::parse(self.address.trim()).ok()?;
        (matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none())
        .then_some(url)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub visible: bool,
    pub active: bool,
    /// Zero pauses painting, not the event loop.
    pub fps: f64,
    pub dirty_only: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Move(i32, i32, bool),
    Button(i32, i32, i32, bool),
    Wheel(i32, i32, i32, i32, u32),
    Key(u32, u32, String, bool),
    Focus(bool),
    Reload,
    ClearCache,
    ClearCookies,
    Fallback,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Command {
    Init(Profile),
    Open(u64, String, Page, Activity),
    State(u64, Activity),
    Input(u64, Event),
    Close(u64),
    Stop,
}

const LIMIT: usize = 1024 * 1024;
impl Command {
    pub fn send(&self, out: &mut impl Write) -> io::Result<()> {
        let data = serde_json::to_vec(self)?;
        if data.len() > LIMIT {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        out.write_all(&(data.len() as u32).to_le_bytes())?;
        out.write_all(&data)?;
        out.flush()
    }

    pub fn read(input: &mut impl Read) -> io::Result<Self> {
        let mut len = [0; 4];
        input.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len) as usize;
        if len > LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut data = vec![0; len];
        input.read_exact(&mut data)?;
        Ok(serde_json::from_slice(&data)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_commands() {
        for bytes in [&[255u8; 4][..], &[5, 0, 0, 0, 1, 2], &[0, 0, 0, 0]] {
            assert!(Command::read(&mut &*bytes).is_err());
        }
    }

    #[test]
    fn address_policy() {
        let mut page = Page {
            local: false,
            address: String::new(),
            size: Size(1, 1),
            zoom: 100,
            d3d: false,
            css: String::new(),
            background: None,
            events: false,
        };
        for rejected in [
            "file:///tmp/x",
            "data:text/html,Hello",
            "javascript:void 0",
            "https://a:b@example.com/",
        ] {
            page.address = rejected.into();
            assert!(page.url().is_none());
        }
        page.address = "https://example.org/overlay?id=99".into();
        assert!(page.url().is_some());
        page.local = true;
        for rejected in ["../x.html", "//server/x.html", r"\\server\x.html"] {
            page.address = rejected.into();
            assert!(page.url().is_none());
        }
    }
}
