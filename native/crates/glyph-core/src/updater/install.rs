use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{renameat_with, RenameFlags, CWD};

use super::archive::extract_app;
use super::manifest::check_version;
use super::ReadyUpdate;

const STAGING: &str = ".glyph-update-";

struct Staging(PathBuf);

impl Staging {
    fn in_dir(parent: &Path) -> io::Result<Self> {
        let dir = parent.join(format!("{STAGING}{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!(%error, path = %self.0.display(), "could not remove update files");
        }
    }
}

fn app_bundle_of(executable: &Path) -> Result<PathBuf, String> {
    executable
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "Glyph is not running from an app bundle".to_string())
}

fn previous_app(app: &Path) -> PathBuf {
    let name = app.file_stem().unwrap_or_default().to_string_lossy();
    app.with_file_name(format!("{name} (previous).app"))
}

fn remove_leftovers(parent: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(parent)?.flatten() {
        let is_staging = entry.file_name().to_string_lossy().starts_with(STAGING);
        if is_staging && entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

fn exchange(new_app: &Path, app: &Path) -> io::Result<()> {
    renameat_with(CWD, new_app, CWD, app, RenameFlags::EXCHANGE)?;
    Ok(())
}

fn replace_in_two_steps(new_app: &Path, app: &Path) -> io::Result<()> {
    let previous = previous_app(app);
    if previous.exists() {
        std::fs::remove_dir_all(&previous)?;
    }
    std::fs::rename(app, &previous)?;
    let Err(error) = std::fs::rename(new_app, app) else {
        return std::fs::remove_dir_all(previous);
    };
    std::fs::rename(&previous, app).map_err(|restore_error| {
        io::Error::other(format!(
            "{error}; the previous app is at {}: {restore_error}",
            previous.display()
        ))
    })?;
    Err(error)
}

fn swap_app(update: &ReadyUpdate, app: &Path) -> io::Result<()> {
    let parent = app
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the app has no folder"))?;
    if let Err(error) = remove_leftovers(parent) {
        tracing::warn!(%error, "could not remove the files of an earlier update");
    }
    let staging = Staging::in_dir(parent)?;
    let new_app = staging.path("new.app");
    unpack(update, &new_app)?;
    match exchange(&new_app, app) {
        Ok(()) => Ok(()),
        Err(error) => {
            tracing::info!(%error, "the app cannot be exchanged in one step");
            replace_in_two_steps(&new_app, app)
        }
    }
}

fn unpack(update: &ReadyUpdate, new_app: &Path) -> io::Result<()> {
    extract_app(&update.archive, new_app)?;
    check_version(&update.update, new_app)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(any(target_os = "macos", test))]
const SWAP: &str = r#"
trap "" HUP INT TERM
staged="$1.new"
previous="${1%.app} (previous).app"
/bin/rm -rf "$staged" "$previous" && /bin/mv -f "$2" "$staged" || exit 1
/bin/mv -f "$1" "$previous" || exit 1
if /bin/mv -f "$staged" "$1"; then
  /bin/rm -rf "$previous"
  exit 0
fi
/bin/rm -rf "$1"
/bin/mv -f "$previous" "$1"
exit 1
"#;

#[cfg(target_os = "macos")]
fn swap_app_as_administrator(update: &ReadyUpdate, app: &Path) -> Result<(), String> {
    const SCRIPT: [&str; 3] = [
        "on run {swap, currentApp, newApp}",
        "do shell script \"/bin/sh -c \" & quoted form of swap & \" swap \" & quoted form of currentApp & \" \" & quoted form of newApp with administrator privileges",
        "end run",
    ];
    let staging = Staging::in_dir(&std::env::temp_dir()).map_err(|error| error.to_string())?;
    let new_app = staging.path("new.app");
    unpack(update, &new_app).map_err(|error| error.to_string())?;
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(SCRIPT.iter().flat_map(|line| ["-e", line]))
        .arg(SWAP)
        .arg(app)
        .arg(&new_app)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(not(target_os = "macos"))]
fn swap_app_as_administrator(_: &ReadyUpdate, app: &Path) -> Result<(), String> {
    Err(format!("{} cannot be replaced", app.display()))
}

fn refresh_modified_time(app: &Path) {
    let touched =
        std::fs::File::open(app).and_then(|app| app.set_modified(std::time::SystemTime::now()));
    if let Err(error) = touched {
        tracing::warn!(%error, "could not refresh the updated app's date");
    }
}

pub(super) fn install_into(update: &ReadyUpdate, app: &Path) -> Result<(), String> {
    match swap_app(update, app) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            swap_app_as_administrator(update, app)?;
        }
        Err(error) => return Err(error.to_string()),
    }
    refresh_modified_time(app);
    Ok(())
}

pub fn update_install(update: &ReadyUpdate) -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|error| error.to_string())?;
    let app = app_bundle_of(&executable)?;
    install_into(update, &app)?;
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_app_bundle_that_is_running() {
        let app = app_bundle_of(Path::new("/Applications/Glyph.app/Contents/MacOS/glyph"));
        assert_eq!(app, Ok(PathBuf::from("/Applications/Glyph.app")));
        assert!(app_bundle_of(Path::new("/usr/bin/glyph")).is_err());
    }

    #[test]
    fn a_swap_as_administrator_that_fails_keeps_the_old_app() {
        let dir = std::env::temp_dir().join(format!("glyph-swap-{}", uuid::Uuid::new_v4()));
        let (app, new_app) = (dir.join("Glyph's.app"), dir.join("new.app"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("version"), "1").unwrap();
        let swap = || {
            let mut shell = std::process::Command::new("/bin/sh");
            shell.args(["-c", SWAP, "swap"]).arg(&app).arg(&new_app);
            let succeeded = shell.output().unwrap().status.success();
            (
                succeeded,
                std::fs::read_to_string(app.join("version")).unwrap(),
            )
        };
        assert_eq!(swap(), (false, "1".into()));
        std::fs::create_dir_all(&new_app).unwrap();
        std::fs::write(new_app.join("version"), "2").unwrap();
        assert_eq!(swap(), (true, "2".into()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn both_ways_of_replacing_leave_only_the_new_app() {
        for replace in [exchange, replace_in_two_steps] {
            let space = crate::index::TempSpace::new();
            let (app, new_app) = (space.path().join("G.app"), space.path().join("new/new.app"));
            for (folder, text) in [(&app, "1"), (&new_app, "2"), (&previous_app(&app), "0")] {
                std::fs::create_dir_all(folder).unwrap();
                std::fs::write(folder.join("version"), text).unwrap();
            }
            replace(&new_app, &app).unwrap();
            let version = std::fs::read_to_string(app.join("version"));
            assert_eq!(version.unwrap(), "2");
            std::fs::remove_dir_all(&app).unwrap();
            assert!(replace(&new_app.join("missing"), &app).is_err());
        }
    }
}
