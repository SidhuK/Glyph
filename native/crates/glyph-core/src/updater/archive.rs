use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::EntryType;

pub(super) const LARGEST_DOWNLOAD: usize = 512 * 1024 * 1024;
const LARGEST_APP: u64 = 2 * 1024 * 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn path_inside_app(path: &Path) -> io::Result<PathBuf> {
    let inside: PathBuf = path.components().skip(1).collect();
    let is_contained = inside
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if is_contained {
        Ok(inside)
    } else {
        Err(invalid("the update has a file outside the app"))
    }
}

fn stays_inside(link: &Path, target: &Path) -> bool {
    let mut depth = link.components().count().saturating_sub(1);
    for part in target.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir if depth > 0 => depth -= 1,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

fn passes_through_a_link(app: &Path, inside: &Path) -> bool {
    let parents = inside.ancestors().skip(1);
    parents
        .filter(|parent| !parent.as_os_str().is_empty())
        .any(|parent| {
            app.join(parent)
                .symlink_metadata()
                .is_ok_and(|found| found.is_symlink())
        })
}

pub(super) fn extract_app(archive: &[u8], destination: &Path) -> io::Result<()> {
    extract_at_most(LARGEST_APP, archive, destination)
}

fn extract_at_most(largest: u64, archive: &[u8], destination: &Path) -> io::Result<()> {
    std::fs::create_dir_all(destination)?;
    let mut unpacked = GzDecoder::new(archive).take(largest);
    let mut archive = tar::Archive::new(&mut unpacked);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let inside = path_inside_app(&entry.path()?)?;
        let is_allowed = match entry.header().entry_type() {
            EntryType::Regular | EntryType::Directory => true,
            EntryType::Symlink => entry
                .link_name()?
                .is_some_and(|target| stays_inside(&inside, &target)),
            _ => false,
        };
        if !is_allowed || passes_through_a_link(destination, &inside) {
            return Err(invalid("the update has a link that leads outside the app"));
        }
        let path = destination.join(inside);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        entry.unpack(&path)?;
    }
    if unpacked.limit() == 0 {
        return Err(invalid("the update is too large"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::TempSpace;

    enum Entry {
        File(&'static str, &'static str),
        Link(&'static str, &'static str),
        HardLink(&'static str, &'static str),
    }

    fn archive(entries: &[Entry]) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut archive = tar::Builder::new(encoder);
        for entry in entries {
            let mut header = tar::Header::new_gnu();
            header.set_mode(0o755);
            header.set_size(0);
            let (path, text) = match entry {
                Entry::File(path, text) => (path, *text),
                Entry::Link(path, target) | Entry::HardLink(path, target) => {
                    let is_link = matches!(entry, Entry::Link(..));
                    header.set_entry_type(match is_link {
                        true => EntryType::Symlink,
                        false => EntryType::Link,
                    });
                    header.set_link_name(target).unwrap();
                    (path, "")
                }
            };
            header.set_size(text.len() as u64);
            archive
                .append_data(&mut header, path, text.as_bytes())
                .unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    fn unpacked(entries: &[Entry]) -> io::Result<TempSpace> {
        let space = TempSpace::new();
        extract_app(&archive(entries), &space.path().join("new.app"))?;
        Ok(space)
    }

    #[test]
    fn links_inside_the_app_are_kept_and_others_refused() {
        use Entry::{File, HardLink, Link};
        let framework = unpacked(&[
            File("G.app/F/Versions/A/F", "code"),
            Link("G.app/F/Versions/Current", "A"),
            Link("G.app/F/F", "Versions/Current/F"),
        ]);
        let framework = framework.unwrap();
        let code = std::fs::read_to_string(framework.path().join("new.app/F/F"));
        assert_eq!(code.unwrap(), "code");
        let hostile = [
            vec![Link("G.app/a", "/etc")],
            vec![Link("G.app/a", "../other.app")],
            vec![Link("G.app/a/b", "../../x")],
            vec![HardLink("G.app/a", "/etc/hosts")],
            vec![
                Link("G.app/a/b/c", "../.."),
                Link("G.app/a/b/c/d", "../../.."),
            ],
            vec![
                File("G.app/a/x", ""),
                Link("G.app/b", "a"),
                File("G.app/b/y", ""),
            ],
        ];
        for entries in hostile {
            assert!(unpacked(&entries).is_err());
        }
    }

    #[test]
    fn an_app_that_is_too_large_is_refused() {
        let space = TempSpace::new();
        let files = archive(&[
            Entry::File("G.app/a", "0123456789"),
            Entry::File("G.app/b", ""),
        ]);
        let into = |largest, name| extract_at_most(largest, &files, &space.path().join(name));
        assert!(into(100, "small").is_err());
        assert!(into(1200, "smaller").is_err());
        assert!(into(1 << 20, "large").is_ok());
    }
}
