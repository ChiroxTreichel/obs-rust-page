use crate::{audio::Output, log};
use page_protocol::{Activity, Command, Event, Frame, Page, Profile};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, AtomicU64, Ordering::*},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(PartialEq)]
pub struct Settings {
    pub audio: bool,
    pub page: Page,
    pub profile: Profile,
    pub fps: f64,
    pub background: f64,
    pub dirty: bool,
    pub unload: bool,
    pub refresh: bool,
    pub recover: bool,
    pub diagnostics: bool,
}

#[derive(Default)]
pub struct Desired {
    pub config: Option<Arc<Settings>>,
    pub visible: bool,
    pub active: bool,
    pub events: VecDeque<Event>,
}

impl Desired {
    pub fn push(&mut self, event: Event) {
        if matches!(event, Event::Move(..)) && matches!(self.events.back(), Some(Event::Move(..))) {
            self.events.pop_back();
        }
        if self.events.len() < 128 {
            self.events.push_back(event);
        }
    }
}

pub struct Source {
    pub output: Output,
    pub id: u64,
    pub uuid: String,
    pub profiles: PathBuf,
    pub desired: Mutex<Desired>,
    pub generation: AtomicU64,
    pub fallback: AtomicU64,
    pub size: AtomicU64,
    pub frame: Mutex<Option<(u64, page_protocol::Size, Frame)>>,
    pub uploads: AtomicU64,
    pub reused: AtomicU64,
    pub first_us: AtomicU64,
    pub since: Instant,
    pub wake: thread::Thread,
    pub report: AtomicBool,
}

impl Source {
    pub fn change(&self, f: impl FnOnce(&mut Desired)) {
        f(&mut self.desired.lock().unwrap());
        self.wake.unpark();
    }
    pub fn reset(&self) {
        self.generation.fetch_add(1, Release);
    }
    fn report(&self) {
        let frame = self.frame.lock().unwrap();
        let stats = frame.as_ref().map(|(_, _, frame)| frame.stats());
        log(&format!(
            "id={} backend={} paints={} uploads={} reused={} discarded={} paint_us={} load_us={} first_upload_us={} errors={}",
            self.id,
            if stats.is_some_and(|s| s.dxgi.load(Relaxed) != 0) {
                "D3D11"
            } else {
                "CPU-Transfer"
            },
            stats.map_or(0, |s| s.paints.load(Relaxed)),
            self.uploads.load(Relaxed),
            self.reused.load(Relaxed),
            stats.map_or(0, |s| s.discarded.load(Relaxed)),
            stats.map_or(0, |s| s.paint_us.load(Relaxed)),
            stats.map_or(0, |s| s.load_us.load(Relaxed)),
            self.first_us.load(Relaxed),
            stats.map_or(0, |s| s.errors.load(Relaxed))
        ));
    }
}

#[derive(Default)]
struct Registry {
    sources: Mutex<Vec<Weak<Source>>>,
    stop: AtomicBool,
}
pub struct Manager {
    registry: Arc<Registry>,
    worker: JoinHandle<()>,
    profiles: PathBuf,
}

impl Manager {
    pub fn start(helper: PathBuf, profiles: PathBuf) -> std::io::Result<Self> {
        let registry = Arc::new(Registry::default());
        let pool = registry.clone();
        let worker = thread::Builder::new()
            .name("Rust Browser".into())
            .spawn(move || run(helper, pool))?;
        Ok(Self {
            registry,
            worker,
            profiles,
        })
    }
    pub fn stop(self) {
        self.registry.stop.store(true, Release);
        self.worker.thread().unpark();
        let _ = self.worker.join();
    }
    pub fn create(&self, uuid: String, output: Output) -> Arc<Source> {
        static ID: AtomicU64 = AtomicU64::new(1);
        let source = Arc::new(Source {
            id: ID.fetch_add(1, Relaxed),
            uuid,
            output,
            profiles: self.profiles.clone(),
            desired: Mutex::default(),
            generation: AtomicU64::new(1),
            fallback: AtomicU64::new(0),
            size: AtomicU64::new(0),
            frame: Mutex::default(),
            wake: self.worker.thread().clone(),
            uploads: AtomicU64::new(0),
            reused: AtomicU64::new(0),
            since: Instant::now(),
            first_us: AtomicU64::new(0),
            report: AtomicBool::new(false),
        });
        self.registry
            .sources
            .lock()
            .unwrap()
            .push(Arc::downgrade(&source));
        source
    }
}

// Only this process writer may block on a full pipe. Its bounded channel
// leaves the supervisor free to reap or kill a hung child.
struct Process {
    child: Child,
    _session: Option<tempfile::TempDir>,
    tx: Option<mpsc::SyncSender<Command>>,
    writer: Option<JoinHandle<()>>,
    audio: Option<JoinHandle<()>>,
    views: HashMap<u64, (u64, Activity)>,
}
impl Process {
    fn launch(
        helper: &PathBuf,
        profiles: &PathBuf,
        mut profile: Profile,
        audio: Option<(Weak<Source>, u64)>,
    ) -> std::io::Result<Self> {
        // Keep even relative SQLite paths in the OBS profile. A temporary
        // directory is owned by the supervisor until the child has exited.
        let session = if profile.storage.is_none() {
            std::fs::create_dir_all(profiles)?;
            Some(
                tempfile::Builder::new()
                    .prefix("session-")
                    .tempdir_in(profiles)?,
            )
        } else {
            None
        };
        let dir = match &session {
            Some(tmp) => tmp.path(),
            None => profile.storage.as_deref().unwrap(),
        };
        let dir = std::path::absolute(dir)?;
        std::fs::create_dir_all(&dir)?;
        profile.storage = Some(PathBuf::from("."));
        let mut cmd = std::process::Command::new(std::path::absolute(helper)?);
        cmd.current_dir(&dir)
            .env("TEMP", &dir)
            .env("TMP", &dir)
            .env("TMPDIR", &dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        if audio.is_some() {
            cmd.arg("--obs-audio");
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(if audio.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::null())
            .spawn()?;
        let audio = if let Some((source, generation)) = audio {
            match Output::listen(child.stdout.take().unwrap(), source, generation) {
                Ok(thread) => Some(thread),
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(err);
                }
            }
        } else {
            None
        };
        let mut input = child.stdin.take().unwrap();
        let (tx, rx) = mpsc::sync_channel::<Command>(256);
        let writer = thread::Builder::new()
            .name("Rust Browser IPC".into())
            .spawn(move || {
                if Command::Init(profile).send(&mut input).is_err() {
                    return;
                }
                for command in rx {
                    if command.send(&mut input).is_err() {
                        break;
                    }
                }
            });
        match writer {
            Ok(w) => Ok(Self {
                child,
                _session: session,
                tx: Some(tx),
                writer: Some(w),
                audio,
                views: HashMap::new(),
            }),
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(thread) = audio {
                    let _ = thread.join();
                }
                Err(err)
            }
        }
    }
    fn send(&self, msg: Command) -> bool {
        self.tx.as_ref().unwrap().try_send(msg).is_ok()
    }
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None)) && !self.writer.as_ref().unwrap().is_finished()
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.try_send(Command::Stop);
        }
        let timeout = Instant::now() + Duration::from_secs(3);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < timeout {
            thread::sleep(Duration::from_millis(10));
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        if let Some(thread) = self.audio.take() {
            let _ = thread.join();
        }
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

struct Pending {
    src: Arc<Source>,
    cfg: Arc<Settings>,
    generation: u64,
    state: Activity,
}

// Servo's media client ID identifies a document, not a WebView. Audio
// sources therefore get an exclusive renderer for each document generation.
// This also prevents a retiring player feeding a replacement page.
#[derive(PartialEq, Eq, Hash)]
struct ProcessKey(Profile, Option<(u64, u64)>);
impl ProcessKey {
    fn matches(&self, v: &Pending) -> bool {
        self.0 == v.cfg.profile && self.1 == v.cfg.audio.then_some((v.src.id, v.generation))
    }
}
fn run(helper: PathBuf, registry: Arc<Registry>) {
    let mut processes = HashMap::<ProcessKey, Process>::new();
    let mut failures = HashMap::<u64, (u64, Instant)>::new();
    let mut report = Instant::now();
    while !registry.stop.load(Acquire) {
        let sources: Vec<_> = {
            let mut list = registry.sources.lock().unwrap();
            list.retain(|w| w.strong_count() > 0);
            list.iter().filter_map(Weak::upgrade).collect()
        };
        let mut pending = HashMap::new();
        failures.retain(|id, _| sources.iter().any(|src| src.id == *id));
        for src in sources {
            let mut d = src.desired.lock().unwrap();
            let Some(cfg) = d.config.clone() else {
                continue;
            };
            let state = Activity {
                visible: d.visible,
                active: d.active,
                dirty_only: cfg.dirty,
                fps: if d.visible { cfg.fps } else { cfg.background },
            };
            let generation = src.generation.load(Acquire);
            let unloaded = !d.visible && cfg.unload;
            if unloaded {
                d.events.clear();
            }
            drop(d);
            if src.report.swap(false, Relaxed)
                || (cfg.diagnostics && report.elapsed().as_secs() >= 5)
            {
                src.report();
            }
            if unloaded || cfg.page.address.is_empty() {
                src.frame.lock().unwrap().take();
                continue;
            }
            pending.insert(
                src.id,
                Pending {
                    src,
                    cfg,
                    generation,
                    state,
                },
            );
        }
        if report.elapsed().as_secs() >= 5 {
            report = Instant::now();
        }
        let mut retry = false;
        processes.retain(|profile, p| {
            if !p.alive() {
                log("Renderer beendet. Wiederanlauf gemäß Quelleneinstellungen.");
                for (&id, &(generation, _)) in &p.views {
                    failures.insert(id, (generation, Instant::now()));
                }
                return false;
            }
            let closing: Vec<_> = p
                .views
                .keys()
                .filter(|id| pending.get(id).is_none_or(|v| !profile.matches(v)))
                .copied()
                .collect();
            for id in closing {
                if p.send(Command::Close(id)) {
                    p.views.remove(&id);
                } else {
                    retry = true;
                }
            }
            !p.views.is_empty() || pending.values().any(|v| profile.matches(v))
        });
        for (
            id,
            Pending {
                src,
                cfg,
                generation,
                state,
            },
        ) in pending
        {
            if let Some(&(failed, when)) = failures.get(&id) {
                if failed == generation && (!cfg.recover || when.elapsed().as_secs() < 5) {
                    continue;
                }
                failures.remove(&id);
            }
            let p = match processes.entry(ProcessKey(
                cfg.profile.clone(),
                cfg.audio.then_some((id, generation)),
            )) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    match Process::launch(
                        &helper,
                        &src.profiles,
                        cfg.profile.clone(),
                        cfg.audio.then(|| (Arc::downgrade(&src), generation)),
                    ) {
                        Ok(p) => e.insert(p),
                        Err(_) => {
                            log("Renderer konnte nicht gestartet werden.");
                            failures.insert(id, (generation, Instant::now()));
                            continue;
                        }
                    }
                }
            };
            let current = p.views.get(&id).copied();
            if current.is_none_or(|(g, _)| g != generation) {
                let Ok((frame, name)) = Frame::create(cfg.page.size) else {
                    log("Nicht genügend Shared Memory für Rust Browser.");
                    failures.insert(id, (generation, Instant::now()));
                    continue;
                };
                if !p.send(Command::Open(id, name, cfg.page.clone(), state)) {
                    retry = true;
                    continue;
                }
                *src.frame.lock().unwrap() = Some((generation, cfg.page.size, frame));
                p.views.insert(id, (generation, state));
            } else if current != Some((generation, state)) {
                if !p.send(Command::State(id, state)) {
                    retry = true;
                    continue;
                }
                p.views.insert(id, (generation, state));
            }
            let fallback = src.fallback.swap(0, AcqRel);
            if fallback == generation {
                if !p.send(Command::Input(id, Event::Fallback)) {
                    src.fallback.store(fallback, Release);
                    retry = true;
                } else {
                    log("D3D11-Import fehlgeschlagen, wechsle auf CPU-Transfer.");
                }
            }
            let mut d = src.desired.lock().unwrap();
            if src.generation.load(Acquire) != generation {
                continue;
            }
            while let Some(event) = d.events.front() {
                if !p.send(Command::Input(id, event.clone())) {
                    retry = true;
                    break;
                }
                d.events.pop_front();
            }
        }
        if processes.is_empty() && failures.is_empty() {
            thread::park();
        } else {
            thread::park_timeout(Duration::from_millis(if retry { 15 } else { 500 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_coalesced() {
        let mut d = Desired::default();
        for n in 0..500 {
            d.push(Event::Move(n, n, false));
        }
        assert!(matches!(
            d.events.pop_front(),
            Some(Event::Move(499, 499, false))
        ));
        for _ in 0..500 {
            d.push(Event::Focus(true));
        }
        assert_eq!(d.events.len(), 128);
    }
}
