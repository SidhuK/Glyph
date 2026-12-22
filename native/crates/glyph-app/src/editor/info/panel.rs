use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*, px, relative,
};

use super::{
    backlinks::{FileDates, Links},
    mentions::Mentions,
    text::TextFacts,
};
use crate::{
    assets::IconName,
    editor::{
        NoteEditor, NoteEvent, SessionEvent, open_note,
        properties::{PropertiesEvent, PropertiesPanel},
    },
    shell::{NavigationEvent, PanelId, ShellContext, SpaceEvent},
    t,
    theme::ActiveTheme as _,
    ui::{IconButton, WindowDrag as _},
};

const FACTS_DELAY: Duration = Duration::from_millis(700);
const HEADER_HEIGHT: f32 = 58.;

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
            properties: None,
            tab: Tab::default(),
            counting: None,
            followed: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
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
        self.properties = None;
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
        let block = session.read(cx).front_matter().block.clone();
        let space = note.read(cx).space(cx);
        let properties = cx.new(|cx| PropertiesPanel::new(space, &block, cx).dense());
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
                    let block = session.read(cx).front_matter().block.clone();
                    if let Some(properties) = &panel.properties {
                        properties.update(cx, |properties, cx| properties.set_block(&block, cx));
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
        let session = note.read(cx).session().clone();
        match event {
            PropertiesEvent::Changed(block) => {
                let block = block.clone();
                session.update(cx, |session, cx| session.set_front_matter(block, cx));
            }
            PropertiesEvent::Settled => session.update(cx, |session, cx| session.save(cx)),
            PropertiesEvent::OpenLink(target) => self.open_wiki(target.clone(), window, cx),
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
        let session = note.read(cx).session().read(cx);
        if !session.is_loaded() {
            return;
        }
        let (Ok(text), Ok(body)) = (session.text(), session.body()) else {
            return;
        };
        let path = self.path(cx);
        let facts = cx.background_spawn(async move { TextFacts::of(&text, &body, &path) });
        self.counting = Some(cx.spawn(async move |this, cx| {
            let facts = facts.await;
            this.update(cx, |panel, cx| {
                panel.facts = facts;
                cx.notify();
            })
            .ok();
        }));
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .id("info-header")
            .drags_window()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(theme.scale.px(HEADER_HEIGHT - 4.))
            .pl(px(8.))
            .pr(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(theme.scale.text.sm * 2.)
                    .px(px(8.))
                    .rounded(theme.radius.md)
                    .bg(theme.colors.state_on)
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(1.))
                    .text_color(theme.colors.text_primary)
                    .child(t!("editor:infoSidebar.infoTab")),
            )
            .child(
                IconButton::new("close-info", IconName::Cancel01Icon)
                    .icon_size(theme.scale.icon.lg)
                    .hint(t!("editor:infoSidebar.close"))
                    .on_click(cx.listener(|panel, _, _, cx| panel.close(cx))),
            )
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
}

impl Render for InfoPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow(window, cx);
        let theme = cx.theme().clone();
        let content = div()
            .id("info-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(8.))
            .px(px(16.))
            .pb(px(16.))
            .children(self.properties.clone().map(|panel| {
                div()
                    .pt(px(2.))
                    .text_size(theme.scale.text.sm)
                    .line_height(relative(1.42))
                    .child(panel)
            }))
            .child(self.tabs(cx))
            .child(self.body(window, cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .child(self.header(cx))
            .child(content)
    }
}
