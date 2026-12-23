use glyph_core::ai_chat::logo_provider;
use gpui::{
    Anchor, App, Context, Div, FontWeight, IntoElement, RenderOnce, SharedString, Stateful, Window,
    div, prelude::*, px, relative,
};

use super::Composer;
use crate::{
    ai::{
        assistant::{Assistant, ModelList},
        brief, provider_logo,
    },
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{
        DropdownMenu, FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Menu,
        MenuItem, Named as _, Picture, Selectable,
    },
};

const PILL_HEIGHT: f32 = 26.;
const DISABLED_OPACITY: f32 = 0.6;

#[derive(IntoElement)]
struct ModelPill {
    label: SharedString,
    logo: Option<Picture>,
    hint: SharedString,
    is_open: bool,
}

impl Selectable for ModelPill {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for ModelPill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, icon) = (theme.colors, theme.scale.icon);
        let has_profile = self.logo.is_some();
        let logo = self.logo.map(|logo| {
            div()
                .flex()
                .flex_none()
                .size(icon.lg)
                .mr(px(2.))
                .items_center()
                .justify_center()
                .child(logo.square(icon.xl))
        });
        let pill: Stateful<Div> = div()
            .id("model-pill")
            .aria_expanded(self.is_open)
            .debug_selector(|| "model-pill".into())
            .flex()
            .max_w_full()
            .min_w_0()
            .h(px(PILL_HEIGHT))
            .items_center()
            .gap(px(4.))
            .pl(px(5.))
            .pr(px(9.))
            .rounded_full()
            .hover_fill(HoverFill::new(colors.bg_hover, px(999.)))
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.4))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .children(logo)
            .child(div().min_w_0().truncate().child(self.label.clone()))
            .child(Icon::new(IconName::ArrowDown).size(icon.sm));
        if !has_profile {
            return pill.opacity(DISABLED_OPACITY);
        }
        pill.cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .when(self.is_open, |pill| {
                pill.bg(colors.bg_hover).text_color(colors.text_primary)
            })
            .hover(move |style| style.text_color(colors.text_primary))
            .hinted(self.hint)
            .named_button(self.label)
    }
}

fn unread(label: SharedString, icon: IconName) -> MenuItem {
    MenuItem::new(label, |_, _| {}).icon(icon).disabled(true)
}

fn models_menu(assistant: &gpui::Entity<Assistant>, cx: &App) -> Menu {
    let state = assistant.read(cx);
    let Some(active) = state.active_profile() else {
        return Menu::new();
    };
    match state.models() {
        ModelList::Unread | ModelList::Loading => Menu::new().item(unread(
            t!("ai.modelSelector.loading"),
            IconName::Loading03Icon,
        )),
        ModelList::Failed(reason) => {
            let failed = unread(t!("ai.modelSelector.loadFailed"), IconName::Alert02Icon)
                .hint(brief(reason));
            let assistant = assistant.clone();
            let retry = MenuItem::new(t!("ai.modelSelector.retry"), move |_, cx| {
                assistant.update(cx, Assistant::list_models);
            });
            Menu::new()
                .item(failed)
                .item(retry.icon(IconName::RefreshIcon).stays_open())
        }
        ModelList::Ready(models) if models.is_empty() => Menu::new().item(unread(
            t!("ai.modelSelector.empty"),
            IconName::InformationCircleIcon,
        )),
        ModelList::Ready(models) => Menu::new().items(models.iter().map(|model| {
            let (id, assistant) = (model.id.clone(), assistant.clone());
            let logo = provider_logo(logo_provider(active.provider, &model.name), cx);
            MenuItem::new(model.name.clone(), move |_, cx| {
                assistant.update(cx, |assistant, cx| assistant.pick_model(&id, cx));
            })
            .icon(logo)
            .checked(model.id == active.model)
        })),
    }
}

impl Composer {
    pub(super) fn model_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let assistant = self.assistant.read(cx);
        let active = assistant.active_profile();
        let logo = active.map(|active| {
            let name = assistant.model_name(&active.model).unwrap_or_default();
            provider_logo(logo_provider(active.provider, &name), cx)
        });
        let hint = active
            .map(|active| active.model.clone())
            .filter(|model| !model.is_empty())
            .map_or_else(|| t!("ai.modelSelector.select"), SharedString::from);
        let pill = ModelPill {
            label: assistant.model_label(),
            logo,
            hint,
            is_open: false,
        };
        let state = self.assistant.clone();
        DropdownMenu::new("model-menu", pill, move |_, _| {
            let (opened, shown) = (state.clone(), state.clone());
            Menu::following(
                &state,
                move |cx| opened.update(cx, Assistant::list_models),
                move |cx| models_menu(&shown, cx),
            )
        })
        .anchor(Anchor::BottomRight)
        .min_w_0()
    }
}
