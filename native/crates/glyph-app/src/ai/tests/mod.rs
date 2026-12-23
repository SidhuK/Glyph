mod flows;
mod server;

use std::time::Duration;

use glyph_core::{
    ai_chat::ChatStatus,
    api::{
        AiProviderKind, ai_active_profile_get, ai_active_profile_set, ai_profile_upsert,
        ai_profiles_list, ai_secret_set,
    },
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::assistant::{Assistant, assistant};
use crate::{
    app::testing::TestApp,
    commands::Command,
    shell::{
        ShellContext,
        tests::{open_files, open_shell, run},
    },
};

const HISTORY: &str = ".glyph/Glyph/ai_history";
const WAITS: usize = 200;
const WAIT: Duration = Duration::from_millis(25);

fn point_at(app: &TestApp, window: &str, address: &str) {
    let active = ai_active_profile_get(&app.core, window).unwrap();
    let mut profiles = ai_profiles_list(&app.core, window).unwrap().into_iter();
    let mut profile = profiles
        .find(|profile| active.as_ref().is_none_or(|id| *id == profile.id))
        .unwrap();
    profile.provider = AiProviderKind::LlamaCpp;
    profile.base_url = Some(address.to_owned());
    profile.allow_private_hosts = true;
    profile.model = "fake".into();
    let profile = ai_profile_upsert(&app.core, window, profile).unwrap();
    ai_active_profile_set(&app.core, window, Some(profile.id)).unwrap();
}

struct Chat<'a> {
    app: TestApp,
    context: ShellContext,
    assistant: Entity<Assistant>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Chat<'a> {
    fn open(address: &str, cx: &'a mut TestAppContext) -> Self {
        let (app, shell, cx) = open_shell(cx);
        let files = [
            ("Plan.md", "The words of the plan"),
            ("Work/Budget.md", "Money"),
        ];
        let context = open_files(&files, &app, &shell, cx);
        let window = context.window.clone();
        point_at(&app, &window, address);
        let assistant = cx.update(|_, cx| assistant(&context, cx));
        cx.run_until_parked();
        run(Command::ToggleAi, cx);
        Self {
            app,
            context,
            assistant,
            cx,
        }
    }

    fn point_at(&mut self, address: &str) {
        point_at(&self.app, &self.context.window, address);
        self.cx.run_until_parked();
    }

    fn save_key(&self, key: &str) {
        let (core, window) = (&self.app.core, &self.context.window);
        let profile = ai_active_profile_get(core, window).unwrap().unwrap();
        ai_secret_set(core, window, profile, key.to_owned()).unwrap();
    }

    fn history_files(&self) -> Vec<String> {
        let folder = self.context.absolute(HISTORY);
        let files = std::fs::read_dir(folder).unwrap();
        files
            .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
            .collect()
    }

    fn is_saved(&self, words: &str) -> bool {
        let folder = self.context.absolute(HISTORY);
        (0..WAITS).any(|_| {
            std::thread::sleep(WAIT);
            folder.is_dir() && self.history_files().iter().any(|text| text.contains(words))
        })
    }

    fn click(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector);
        let center = bounds
            .unwrap_or_else(|| panic!("{selector} is not shown"))
            .center();
        self.cx.simulate_click(center, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn is_shown(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn type_in(&mut self, text: &str) {
        self.click("composer-input");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn wait_for(&mut self, what: &str, is_done: impl Fn(&Assistant) -> bool) {
        for _ in 0..WAITS {
            self.cx.run_until_parked();
            if self
                .assistant
                .read_with(self.cx, |assistant, _| is_done(assistant))
            {
                return;
            }
            std::thread::sleep(WAIT);
        }
        panic!("{what} did not happen");
    }

    fn wait_for_reply(&mut self) {
        self.wait_for("the reply", |assistant| !assistant.is_awaiting_reply());
    }

    fn messages(&self) -> Vec<(String, String)> {
        self.assistant.read_with(self.cx, |assistant, _| {
            let messages = assistant.conversation().messages().iter();
            messages
                .map(|one| (one.role.to_string(), one.content.clone()))
                .collect()
        })
    }

    fn has_failed(&self) -> bool {
        self.assistant.read_with(self.cx, |assistant, _| {
            matches!(assistant.conversation().status(), ChatStatus::Failed(_))
        })
    }
}
