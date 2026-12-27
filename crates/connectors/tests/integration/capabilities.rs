//! Matrix of the capabilities of the engines, `docs/reference/CAPABILITIES.md`:
//! what each engine declares (`Driver::capabilities`), side by side, so that
//! the work on an engine and the gaps between them are read at a glance, and
//! that each change of a capability shows in the diff of a commit.
//!
//! The test writes the matrix, as `ts-rs` writes the TypeScript types: the
//! file is committed with the change that modifies it, and the CI fails on
//! a matrix left out of date. The fields of `Capabilities` and of
//! `FilesRules` are destructured without `..`: a new field does not build
//! until the matrix shows it.

use std::fmt::Debug;
use std::path::Path;

use prisme_connectors::api::{Capabilities, Engine, Family, FilesRules};
use prisme_connectors::catalog::ObjectKind;
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_dialects::classify::WriteKind;

/// Mark of a capability an engine has.
const YES: &str = "✅";
/// Mark of a capability an engine lacks.
const NO: &str = "—";

/// Mark of `value`.
fn mark(value: bool) -> &'static str {
    if value { YES } else { NO }
}

/// Names of `items`, as their variants are named, joined by commas; `—`
/// when there is none.
fn names<T: Debug>(items: &[T]) -> String {
    if items.is_empty() {
        NO.to_string()
    } else {
        items
            .iter()
            .map(|item| format!("`{item:?}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// A row of a table: its label, then one cell per engine.
fn row(label: &str, cells: impl IntoIterator<Item = String>) -> String {
    let cells: Vec<String> = cells.into_iter().collect();
    format!("| {label} | {} |\n", cells.join(" | "))
}

/// Head of a table whose columns are the engines, after the column
/// `first`.
fn head(first: &str) -> String {
    let engines: Vec<String> = Engine::ALL
        .iter()
        .map(|engine| format!("`{}`", engine.key()))
        .collect();
    let rule = vec!["---"; engines.len() + 1].join(" | ");
    format!("| {first} | {} |\n| {rule} |\n", engines.join(" | "))
}

/// Names every field of `Capabilities`, none left out by `..`: a new field
/// does not build until a row of the matrix shows it, and its name is added
/// here.
fn shown_capabilities(capabilities: &Capabilities) {
    let Capabilities {
        transactions: _,
        cancellation: _,
        parallel_sessions: _,
        shared_mode: _,
        switch_namespace: _,
        reopened_levels: _,
        attachments: _,
        namespace_levels: _,
        object_kinds: _,
        object_depths: _,
        server_kinds: _,
        foreign_keys: _,
        triggers: _,
        case_sensitive_types: _,
        write_kinds: _,
        session_settings: _,
        notices: _,
        rows_estimate: _,
        execution_progress: _,
        server: _,
        files: _,
        extensions: _,
    } = capabilities;
}

/// Names every field of `FilesRules`, as `shown_capabilities`.
fn shown_rules(rules: &FilesRules) {
    let FilesRules {
        reserved_names: _,
        attached_max: _,
        names_ignore_case: _,
        statistics: _,
        file_formats: _,
        database_extensions: _,
    } = rules;
}

/// Each item of the lists of `lists`, once, in the order of its first
/// appearance: the kinds an engine at least declares.
fn union<T: PartialEq + Copy>(lists: impl IntoIterator<Item = Vec<T>>) -> Vec<T> {
    let mut all = Vec::new();
    for item in lists.into_iter().flatten() {
        if !all.contains(&item) {
            all.push(item);
        }
    }
    all
}

/// Rows of the capabilities that each engine has or lacks, and of the
/// lists it declares (`shown_capabilities`).
fn capabilities_rows(all: &[Capabilities]) -> String {
    let field =
        |label: &str, cell: &dyn Fn(&Capabilities) -> String| row(label, all.iter().map(cell));
    let mut text = String::new();
    text += &field("`transactions`", &|c| mark(c.transactions).into());
    text += &field("`cancellation`", &|c| mark(c.cancellation).into());
    text += &field("`parallel_sessions`", &|c| mark(c.parallel_sessions).into());
    text += &field("`shared_mode`", &|c| mark(c.shared_mode).into());
    text += &field("`switch_namespace`", &|c| mark(c.switch_namespace).into());
    text += &field("`reopened_levels`", &|c| c.reopened_levels.to_string());
    text += &field("`attachments`", &|c| mark(c.attachments).into());
    text += &field("`notices`", &|c| mark(c.notices).into());
    text += &field("`rows_estimate`", &|c| mark(c.rows_estimate).into());
    text += &field("`execution_progress`", &|c| {
        mark(c.execution_progress).into()
    });
    text += &field("`extensions`", &|c| mark(c.extensions).into());
    text += &field("`files`", &|c| mark(c.files.is_some()).into());
    text += &field("`server`", &|c| {
        c.server.as_ref().map_or_else(
            || "—".to_string(),
            |rules| {
                let schemes: Vec<String> = rules
                    .url_schemes
                    .iter()
                    .map(|scheme| format!("`{scheme}://`"))
                    .collect();
                let tls_parameters: Vec<String> = rules
                    .url_tls_parameters
                    .iter()
                    .map(|parameter| format!("`{parameter}`"))
                    .collect();
                let names = rules
                    .name_max_bytes
                    .map(|bytes| format!(", names of {bytes} bytes"))
                    .unwrap_or_default();
                let tls_port = rules
                    .tls_port
                    .map(|port| format!(" ({port} for TLS)"))
                    .unwrap_or_default();
                format!(
                    "port {}{tls_port}{names}, {}, TLS by {}",
                    rules.default_port,
                    schemes.join(" "),
                    tls_parameters.join(" ")
                )
            },
        )
    });
    text += &field("`namespace_levels`", &|c| names(&c.namespace_levels));
    text += &field("`object_depths`", &|c| {
        let depths: Vec<String> = c.object_depths.iter().map(u8::to_string).collect();
        depths.join(", ")
    });
    text += &field("`server_kinds`", &|c| {
        if c.server_kinds.is_empty() {
            NO.to_string()
        } else {
            names(&c.server_kinds)
        }
    });
    text += &field("`foreign_keys`", &|c| mark(c.foreign_keys).into());
    text += &field("`triggers`", &|c| mark(c.triggers).into());
    text += &field("`case_sensitive_types`", &|c| {
        mark(c.case_sensitive_types).into()
    });
    text += &field("`session_settings`", &|c| {
        if c.session_settings.is_empty() {
            "any".to_string()
        } else {
            c.session_settings
                .iter()
                .map(|setting| format!("`{setting}`"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    });
    text
}

/// Rows of the rules of the databases held in files, `—` for an engine of
/// another family (`shown_rules`).
fn files_rows(all: &[Capabilities]) -> String {
    let field = |label: &str, cell: &dyn Fn(&FilesRules) -> String| {
        row(
            label,
            all.iter()
                .map(|c| c.files.as_ref().map_or_else(|| NO.to_string(), cell)),
        )
    };
    let quoted = |items: &[String]| {
        if items.is_empty() {
            NO.to_string()
        } else {
            items
                .iter()
                .map(|item| format!("`{item}`"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let mut text = String::new();
    text += &field("`reserved_names`", &|r| quoted(&r.reserved_names));
    text += &field("`attached_max`", &|r| {
        r.attached_max
            .map_or_else(|| "no limit".to_string(), |max| max.to_string())
    });
    text += &field("`names_ignore_case`", &|r| mark(r.names_ignore_case).into());
    text += &field("`statistics`", &|r| mark(r.statistics).into());
    text += &field("`file_formats`", &|r| names(&r.file_formats));
    text += &field("`database_extensions`", &|r| quoted(&r.database_extensions));
    text
}

/// The matrix, as `docs/reference/CAPABILITIES.md` holds it.
fn matrix() -> String {
    let all: Vec<Capabilities> = Engine::ALL
        .iter()
        .map(|&engine| drivers::of(engine).capabilities())
        .collect();
    for capabilities in &all {
        shown_capabilities(capabilities);
        capabilities.files.as_ref().map(shown_rules);
    }
    let mut text = String::from(
        "# Capabilities of the engines\n\n\
         Generated by `cargo test` (`crates/connectors/tests/integration/capabilities.rs`) from the \
         `Capabilities` each driver declares (`crates/connectors/src/api.rs`, where each field is \
         documented): not edited by hand, committed with the change that modifies it. The contract \
         suite checks each capability against what the sessions of the engine do \
         (`crates/connectors/tests/integration/contract.rs`); `docs/guides/DEVELOPER.md`, section \
         \"Adding an engine\", lists the steps of a new engine.\n\n",
    );

    text += "## Engines and flavors\n\n";
    text += "| Flavor | Engine | Family | Dialect | Oldest version supported |\n";
    text += "| --- | --- | --- | --- | --- |\n";
    for flavor in Flavor::ALL {
        let engine = flavor.engine();
        let oldest = match engine.family() {
            Family::Server => flavor.oldest_supported().to_string(),
            Family::Files => "its library, embedded".to_string(),
        };
        text += &format!(
            "| `{}` | `{}` | `{}` | `{:?}` | {oldest} |\n",
            flavor.key(),
            engine.key(),
            engine.family().key(),
            flavor.dialect(),
        );
    }

    text += "\n## Capabilities\n\n";
    text += &head("Capability");
    text += &capabilities_rows(&all);

    text += "\n## Databases held in files\n\n";
    text += &head("Rule");
    text += &files_rows(&all);

    text += "\n## Kinds of objects of the catalog\n\n";
    text += &head("`ObjectKind`");
    let object_kinds: Vec<ObjectKind> = union(all.iter().map(|c| c.object_kinds.clone()));
    for kind in object_kinds {
        text += &row(
            &format!("`{kind:?}`"),
            all.iter()
                .map(|c| mark(c.object_kinds.contains(&kind)).to_string()),
        );
    }

    text += "\n## Kinds of write\n\n";
    text += &head("`WriteKind`");
    for kind in WriteKind::ALL {
        text += &row(
            &format!("`{}`", kind.as_str()),
            all.iter()
                .map(|c| mark(c.write_kinds.contains(&kind)).to_string()),
        );
    }
    text
}

#[test]
fn writes_the_matrix_of_the_capabilities() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/CAPABILITIES.md");
    let matrix = matrix();
    if std::fs::read_to_string(&path).ok().as_deref() != Some(matrix.as_str()) {
        std::fs::write(&path, matrix).unwrap();
    }
}
