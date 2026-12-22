use std::cmp::Ordering;

use glyph_core::{api::TagCount, text_order::compare_natural};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRow {
    pub tag: String,
    pub label: String,
    pub count: u32,
    pub depth: u32,
}

#[derive(Default)]
struct Branch<'a> {
    tag: Option<&'a TagCount>,
    children: Vec<Branch<'a>>,
}

fn is_inside(tag: &str, ancestor: &str) -> bool {
    tag.strip_prefix(ancestor)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn by_use(left: &TagCount, right: &TagCount) -> Ordering {
    right
        .total_count
        .cmp(&left.total_count)
        .then_with(|| compare_natural(&left.tag, &right.tag))
}

impl<'a> Branch<'a> {
    fn insert(&mut self, tag: &'a TagCount) {
        let parent = self.children.iter_mut().find(|child| {
            child
                .tag
                .is_some_and(|known| is_inside(&tag.tag, &known.tag))
        });
        match parent {
            Some(parent) => parent.insert(tag),
            None => self.children.push(Branch {
                tag: Some(tag),
                children: Vec::new(),
            }),
        }
    }

    fn collect(mut self, rows: &mut Vec<TagRow>) {
        if let Some(tag) = self.tag {
            rows.push(TagRow {
                label: tag.tag.rsplit('/').next().unwrap_or(&tag.tag).to_owned(),
                tag: tag.tag.clone(),
                count: tag.total_count,
                depth: tag.depth,
            });
        }
        self.children
            .sort_by(|left, right| match (left.tag, right.tag) {
                (Some(left), Some(right)) => by_use(left, right),
                _ => Ordering::Equal,
            });
        for child in self.children {
            child.collect(rows);
        }
    }
}

pub fn tag_rows(tags: &[TagCount]) -> Vec<TagRow> {
    let mut ordered: Vec<&TagCount> = tags.iter().collect();
    ordered.sort_by_key(|tag| tag.tag.matches('/').count());
    let mut root = Branch::default();
    for tag in ordered {
        root.insert(tag);
    }
    let mut rows = Vec::with_capacity(tags.len());
    root.collect(&mut rows);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str, total_count: u32) -> TagCount {
        TagCount {
            tag: name.into(),
            direct_count: total_count,
            total_count,
            depth: name.matches('/').count() as u32,
            is_explicit: true,
        }
    }

    #[test]
    fn nested_tags_follow_their_parent() {
        let rows = tag_rows(&[
            tag("work/plans", 2),
            tag("home", 3),
            tag("work", 5),
            tag("work/ideas", 4),
            tag("art", 3),
        ]);
        let names: Vec<_> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(names, ["work", "work/ideas", "work/plans", "art", "home"]);
        assert_eq!(rows[1].label, "ideas");
        assert_eq!(rows[1].depth, 1);
    }
}
