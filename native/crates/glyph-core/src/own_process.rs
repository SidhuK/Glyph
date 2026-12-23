use std::collections::BTreeSet;
use std::io;
use std::process::{Output, Stdio};
use std::sync::{Mutex, MutexGuard};

use rustix::process::{kill_process_group, Pid, Signal};
use tokio::process::{Child, Command};

static RUNNING: Mutex<BTreeSet<i32>> = Mutex::new(BTreeSet::new());

fn running() -> MutexGuard<'static, BTreeSet<i32>> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner())
}

fn kill_group(id: i32) {
    if let Some(Err(error)) = Pid::from_raw(id).map(|id| kill_process_group(id, Signal::KILL)) {
        tracing::debug!(id, %error, "the process group had already ended");
    }
}

pub(crate) struct ProcessGroup(Option<i32>);

impl ProcessGroup {
    pub(crate) fn led_by(process: Option<u32>) -> Self {
        let id = process.and_then(|id| i32::try_from(id).ok());
        running().extend(id);
        Self(id)
    }

    pub(crate) fn stop(&self) {
        if let Some(id) = self.0.filter(|id| running().remove(id)) {
            kill_group(id);
        }
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, ProcessGroup)> {
    let child = command.process_group(0).kill_on_drop(true).spawn()?;
    let group = ProcessGroup::led_by(child.id());
    Ok((child, group))
}

pub(crate) async fn output(command: &mut Command) -> io::Result<Output> {
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let (child, _group) = spawn(command)?;
    child.wait_with_output().await
}

pub fn stop_all() {
    for id in std::mem::take(&mut *running()) {
        kill_group(id);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rustix::process::test_kill_process;
    use tokio::io::{AsyncBufReadExt as _, BufReader};

    use super::*;

    #[tokio::test]
    async fn programs_started_by_a_program_end_with_it() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 300 & echo $!; wait"]);
        command.stdout(Stdio::piped());
        let (mut child, group) = spawn(&mut command).unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let started = lines.next_line().await.unwrap().unwrap();
        let started = Pid::from_raw(started.parse().unwrap()).unwrap();
        assert!(test_kill_process(started).is_ok());
        drop(group);
        child.wait().await.unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(5), lines.next_line()).await;
        assert_eq!(ended.unwrap().unwrap(), None);
    }
}
