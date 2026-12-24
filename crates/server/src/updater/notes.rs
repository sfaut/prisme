//! Release notes: the Markdown of a release or of `docs/CHANGELOG.md`,
//! rendered as HTML on the server, the breaking changes it announces and the
//! changelog split by version (`docs/roadmaps/UPDATE.md`, decisions 7 to 9).
//!
//! The rendering is that of the crate `markdown` with its default options:
//! raw HTML of the text is escaped and the links of a dangerous protocol
//! (`javascript:`) are written without their target. The interface puts the
//! result in one place only, the component `ReleaseNotes.vue`.

use std::sync::OnceLock;

use super::version::Version;

/// The changelog of the repository, embedded in the executable so that the
/// history reads without a network.
const CHANGELOG: &str = include_str!("../../../../docs/CHANGELOG.md");

/// Start of a line that announces a breaking change, once its list marker is
/// left out.
const BREAKING_PREFIX: &str = "Breaking:";

/// A version of the changelog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Its version.
    pub version: Version,
    /// Its date, as the changelog writes it (`2026-12-18`).
    pub date: String,
    /// Its notes, in Markdown, without the heading of the version.
    pub notes: String,
}

/// HTML of a text in Markdown, safe to insert in a page.
pub(crate) fn render(markdown: &str) -> String {
    markdown::to_html(markdown)
}

/// The breaking changes a text announces: the lines that start with
/// `Breaking:`, alone or as an item of a list, without the marker.
pub(crate) fn breaking_changes(markdown: &str) -> Vec<String> {
    markdown
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = line
                .strip_prefix("- ")
                .or_else(|| line.strip_prefix("* "))
                .unwrap_or(line);
            let text = line.strip_prefix(BREAKING_PREFIX)?.trim();
            (!text.is_empty()).then(|| text.to_string())
        })
        .collect()
}

/// Splits a changelog into its versions, in the order of the text (the most
/// recent first). A version starts at a line `## vX.Y.Z (date)`; what comes
/// before the first one (the title and the introduction) is left out.
pub(crate) fn parse_changelog(text: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ")
            && let Some((version, date)) = parse_heading(heading)
        {
            entries.push(Entry {
                version,
                date,
                notes: String::new(),
            });
            continue;
        }
        if let Some(entry) = entries.last_mut() {
            entry.notes.push_str(line);
            entry.notes.push('\n');
        }
    }
    for entry in &mut entries {
        entry.notes = entry.notes.trim().to_string();
    }
    entries
}

/// The version and the date of the heading `v0.20.0 (2026-12-18)` of an entry.
fn parse_heading(heading: &str) -> Option<(Version, String)> {
    let (version, rest) = heading.split_once(' ')?;
    let date = rest.strip_prefix('(')?.strip_suffix(')')?;
    Some((Version::parse(version)?, date.to_string()))
}

/// The versions of the embedded changelog, read once.
pub(crate) fn changelog() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| parse_changelog(CHANGELOG))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_markdown_as_html() {
        let html = render("### Fixes\n\n- A **bold** fix with `code`.\n");
        assert!(html.contains("<h3>Fixes</h3>"), "{html}");
        assert!(html.contains("<strong>bold</strong>"), "{html}");
        assert!(html.contains("<code>code</code>"), "{html}");
    }

    #[test]
    fn leaves_no_script_nor_dangerous_link_alive() {
        let html = render(
            "<script>alert(1)</script>\n\n[click](javascript:alert(1))\n\n<img src=x onerror=alert(1)>\n",
        );
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
        // A link to the web stays.
        assert!(render("[docs](https://example.com)").contains("href=\"https://example.com\""));
    }

    #[test]
    fn finds_the_breaking_changes_of_a_text() {
        let notes = "### Changes\n\n- Breaking: the option `--port` is gone.\nBreaking: the format changes\n* Breaking: third\n- Not breaking: nothing\n- Breaking:\n";
        assert_eq!(
            breaking_changes(notes),
            [
                "the option `--port` is gone.",
                "the format changes",
                "third"
            ]
        );
        assert!(breaking_changes("Nothing to see").is_empty());
    }

    #[test]
    fn splits_a_changelog_by_version() {
        let text = "# Changelog\n\nIntroduction.\n\n## v0.2.0 (2026-02-01)\n\n### New\n\n- B\n\n## v0.1.0 (2026-01-01)\n\n- A\n\n## Not a version\n\nStill A.\n";
        let entries = parse_changelog(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].version, Version::parse("0.2.0").unwrap());
        assert_eq!(entries[0].date, "2026-02-01");
        assert_eq!(entries[0].notes, "### New\n\n- B");
        assert_eq!(entries[1].notes, "- A\n\n## Not a version\n\nStill A.");
    }

    #[test]
    fn reads_the_changelog_of_the_repository() {
        let entries = changelog();
        assert!(entries.len() >= 20, "{} entries", entries.len());
        // Most recent first, each version older than the previous one.
        assert!(
            entries
                .windows(2)
                .all(|pair| pair[0].version > pair[1].version)
        );
        assert!(
            entries
                .iter()
                .all(|entry| !entry.date.is_empty() && !entry.notes.is_empty())
        );
    }
}
