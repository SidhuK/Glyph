use gpui::{
    App, AppContext as _, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    shell::{
        LicenseNotice, ListHeader, Location, Panel, PanelId, Section, ShellContext, ShellSettings,
        has_list, has_panel, has_section, register_file_view, register_list, register_panel,
        register_section,
    },
    theme::ActiveTheme as _,
    ui::IconButton,
};

const SECTIONS: [Section; 7] = [
    Section::Agent,
    Section::Inbox,
    Section::Archive,
    Section::AllNotes,
    Section::Databases,
    Section::Tasks,
    Section::Connections,
];

struct Sample {
    label: SharedString,
}

impl Render for Sample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(24.))
            .text_color(cx.theme().colors.text_tertiary)
            .child(self.label.clone())
    }
}

struct SampleList(ShellContext);

impl Render for SampleList {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            ListHeader::new("All notes", &self.0)
                .count("39")
                .action(IconButton::new("sample-new", IconName::PencilEdit02Icon)),
        )
    }
}

fn sample(label: impl Into<SharedString>, cx: &mut App) -> gpui::Entity<Sample> {
    let label = label.into();
    cx.new(|_| Sample { label })
}

pub fn register_sample_areas(cx: &mut App) {
    for section in SECTIONS
        .into_iter()
        .filter(|section| !has_section(*section, cx))
        .collect::<Vec<_>>()
    {
        register_section(section, cx, move |_, _, cx| sample(section.title(), cx));
    }
    register_file_view(|_| true, cx, |_, path, _, cx| sample(path, cx));
    if !has_list(cx) {
        register_sample_list(cx);
    }
    register_sample_panels(cx);
    ShellSettings::update(cx, |settings| {
        settings.license = Some(LicenseNotice::Community {
            purchase_url: "https://glyphformac.com".into(),
        });
    });
}

fn register_sample_list(cx: &mut App) {
    register_list(
        cx,
        |location, _| {
            matches!(
                location,
                Some(Location::File(_) | Location::Section(Section::AllNotes))
            )
        },
        |context, _, cx| {
            let sidebar = context.sidebar.clone();
            sidebar.update(cx, |sidebar, cx| {
                sidebar.set_browsed(Some(Section::AllNotes), cx)
            });
            let context = context.clone();
            cx.new(|_| SampleList(context))
        },
    );
}

fn register_sample_panels(cx: &mut App) {
    let panels = [
        (PanelId::Assistant, IconName::AiBrain04Icon, "Assistant"),
        (
            PanelId::NoteInfo,
            IconName::LayoutAlignRightIcon,
            "Note info",
        ),
    ];
    for (id, icon, label) in panels {
        if has_panel(id, cx) {
            continue;
        }
        let panel = Panel {
            id,
            icon,
            label: || "Sample panel".into(),
            command: None,
            shown_at: |location| matches!(location, Some(Location::File(_))),
        };
        register_panel(panel, cx, move |_, _, cx| sample(label, cx));
    }
}
