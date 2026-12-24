//! Documents of `docs/`, checked against the files that name them: every
//! path `docs/…` written in the repository leads to a file or a folder,
//! every relative link of a document too, and the index `docs/README.md`
//! lists every document.
//!
//! The entries of `docs/CHANGELOG.md` keep the paths of their time: they are
//! left out.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The index of the documents.
const INDEX: &str = "docs/README.md";

/// The changelog, whose entries name the documents by their former paths.
const CHANGELOG: &str = "docs/CHANGELOG.md";

/// Root of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Files of the repository, by their path from the root with `/`: those Git
/// follows, and the new ones it does not ignore.
fn files() -> Vec<String> {
    let output = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root())
        .output()
        .expect("git ls-files");
    assert!(output.status.success(), "git ls-files: {}", output.status);
    String::from_utf8(output.stdout)
        .expect("paths in UTF-8")
        .split_terminator('\0')
        // A file deleted and not staged is still listed.
        .filter(|path| root().join(path).is_file())
        .map(str::to_string)
        .collect()
}

/// Paths `docs/…` of the repository written in a text. One that belongs to a
/// longer path or to a URL (`duckdb.org/docs/…`) is another one's, and one
/// that holds a placeholder (`docs/roadmaps/<SUBJECT>.md`) names no file.
fn cited(text: &str) -> BTreeSet<&str> {
    let in_path = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    text.match_indices("docs/")
        .filter(|(start, _)| !text[..*start].ends_with(in_path))
        .filter_map(|(start, _)| {
            let rest = &text[start..];
            let end = rest.find(|c| !in_path(c)).unwrap_or(rest.len());
            let open = rest[end..].starts_with(['<', '*', '$', '{', '…']);
            (!open).then(|| rest[..end].trim_end_matches(['.', '-']))
        })
        .collect()
}

/// Targets of the relative links of a Markdown text, without their anchor.
fn links(text: &str) -> Vec<&str> {
    text.match_indices("](")
        .filter_map(|(start, _)| {
            let target = text[start + 2..].split([')', '\n']).next()?;
            let path = target.split('#').next()?;
            (!path.is_empty() && !path.contains(':')).then_some(path)
        })
        .collect()
}

#[test]
fn cited_documents_exist() {
    let mut missing = Vec::new();
    for file in files().iter().filter(|file| *file != CHANGELOG) {
        // A binary file names no document.
        let Ok(text) = fs::read_to_string(root().join(file)) else {
            continue;
        };
        for path in cited(&text) {
            if !root().join(path).exists() {
                missing.push(format!("{file}: {path}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "paths of docs/ that lead nowhere:\n{}",
        missing.join("\n")
    );
}

#[test]
fn links_of_the_documents_lead_somewhere() {
    let mut broken = Vec::new();
    for file in files() {
        if !file.starts_with("docs/") || !file.ends_with(".md") {
            continue;
        }
        let path = root().join(&file);
        let folder = path.parent().expect("folder of a document");
        let text = fs::read_to_string(&path).expect("document in UTF-8");
        for link in links(&text) {
            if !folder.join(link).exists() {
                broken.push(format!("{file}: {link}"));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "links that lead nowhere:\n{}",
        broken.join("\n")
    );
}

#[test]
fn index_lists_every_document() {
    let index = fs::read_to_string(root().join(INDEX)).expect("index of the documents");
    let listed: BTreeSet<&str> = links(&index).into_iter().collect();
    let forgotten: Vec<String> = files()
        .into_iter()
        .filter(|file| file.ends_with(".md") && file != INDEX)
        .filter(|file| {
            file.strip_prefix("docs/")
                .is_some_and(|path| !listed.contains(path))
        })
        .collect();
    assert!(
        forgotten.is_empty(),
        "documents missing from {INDEX}:\n{}",
        forgotten.join("\n")
    );
}

#[test]
fn cited_reads_the_paths_of_the_repository_only() {
    let text = "see `docs/guides/DEVELOPER.md`, docs/ideas/, ../../docs/A.md, \
                https://duckdb.org/docs/sql and docs/roadmaps/<SUBJECT>.md, docs/CHANGELOG.md.";
    assert_eq!(
        cited(text),
        BTreeSet::from([
            "docs/CHANGELOG.md",
            "docs/guides/DEVELOPER.md",
            "docs/ideas/"
        ])
    );
}
