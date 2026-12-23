use std::io::Read;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{kill_process_group, Pid, Signal};

const TIMEOUT: Duration = Duration::from_secs(30);
const TIME_TO_CLEAN_UP: Duration = Duration::from_secs(5);

pub(super) struct Output {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

pub(super) fn git() -> Command {
    let mut command = Command::new("git");
    command.args(["-c", "core.fsmonitor=false", "--literal-pathspecs"]);
    command
}

pub(super) fn git_in(space_root: &Path) -> Command {
    let mut command = git();
    command.current_dir(space_root);
    command
}

pub(super) fn run(command: Command) -> Result<Output, String> {
    run_within(command, TIMEOUT)
}

fn wait_until(child: &mut Child, deadline: Instant) -> Result<Option<ExitStatus>, String> {
    let mut poll_interval = Duration::from_millis(1);
    loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => return Ok(Some(status)),
            None if Instant::now() >= deadline => return Ok(None),
            None => {
                thread::sleep(poll_interval);
                poll_interval = (poll_interval * 2).min(Duration::from_millis(50));
            }
        }
    }
}

fn stop(child: &mut Child) -> Result<(), String> {
    let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    let group = group.ok_or("git has no process id")?;
    let signal = |signal| {
        if let Err(error) = kill_process_group(group, signal) {
            tracing::debug!(%error, "git had already stopped");
        }
    };
    signal(Signal::TERM);
    if wait_until(child, Instant::now() + TIME_TO_CLEAN_UP)?.is_none() {
        tracing::warn!("git did not stop when asked and is killed");
    }
    signal(Signal::KILL);
    child.wait().map_err(|error| error.to_string())?;
    Ok(())
}

fn reader(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            if let Err(error) = pipe.read_to_end(&mut buffer) {
                tracing::warn!(%error, "the output of git ended early");
            }
        }
        buffer
    })
}

fn run_within(mut command: Command, limit: Duration) -> Result<Output, String> {
    let mut child = command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdout = reader(child.stdout.take());
    let stderr = reader(child.stderr.take());
    let status = wait_until(&mut child, Instant::now() + limit)?;
    if status.is_none() {
        stop(&mut child)?;
    }
    let stdout = stdout.join().map_err(|_| "git stdout reader panicked")?;
    let stderr = stderr.join().map_err(|_| "git stderr reader panicked")?;
    let status = status.ok_or("git command timed out")?;
    Ok(Output {
        success: status.success(),
        stdout,
        stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;
    use crate::index::TempSpace;

    fn new_repo() -> TempSpace {
        let space = TempSpace::new();
        let mut init = git_in(space.path());
        init.args(["init", "-b", "main"]);
        assert!(run(init).unwrap().success);
        space
    }

    fn configure(space: &TempSpace, name: &str, value: &str) {
        let mut config = git_in(space.path());
        config.args(["config", name, value]);
        assert!(run(config).unwrap().success);
    }

    #[test]
    fn git_stopped_after_its_time_leaves_no_lock_and_no_process() {
        let space = new_repo();
        let marker = space.path().join("late");
        let filter = format!("sleep 7; touch '{}'; cat", marker.display());
        configure(&space, "filter.slow.clean", &filter);
        fs::write(space.path().join(".gitattributes"), "*.md filter=slow\n").unwrap();
        fs::write(space.path().join("a.md"), "text").unwrap();
        let mut add = git_in(space.path());
        add.args(["add", "-A", "."]);
        let started = Instant::now();
        let stopped = run_within(add, Duration::from_secs(1));
        assert_eq!(stopped.err().as_deref(), Some("git command timed out"));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(!space.path().join(".git/index.lock").exists());
        thread::sleep(Duration::from_secs(8).saturating_sub(started.elapsed()));
        assert!(!marker.exists());
    }

    #[test]
    fn a_program_named_in_the_repository_does_not_watch_the_files() {
        let space = new_repo();
        let program = space.path().join("monitor.sh");
        let marker = space.path().join("ran");
        let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        configure(&space, "core.fsmonitor", &program.to_string_lossy());
        let mut status = git_in(space.path());
        status.args(["status", "--porcelain"]);
        assert!(run(status).unwrap().success);
        assert!(!marker.exists());
    }
}
