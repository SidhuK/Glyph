use gpui::TestAppContext;

use super::{
    Chat,
    server::{serve, serve_broken, serve_failing},
};
use crate::{
    commands::{Command, unhandled_commands},
    shell::{ShellSettings, tests::run},
};

const NOWHERE: &str = "http://127.0.0.1:9/v1";
const KEY: &str = "made-up-key-for-tests";

fn entry(role: &str, text: &str) -> (String, String) {
    (role.to_owned(), text.to_owned())
}

#[gpui::test]
fn a_question_is_answered_and_kept(cx: &mut TestAppContext) {
    let server = serve(&["A **short** ", "answer"], true);
    let mut chat = Chat::open(&server.address, cx);
    chat.type_in("What is planned?");
    chat.press("enter");
    chat.wait_for_reply();
    let answered = [
        entry("user", "What is planned?"),
        entry("assistant", "A **short** answer"),
    ];
    assert_eq!(chat.messages(), answered);
    assert!(server.requests.recv().unwrap().contains("What is planned?"));

    chat.click("recent-chats");
    chat.wait_for("the history", |assistant| {
        assistant
            .history()
            .chats
            .as_ref()
            .is_some_and(|chats| !chats.is_empty())
    });
    chat.click("new-chat");
    assert!(chat.messages().is_empty());
    let id = chat.assistant.read_with(chat.cx, |assistant, _| {
        let chats = assistant.history().chats.as_ref().unwrap();
        chats[0].job_id.clone()
    });
    chat.cx.update(|_, cx| {
        chat.assistant
            .update(cx, |assistant, cx| assistant.open_chat(id, cx));
    });
    chat.wait_for("the old chat", |assistant| {
        assistant.history().selected.is_some()
    });
    assert_eq!(chat.messages(), answered);
}

#[gpui::test]
fn a_refused_question_can_be_asked_again(cx: &mut TestAppContext) {
    let mut chat = Chat::open(NOWHERE, cx);
    chat.type_in("Anyone there?");
    chat.press("enter");
    chat.wait_for_reply();
    assert!(chat.has_failed());
    assert_eq!(chat.messages()[0], entry("user", "Anyone there?"));
    chat.click("retry-failed");
    chat.wait_for_reply();
    assert!(chat.has_failed());
    let questions = chat
        .messages()
        .into_iter()
        .filter(|(role, _)| role == "user");
    assert_eq!(questions.count(), 1);
}

#[gpui::test]
fn a_key_reaches_only_its_provider(cx: &mut TestAppContext) {
    let server = serve(&["Fine"], true);
    let mut chat = Chat::open(&server.address, cx);
    chat.save_key(KEY);
    chat.type_in("Hello");
    chat.press("enter");
    chat.wait_for_reply();
    let request = server.requests.recv().unwrap();
    assert!(request.to_lowercase().contains(&format!("bearer {KEY}")));
    assert!(chat.history_files().iter().all(|text| !text.contains(KEY)));

    chat.point_at(NOWHERE);
    chat.type_in("Hello again");
    chat.press("enter");
    chat.wait_for_reply();
    assert!(chat.has_failed());
    let status = chat.assistant.read_with(chat.cx, |assistant, _| {
        format!("{:?}", assistant.conversation().status())
    });
    assert!(!status.contains(KEY));
}

#[gpui::test]
fn a_broken_answer_is_an_error(cx: &mut TestAppContext) {
    let server = serve_broken(&["The first words"]);
    let mut chat = Chat::open(&server.address, cx);
    chat.type_in("Go on");
    chat.press("enter");
    chat.wait_for_reply();
    assert!(chat.has_failed());
    assert_eq!(chat.messages()[1], entry("assistant", "The first words"));
}

#[gpui::test]
fn an_error_sent_after_some_words_is_shown(cx: &mut TestAppContext) {
    let server = serve_failing(&["The first ", "words"], "internal server error");
    let mut chat = Chat::open(&server.address, cx);
    chat.type_in("Go on");
    chat.press("enter");
    chat.wait_for_reply();
    assert!(chat.has_failed());
    assert_eq!(chat.messages()[1], entry("assistant", "The first words"));
    assert!(chat.is_saved("The first words"));
    assert_eq!(server.requests.try_iter().count(), 1);
}

#[gpui::test]
fn a_slow_answer_can_be_stopped(cx: &mut TestAppContext) {
    let server = serve(&["The first words"], false);
    let mut chat = Chat::open(&server.address, cx);
    chat.type_in("Take your time");
    chat.press("enter");
    chat.wait_for("the first words", |assistant| {
        let messages = assistant.conversation().messages();
        messages
            .last()
            .is_some_and(|one| one.content == "The first words")
    });
    chat.click("stop-reply");
    chat.wait_for_reply();
    assert!(!chat.has_failed());
    assert_eq!(chat.messages()[1], entry("assistant", "The first words"));
    assert!(chat.is_shown("send"));
    assert!(chat.is_saved("The first words"));
}

#[gpui::test]
fn notes_are_attached_as_chips(cx: &mut TestAppContext) {
    let server = serve(&["Read"], true);
    let mut chat = Chat::open(&server.address, cx);
    chat.cx
        .update(|_, cx| chat.context.open_file("Plan.md", cx));
    chat.cx.run_until_parked();
    assert!(chat.is_shown("suggested-note"));
    run(Command::AiAttachCurrentNote, chat.cx);
    assert!(!chat.is_shown("suggested-note"));
    chat.click("composer-input");
    chat.press("backspace backspace");
    assert!(chat.is_shown("suggested-note"));

    chat.type_in("@Bud");
    chat.wait_for("the index", |assistant| !assistant.index().files.is_empty());
    chat.click("context-Work/Budget.md");
    assert!(!chat.is_shown("add-context"));
    chat.cx.simulate_input("how much?");
    chat.press("enter");
    chat.wait_for_reply();
    assert_eq!(chat.messages()[0], entry("user", "how much?"));
    let sent = server.requests.recv().unwrap();
    assert!(sent.contains("Money"));
    assert!(!sent.contains("The words of the plan"));
}

#[gpui::test]
fn enter_adds_the_mentioned_note_before_it_asks(cx: &mut TestAppContext) {
    let server = serve(&["Read"], true);
    let mut chat = Chat::open(&server.address, cx);
    chat.type_in("@Bud");
    chat.wait_for("the index", |assistant| !assistant.index().files.is_empty());
    chat.press("enter");
    assert!(chat.messages().is_empty());
    assert!(!chat.is_shown("add-context"));
    chat.cx.simulate_input("how much?");
    chat.press("enter");
    chat.wait_for_reply();
    assert_eq!(chat.messages()[0], entry("user", "how much?"));
    assert!(server.requests.recv().unwrap().contains("Money"));
}

#[gpui::test]
fn the_draft_keeps_its_keys(cx: &mut TestAppContext) {
    let mut chat = Chat::open(NOWHERE, cx);
    chat.type_in("/ca");
    assert!(chat.is_shown("canvas-command"));
    chat.press("tab");
    assert!(!chat.is_shown("canvas-command"));
    assert!(chat.messages().is_empty());
    chat.cx.simulate_input("@");
    assert!(chat.is_shown("add-context"));
    chat.press("escape");
    assert!(!chat.is_shown("add-context"));
    chat.press("shift-enter");
    assert!(chat.messages().is_empty());
}

#[gpui::test]
fn everything_hides_when_ai_is_off(cx: &mut TestAppContext) {
    let mut chat = Chat::open(NOWHERE, cx);
    assert!(chat.is_shown("assistant"));
    let missing = chat.cx.update(|_, cx| unhandled_commands(cx));
    let of_ai = [
        Command::ToggleAi,
        Command::AiAttachCurrentNote,
        Command::AiAttachAllOpenNotes,
        Command::AiSelectionToContext,
    ];
    assert!(of_ai.iter().all(|command| !missing.contains(command)));
    chat.cx
        .update(|_, cx| cx.global_mut::<ShellSettings>().ai_enabled = false);
    chat.cx.run_until_parked();
    assert!(!chat.is_shown("assistant"));
    run(Command::ToggleAi, chat.cx);
    assert!(!chat.is_shown("assistant"));
}
