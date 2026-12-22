use std::{collections::HashMap, sync::Arc};

use glyph_core::api::{DatabaseColumn, DatabaseRow};

pub fn unique_values(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty() && seen.insert(value.to_lowercase()))
        .collect()
}

pub fn column_values(rows: &[Arc<DatabaseRow>], column: &DatabaseColumn) -> Vec<String> {
    let mut counts: HashMap<String, (String, usize)> = HashMap::new();
    for row in rows {
        let value = column.cell_value(row);
        let text = value.value_text.into_iter();
        for entry in text.chain(value.value_list) {
            let entry = entry.trim();
            if !entry.is_empty() {
                let count = counts
                    .entry(entry.to_lowercase())
                    .or_insert_with(|| (entry.to_owned(), 0));
                count.1 += 1;
            }
        }
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by(|(left, (_, fewer)), (right, (_, more))| {
        more.cmp(fewer).then_with(|| left.cmp(right))
    });
    counts.into_iter().map(|(_, (value, _))| value).collect()
}

pub fn matching(values: Vec<String>, taken: &[String], query: &str, limit: usize) -> Vec<String> {
    let query = query.trim().to_lowercase();
    let taken: Vec<_> = taken
        .iter()
        .map(|value| value.trim().to_lowercase())
        .collect();
    let is_offered = |value: &String| {
        let value = value.to_lowercase();
        value.contains(&query) && !taken.contains(&value)
    };
    values.into_iter().filter(is_offered).take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::testing::{column, row};

    #[test]
    fn common_values_come_first_whatever_their_case() {
        let rows = [
            row("a.md", &[("owner", "Rui")]),
            row("b.md", &[("owner", "Ana")]),
            row("c.md", &[("owner", "ana ")]),
            row("d.md", &[("owner", " ")]),
        ];
        assert_eq!(
            column_values(&rows, &column("owner", "text")),
            ["Ana", "Rui"]
        );
    }

    #[test]
    fn taken_values_are_not_offered_again() {
        let values = ["Ana", "Rui", "Anton"].map(str::to_owned).to_vec();
        let taken = ["ana".to_owned()];
        assert_eq!(matching(values.clone(), &taken, "an", 8), ["Anton"]);
        assert_eq!(matching(values, &[], "", 2), ["Ana", "Rui"]);
    }
}
