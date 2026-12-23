use glyph_core::{
    api::space_setting_write,
    settings::{ConnectionsGraphOptions, SettingsScope, space_settings::CONNECTIONS_GRAPH},
};
use gpui::{Context, EventEmitter, Subscription, Task, Window};

use crate::{
    app::settings,
    connections::graph::Display,
    shell::{ShellContext, ShellSettings},
    t,
    ui::report_error,
};

pub struct Options {
    context: ShellContext,
    pub shown: ConnectionsGraphOptions,
    saved: ConnectionsGraphOptions,
    saving: Option<Task<()>>,
    _settings: Subscription,
}

pub struct OptionsChanged;

impl EventEmitter<OptionsChanged> for Options {}

pub fn display(options: &ConnectionsGraphOptions) -> Display {
    Display {
        node_scale: options.node_size_scale(),
        link_opacity: options.link_opacity_value(),
        link_scale: options.link_thickness_scale(),
    }
}

impl Options {
    pub fn new(context: &ShellContext, cx: &mut Context<Self>) -> Self {
        let saved = settings(cx).connections_graph.clone();
        Self {
            context: context.clone(),
            shown: saved.clone(),
            saved,
            saving: None,
            _settings: cx.observe_global::<ShellSettings>(Self::follow),
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let current = settings(cx).connections_graph.clone();
        if current == self.saved {
            return;
        }
        self.saved = current.clone();
        if self.saving.is_none() && self.shown != current {
            self.show(current, cx);
        }
    }

    fn show(&mut self, options: ConnectionsGraphOptions, cx: &mut Context<Self>) {
        self.shown = options;
        cx.emit(OptionsChanged);
        cx.notify();
    }

    pub fn change(
        &mut self,
        options: ConnectionsGraphOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if options == self.shown {
            return;
        }
        self.show(options, cx);
        if self.saving.is_none() {
            self.save(window, cx);
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.shown.clone();
        let scope = SettingsScope::space(&self.context.space);
        let written = options.clone();
        let saving = self.context.run(cx, move |core, _| {
            space_setting_write(core, &CONNECTIONS_GRAPH, &written, &scope)
        });
        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let result = saving.await;
            let finished = this.update_in(cx, |this, window, cx| {
                this.saving = None;
                match result {
                    Ok(()) if this.shown != options => this.save(window, cx),
                    Ok(()) => this.saved = options,
                    Err(error) => {
                        this.show(this.saved.clone(), cx);
                        report_error(t!("commandPalette.settingUpdateFailed"), &error, window, cx);
                    }
                }
            });
            if let Err(error) = finished {
                tracing::debug!(%error, "the connections closed before their options were saved");
            }
        }));
    }
}
