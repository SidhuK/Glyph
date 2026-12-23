use std::{
    path::{Path, PathBuf},
    process::Command as Process,
    time::Duration,
};

use glyph_core::api::{SpaceEntry, git_sync_config_read};
use gpui::{TestAppContext, VisualTestContext};
use tempfile::TempDir;

use crate::{
    app::testing::TestApp,
    commands::Command,
    shell::{
        ShellContext,
        tests::{open_shell, run},
    },
};

const WAITS: usize = 200;
const WAIT: Duration = Duration::from_millis(50);
const SYNC_INTERVAL: Duration = Duration::from_secs(11 * 60);

fn git(folder: &Path, arguments: &[&str]) -> String {
    let output = Process::new("git")
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn linked_space(app: &TestApp) -> (PathBuf, TempDir) {
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--bare", "-b", "main"]);
    let space = app.space(&[("a.md", "Hello")]);
    git(&space, &["init", "-b", "main"]);
    git(&space, &["config", "user.name", "Test"]);
    git(&space, &["config", "user.email", "test@example.com"]);
    git(&space, &["add", "a.md"]);
    git(&space, &["commit", "-m", "First"]);
    let address = remote.path().to_string_lossy().into_owned();
    git(&space, &["remote", "add", "origin", &address]);
    git(&space, &["push", "-u", "origin", "main"]);
    (space, remote)
}

fn wait_for(
    what: &str,
    cx: &mut VisualTestContext,
    mut is_done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..WAITS {
        cx.run_until_parked();
        if is_done(cx) {
            return;
        }
        std::thread::sleep(WAIT);
    }
    panic!("{what} did not happen");
}

fn subjects(remote: &TempDir) -> Vec<String> {
    let log = git(remote.path(), &["log", "--format=%s", "main"]);
    log.lines().map(str::to_owned).collect()
}

fn is_enabled(app: &TestApp) -> Option<bool> {
    let config = git_sync_config_read(&app.core, "main").unwrap()?;
    config.auto_sync_prompted.then_some(config.enabled)
}

fn enter(cx: &mut TestAppContext, answer: &str) -> (TestApp, ShellContext, TempDir) {
    let (app, shell, cx) = open_shell(cx);
    let (space, remote) = linked_space(&app);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&space, SpaceEntry::Open, window, cx)
        })
    });
    wait_for("the question", cx, |cx| cx.has_pending_prompt());
    cx.simulate_prompt_answer(answer);
    wait_for("the answer", cx, |_| is_enabled(&app).is_some());
    let context = shell.read_with(cx, |shell, _| shell.context().cloned());
    (app, context.unwrap(), remote)
}

#[gpui::test]
fn a_declined_repository_syncs_only_when_asked(cx: &mut TestAppContext) {
    let (app, context, remote) = enter(cx, "Not Now");
    let window = cx.windows()[0];
    let cx = &mut VisualTestContext::from_window(window, cx);
    assert_eq!(is_enabled(&app), Some(false));
    std::fs::write(context.absolute("b.md"), "New").unwrap();
    assert_eq!(subjects(&remote), ["First"]);
    run(Command::GitSyncNow, cx);
    wait_for("the sync", cx, |_| {
        subjects(&remote) == ["Glyph sync", "First"]
    });
    assert!(git(remote.path(), &["ls-tree", "-r", "--name-only", "main"]).contains("b.md"));
}

#[gpui::test]
fn an_accepted_repository_syncs_on_its_own(cx: &mut TestAppContext) {
    let (app, context, remote) = enter(cx, "Enable Automatic Sync");
    let window = cx.windows()[0];
    let cx = &mut VisualTestContext::from_window(window, cx);
    assert_eq!(is_enabled(&app), Some(true));
    wait_for("the first sync", cx, |cx| {
        let status = context.git.read_with(cx, |git, _| git.status().cloned());
        status.is_some_and(|status| status.last_success_at_ms.is_some() && !status.is_syncing)
    });
    std::fs::write(context.absolute("b.md"), "Later").unwrap();
    let before = subjects(&remote).len();
    wait_for("the scheduled sync", cx, |cx| {
        cx.executor().advance_clock(SYNC_INTERVAL);
        subjects(&remote).len() > before
    });
}
