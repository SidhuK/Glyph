use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    time::Duration,
};

use glyph_core::api::{ai_active_profile_get, ai_profiles_list, ai_secret_status};
use gpui::{TestAppContext, VisualTestContext};

use super::*;
use crate::{
    ai::with_model,
    settings::pane::Rows,
    shell::tests::{open_files, open_shell},
};

const WAITS: usize = 100;
const WAIT: Duration = Duration::from_millis(50);
const MODELS: &str = r#"{"object":"list","data":[{"id":"local-model","object":"model"}]}"#;

fn model_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _read = stream.read(&mut request).unwrap();
            let length = MODELS.len();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{MODELS}"
            )
            .unwrap();
        }
    });
    format!("http://{address}/v1")
}

fn wait_for(cx: &mut VisualTestContext, mut is_done: impl FnMut(&mut VisualTestContext) -> bool) {
    for _ in 0..WAITS {
        cx.run_until_parked();
        if is_done(cx) {
            return;
        }
        std::thread::sleep(WAIT);
    }
    panic!("the AI settings did not settle");
}

fn provider(ai: &Entity<AiPane>, cx: &VisualTestContext) -> Option<AiProviderKind> {
    ai.read_with(cx, |ai, _| ai.draft.as_ref().map(|draft| draft.provider))
}

#[gpui::test]
fn providers_keys_and_models_are_saved(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_files(&[("a.md", "Hello")], &app, &shell, cx);
    let window = context.window.clone();
    let ai = cx.update(|window, cx| {
        let pane = Pane {
            rows: cx.new(|_| Rows::default()),
            context: Some(context),
        };
        cx.new(|cx| AiPane::new(pane, window, cx))
    });
    wait_for(cx, |cx| provider(&ai, cx).is_some());
    let server = AiProviderKind::OpenaiCompat;
    cx.update(|window, cx| ai.update(cx, |ai, cx| ai.switch(server, window, cx)));
    wait_for(cx, |cx| {
        ai.read_with(cx, |ai, _| {
            ai.switching.is_none() && ai.has_key == Some(false)
        })
    });
    let active = ai_active_profile_get(&app.core, &window).unwrap();
    assert_eq!(active.as_deref(), Some(server.key()));

    let url = model_server();
    ai.update(cx, |ai, cx| {
        ai.change(
            |draft| {
                draft.base_url = Some(url.clone());
                draft.allow_private_hosts = true;
            },
            cx,
        );
    });
    cx.update(|window, cx| {
        ai.update(cx, |ai, cx| {
            ai.key
                .update(cx, |key, cx| key.set_value("test-key", window, cx));
            ai.save_key(window, cx);
        });
    });
    wait_for(cx, |cx| ai.read_with(cx, |ai, _| ai.has_key == Some(true)));
    assert!(ai_secret_status(&app.core, &window, server.key().into()).unwrap());
    assert!(ai.read_with(cx, |ai, cx| ai.key.read(cx).value().is_empty()));

    ai.update(cx, |ai, cx| ai.list_models(cx));
    wait_for(cx, |cx| {
        ai.read_with(cx, |ai, _| !matches!(ai.models, Models::Loading { .. }))
    });
    let models = ai.read_with(cx, |ai, _| match &ai.models {
        Models::Ready(models) => models.clone(),
        Models::Failed(error) => panic!("{error}"),
        _ => Vec::new(),
    });
    assert_eq!(models[0].id, "local-model");

    ai.update(cx, |ai, cx| {
        ai.change(|draft| draft.allow_private_hosts = false, cx);
        assert!(matches!(ai.models, Models::Unread));
        ai.list_models(cx);
        assert!(matches!(ai.models, Models::Unread));
        ai.change(|draft| draft.allow_private_hosts = true, cx);
    });
    cx.run_until_parked();

    ai.update(cx, |ai, cx| {
        ai.change(
            |draft| *draft = with_model(draft, "local-model", &models),
            cx,
        );
    });
    cx.run_until_parked();
    let profiles = ai_profiles_list(&app.core, &window).unwrap();
    let saved = profiles.iter().find(|profile| profile.provider == server);
    let saved = saved.unwrap();
    assert_eq!(saved.model, "local-model");
    assert_eq!(saved.base_url.as_deref(), Some(url.as_str()));

    cx.update(|window, cx| ai.update(cx, |ai, cx| ai.change_key(None, window, cx)));
    wait_for(cx, |cx| ai.read_with(cx, |ai, _| ai.has_key == Some(false)));
    assert!(!ai_secret_status(&app.core, &window, server.key().into()).unwrap());
}

#[test]
fn a_new_model_keeps_an_offered_effort() {
    let model = |id: &str, efforts: &[&str], default: &str| -> AiModel {
        let efforts: Vec<_> = efforts
            .iter()
            .map(|effort| json!({"effort": effort}))
            .collect();
        serde_json::from_value(json!({
            "id": id,
            "name": id,
            "reasoning_effort": efforts,
            "default_reasoning_effort": default,
        }))
        .unwrap()
    };
    let models = [
        model("wide", &["low", "high"], "low"),
        model("narrow", &["low"], "low"),
    ];
    let profile: AiProfile = serde_json::from_value(json!({
        "id": "pi", "name": "PI", "provider": "pi", "model": "", "base_url": null,
        "reasoning_effort": "high",
    }))
    .unwrap();
    let effort = |id| with_model(&profile, id, &models).reasoning_effort;
    assert_eq!(effort("wide").as_deref(), Some("high"));
    assert_eq!(effort("narrow").as_deref(), Some("low"));
}
