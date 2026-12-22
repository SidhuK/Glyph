use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, IntoElement, Pixels, SharedString, Window, div, prelude::*, px,
    rems,
};
use gpui_component::{
    WindowExt as _,
    dialog::{Dialog, DialogEntrance, DialogId},
};

use super::{Button, ButtonVariant, Icon, IconButton};
use crate::{assets::IconName, t, theme::ActiveTheme as _};

const DEFAULT_WIDTH: f32 = 32.;

type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ConfirmHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub struct DialogSpec {
    title: Option<SharedString>,
    description: Option<SharedString>,
    width: Option<Pixels>,
    dismissable: bool,
    bare: Option<Pixels>,
    body: Option<ContentBuilder>,
    footer: Option<ContentBuilder>,
    on_confirm: Option<ConfirmHandler>,
}

impl DialogSpec {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::untitled()
        }
    }

    pub fn untitled() -> Self {
        Self {
            title: None,
            description: None,
            width: None,
            dismissable: true,
            bare: None,
            body: None,
            footer: None,
            on_confirm: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn dismissable(mut self, dismissable: bool) -> Self {
        self.dismissable = dismissable;
        self
    }

    pub fn bare(mut self, padding: Pixels) -> Self {
        self.bare = Some(padding);
        self
    }

    pub fn body<E: IntoElement>(
        mut self,
        body: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.body = Some(Rc::new(move |window, cx| {
            body(window, cx).into_any_element()
        }));
        self
    }

    pub fn footer<E: IntoElement>(
        mut self,
        footer: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.footer = Some(Rc::new(move |window, cx| {
            footer(window, cx).into_any_element()
        }));
        self
    }

    pub fn on_confirm(mut self, confirm: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(confirm));
        self
    }

    pub fn open(self, window: &mut Window, cx: &mut App) -> DialogId {
        window.open_dialog(cx, move |dialog, window, cx| self.frame(dialog, window, cx))
    }

    fn frame(&self, dialog: Dialog, window: &mut Window, cx: &mut App) -> Dialog {
        let body = self.body.as_ref().map(|body| body(window, cx));
        let footer = self.footer.as_ref().map(|footer| footer(window, cx));
        let confirm = self.on_confirm.clone();
        let theme = cx.theme();
        let header = self.title.is_some() || self.description.is_some();
        let column = div()
            .relative()
            .flex()
            .flex_col()
            .gap(rems(1.))
            .text_size(theme.scale.text.base)
            .when(header, |column| column.child(self.header(cx)))
            .children(body)
            .children(footer.map(|footer| div().flex().justify_end().gap(rems(0.5)).child(footer)))
            .when(self.dismissable && self.bare.is_none(), |column| {
                column.child(
                    div().absolute().top(rems(-0.5)).right(rems(-0.5)).child(
                        IconButton::new("close-dialog", Icon::new(IconName::Close))
                            .size(rems(1.5).to_pixels(theme.scale.rem))
                            .icon_size(theme.scale.icon.lg)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
            });
        let width = self
            .width
            .unwrap_or_else(|| rems(DEFAULT_WIDTH).to_pixels(theme.scale.rem));
        dialog
            .centered()
            .entrance(DialogEntrance::FadeSlide)
            .close_button(false)
            .overlay_closable(self.dismissable)
            .keyboard(self.dismissable)
            .w(width)
            .p(self
                .bare
                .unwrap_or_else(|| rems(1.5).to_pixels(theme.scale.rem)))
            .rounded(theme.radius.lg)
            .child(column)
            .on_ok(move |_, window, cx| match &confirm {
                Some(confirm) => {
                    confirm(window, cx);
                    true
                }
                None => false,
            })
    }

    fn header(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(rems(0.5))
            .pr(rems(1.5))
            .children(self.title.clone().map(|title| {
                div()
                    .text_size(rems(1.125))
                    .line_height(rems(1.125))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title)
            }))
            .children(self.description.clone().map(|description| {
                div()
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_secondary)
                    .child(description)
            }))
    }
}

pub struct ConfirmDialog {
    pub title: SharedString,
    pub description: SharedString,
    pub confirm: SharedString,
    pub destructive: bool,
}

impl ConfirmDialog {
    pub fn open(
        self,
        window: &mut Window,
        cx: &mut App,
        on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    ) -> DialogId {
        let on_confirm: ConfirmHandler = Rc::new(on_confirm);
        let (label, destructive) = (self.confirm, self.destructive);
        let clicked = on_confirm.clone();
        DialogSpec::new(self.title)
            .description(self.description)
            .footer(move |_, _| {
                let clicked = clicked.clone();
                let variant = match destructive {
                    true => ButtonVariant::Destructive,
                    false => ButtonVariant::Primary,
                };
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("cancel", t!("folio.delete.cancel"))
                            .variant(ButtonVariant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("confirm", label.clone())
                            .variant(variant)
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                clicked(window, cx);
                            }),
                    )
            })
            .on_confirm(move |window, cx| on_confirm(window, cx))
            .open(window, cx)
    }
}
