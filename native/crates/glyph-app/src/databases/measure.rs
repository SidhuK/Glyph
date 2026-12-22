use gpui::{Canvas, Context, Pixels, Size, Styled as _, canvas};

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
