use std::{path::PathBuf, rc::Rc};

use glyph_core::rel_path::{basename, normalize_rel_path};
use glyph_core::space_fs::read_write::paths::space_relativize_path;
use gpui::{
    App, ElementId, FontWeight, IntoElement, PathPromptOptions, RenderOnce, Role, SharedString,
    Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    shell::ShellContext,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Hinted as _, Icon, Named as _, report_error},
};

type PickHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct FolderPicker {
    id: ElementId,
    context: ShellContext,
    value: String,
    placeholder: SharedString,
    on_pick: PickHandler,
}

fn choose(context: &ShellContext, on_pick: PickHandler, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    let access = context.access();
    let task = cx.spawn(async move |cx| {
        let path: Option<PathBuf> = match chosen.await {
            Ok(Ok(paths)) => paths.and_then(|paths| paths.into_iter().next()),
            Ok(Err(error)) => return Err(error.to_string()),
            Err(_) => None,
        };
        let Some(path) = path else {
            return Ok(None);
        };
        let path = path.to_string_lossy().into_owned();
        let relative = cx.update(|cx| {
            access.run(cx, move |core, window| {
                space_relativize_path(core, window, path)
            })
        });
        relative.await.map(Some)
    });
    context.finish(
        task,
        window,
        cx,
        move |_, picked, window, cx| match picked {
            Ok(Some(folder)) => on_pick(normalize_rel_path(&folder), window, cx),
            Ok(None) => {}
            Err(error) => report_error(t!("collections.source.chooseFolder"), &error, window, cx),
        },
    );
}

impl FolderPicker {
    pub fn new(
        id: impl Into<ElementId>,
        context: ShellContext,
        value: String,
        placeholder: impl Into<SharedString>,
        on_pick: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            context,
            value,
            placeholder: placeholder.into(),
            on_pick: Rc::new(on_pick),
        }
    }
}

impl RenderOnce for FolderPicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let accent = colors.interactive_accent;
        let (label, title) = match self.value.is_empty() {
            true => (self.placeholder.clone(), self.placeholder),
            false => (
                basename(&self.value).to_owned().into(),
                SharedString::from(self.value),
            ),
        };
        let (context, on_pick) = (self.context, self.on_pick);
        div()
            .id(self.id)
            .named(Role::Button, label.clone())
            .relative()
            .flex()
            .w_full()
            .min_h(px(32.))
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .rounded(theme.radius.sm + px(2.))
            .border_1()
            .border_color(fade(colors.border_light, 68.))
            .bg(mix(colors.bg_primary, 86., colors.bg_secondary))
            .text_color(accent)
            .font_weight(FontWeight::MEDIUM)
            .hover(move |style| {
                style
                    .bg(mix(accent, 10., colors.bg_hover))
                    .border_color(mix(accent, 24., colors.border_default))
            })
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(IconName::Folder03Icon).size(theme.scale.icon.md))
            .child(div().min_w_0().truncate().child(label))
            .on_click(move |_, window, cx| choose(&context, on_pick.clone(), window, cx))
            .hinted(title)
    }
}
