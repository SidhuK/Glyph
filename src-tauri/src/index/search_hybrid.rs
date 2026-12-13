use std::collections::HashMap;

use rusqlite::Connection;

use super::types::SearchResult;

const CANDIDATE_LIMIT: i64 = 300;

fn tokenize_query(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .map(str::trim)
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_lowercase())
        .collect()
}

fn ascii_trigrams_sorted(s: &str) -> Vec<u32> {
    let bytes = s.as_bytes();
    if bytes.len() < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(bytes.len() - 2);
    for w in bytes.windows(3) {
        out.push(((w[0] as u32) << 16) | ((w[1] as u32) << 8) | (w[2] as u32));
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn trigrams_sorted(s: &str) -> Vec<[char; 3]> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(chars.len() - 2);
    for w in chars.windows(3) {
        out.push([w[0], w[1], w[2]]);
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn sorted_intersection_count<T: Ord>(a: &[T], b: &[T]) -> usize {
    let (mut i, mut j, mut inter) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                inter += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    inter
}

enum QueryTrigrams {
    Ascii(Vec<u32>),
    Unicode(Vec<[char; 3]>),
}

impl QueryTrigrams {
    fn new(query_lc: &str) -> Self {
        if query_lc.is_ascii() {
            Self::Ascii(ascii_trigrams_sorted(query_lc))
        } else {
            Self::Unicode(trigrams_sorted(query_lc))
        }
    }

    fn jaccard(&self, text_lc: &str) -> f64 {
        match self {
            Self::Ascii(qa) if text_lc.is_ascii() => {
                if qa.is_empty() {
                    return 0.0;
                }
                let tb = ascii_trigrams_sorted(text_lc);
                if tb.is_empty() {
                    return 0.0;
                }
                let inter = sorted_intersection_count(qa, &tb) as f64;
                let union = (qa.len() + tb.len()) as f64 - inter;
                if union <= 0.0 { 0.0 } else { inter / union }
            }
            Self::Ascii(qa) => {
                if qa.is_empty() {
                    return 0.0;
                }
                let qu: Vec<[char; 3]> = qa
                    .iter()
                    .map(|&v| [((v >> 16) & 0xff) as u8 as char, ((v >> 8) & 0xff) as u8 as char, (v & 0xff) as u8 as char])
                    .collect();
                let tb = trigrams_sorted(text_lc);
                if tb.is_empty() {
                    return 0.0;
                }
                let inter = sorted_intersection_count(&qu, &tb) as f64;
                let union = (qu.len() + tb.len()) as f64 - inter;
                if union <= 0.0 { 0.0 } else { inter / union }
            }
            Self::Unicode(qu) => {
                if qu.is_empty() {
                    return 0.0;
                }
                let tb = trigrams_sorted(text_lc);
                if tb.is_empty() {
                    return 0.0;
                }
                let inter = sorted_intersection_count(qu, &tb) as f64;
                let union = (qu.len() + tb.len()) as f64 - inter;
                if union <= 0.0 { 0.0 } else { inter / union }
            }
        }
    }
}

fn semantic_score(
    query_lc: &str,
    query_trigrams: &QueryTrigrams,
    terms: &[String],
    title: &str,
    preview: &str,
) -> f64 {
    let title_lc = title.to_lowercase();
    let preview_lc = preview.to_lowercase();
    let mut text = String::with_capacity(title_lc.len() + 1 + preview_lc.len());
    text.push_str(&title_lc);
    text.push(' ');
    text.push_str(&preview_lc);

    let mut matched = 0usize;
    for t in terms {
        if text.contains(t) {
            matched += 1;
        }
    }
    let overlap = if terms.is_empty() {
        0.0
    } else {
        matched as f64 / terms.len() as f64
    };

    let tri = query_trigrams.jaccard(&text);
    let phrase_bonus = if text.contains(query_lc) { 0.2 } else { 0.0 };
    let title_bonus = if title_lc.contains(query_lc) {
        0.1
    } else {
        0.0
    };

    (0.6 * overlap) + (0.4 * tri) + phrase_bonus + title_bonus
}

fn keyword_search(
    conn: &Connection,
    query: &str,
    tags: &[String],
    include_archived: bool,
    limit: i64,
) -> Result<Vec<SearchResult>, String> {
    let mut sql = String::from(
        "SELECT notes_fts.id, notes_fts.title,
                snippet(notes_fts, 2, '⟦', '⟧', '…', 10) AS snip,
                bm25(notes_fts) AS score
         FROM notes_fts ",
    );
    for i in 0..tags.len() {
        sql.push_str(&format!(
            "JOIN tags t{idx} ON t{idx}.note_id = notes_fts.id AND t{idx}.tag = ? ",
            idx = i
        ));
    }
    sql.push_str("WHERE notes_fts MATCH ? ");
    if !include_archived {
        sql.push_str(&format!(
            "AND notes_fts.id NOT IN ({}) ",
            crate::notes::archive::ARCHIVED_NOTE_IDS
        ));
    }
    sql.push_str("ORDER BY score LIMIT ?");

    let mut stmt = conn.prepare_cached(&sql).map_err(|e| e.to_string())?;
    let mut params: Vec<rusqlite::types::Value> = tags
        .iter()
        .map(|t| rusqlite::types::Value::from(t.clone()))
        .collect();
    params.push(rusqlite::types::Value::from(query.to_string()));
    params.push(rusqlite::types::Value::from(limit));

    let mut rows = stmt
        .query(rusqlite::params_from_iter(params.iter()))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        out.push(SearchResult {
            id: row.get(0).map_err(|e| e.to_string())?,
            title: row.get(1).map_err(|e| e.to_string())?,
            snippet: row.get(2).map_err(|e| e.to_string())?,
            score: row.get(3).map_err(|e| e.to_string())?,
            match_index: None,
            match_query: None,
            line: None,
        });
    }
    Ok(out)
}

fn semantic_candidates(
    conn: &Connection,
    terms: &[String],
    tags: &[String],
    include_archived: bool,
) -> Result<Vec<(String, String, String)>, String> {
    let mut sql = String::from("SELECT n.id, n.title, n.preview FROM notes n ");
    for i in 0..tags.len() {
        sql.push_str(&format!(
            "JOIN tags t{idx} ON t{idx}.note_id = n.id AND t{idx}.tag = ? ",
            idx = i
        ));
    }
    sql.push_str("WHERE 1=1 ");
    if !include_archived {
        sql.push_str(&format!("AND {} ", crate::notes::archive::ACTIVE_NOTES));
    }
    if !terms.is_empty() {
        sql.push_str("AND (");
        for (i, _) in terms.iter().enumerate() {
            if i > 0 {
                sql.push_str(" OR ");
            }
            sql.push_str("lower(n.title) LIKE ? OR lower(n.preview) LIKE ?");
        }
        sql.push_str(") ");
    }
    sql.push_str("ORDER BY n.updated DESC LIMIT ?");

    let mut stmt = conn.prepare_cached(&sql).map_err(|e| e.to_string())?;
    let mut params: Vec<rusqlite::types::Value> = tags
        .iter()
        .map(|t| rusqlite::types::Value::from(t.clone()))
        .collect();
    for t in terms {
        let like = format!("%{t}%");
        params.push(rusqlite::types::Value::from(like.clone()));
        params.push(rusqlite::types::Value::from(like));
    }
    params.push(rusqlite::types::Value::from(CANDIDATE_LIMIT));

    let mut rows = stmt
        .query(rusqlite::params_from_iter(params.iter()))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        out.push((
            row.get(0).map_err(|e| e.to_string())?,
            row.get(1).map_err(|e| e.to_string())?,
            row.get(2).map_err(|e| e.to_string())?,
        ));
    }
    Ok(out)
}

fn fts_prefix_candidates(
    conn: &Connection,
    terms: &[String],
    tags: &[String],
    include_archived: bool,
) -> Result<Vec<(String, String, String)>, String> {
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let fts_query = terms
        .iter()
        .map(|t| format!("{t}*"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let mut sql = String::from(
        "SELECT n.id, n.title, n.preview
         FROM notes_fts
         JOIN notes n ON n.id = notes_fts.id ",
    );
    for i in 0..tags.len() {
        sql.push_str(&format!(
            "JOIN tags t{idx} ON t{idx}.note_id = n.id AND t{idx}.tag = ? ",
            idx = i
        ));
    }
    sql.push_str("WHERE notes_fts MATCH ? ");
    if !include_archived {
        sql.push_str(&format!("AND {} ", crate::notes::archive::ACTIVE_NOTES));
    }
    sql.push_str("ORDER BY bm25(notes_fts) LIMIT ?");

    let mut stmt = conn.prepare_cached(&sql).map_err(|e| e.to_string())?;
    let mut params: Vec<rusqlite::types::Value> = tags
        .iter()
        .map(|t| rusqlite::types::Value::from(t.clone()))
        .collect();
    params.push(rusqlite::types::Value::from(fts_query));
    params.push(rusqlite::types::Value::from(CANDIDATE_LIMIT));

    let mut rows = stmt
        .query(rusqlite::params_from_iter(params.iter()))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        out.push((
            row.get(0).map_err(|e| e.to_string())?,
            row.get(1).map_err(|e| e.to_string())?,
            row.get(2).map_err(|e| e.to_string())?,
        ));
    }
    Ok(out)
}

pub fn hybrid_search(
    conn: &Connection,
    query: &str,
    tags: &[String],
    include_archived: bool,
    limit: i64,
) -> Result<Vec<SearchResult>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let q_lc = q.to_lowercase();
    let query_trigrams = QueryTrigrams::new(&q_lc);
    let terms = tokenize_query(&q_lc);

    let keyword =
        keyword_search(conn, q, tags, include_archived, limit.max(50)).unwrap_or_default();

    let mut ranked: HashMap<String, SearchResult> = HashMap::with_capacity(keyword.len() + 64);
    let keyword_len = keyword.len().max(1) as f64;
    let need_extra_candidates = keyword.len() < limit.max(1) as usize;

    for (idx, r) in keyword.into_iter().enumerate() {
        let rank_score = 1.0 - (idx as f64 / keyword_len);
        let sem = semantic_score(&q_lc, &query_trigrams, &terms, &r.title, &r.snippet);
        ranked.insert(
            r.id.clone(),
            SearchResult {
                score: 0.7 * rank_score + 0.5 * sem,
                ..r
            },
        );
    }

    if need_extra_candidates {
        let target_count = limit.max(1) as usize;
        if !terms.is_empty() {
            let fts_candidates =
                fts_prefix_candidates(conn, &terms, tags, include_archived).unwrap_or_default();
            for (id, title, preview) in fts_candidates {
                if ranked.contains_key(&id) {
                    continue;
                }
                let sem = semantic_score(&q_lc, &query_trigrams, &terms, &title, &preview);
                if sem <= 0.0 {
                    continue;
                }
                ranked.insert(
                    id.clone(),
                    SearchResult {
                        id,
                        title,
                        snippet: preview,
                        score: 0.5 * sem,
                        match_index: None,
                        match_query: None,
                        line: None,
                    },
                );
            }
        }

        if ranked.len() < target_count {
            let candidates = semantic_candidates(conn, &terms, tags, include_archived)?;
            for (id, title, preview) in candidates {
                if ranked.contains_key(&id) {
                    continue;
                }
                let sem = semantic_score(&q_lc, &query_trigrams, &terms, &title, &preview);
                if sem <= 0.0 {
                    continue;
                }
                ranked.insert(
                    id.clone(),
                    SearchResult {
                        id,
                        title,
                        snippet: preview,
                        score: 0.5 * sem,
                        match_index: None,
                        match_query: None,
                        line: None,
                    },
                );
            }
        }
    }

    let mut out: Vec<SearchResult> = ranked.into_values().collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(limit.max(1) as usize);
    Ok(out)
}
