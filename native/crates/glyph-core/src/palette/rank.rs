use super::query::{PaletteQuery, PaletteScope};
use super::{PaletteResult, PaletteResultKind};

fn is_in_scope(kind: PaletteResultKind, scope: PaletteScope) -> bool {
    use PaletteResultKind as Kind;
    match scope {
        PaletteScope::Commands => kind == Kind::Command,
        PaletteScope::Settings => kind == Kind::Setting,
        PaletteScope::Folders => kind == Kind::Folder,
        PaletteScope::Tags => matches!(kind, Kind::Tag | Kind::Note | Kind::Content),
        PaletteScope::People => matches!(kind, Kind::Person | Kind::Note | Kind::Content),
        PaletteScope::Templates => kind == Kind::Template,
        PaletteScope::All => !matches!(kind, Kind::Action | Kind::Destination),
    }
}

pub fn rank_palette_result(result: &PaletteResult, query: &PaletteQuery) -> Option<i32> {
    if !is_in_scope(result.kind, query.scope) {
        return None;
    }
    let text = query.text.trim().to_lowercase();
    if text.is_empty() {
        let is_shown = query.scope != PaletteScope::All || result.is_shown_before_typing;
        return is_shown.then_some(result.rank_boost);
    }
    let label = result.label.to_lowercase();
    let category = result.category.to_lowercase();
    let description = result
        .description
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let keywords = result.keywords.join(" ").to_lowercase();
    let trailing = result
        .trailing
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let searchable = format!("{label} {keywords} {category} {description} {trailing}");
    let has_every_word = |place: &str| text.split_whitespace().all(|word| place.contains(word));
    if !has_every_word(&searchable) {
        return None;
    }
    let score = if label == text {
        1000
    } else if label.starts_with(&text) {
        900
    } else if has_every_word(&label) {
        800
    } else if label.contains(&text) {
        700
    } else if keywords.contains(&text) {
        600
    } else if category.contains(&text) {
        500
    } else if description.contains(&text) {
        400
    } else {
        300
    };
    Some(score + result.rank_boost)
}

pub fn step_palette_selection(
    results: &[PaletteResult],
    selected_id: Option<&str>,
    is_forward: bool,
) -> Option<usize> {
    let count = results.len();
    let selected = results
        .iter()
        .position(|result| Some(result.id.as_str()) == selected_id);
    (1..=count)
        .map(|offset| match (selected, is_forward) {
            (Some(index), true) => (index + offset) % count,
            (None, true) => offset - 1,
            (selected, false) => (selected.unwrap_or(0) + count - offset) % count,
        })
        .find(|index| results[*index].is_enabled)
}

pub fn step_palette_choice(
    count: usize,
    current: Option<usize>,
    is_forward: bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (current, is_forward) {
        (Some(index), true) => (index + 1) % count,
        (None, true) => 0,
        (current, false) => (current.unwrap_or(0) + count - 1) % count,
    })
}

#[cfg(test)]
mod tests {
    use super::super::PaletteTarget;
    use super::*;
    use crate::palette::parse_palette_query;

    fn result(id: &str, kind: PaletteResultKind, label: &str) -> PaletteResult {
        let target = PaletteTarget::Command(id.to_string());
        PaletteResult::new(id.into(), kind, target, label.into(), "Settings".into())
    }

    #[test]
    fn exact_titles_rank_ahead_of_keywords_and_descriptions() {
        let query = parse_palette_query("theme");
        let exact = result("exact", PaletteResultKind::Setting, "Theme");
        let mut keyword = result("keyword", PaletteResultKind::Setting, "Appearance");
        keyword.keywords = vec!["theme".into()];
        let mut described = result("description", PaletteResultKind::Setting, "Colors");
        described.description = Some("Choose a theme".into());
        let rank = |result| rank_palette_result(result, &query);
        assert!(rank(&exact) > rank(&keyword));
        assert!(rank(&keyword) > rank(&described));
        assert!(rank(&described).is_some());
    }

    #[test]
    fn selection_wraps_and_skips_unavailable_results() {
        let first = result("first", PaletteResultKind::Command, "First");
        let mut disabled = result("disabled", PaletteResultKind::Setting, "Unavailable");
        disabled.is_enabled = false;
        let last = result("last", PaletteResultKind::Command, "Last");
        let results = [first, disabled, last];
        let step = |id, is_forward| step_palette_selection(&results, id, is_forward);
        assert_eq!(step(Some("first"), false), Some(2));
        assert_eq!(step(Some("last"), true), Some(0));
        assert_eq!(step(Some("first"), true), Some(2));
        assert_eq!(step(None, true), Some(0));
        assert_eq!(step(None, false), Some(2));
        assert_eq!(step_palette_selection(&results[1..2], None, true), None);
    }

    #[test]
    fn choices_cycle_in_both_directions() {
        assert_eq!(step_palette_choice(3, Some(0), true), Some(1));
        assert_eq!(step_palette_choice(3, Some(0), false), Some(2));
        assert_eq!(step_palette_choice(3, Some(2), true), Some(0));
        assert_eq!(step_palette_choice(0, None, true), None);
    }
}
