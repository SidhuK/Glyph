use glyph_core::settings::SidebarItem;

pub(super) fn visible_order(order: &[SidebarItem]) -> Vec<SidebarItem> {
    let pinned = [SidebarItem::NewCanvas, SidebarItem::Calendar];
    let shown = order.iter().copied();
    shown.filter(|item| !pinned.contains(item)).collect()
}

pub(super) fn moved(
    order: &[SidebarItem],
    held: SidebarItem,
    target: SidebarItem,
) -> Vec<SidebarItem> {
    let mut order = order.to_vec();
    let place = |item| order.iter().position(|other| *other == item);
    if let (Some(from), Some(to)) = (place(held), place(target)) {
        let held = order.remove(from);
        order.insert(to, held);
    }
    order
}

pub(super) fn stored_order(visible: &[SidebarItem]) -> Vec<SidebarItem> {
    visible
        .iter()
        .flat_map(|item| match item {
            SidebarItem::NewNote => vec![SidebarItem::NewNote, SidebarItem::NewCanvas],
            item => vec![*item],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use glyph_core::settings::sidebar::DEFAULT_SIDEBAR_ORDER;

    use super::*;

    #[test]
    fn moving_an_item_keeps_new_canvas_behind_new_note() {
        let shown = visible_order(&DEFAULT_SIDEBAR_ORDER);
        assert!(!shown.contains(&SidebarItem::NewCanvas));
        assert!(!shown.contains(&SidebarItem::Calendar));
        let next = moved(&shown, SidebarItem::NewNote, SidebarItem::Tasks);
        let stored = stored_order(&next);
        let place = |item| stored.iter().position(|other| *other == item).unwrap();
        assert_eq!(place(SidebarItem::NewNote), place(SidebarItem::Tasks) + 1);
        assert_eq!(
            place(SidebarItem::NewCanvas),
            place(SidebarItem::NewNote) + 1
        );
        assert_eq!(
            moved(&shown, SidebarItem::Calendar, SidebarItem::Tasks),
            shown
        );
    }
}
