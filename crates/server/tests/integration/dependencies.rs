//! Inventory of the dependencies, `docs/reference/DEPENDENCIES.md`, checked
//! against the manifests: every dependency of `crates/*/Cargo.toml`, of
//! `web/package.json` and of `packages/abscisse/package.json` has its entry, every entry names a dependency still
//! there, and every constraint fixed on purpose (`=` in a `Cargo.toml`, an
//! exact version or `~` in a `package.json`, the channel of
//! `rust-toolchain.toml`) is the one of the table "Pinned versions".
//!
//! The document is written by hand, so this test only reads it: a change
//! of a manifest fails `cargo test` until the document follows it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Name under which the table "Pinned versions" lists the version of Rust.
const TOOLCHAIN: &str = "rust-toolchain.toml";

/// Root of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads a file of the repository, given by its path from the root.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Names written between backticks in a text (`` `tokio`, `axum` ``).
fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The dependencies of the manifests, each with the constraints its
/// manifests give it (one per manifest, the same crate being used by
/// several crates).
#[derive(Default)]
struct Manifests {
    constraints: BTreeMap<String, BTreeSet<String>>,
    /// The packages of the `package.json`, whose exact versions are pins.
    npm: BTreeSet<String>,
}

impl Manifests {
    /// Reads every manifest of the workspace, of the interface and of Abscisse.
    fn read() -> Self {
        let mut manifests = Self::default();
        let crates = root().join("crates");
        let mut folders: Vec<PathBuf> = fs::read_dir(&crates)
            .unwrap_or_else(|error| panic!("{}: {error}", crates.display()))
            .map(|entry| entry.expect("entry of crates/").path())
            .filter(|folder| folder.join("Cargo.toml").is_file())
            .collect();
        folders.sort();
        for folder in folders {
            manifests.add_cargo(&folder.join("Cargo.toml"));
        }
        manifests.add_npm(&root().join("web/package.json"));
        manifests.add_npm(&root().join("packages/abscisse/package.json"));
        manifests.add_toolchain(&root().join(TOOLCHAIN));
        manifests
    }

    /// The dependencies of a `Cargo.toml`, the crates of the workspace
    /// (given by their `path`) left out.
    fn add_cargo(&mut self, path: &Path) {
        let manifest: toml::Table = read(path)
            .parse()
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut tables = Vec::new();
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            tables.extend(manifest.get(section).and_then(toml::Value::as_table));
        }
        let targets = manifest.get("target").and_then(toml::Value::as_table);
        for target in targets.into_iter().flat_map(toml::Table::values) {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                tables.extend(target.get(section).and_then(toml::Value::as_table));
            }
        }
        for (key, value) in tables.into_iter().flatten() {
            let (name, version) = match value {
                toml::Value::String(version) => (key.as_str(), Some(version.as_str())),
                toml::Value::Table(details) if details.contains_key("path") => continue,
                toml::Value::Table(details) => (
                    details
                        .get("package")
                        .and_then(toml::Value::as_str)
                        .unwrap_or(key),
                    details.get("version").and_then(toml::Value::as_str),
                ),
                _ => panic!("{}: unexpected form of `{key}`", path.display()),
            };
            let version =
                version.unwrap_or_else(|| panic!("{}: `{name}` has no version", path.display()));
            self.add(name, version);
        }
    }

    /// The dependencies of a `package.json`, those of the page and those of
    /// the development.
    fn add_npm(&mut self, path: &Path) {
        let manifest: serde_json::Value = serde_json::from_str(&read(path))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for section in ["dependencies", "devDependencies"] {
            let packages = manifest[section].as_object().into_iter().flatten();
            for (name, version) in packages {
                let version = version
                    .as_str()
                    .unwrap_or_else(|| panic!("{}: `{name}` has no version", path.display()));
                self.add(name, version);
                self.npm.insert(name.clone());
            }
        }
    }

    /// The version of Rust, `channel` of `rust-toolchain.toml`.
    fn add_toolchain(&mut self, path: &Path) {
        let toolchain: toml::Table = read(path)
            .parse()
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let channel = toolchain["toolchain"]["channel"]
            .as_str()
            .unwrap_or_else(|| panic!("{}: no channel", path.display()));
        self.constraints
            .entry(TOOLCHAIN.to_string())
            .or_default()
            .insert(channel.to_string());
    }

    /// Records a constraint of a dependency.
    fn add(&mut self, name: &str, version: &str) {
        self.constraints
            .entry(name.to_string())
            .or_default()
            .insert(version.to_string());
    }

    /// The dependencies, the version of Rust left out (it has no entry).
    fn names(&self) -> impl Iterator<Item = &str> {
        self.constraints
            .keys()
            .map(String::as_str)
            .filter(|name| *name != TOOLCHAIN)
    }

    /// Whether a constraint is fixed on purpose: `=` of Cargo, an exact
    /// version or `~` of npm, the channel of Rust. A plain version of Cargo
    /// and `^` of npm accept any compatible version.
    fn is_pinned(&self, name: &str, constraint: &str) -> bool {
        name == TOOLCHAIN
            || constraint.starts_with('=')
            || constraint.starts_with('~')
            || (self.npm.contains(name) && constraint.starts_with(|c: char| c.is_ascii_digit()))
    }
}

/// Whether the constraint of a manifest is the one of a row of "Pinned
/// versions": the same, or a version within it (`^24.19.5` within `^24`).
fn within(constraint: &str, listed: &str) -> bool {
    constraint == listed || constraint.starts_with(&format!("{listed}."))
}

/// What `docs/reference/DEPENDENCIES.md` holds: the names of its entries, and
/// the rows of its table "Pinned versions" (name, constraint).
struct Inventory {
    entries: BTreeSet<String>,
    pinned: BTreeMap<String, String>,
}

impl Inventory {
    /// Reads the document.
    fn read() -> Self {
        let text = read(&root().join("docs/reference/DEPENDENCIES.md"));
        let entries = text
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .flat_map(quoted)
            .collect();
        let section = text
            .split("\n## ")
            .find(|section| section.starts_with("Pinned versions\n"))
            .expect("section \"Pinned versions\" of docs/reference/DEPENDENCIES.md");
        let mut pinned = BTreeMap::new();
        for row in section
            .lines()
            .filter(|line| line.starts_with("| "))
            .skip(1)
        {
            let cells: Vec<&str> = row.split(" | ").collect();
            let constraint = quoted(cells[1]).concat();
            for name in quoted(cells[0]) {
                pinned.insert(name, constraint.clone());
            }
        }
        Self { entries, pinned }
    }
}

#[test]
fn inventory_follows_the_manifests() {
    let manifests = Manifests::read();
    let inventory = Inventory::read();
    let mut errors = Vec::new();

    for name in manifests.names() {
        if !inventory.entries.contains(name) {
            errors.push(format!("`{name}` has no entry"));
        }
    }
    for name in &inventory.entries {
        if !manifests.constraints.contains_key(name) {
            errors.push(format!(
                "the entry `{name}` names no dependency of the manifests"
            ));
        }
    }
    for (name, constraints) in &manifests.constraints {
        let listed = inventory.pinned.get(name);
        for constraint in constraints {
            match listed {
                Some(listed) if !within(constraint, listed) => errors.push(format!(
                    "`{name}` is `{constraint}` in a manifest, `{listed}` in \"Pinned versions\""
                )),
                None if manifests.is_pinned(name, constraint) => errors.push(format!(
                    "`{name}` is fixed to `{constraint}`, without a row in \"Pinned versions\""
                )),
                _ => {}
            }
        }
    }
    for name in inventory.pinned.keys() {
        if !manifests.constraints.contains_key(name) {
            errors.push(format!(
                "the row `{name}` of \"Pinned versions\" names no dependency"
            ));
        }
    }

    assert!(
        errors.is_empty(),
        "docs/reference/DEPENDENCIES.md does not follow the manifests:\n- {}",
        errors.join("\n- ")
    );
}
