use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Stateful, Subscription, Task, Window, div, prelude::*, px, relative,
};

use super::{
    backlinks::{FileDates, Links},
    mentions::Mentions,
    text::TextFacts,
};
use crate::{
    careful::careful,
    editor::{
        NoteEditor, NoteEvent, SessionEvent,
        history::{HistoryTimeline, can_show_history},
        open_note,
        properties::{PropertiesEvent, PropertiesPanel},
        text::FrontMatter,
    },
    shell::{NavigationEvent, PanelId, ShellContext, SpaceEvent},
    t,
    theme::ActiveTheme as _,
    ui::report_error,
};

const FACTS_DELAY: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Stats,
    Contents,
    Backlinks,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Stats, Self::Contents, Self::Backlinks];

    fn label(self) -> SharedString {
        match self {
            Self::Stats => t!("editor:infoSidebar.tabs.stats"),
            Self::Contents => t!("editor:infoSidebar.tabs.contents"),
            Self::Backlinks => t!("editor:infoSidebar.tabs.backlinks"),
        }
    }
}

pub struct InfoPanel {
    pub(super) context: ShellContext,
    pub(super) note: Option<Entity<NoteEditor>>,
    pub(super) facts: TextFacts,
    pub(super) dates: FileDates,
    pub(super) links: Links,
    pub(super) links_error: Option<SharedString>,
    pub(super) loading_links: Option<Task<()>>,
    pub(super) mentions: Mentions,
    pub(super) timeline: Option<Entity<HistoryTimeline>>,
    properties: Option<Entity<PropertiesPanel>>,
    tab: Tab,
    counting: Option<Task<()>>,
    followed: Vec<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl InfoPanel {
    pub fn new(context: ShellContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = context.navigation.read(cx).current();
        let subscriptions = vec![
            cx.subscribe_in(&context.navigation, window, {
                let mut shown = shown;
                move |panel, navigation, event, _, cx| {
                    let current = navigation.read(cx).current();
                    if !matches!(event, NavigationEvent::Renamed { .. }) && current != shown {
                        panel.close(cx);
                    }
                    shown = current;
                }
            }),
            cx.subscribe(&context.changes, |panel, _, event, cx| {
                if matches!(event, SpaceEvent::Indexed | SpaceEvent::Changed(_)) {
                    panel.load_links(cx);
                }
            }),
        ];
        Self {
            context,
            note: None,
            facts: TextFacts::default(),
            dates: FileDates::default(),
            links: Links::default(),
            links_error: None,
            loading_links: None,
            mentions: Mentions::default(),
            timeline: None,
            properties: None,
            tab: Tab::default(),
            counting: None,
            followed: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        self.context.layout.update(cx, |layout, cx| {
            if layout.panel() == Some(PanelId::NoteInfo) {
                layout.open_panel(None, cx);
            }
        });
    }

    pub(super) fn path(&self, cx: &App) -> SharedString {
        let space = self.note.as_ref().and_then(|note| note.read(cx).space(cx));
        space
            .map(|space| space.path().to_owned().into())
            .unwrap_or_default()
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note = open_note(&self.context, cx);
        if note == self.note {
            return;
        }
        self.followed.clear();
        if let Some(properties) = self.properties.take() {
            properties.update(cx, |properties, cx| properties.finish_typing(cx));
        }
        self.timeline = None;
        self.facts = TextFacts::default();
        self.dates = FileDates::default();
        self.links = Links::default();
        self.mentions = Mentions::default();
        self.tab = Tab::default();
        self.note.clone_from(&note);
        let Some(note) = note else {
            return;
        };
        let session = note.read(cx).session().clone();
        let block = session.read(cx).front_block().unwrap_or_default();
        let space = note.read(cx).space(cx);
        let properties = cx.new(|cx| {
            let panel = PropertiesPanel::new(space, &block, cx).dense();
            panel.follow(&session, window, cx)
        });
        self.followed = vec![
            cx.subscribe_in(&properties, window, |panel, _, event, window, cx| {
                panel.property_event(event, window, cx);
            }),
            cx.subscribe(&note, |_, _, event, cx| {
                if matches!(event, NoteEvent::ModeChanged(_)) {
                    cx.notify();
                }
            }),
            cx.observe(&note, |panel, _, cx| {
                if panel.tab == Tab::Contents {
                    cx.notify();
                }
            }),
            cx.observe(&session, |panel, _, cx| panel.count_later(cx)),
            cx.subscribe(&session, |panel, session, event, cx| match event {
                SessionEvent::Opened
                | SessionEvent::Reloaded
                | SessionEvent::FrontMatterChanged => {
                    if let Ok(block) = session.read(cx).front_block() {
                        panel.show_block(&block, cx);
                    }
                    panel.count(cx);
                }
                SessionEvent::Saved => panel.load_links(cx),
                _ => {}
            }),
        ];
        self.properties = Some(properties);
        self.count(cx);
        self.load_links(cx);
        self.load_mentions(cx);
    }

    fn property_event(
        &mut self,
        event: &PropertiesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = self.note.clone() else {
            return;
        };
        match event {
            PropertiesEvent::Changed(block) => {
                let block = block.clone();
                let set = note.update(cx, |note, cx| note.set_front_matter(block, cx));
                if let Err(error) = set {
                    report_error(t!("editor:properties.failed"), &error, window, cx);
                    let held = note.read(cx).session().read(cx).front_block();
                    self.show_block(&held.unwrap_or_default(), cx);
                }
            }
            PropertiesEvent::Settled => {
                let session = note.read(cx).session().clone();
                session.update(cx, |session, cx| session.save(cx));
            }
            PropertiesEvent::OpenLink(target) => self.open_wiki(target.clone(), window, cx),
        }
    }

    fn show_block(&self, block: &str, cx: &mut Context<Self>) {
        if let Some(properties) = &self.properties {
            properties.update(cx, |properties, cx| properties.set_block(block, cx));
        }
    }

    fn count_later(&mut self, cx: &mut Context<Self>) {
        self.counting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FACTS_DELAY).await;
            this.update(cx, |panel, cx| panel.count(cx)).ok();
        }));
    }

    fn count(&mut self, cx: &mut Context<Self>) {
        let Some(note) = &self.note else {
            return;
        };
        let session = note.read(cx).session().clone();
        let held = session.read(cx);
        let (Some(counted), Ok(text)) = (held.document().cloned(), held.text()) else {
            return;
        };
        let path = self.path(cx);
        let facts = cx.background_spawn(async move {
            careful(|| {
                let (front, body) = FrontMatter::split(&text);
                Ok((TextFacts::of(&text, body, &path), front.block))
            })
        });
        self.counting = Some(cx.spawn(async move |this, cx| {
            let (facts, block) = match facts.await {
                Ok(counted) => counted,
                Err(error) => return tracing::error!(%error, "a note could not be counted"),
            };
            this.update(cx, |panel, cx| {
                let held = session.read(cx);
                let is_current = held.document().is_some_and(|doc| doc.ptr_eq(&counted));
                if held.mode().is_raw() && is_current {
                    panel.show_block(&block, cx);
                }
                panel.facts = facts;
                cx.notify();
            })
            .ok();
        }));
    }

    fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let tabs = Tab::ALL.map(|tab| {
            let on = tab == self.tab;
            div()
                .id(("info-tab", tab as usize))
                .relative()
                .pt(px(2.))
                .pb(px(5.))
                .text_color(if on {
                    colors.text_primary
                } else {
                    colors.text_tertiary
                })
                .cursor_pointer()
                .when(!on, |row| {
                    row.hover(|style| style.text_color(colors.text_secondary))
                })
                .when(on, |row| {
                    row.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(1.5))
                            .bg(colors.text_primary),
                    )
                })
                .child(tab.label())
                .on_click(cx.listener(move |panel, _, _, cx| {
                    panel.tab = tab;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .mt(px(12.))
            .pt(px(10.))
            .border_t_1()
            .border_color(colors.border_light)
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.2))
            .children(tabs)
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            Tab::Stats => self.stats_tab(cx),
            Tab::Contents => self.outline_tab(window, cx),
            Tab::Backlinks => self.backlinks_tab(cx),
        }
    }

    fn information(
        &mut self,
        content: Stateful<Div>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme().clone();
        content
            .children(self.properties.clone().map(|panel| {
                div()
                    .pt(px(2.))
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.42))
                    .child(panel)
            }))
            .child(self.tabs(cx))
            .child(self.body(window, cx))
    }
}

impl Render for InfoPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow(window, cx);
        if !can_show_history(&self.context, cx) {
            self.timeline = None;
        }
        let content = div()
            .id("info-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(8.))
            .px(px(16.))
            .pb(px(16.));
        let content = match self.timeline.clone() {
            Some(timeline) => content.child(timeline),
            None => self.information(content, window, cx),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .child(self.header(cx))
            .child(content)
    }
}
