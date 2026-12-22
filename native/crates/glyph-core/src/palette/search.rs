use std::collections::HashSet;

use super::query::parse_search_query;
use crate::index::commands::{search_advanced, search_parse_and_run};
use crate::index::types::SearchResult;
use crate::Core;

const SEARCH_LIMIT: u32 = 1500;

#[derive(Clone, Debug, Default)]
pub struct PaletteMatches {
    pub titles: Vec<SearchResult>,
    pub contents: Vec<SearchResult>,
}

pub fn palette_search(
    core: &Core,
    window: &str,
    query: &str,
    has_people: bool,
) -> Result<PaletteMatches, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(PaletteMatches::default());
    }
    let mut request = parse_search_query(query, has_people);
    request.limit = Some(SEARCH_LIMIT);
    request.include_archived = true;
    let words = request.query.clone().unwrap_or_default().to_lowercase();
    let is_tag_only = request.tag_only;
    let found = if has_people {
        search_parse_and_run(
            core,
            window,
            query.to_string(),
            Some(SEARCH_LIMIT),
            Some(true),
        )?
    } else {
        search_advanced(core, window, request)?
    };
    if is_tag_only {
        return Ok(PaletteMatches {
            titles: found,
            contents: Vec::new(),
        });
    }
    let mut matches = PaletteMatches::default();
    let mut seen = HashSet::new();
    for result in found {
        let is_title = result.match_index.is_none()
            && (words.is_empty() || result.title.to_lowercase().contains(&words));
        if !is_title {
            matches.contents.push(result);
        } else if seen.insert(result.id.clone()) {
            matches.titles.push(result);
        }
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{index_rebuild, space_write_text};
    use crate::test_support::TestCore;

    #[test]
    fn splits_title_matches_from_body_matches() {
        let core = TestCore::new();
        core.open_space("main");
        for (path, text) in [
            ("Plan.md", "Nothing here"),
            ("Other.md", "A plan and a plan"),
        ] {
            space_write_text(&core, "main", path.into(), text.into(), None).unwrap();
        }
        index_rebuild(&core, "main").unwrap();
        let found = palette_search(&core, "main", "plan", false).unwrap();
        let ids = |results: &[SearchResult]| -> Vec<String> {
            results.iter().map(|result| result.id.clone()).collect()
        };
        assert_eq!(ids(&found.titles), ["Plan.md"]);
        assert!(ids(&found.contents).iter().all(|id| id == "Other.md"));
        assert_eq!(found.contents.len(), 2);
    }
}
