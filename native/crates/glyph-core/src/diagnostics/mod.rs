pub mod commands;
pub mod export;

use crate::Core;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const LOG_FILE_NAME: &str = "glyph.log";
const ROTATED_LOG_FILE_NAME: &str = "glyph.1.log";
const MAX_LOG_FILE_BYTES: u64 = 5 * 1024 * 1024;

static ENABLED: AtomicBool = AtomicBool::new(false);
static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static HOME_DIR: OnceLock<Option<String>> = OnceLock::new();
static LOG_FILE: Mutex<Option<OpenLogFile>> = Mutex::new(None);
static SYNC_LOCK: Mutex<()> = Mutex::new(());

struct OpenLogFile {
    file: File,
    len: u64,
}

struct DiagnosticLogWriter;

impl Write for DiagnosticLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if ENABLED.load(Ordering::Acquire) {
            append_to_log(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

const HIDE_PROVIDER_REQUESTS: &str = "rig=off";

pub fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"))
        .add_directive(HIDE_PROVIDER_REQUESTS.parse().expect("a valid log filter"));

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_ansi(false)
                .with_writer(|| DiagnosticLogWriter),
        )
        .try_init();

    install_panic_hook();
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown location".to_string());
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "non-string panic payload".to_string());
        tracing::error!("panic on thread '{thread_name}' at {location}: {message}");
        previous(info);
    }));
}

pub fn init(core: &Core) -> Result<(), String> {
    let _ = LOG_DIR.set(core.log_dir().to_path_buf());
    sync_logging(core)?;
    Ok(())
}

fn saved_logging_enabled(core: &Core) -> bool {
    let settings = core.settings();
    settings.is_on("ui.developerMode") && settings.is_on("ui.diagnosticLogging")
}

pub(crate) fn sync_logging(core: &Core) -> Result<bool, String> {
    let _sync = SYNC_LOCK
        .lock()
        .map_err(|_| "Diagnostic log is unavailable.".to_string())?;
    let enabled = saved_logging_enabled(core);
    let was_enabled = ENABLED.load(Ordering::Acquire);
    if enabled && !was_enabled {
        let mut guard = LOG_FILE
            .lock()
            .map_err(|_| "Diagnostic log is unavailable.".to_string())?;
        *guard = Some(open_log_file(log_dir()?).map_err(|error| error.to_string())?);
        drop(guard);
        ENABLED.store(true, Ordering::Release);
        tracing::info!(
            "Diagnostic logging started (Glyph {}, {})",
            core.info().version,
            std::env::consts::ARCH
        );
    } else if !enabled && was_enabled {
        tracing::info!("Diagnostic logging stopped");
        ENABLED.store(false, Ordering::Release);
        if let Ok(mut guard) = LOG_FILE.lock() {
            *guard = None;
        }
    }
    Ok(enabled)
}

pub(crate) fn logging_enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

fn log_dir() -> Result<&'static Path, String> {
    LOG_DIR
        .get()
        .map(PathBuf::as_path)
        .ok_or_else(|| "Diagnostic log folder is not available.".to_string())
}

fn home_dir() -> Option<&'static str> {
    HOME_DIR
        .get_or_init(|| std::env::var("HOME").ok().filter(|home| home.len() > 1))
        .as_deref()
}

pub(crate) fn redact(text: &str) -> String {
    match home_dir() {
        Some(home) => text.replace(home, "~"),
        None => text.to_string(),
    }
}

fn open_log_file(dir: &Path) -> io::Result<OpenLogFile> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LOG_FILE_NAME))?;
    let len = file.metadata()?.len();
    Ok(OpenLogFile { file, len })
}

fn append_to_log(buf: &[u8]) {
    let Ok(dir) = log_dir() else {
        return;
    };
    let line = redact(&String::from_utf8_lossy(buf));
    let Ok(mut guard) = LOG_FILE.lock() else {
        return;
    };
    let line_len = line.len() as u64;
    if guard
        .as_ref()
        .is_some_and(|open| open.len + line_len > MAX_LOG_FILE_BYTES)
    {
        *guard = None;
        let _ = fs::rename(dir.join(LOG_FILE_NAME), dir.join(ROTATED_LOG_FILE_NAME));
    }
    if guard.is_none() {
        *guard = open_log_file(dir).ok();
    }
    if let Some(open) = guard.as_mut() {
        if open.file.write_all(line.as_bytes()).is_ok() {
            open.len += line_len;
        }
    }
}

fn log_file_paths(dir: &Path) -> [PathBuf; 2] {
    [dir.join(ROTATED_LOG_FILE_NAME), dir.join(LOG_FILE_NAME)]
}

fn copy_logs_into(dest_dir: &Path) -> Result<(), String> {
    let dir = log_dir()?;
    let _guard = LOG_FILE
        .lock()
        .map_err(|_| "Diagnostic log is unavailable.".to_string())?;
    for path in log_file_paths(dir) {
        let Some(name) = path.file_name() else {
            continue;
        };
        match fs::copy(&path, dest_dir.join(name)) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

fn clear_logs() -> Result<(), String> {
    let dir = log_dir()?;
    let mut guard = LOG_FILE
        .lock()
        .map_err(|_| "Diagnostic log is unavailable.".to_string())?;
    *guard = None;
    for path in log_file_paths(dir) {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}
