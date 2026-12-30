//! Run with tests/serve.py. Exercise actual HTTP, JS, CSS and shared contexts.
use page_protocol::{Activity, Command, Frame, Page, Profile, Size};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use std::{process::Stdio, thread::sleep};

fn main() {
    let count: u64 = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "5".to_string())
        .parse()
        .unwrap();
    assert!((1..=50).contains(&count));
    let bin = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(format!(
            "rust-page-renderer{}",
            std::env::consts::EXE_SUFFIX
        ));
    let session = tempfile::tempdir().unwrap();
    let mut child = std::process::Command::new(bin)
        .current_dir(session.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut send = |msg: Command| msg.send(&mut input).unwrap();
    send(Command::Init(Profile {
        storage: Some(".".into()),
        ..Profile::default()
    }));
    let mut frames = vec![];
    let state = Activity {
        visible: true,
        active: true,
        fps: 10.,
        dirty_only: true,
    };
    let size = Size(256, 128);
    for id in 0..count {
        let (frame, name) = Frame::create(size).unwrap();
        let file = match id {
            0 => "features.html",
            1 => "cases.html?case=js",
            _ => "probe.html",
        };
        send(Command::Open(
            id,
            name,
            Page {
                address: format!("http://127.0.0.1:8951/{file}"),
                size,
                local: false,
                zoom: 100,
                d3d: false,
                css: "body{--probe:pass}".into(),
                background: None,
                events: true,
            },
            state,
        ));
        frames.push(frame);
    }
    let deadline = Instant::now() + Duration::from_secs(12 + count);
    let mut features = [false; 16];
    let mut rendered = vec![false; count as usize];
    loop {
        for (id, frame) in frames.iter().enumerate() {
            frame.consume(|rgba| {
                if id == 0 {
                    for (n, result) in features.iter_mut().enumerate() {
                        let offset = (119 * 256 + 16 * n + 8) * 4;
                        *result = rgba[offset + 1] > 225 && rgba[offset + 3] == 255;
                    }
                    rendered[id] = features[0];
                } else if id == 1 {
                    rendered[id] = frame.stats().paints.load(Relaxed) > 3;
                } else {
                    rendered[id] = rgba[(95 * 256 + 32) * 4 + 3] == 128;
                }
            });
        }
        if rendered.iter().all(|v| *v) && features.iter().all(|v| *v) {
            break;
        }
        if Instant::now() > deadline || child.try_wait().unwrap().is_some() {
            break;
        }
        sleep(Duration::from_millis(50));
    }
    println!(
        "Views with expected output {}/{}",
        rendered.iter().filter(|v| **v).count(),
        count
    );
    for (name,result) in "DOM LocalStorage SessionStorage Cookies Fetch Canvas WebGL WASM OBS PNG IndexedDB WebSocket rAF SVG CSS Flex".split_whitespace().zip(features){
        println!("{name} = {result}");
    }
    sleep(Duration::from_secs(1));
    let totals = || {
        frames
            .iter()
            .map(|f| f.stats().paints.load(Relaxed))
            .collect::<Vec<_>>()
    };
    let before = totals();
    sleep(Duration::from_secs(2));
    let after = totals();
    let delta: Vec<_> = after.iter().zip(&before).map(|(a, b)| a - b).collect();
    println!("Paints over 2 seconds {delta:?}");
    if count > 1 {
        send(Command::State(
            1,
            Activity {
                fps: 0.,
                visible: false,
                active: false,
                ..state
            },
        ));
        sleep(Duration::from_millis(250));
        let hidden = totals()[1];
        sleep(Duration::from_secs(1));
        assert_eq!(hidden, totals()[1]);
    }
    send(Command::Stop);
    assert!(child.wait().unwrap().success());
    assert!(rendered.iter().all(|v| *v));
    assert!(features.iter().all(|v| *v));
    if count > 1 {
        assert!((1..=21).contains(&delta[1]));
    }
    assert!(delta.iter().skip(2).all(|n| *n == 0));
}
