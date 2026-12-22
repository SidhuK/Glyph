use std::ops::Range;

use similar::{Algorithm, DiffOp, capture_diff_slices};

struct Hunk<'a> {
    base: Range<usize>,
    lines: &'a [&'a str],
}

impl Hunk<'_> {
    fn is_same(&self, other: &Self) -> bool {
        self.base == other.base && self.lines == other.lines
    }

    fn clashes_with(&self, other: &Self) -> bool {
        let overlap = self.base.start < other.base.end && other.base.start < self.base.end;
        overlap || self.base == other.base
    }
}

fn hunks<'a>(base: &[&str], changed: &'a [&'a str]) -> Vec<Hunk<'a>> {
    capture_diff_slices(Algorithm::Myers, base, changed)
        .into_iter()
        .filter(|op| !matches!(op, DiffOp::Equal { .. }))
        .map(|op| Hunk {
            base: op.old_range(),
            lines: &changed[op.new_range()],
        })
        .collect()
}

pub fn merge(base: &str, ours: &str, theirs: &str) -> Option<String> {
    let [base, ours, theirs] =
        [base, ours, theirs].map(|text| text.split_inclusive('\n').collect::<Vec<_>>());
    let (mut hunks, others) = (hunks(&base, &ours), self::hunks(&base, &theirs));
    for other in others {
        if hunks.iter().any(|hunk| hunk.is_same(&other)) {
            continue;
        }
        if hunks.iter().any(|hunk| hunk.clashes_with(&other)) {
            return None;
        }
        hunks.push(other);
    }
    hunks.sort_by_key(|hunk| (hunk.base.start, hunk.base.end));
    let mut merged = String::new();
    let mut taken = 0;
    for hunk in &hunks {
        merged.extend(base[taken..hunk.base.start].iter().copied());
        merged.extend(hunk.lines.iter().copied());
        taken = hunk.base.end;
    }
    merged.extend(base[taken..].iter().copied());
    Some(merged)
}

#[cfg(test)]
mod tests {
    use super::merge;

    const BASE: &str = "one\r\ntwo\nthree\n\nfour";

    #[test]
    fn changes_to_different_lines_are_both_kept() {
        let ours = BASE.replace("two", "two mine");
        let theirs = BASE.replace("three\n", "three theirs\nadded\n");
        let expected = "one\r\ntwo mine\nthree theirs\nadded\n\nfour";
        assert_eq!(merge(BASE, &ours, &theirs).as_deref(), Some(expected));
        assert_eq!(merge(BASE, &theirs, &ours).as_deref(), Some(expected));
        assert_eq!(merge(BASE, &ours, &ours).as_deref(), Some(ours.as_str()));
    }

    #[test]
    fn changes_to_one_line_are_a_conflict() {
        let ours = BASE.replace("two", "two mine");
        assert_eq!(merge(BASE, &ours, &BASE.replace("two", "2")), None);
        assert_eq!(merge(BASE, &ours, &BASE.replace("two\n", "")), None);
        let ends = [format!("{BASE} a"), format!("{BASE} b")];
        assert_eq!(merge(BASE, &ends[0], &ends[1]), None);
    }
}
