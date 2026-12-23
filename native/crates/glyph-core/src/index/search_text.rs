use rusqlite::{params, Connection};

use crate::utils::note_title_from_path;

fn title_query(note_id: &str) -> String {
    let title = note_title_from_path(note_id).replace('"', "\"\"");
    format!("title : \"{title}\"")
}

pub(super) fn delete_search_text(conn: &Connection, note_id: &str) -> rusqlite::Result<usize> {
    let found = conn.execute(
        "DELETE FROM notes_fts WHERE rowid IN
         (SELECT rowid FROM notes_fts WHERE notes_fts MATCH ? AND id = ?)",
        params![title_query(note_id), note_id],
    )?;
    if found > 0 {
        return Ok(found);
    }
    conn.execute("DELETE FROM notes_fts WHERE id = ?", [note_id])
}

#[cfg(test)]
mod tests {
    use rusqlite::{params, Connection};

    use super::delete_search_text;
    use crate::{index::schema::ensure_schema, utils::note_title_from_path};

    fn indexed(notes: &[&str]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        for note in notes {
            conn.execute(
                "INSERT INTO notes_fts(id, title, body) VALUES(?, ?, 'text')",
                params![note, note_title_from_path(note)],
            )
            .unwrap();
        }
        conn
    }

    fn left(conn: &Connection) -> Vec<String> {
        let mut statement = conn
            .prepare("SELECT id FROM notes_fts ORDER BY id")
            .unwrap();
        let ids = statement.query_map([], |row| row.get(0)).unwrap();
        ids.map(Result::unwrap).collect()
    }

    #[test]
    fn only_the_named_note_loses_its_text() {
        let notes = [
            "Plan.md",
            "Work/Plan.md",
            "Work/Plan for \"May\" AND (June).md",
            "Work/….md",
            "計画.md",
        ];
        for note in notes {
            let conn = indexed(&notes);
            assert_eq!(delete_search_text(&conn, note).unwrap(), 1, "{note}");
            let mut others: Vec<_> = notes.iter().filter(|other| **other != note).collect();
            others.sort();
            assert_eq!(left(&conn).iter().collect::<Vec<_>>(), others, "{note}");
        }
    }

    #[test]
    fn a_text_kept_under_another_title_is_still_deleted() {
        let conn = indexed(&[]);
        conn.execute(
            "INSERT INTO notes_fts(id, title, body) VALUES('Plan.md', 'Old', 'text')",
            [],
        )
        .unwrap();
        assert_eq!(delete_search_text(&conn, "Plan.md").unwrap(), 1);
        assert!(left(&conn).is_empty());
    }
}
