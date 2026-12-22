use glyph_core::api::DatabaseViewDefinition;

use crate::t;

const BOARD: &str = "board";

pub fn next_view_name(views: &[DatabaseViewDefinition], layout: &str) -> String {
    let name = |number: usize| match layout {
        BOARD => t!("collections.viewMenu.defaultBoardName", number = number),
        _ => t!("collections.viewMenu.defaultTableName", number = number),
    };
    let same_layout = views.iter().filter(|view| view.layout == layout).count();
    let is_free = |wanted: &str| views.iter().all(|view| view.name != wanted);
    let mut numbers = (same_layout + 1..).map(name);
    numbers
        .find(|wanted| is_free(wanted))
        .map(|wanted| wanted.to_string())
        .unwrap_or_default()
}

pub fn view_after_deleting(views: &[DatabaseViewDefinition], deleted: &str) -> Option<String> {
    let mut rest = views.iter().filter(|view| view.id != deleted);
    rest.next().map(|view| view.id.clone())
}

pub fn stepped_view(views: &[DatabaseViewDefinition], current: &str, key: &str) -> Option<String> {
    let index = views.iter().position(|view| view.id == current)?;
    let last = views.len() - 1;
    let next = match key {
        "right" => (index + 1) % views.len(),
        "left" => index.checked_sub(1).unwrap_or(last),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    Some(views[next].id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::testing::table_view;

    fn views(names: &[(&str, &str)]) -> Vec<DatabaseViewDefinition> {
        let template = |layout: &str| DatabaseViewDefinition {
            layout: layout.to_owned(),
            ..table_view().view
        };
        let named = names.iter().map(|(name, layout)| DatabaseViewDefinition {
            id: (*name).to_owned(),
            name: (*name).to_owned(),
            ..template(layout)
        });
        named.collect()
    }

    #[test]
    fn new_views_skip_names_that_are_taken() {
        let views = views(&[
            ("Board", "board"),
            ("Board 2", "board"),
            ("Board 3", "table"),
        ]);
        assert_eq!(next_view_name(&views, "board"), "Board 4");
        assert_eq!(next_view_name(&views, "table"), "Table 2");
    }

    #[test]
    fn arrows_wrap_around_the_tabs() {
        let views = views(&[("a", "table"), ("b", "table"), ("c", "board")]);
        assert_eq!(stepped_view(&views, "c", "right").as_deref(), Some("a"));
        assert_eq!(stepped_view(&views, "a", "left").as_deref(), Some("c"));
        assert_eq!(stepped_view(&views, "a", "end").as_deref(), Some("c"));
        assert_eq!(stepped_view(&views, "a", "x"), None);
        assert_eq!(view_after_deleting(&views, "a").as_deref(), Some("b"));
    }
}
