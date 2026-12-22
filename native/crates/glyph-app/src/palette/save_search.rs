use glyph_core::{
    api::{DatabaseSource, NewDatabaseView, databases_create},
    databases::views::next_collection_name,
    palette::{PaletteScope, parse_palette_query},
};
use gpui::{App, Context, Window};

use super::state::Palette;
use crate::{
    t,
    ui::{Toast, report_error},
};

const NAME_LIMIT: usize = 56;
const SHORTENED_NAME: usize = 53;
const SEARCH_SOURCE: &str = "search";

fn collection_name(query: &str) -> String {
    if query.encode_utf16().count() <= NAME_LIMIT {
        return query.to_owned();
    }
    let kept: String = query.chars().take(SHORTENED_NAME).collect();
    format!("{kept}…")
}

impl Palette {
    pub(super) fn can_save_search(&self, cx: &App) -> bool {
        if self.is_secret(cx) || self.moves().is_some() || self.context.is_none() {
            return false;
        }
        let query = parse_palette_query(&self.query(cx));
        let is_search = matches!(
            query.scope,
            PaletteScope::All | PaletteScope::Tags | PaletteScope::People
        );
        is_search && !query.text.is_empty()
    }

    pub(super) fn is_search_saved(&self, cx: &App) -> bool {
        let query = self.query(cx);
        let databases = self.sources.databases.iter().flatten();
        databases
            .map(|database| &database.source)
            .any(|source| source.kind == SEARCH_SOURCE && source.value == query.trim())
    }

    pub(super) fn save_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(context), Some(databases)) = (self.context.clone(), &self.sources.databases)
        else {
            return;
        };
        let query = self.query(cx).trim().to_owned();
        let name = next_collection_name(databases, Some(&collection_name(&query)));
        let view = NewDatabaseView {
            name: t!("collections.viewMenu.board").to_string(),
            layout: "board".to_owned(),
        };
        self.sources.is_saving_search = true;
        let saved = context.run(cx, move |core, window| {
            let source = DatabaseSource {
                kind: SEARCH_SOURCE.to_owned(),
                value: query,
                recursive: false,
            };
            databases_create(core, window, name, None, Some(source), Some(true), view)
        });
        let palette = cx.entity().downgrade();
        context.finish(saved, window, cx, move |_, saved, window, cx| {
            match saved {
                Ok(_) => Toast::success(t!("commandPalette.searchSaved")).show(window, cx),
                Err(error) => {
                    report_error(t!("commandPalette.saveSearchFailed"), &error, window, cx);
                }
            }
            let updated = palette.update(cx, |palette, cx| {
                palette.sources.is_saving_search = false;
                palette.load_databases(cx);
                cx.notify();
            });
            if let Err(error) = updated {
                tracing::debug!(%error, "the palette closed before the search was saved");
            }
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_searches_get_a_shorter_name() {
        assert_eq!(collection_name("plan"), "plan");
        let name = collection_name(&"a".repeat(60));
        assert_eq!(name.chars().count(), 54);
        assert!(name.ends_with('…'));
    }
}
