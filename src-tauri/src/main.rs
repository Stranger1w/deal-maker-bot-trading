use anyhow::Context;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, State, WindowEvent};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::{Mutex as TokioMutex, RwLock};

use crate::engine::{EngineConfig, EngineState, run_engine_tick, start_engine, stop_engine, TickResult};

mod crypto;
mod database;
mod engine;
mod reconcile;
mod signal;

static SERVER_RESTART_LOCK: AtomicBool = AtomicBool::new(false);

/// Use Tokio mutex for async safety - prevents lock held across await points
static SERVER_PROCESS: OnceLock<TokioMutex<Option<std::process::Child>>> = OnceLock::new();

/// Node.js executable path - resolved at startup to avoid PATH injection
static NODE_PATH: OnceLock<anyhow::Result<PathBuf>> = OnceLock::new();

/// Maximum time to wait for Node server to signal ready
const SERVER_SPAWN_TIMEOUT: Duration = Duration::from_secs(30);

fn sanitize_error(e: &anyhow::Error) -> String {
    eprintln!("Server operation failed: {}", e);
    "Server operation failed. Please check logs.".to_string()
}

/// Resolve Node.js executable path at startup to avoid PATH injection attacks
fn resolve_node_path() -> anyhow::Result<PathBuf> {
    // On Windows, check common installation paths
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            // Standard installer paths
            r"C:\Program Files\nodejs\node.exe",
            r"C:\Program Files (x86)\nodejs\node.exe",
            // Scoop
            &*format!(r"C:\Users\{}\scoop\apps\nodejs\current\node.exe", std::env::var("USERNAME").unwrap_or_default()),
            // Chocolatey
            r"C:\ProgramData\chocolatey\bin\node.exe",
            // nvm-windows
            &*format!(r"C:\Users\{}\AppData\Roaming\nvm\node.exe", std::env::var("USERNAME").unwrap_or_default()),
            // Volta
            &*format!(r"C:\Users\{}\.volta\bin\node.exe", std::env::var("USERNAME").unwrap_or_default()),
        ];

        for path in candidates {
            let pb = PathBuf::from(path);
            if pb.exists() {
                return Ok(pb);
            }
        }
    }

    // Fallback: try to find via `where` (Windows) or `which` (Unix)
    #[cfg(target_os = "windows")]
    {
        let output = Command::new("where").arg("node").output().context("failed to run `where node`")?;
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout);
            let first_line = path_str.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() {
                let pb = PathBuf::from(first_line);
                if pb.exists() {
                    return Ok(pb);
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let output = Command::new("which").arg("node").output().context("failed to run `which node`")?;
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout);
            let first_line = path_str.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() {
                let pb = PathBuf::from(first_line);
                if pb.exists() {
                    return Ok(pb);
                }
            }
        }
    }

    anyhow::bail!("Node.js executable not found. Please ensure Node.js is installed and in PATH.")
}

fn get_server_port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3127)
}

fn get_server_path(app: &tauri::AppHandle) -> anyhow::Result<PathBuf> {
    let resource_dir = app.path().resource_dir()
        .context("failed to get resource directory")?;

    let server_path = resource_dir.join(".output/server/index.mjs");

    // Verify path is within resource_dir after canonicalization (prevents symlink escape)
    let canonical_server = server_path.canonicalize()
        .context("failed to canonicalize server path")?;
    let canonical_resource = resource_dir.canonicalize()
        .context("failed to canonicalize resource directory")?;

    if !canonical_server.starts_with(&canonical_resource) {
        anyhow::bail!("Path traversal detected: server path outside resource directory");
    }

    if !canonical_server.exists() {
        anyhow::bail!("Server file not found at: {}", canonical_server.display());
    }

    Ok(canonical_server)
}

fn spawn_server(app: &tauri::AppHandle) -> anyhow::Result<std::process::Child> {
    let server_path = get_server_path(app)?;
    let port = get_server_port();

    if !server_path.exists() {
        anyhow::bail!("Server file not found at: {}", server_path.display());
    }

    // Get or initialize Node.js path (resolved once at first spawn)
    let node_path = NODE_PATH.get_or_init(|| resolve_node_path());
    let node_path = node_path.as_ref().map_err(|e| anyhow::anyhow!("Failed to resolve Node.js path: {}", e))?.clone();

    let mut cmd = Command::new(&node_path);
    cmd.arg(&server_path)
        .env("PORT", port.to_string())
        .env("NODE_ENV", "production")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let mut child = cmd.spawn()?;

    // Wait for server ready signal with timeout
    if let Some(stdout) = child.stdout.take() {
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(stdout);

        // Use a thread with timeout to avoid blocking indefinitely
        let ready_signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ready_clone = ready_signal.clone();
        let port_str = port.to_string();

        std::thread::spawn(move || {
            for line in reader.lines() {
                if let Ok(line) = line {
                    println!("[Node Server] {}", line);
                    if line.contains("listening") || line.contains("ready") || line.contains(&port_str) {
                        ready_clone.store(true, Ordering::Release);
                        break;
                    }
                }
            }
        });

        // Wait up to SERVER_SPAWN_TIMEOUT for ready signal
        let start = std::time::Instant::now();
        while !ready_signal.load(Ordering::Acquire) {
            if start.elapsed() >= SERVER_SPAWN_TIMEOUT {
                anyhow::bail!("Server spawn timeout: Node server did not signal ready within {:?}", SERVER_SPAWN_TIMEOUT);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // Stderr handling (non-blocking)
    if let Some(stderr) = child.stderr.take() {
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(stderr);
        std::thread::spawn(move || {
            for line in reader.lines() {
                if let Ok(line) = line {
                    eprintln!("[Node Server Error] {}", line);
                }
            }
        });
    }

    Ok(child)
}

fn kill_server() {
    if let Some(mutex) = SERVER_PROCESS.get() {
        // Try to lock without blocking; if locked, another operation is in progress
        if let Ok(mut guard) = mutex.try_lock() {
            if let Some(mut child) = guard.take() {
                if let Err(e) = child.kill() {
                    eprintln!("Failed to kill server process: {}", e);
                }
                if let Err(e) = child.wait() {
                    eprintln!("Failed to wait for server process: {}", e);
                }
            }
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[tokio::main]
pub async fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
                let _ = window.unminimize();
                let _ = window.show();
            }
        }))
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            // Initialize engine state
            let engine_config = EngineConfig::default();
            let engine_state = Arc::new(EngineState::new(engine_config));
            app.manage(engine_state.clone());

            // Initialize auto-updater
            let updater_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = updater_handle.updater().expect("updater not initialized").check().await {
                    eprintln!("Updater check failed: {}", e);
                }
            });

            // Start trading engine (disabled by default - enable via config)
            let engine_handle = handle.clone();
            let engine_state_clone = engine_state.clone();
            tauri::async_runtime::spawn(async move {
                // Engine starts paused - can be enabled via engine_start command
                // For now, we just initialize the state
                println!("Trading engine initialized (paused)");
            });

            tauri::async_runtime::spawn(async move {
                match spawn_server(&handle) {
                    Ok(child) => {
                        if let Some(mutex) = SERVER_PROCESS.get() {
                            let mut guard = mutex.lock().await;
                            *guard = Some(child);
                        }
                        let port = get_server_port();
                        let url = format!("http://localhost:{}", port);

                        if let Some(window) = handle.get_webview_window("main") {
                            if let Err(e) = window.eval(&format!("window.location.href = '{}'", url)) {
                                eprintln!("Failed to navigate to {}: {}", url, e);
                            }
                            let _ = window.show();
                        }
                    }
                    Err(e) => {
                        eprintln!("Failed to spawn server: {}", e);
                        if let Some(window) = handle.get_webview_window("main") {
                            let _ = window.emit("server-error", sanitize_error(&e));
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    kill_server();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_server_url,
            restart_server,
            crypto::encrypt_secret,
            crypto::decrypt_secret,
            crypto::sign_binance_query,
            crypto::sign_okx_query,
            crypto::sign_bybit_query,
            crypto::sign_coinbase_query,
            crypto::sign_kraken_query,
            signal::get_candles,
            signal::detect_regime,
            signal::analyze_bot,
            signal::get_signal,
            signal::calculate_risk_size,
            signal::read_signal_config,
            signal::get_server_port,
            engine::start_engine_cmd,
            engine::stop_engine_cmd,
            engine::get_engine_status,
            engine::run_engine_tick_cmd,
        ])
        .run(tauri::generate_context!())
        .map_err(|e| {
            eprintln!("Failed to run Tauri application: {}", e);
            std::process::exit(1);
        });
}

#[tauri::command]
fn get_server_url() -> String {
    let port = get_server_port();
    format!("http://localhost:{}", port)
}

#[tauri::command]
async fn restart_server(app: tauri::AppHandle) -> Result<String, String> {
    // Prevent concurrent restarts
    if !SERVER_RESTART_LOCK.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        return Err("Server restart already in progress".to_string());
    }

    // Kill old server first (outside of any lock)
    kill_server();

    // Spawn new server
    let spawn_result = spawn_server(&app);

    let result = match spawn_result {
        Ok(child) => {
            // Store new process in mutex (short critical section, no await)
            if let Some(mutex) = SERVER_PROCESS.get() {
                let mut guard = mutex.lock().await;
                *guard = Some(child);
            }
            let port = get_server_port();
            let url = format!("http://localhost:{}", port);

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval(&format!("window.location.href = '{}'", url));
            }

            Ok(url)
        }
        Err(e) => Err(sanitize_error(&e)),
    };

    SERVER_RESTART_LOCK.store(false, Ordering::Release);
    result
}

fn main() {
    run();
}