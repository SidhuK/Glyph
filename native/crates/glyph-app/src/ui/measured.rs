use gpui::{AnyElement, Canvas, Context, Pixels, Size, Styled as _, Window, canvas};

pub fn measured<V: 'static>(
    known: Size<Pixels>,
    store: impl FnOnce(&mut V, Size<Pixels>) + 'static,
    cx: &Context<V>,
) -> Canvas<()> {
    let view = cx.entity().downgrade();
    canvas(
        move |bounds, window, cx| {
            if bounds.size == known {
                return;
            }
            window.defer(cx, move |_, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |view, cx| {
                        store(view, bounds.size);
                        cx.notify();
                    });
                }
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

pub fn fitted<V: 'static>(
    build: impl FnOnce(&mut V, Size<Pixels>, &mut Window, &mut Context<V>) -> AnyElement + 'static,
    cx: &Context<V>,
) -> Canvas<Option<AnyElement>> {
    let view = cx.entity().downgrade();
    canvas(
        move |bounds, window, cx| {
            let view = view.upgrade()?;
            let mut content = view.update(cx, |view, cx| build(view, bounds.size, window, cx));
            content.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            Some(content)
        },
        |_, content, window, cx| {
            if let Some(mut content) = content {
                content.paint(window, cx);
            }
        },
    )
    .size_full()
}
