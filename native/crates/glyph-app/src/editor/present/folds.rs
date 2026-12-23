use std::collections::{HashMap, HashSet};

use markraft_core::{
    kind::DocTypes,
    projection::{Line, Projection},
};

use super::{
    blocks::{BlockKind, kind_of},
    facts::code_language,
    html::{Details, HtmlBlock, classify},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub before: usize,
    pub line: usize,
    pub level: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub key: String,
    pub before: usize,
    pub line: usize,
    pub first: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disclosure {
    pub details: Details,
    pub line: usize,
    pub close: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub sections: Vec<Section>,
    pub branches: Vec<Branch>,
    pub disclosures: Vec<Disclosure>,
    pub html: HashMap<usize, HtmlBlock>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folded {
    pub headings: HashSet<usize>,
    pub branches: HashSet<usize>,
    pub previewed: HashSet<usize>,
}

fn sections(projection: &Projection, types: &DocTypes) -> Vec<Section> {
    let mut found: Vec<Section> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let lines = projection.lines();
    for (index, line) in lines.iter().enumerate() {
        let Some(level) = types.heading_level(line).map(usize::from) else {
            continue;
        };
        while let Some(last) = open.last().copied()
            && found[last].level >= level
        {
            found[last].end = index;
            open.pop();
        }
        open.push(found.len());
        found.push(Section {
            before: line.from() - 1,
            line: index,
            level,
            end: lines.len(),
        });
    }
    found
}

fn branches(projection: &Projection, types: &DocTypes) -> Vec<Branch> {
    let mut found: Vec<Branch> = Vec::new();
    let mut known: HashMap<usize, usize> = HashMap::new();
    for (index, line) in projection.lines().iter().enumerate() {
        let ancestors = line.ancestors();
        for depth in 1..ancestors.len() {
            if !kind_of(types, &ancestors[depth]).is_list() {
                continue;
            }
            let item = kind_of(types, &ancestors[depth - 1]);
            if !item.is_item() {
                continue;
            }
            let before = line.ancestor_before(depth - 1);
            if let Some(branch) = known.get(&before) {
                found[*branch].end = index + 1;
                continue;
            }
            let path: Vec<String> = ancestors[..depth]
                .iter()
                .map(|ancestor| ancestor.index.to_string())
                .collect();
            let name = match item {
                BlockKind::Task(_) => "taskItem",
                _ => "listItem",
            };
            known.insert(before, found.len());
            found.push(Branch {
                key: format!("{name}:{}", path.join(".")),
                before,
                line: projection
                    .lines()
                    .partition_point(|line| line.from() <= before),
                first: index,
                end: index + 1,
            });
        }
    }
    found
}

impl Outline {
    pub fn of(projection: &Projection, types: &DocTypes) -> Self {
        let mut html = HashMap::new();
        let mut disclosures: Vec<Disclosure> = Vec::new();
        let mut open: Vec<(usize, Details)> = Vec::new();
        for (index, line) in projection.lines().iter().enumerate() {
            if !types.is_raw_block(line) {
                continue;
            }
            let block = classify(projection.line_text(index).unwrap_or_default());
            match &block {
                HtmlBlock::DetailsOpen(details) => open.push((index, details.clone())),
                HtmlBlock::DetailsClose => {
                    if let Some((line, details)) = open.pop() {
                        disclosures.push(Disclosure {
                            details,
                            line,
                            close: index,
                        });
                    }
                }
                _ => {}
            }
            html.insert(index, block);
        }
        disclosures.sort_by_key(|disclosure| disclosure.line);
        Self {
            sections: sections(projection, types),
            branches: branches(projection, types),
            disclosures,
            html,
        }
    }

    pub fn hidden(&self, lines: usize, folded: &Folded) -> Vec<bool> {
        let mut hidden = vec![false; lines];
        let mut hide = |from: usize, to: usize| hidden[from..to.min(lines)].fill(true);
        for section in &self.sections {
            if folded.headings.contains(&section.before) {
                hide(section.line + 1, section.end);
            }
        }
        for branch in &self.branches {
            if folded.branches.contains(&branch.before) {
                hide(branch.first, branch.end);
            }
        }
        for disclosure in &self.disclosures {
            if !disclosure.details.open {
                hide(disclosure.line + 1, disclosure.close + 1);
            }
        }
        hidden
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shift {
    from: usize,
    old_to: usize,
    new_to: usize,
}

impl Shift {
    fn between(old: &Projection, new: &Projection) -> Self {
        let (before, after) = (old.lines(), new.lines());
        let same = |(a, b): &(&Line, &Line)| a.same_but_counted(b);
        let start = before.iter().zip(after).take_while(same).count();
        let room = before.len().min(after.len()) - start;
        let tail = before.iter().rev().zip(after.iter().rev());
        let end = tail.take(room).take_while(same).count();
        let position = |projection: &Projection, line: usize| {
            projection
                .line(line)
                .map_or(projection.doc_size(), |line| line.from())
        };
        Self {
            from: position(old, start),
            old_to: position(old, before.len() - end),
            new_to: position(new, after.len() - end),
        }
    }

    fn map(self, position: usize) -> usize {
        if position + 1 >= self.old_to && self.old_to > self.from {
            position + self.new_to - self.old_to
        } else {
            position
        }
    }
}

impl Folded {
    pub fn is_empty(&self) -> bool {
        self.headings.is_empty() && self.branches.is_empty() && self.previewed.is_empty()
    }

    pub fn follow(&mut self, old: &Projection, new: &Projection, outline: &Outline) {
        if self.is_empty() {
            return;
        }
        let shift = Shift::between(old, new);
        let headings: HashSet<usize> = outline.sections.iter().map(|part| part.before).collect();
        let branches: HashSet<usize> = outline.branches.iter().map(|part| part.before).collect();
        let moved = |held: &HashSet<usize>, known: &HashSet<usize>| {
            held.iter()
                .map(|position| shift.map(*position))
                .filter(|position| known.contains(position))
                .collect()
        };
        self.headings = moved(&self.headings, &headings);
        self.branches = moved(&self.branches, &branches);
        if !self.previewed.is_empty() {
            let code = new
                .lines()
                .iter()
                .filter(|line| code_language(line).is_some());
            let code: HashSet<usize> = code.map(|line| line.from() - 1).collect();
            self.previewed = moved(&self.previewed, &code);
        }
    }
}
