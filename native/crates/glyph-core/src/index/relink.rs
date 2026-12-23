use std::collections::BTreeSet;

use rusqlite::{params, params_from_iter, Connection};

use super::db::resolve_title_to_id;
use super::links::parse_outgoing_links;
use super::relationships::retarget_relationships;
use crate::utils;

const NOTES_PER_QUERY: usize = 500;

fn link_kind_for_id(to_id: &str) -> &'static str {
    match utils::is_markdown_path(to_id.as_ref()) {
        true => "note",
        false => "file",
    }
}

pub(super) fn insert_links(
    conn: &Connection,
    from_id: &str,
    to_ids: impl IntoIterator<Item = String>,
    to_titles: impl IntoIterator<Item = String>,
) -> Result<(), String> {
    let mut found = BTreeSet::<(Option<String>, Option<String>, &'static str)>::new();
    for to_id in to_ids {
        let kind = link_kind_for_id(&to_id);
        found.insert((Some(to_id), None, kind));
    }
    for to_title in to_titles {
        found.insert(match resolve_title_to_id(conn, &to_title)? {
            Some(to_id) => (Some(to_id), None, "note"),
            None => (None, Some(to_title), "wikilink"),
        });
    }
    for (to_id, to_title, kind) in found {
        conn.execute(
            "INSERT OR IGNORE INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, ?, ?)",
            params![from_id, to_id, to_title, kind],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn notes_naming(conn: &Connection, note_id: &str) -> Result<Vec<String>, String> {
    let title = utils::note_title_from_path(note_id);
    conn.prepare(
        "SELECT from_id FROM links WHERE to_id = ?1
         UNION
         SELECT from_id FROM links WHERE to_title = ?2 COLLATE NOCASE
         UNION
         SELECT l.from_id FROM links l JOIN notes n ON n.id = l.to_id
         WHERE n.title = ?2 COLLATE NOCASE",
    )
    .and_then(|mut statement| {
        statement
            .query_map([note_id, &title], |row| row.get(0))?
            .collect()
    })
    .map_err(|e| e.to_string())
}

pub(super) fn relink(conn: &Connection, title: &str, from_ids: &[String]) -> Result<(), String> {
    retarget_relationships(conn, title)?;
    for chunk in from_ids.chunks(NOTES_PER_QUERY) {
        let marks = vec!["?"; chunk.len()].join(",");
        let texts = conn
            .prepare(&format!(
                "SELECT id, body FROM notes_fts WHERE id IN ({marks})"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map(params_from_iter(chunk), |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| e.to_string())?;
        for (from_id, text) in texts {
            conn.execute("DELETE FROM links WHERE from_id = ?", [&from_id])
                .map_err(|e| e.to_string())?;
            let (to_ids, to_titles) = parse_outgoing_links(&from_id, &text);
            insert_links(conn, &from_id, to_ids, to_titles)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{open_db, paths, TempSpace};

    type Row = (String, Option<String>, Option<String>, String);

    fn rows(conn: &Connection) -> Vec<Row> {
        conn.prepare(
            "SELECT from_id, to_id, to_title, kind FROM links
             UNION ALL
             SELECT from_id, to_id, to_title, target_title FROM note_relationships
             ORDER BY 1, 2, 3, 4",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    #[test]
    fn links_are_the_same_as_after_a_rebuild_when_notes_come_and_go() {
        let _guard = paths::test_index_root_lock();
        let space = TempSpace::new();
        let root = space.path();
        paths::init_test_index_root(root.join(".index"));
        let write = |note: &str, text: &str| {
            std::fs::create_dir_all(root.join(note).parent().unwrap()).unwrap();
            std::fs::write(root.join(note), text).unwrap();
            crate::index::index_note(root, note, text).unwrap();
        };
        let linking = "---\nrelated: \"[[plan]]\"\n---\n[[Plan]] and [plan](work/Plan.md)\n";
        write("a.md", linking);
        write("work/Plan.md", "text");
        write("b.md", "[[plan]]\n");
        let compare = |step: &str| {
            let kept = rows(&open_db(root).unwrap());
            crate::index::indexer::rebuild_with_progress(root, |_, _| {}).unwrap();
            assert_eq!(kept, rows(&open_db(root).unwrap()), "{step}");
        };
        let remove = |note: &str| {
            std::fs::remove_file(root.join(note)).unwrap();
            crate::index::remove_note(root, note).unwrap();
        };
        compare("the note was made after the link");
        remove("work/Plan.md");
        compare("the note was removed");
        write("other/Plan.md", "text");
        compare("the note was made again somewhere else");
        write("work/Plan.md", "text");
        compare("two notes have the name");
        remove("other/Plan.md");
        compare("one note has the name again");
    }
}
