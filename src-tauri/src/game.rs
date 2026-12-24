use serde::Serialize;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

const START_MARKERS: [&str; 4] = [
    "Backend library:",
    "LWJGL Version:",
    "OpenAL initialized",
    "Sound engine started",
];

#[derive(Clone, Serialize)]
struct GameState {
    state: String,
    code: Option<i32>,
    tail: String,
}

fn announce_started(app: &tauri::AppHandle, started: &AtomicBool) {
    if !started.swap(true, Ordering::SeqCst) {
        let _ = app.emit(
            "game-state",
            GameState {
                state: "started".to_string(),
                code: None,
                tail: String::new(),
            },
        );
    }
}

fn pump<R: Read + Send + 'static>(
    stream: R,
    log: Arc<Mutex<File>>,
    tail: Arc<Mutex<VecDeque<String>>>,
    started: Arc<AtomicBool>,
    app: tauri::AppHandle,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&buf).trim_end().to_string();
            if let Ok(mut file) = log.lock() {
                let _ = writeln!(file, "{}", line);
            }
            if let Ok(mut lines) = tail.lock() {
                lines.push_back(line.clone());
                if lines.len() > 12 {
                    lines.pop_front();
                }
            }
            if START_MARKERS.iter().any(|m| line.contains(m)) {
                announce_started(&app, &started);
            }
        }
    })
}

pub fn spawn_and_watch(
    app: &tauri::AppHandle,
    java: &str,
    jvm: &[String],
    main_class: &str,
    game_args: &[String],
    game_dir: &Path,
    log_path: &Path,
) -> Result<(), String> {
    let log = Arc::new(Mutex::new(
        File::create(log_path).map_err(|e| e.to_string())?,
    ));

    let mut cmd = Command::new(java);
    cmd.args(jvm)
        .arg(main_class)
        .args(game_args)
        .current_dir(game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить Java: {}", e))?;

    let tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    let started = Arc::new(AtomicBool::new(false));

    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        readers.push(pump(
            out,
            log.clone(),
            tail.clone(),
            started.clone(),
            app.clone(),
        ));
    }
    if let Some(err) = child.stderr.take() {
        readers.push(pump(
            err,
            log.clone(),
            tail.clone(),
            started.clone(),
            app.clone(),
        ));
    }

    let app = app.clone();
    std::thread::spawn(move || {
        let begun = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    for reader in readers {
                        let _ = reader.join();
                    }
                    let text = tail
                        .lock()
                        .map(|t| t.iter().cloned().collect::<Vec<_>>().join("\n"))
                        .unwrap_or_default();
                    let _ = app.emit(
                        "game-state",
                        GameState {
                            state: "exited".to_string(),
                            code: status.code(),
                            tail: text,
                        },
                    );
                    break;
                }
                Ok(None) => {
                    if begun.elapsed() > Duration::from_secs(90) {
                        announce_started(&app, &started);
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                Err(_) => break,
            }
        }
    });

    Ok(())
}
