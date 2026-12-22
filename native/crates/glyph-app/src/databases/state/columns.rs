use glyph_core::api::DatabaseSort;
use gpui::Context;

use super::Collections;

fn next_sort(sorts: &[DatabaseSort], column: &str) -> Vec<DatabaseSort> {
    let active = sorts.first().filter(|sort| sort.column_id == column);
    let direction = match active.map(|sort| sort.direction.as_str()) {
        None => "asc",
        Some("asc") => "desc",
        Some(_) => return Vec::new(),
    };
    vec![DatabaseSort {
        column_id: column.to_owned(),
        direction: direction.to_owned(),
    }]
}

impl Collections {
    pub fn toggle_sort(&mut self, column: &str, cx: &mut Context<Self>) {
        let Some(active) = self.active.as_ref() else {
            return;
        };
        let sorts = next_sort(&active.view.sorts, column);
        self.change_view(move |view| view.sorts.clone_from(&sorts), cx);
    }

    fn change_column(
        &mut self,
        id: &str,
        change: impl Fn(&mut glyph_core::api::DatabaseColumn) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        let id = id.to_owned();
        self.change_view(
            move |view| {
                if let Some(column) = view.columns.iter_mut().find(|column| column.id == id) {
                    change(column);
                }
            },
            cx,
        );
    }

    pub fn set_column_icon(&mut self, id: &str, icon: Option<String>, cx: &mut Context<Self>) {
        let icon = icon.filter(|icon| !icon.trim().is_empty());
        self.change_column(id, move |column| column.icon.clone_from(&icon), cx);
    }

    pub fn set_column_width(&mut self, id: &str, width: u32, cx: &mut Context<Self>) {
        self.change_column(id, move |column| column.width = Some(width), cx);
    }

    pub fn set_lane_color(&mut self, lane: String, color: Option<String>, cx: &mut Context<Self>) {
        self.change_view(
            move |view| {
                match &color {
                    Some(color) => view.board_lane_colors.insert(lane.clone(), color.clone()),
                    None => view.board_lane_colors.remove(&lane),
                };
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_cycles_through_both_directions_and_off() {
        let first = next_sort(&[], "title");
        assert_eq!(first[0].direction, "asc");
        let second = next_sort(&first, "title");
        assert_eq!(second[0].direction, "desc");
        assert!(next_sort(&second, "title").is_empty());
        assert_eq!(next_sort(&second, "tags")[0].column_id, "tags");
    }
}
