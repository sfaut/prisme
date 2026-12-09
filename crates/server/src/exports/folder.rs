//! Exports folder: the names of its files, their reading against the table
//! of the exports, the lines of a file written after a given size, and the
//! name offered on download.
//!
//! Prisme names its files `<id>-<instant in ms>.csv`. Only the files with a
//! name of this form are its own: the other files of the folder are never
//! listed nor deleted.

use std::collections::{HashMap, HashSet};
use std::io::{self, Seek, SeekFrom};
use std::path::Path;
use std::time::SystemTime;

use super::csv;

/// Extension of the files.
const EXTENSION: &str = ".csv";

/// Name of the file of export `id`, created at instant `millis` (ms since
/// the Unix epoch): two exports never share a file.
pub(super) fn file_name(id: i64, millis: u128) -> String {
    format!("{id}-{millis}{EXTENSION}")
}

/// Is `name` the name of a file of Prisme?
fn is_export_file(name: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    name.strip_suffix(EXTENSION)
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(id, instant)| digits(id) && digits(instant))
}

/// Files of Prisme in `folder`, with their size in bytes. A folder not
/// created yet holds none.
pub(super) fn scan(folder: &Path) -> io::Result<HashMap<String, u64>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let mut files = HashMap::new();
    for entry in entries {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if let Some(name) = entry.file_name().to_str()
            && metadata.is_file()
            && is_export_file(name)
        {
            files.insert(name.to_string(), metadata.len());
        }
    }
    Ok(files)
}

/// Deletes file `file` of `folder`. A file already gone is not an error.
pub(super) fn remove(folder: &Path, file: &str) -> io::Result<()> {
    match std::fs::remove_file(folder.join(file)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Deletes the files of Prisme of `folder` that are not in `referenced`.
/// Goes on after a failure, and returns the first one.
pub(super) fn remove_orphans(folder: &Path, referenced: &HashSet<String>) -> io::Result<()> {
    let mut failure = None;
    for file in scan(folder)?.into_keys() {
        if !referenced.contains(&file)
            && let Err(error) = remove(folder, &file)
        {
            failure.get_or_insert(error);
        }
    }
    failure.map_or(Ok(()), Err)
}

/// End of a file, beyond a size known to end a line.
#[derive(Debug)]
pub(super) struct Tail {
    /// Lines that end beyond that size.
    pub lines: u64,
    /// Size of the file, in bytes.
    pub size: u64,
    /// Instant of the last write to the file.
    pub modified: SystemTime,
}

/// Reads file `path` beyond its first `offset` bytes, which end a line (or
/// are 0): the lines that end there, its size and the instant of its last
/// write.
pub(super) fn tail(path: &Path, offset: u64) -> io::Result<Tail> {
    let mut file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    file.seek(SeekFrom::Start(offset))?;
    Ok(Tail {
        lines: csv::count_lines(file)?,
        size: metadata.len(),
        modified: metadata.modified()?,
    })
}

/// Value of the `Content-Disposition` header that offers to save the file as
/// `name` (RFC 6266): the name in UTF-8, percent-encoded, and an ASCII
/// version for the clients that do not read it.
pub(super) fn content_disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|character| match character {
            ' '..='~' if character != '"' && character != '\\' => character,
            _ => '_',
        })
        .collect();
    let mut encoded = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own_files() {
        assert!(is_export_file(&file_name(12, 1_792_500_000_000)));
        for name in [
            "notes.txt",
            "12.csv",
            "-1.csv",
            "a-1.csv",
            "12-1.csv.tmp",
            "12-.csv",
        ] {
            assert!(!is_export_file(name), "{name}");
        }
    }

    #[test]
    fn reads_and_cleans_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        assert!(scan(&folder.path().join("absent")).unwrap().is_empty());
        for (name, content) in [("1-10.csv", "a"), ("2-20.csv", "bc"), ("notes.txt", "d")] {
            std::fs::write(folder.path().join(name), content).unwrap();
        }
        let files = scan(folder.path()).unwrap();
        assert_eq!(
            files,
            HashMap::from([("1-10.csv".into(), 1), ("2-20.csv".into(), 2)])
        );

        remove_orphans(folder.path(), &HashSet::from(["1-10.csv".to_string()])).unwrap();
        assert!(folder.path().join("1-10.csv").exists());
        assert!(!folder.path().join("2-20.csv").exists());
        assert!(folder.path().join("notes.txt").exists());

        remove(folder.path(), "1-10.csv").unwrap();
        remove(folder.path(), "1-10.csv").unwrap();
        assert!(scan(folder.path()).unwrap().is_empty());
    }

    #[test]
    fn reads_the_end_of_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("1-10.csv");
        std::fs::write(&path, "a\r\n\"b\r\nc\"\r\nd").unwrap();
        let tail = tail(&path, 3).unwrap();
        // The quoted line break is in a field, the last line is cut short.
        assert_eq!((tail.lines, tail.size), (1, 12));
        assert_eq!(
            tail.modified,
            std::fs::metadata(&path).unwrap().modified().unwrap()
        );
        // Beyond the end of the file: nothing.
        assert_eq!(super::tail(&path, 20).unwrap().lines, 0);
    }

    #[test]
    fn offers_the_name_in_utf_8() {
        assert_eq!(
            content_disposition("requête 1 \"a\".csv"),
            "attachment; filename=\"requ_te 1 _a_.csv\"; \
             filename*=UTF-8''requ%C3%AAte%201%20%22a%22.csv"
        );
    }
}
