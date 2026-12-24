//! Integration tests of the server, in a single binary, as for the other
//! crates (`docs/guides/DEVELOPER.md`, section "Tests").
//!
//! - `dependencies`: the inventory of the dependencies,
//!   `docs/reference/DEPENDENCIES.md`, checked against the manifests.
//! - `documents`: the paths of `docs/` cited in the repository, the links of
//!   the documents, and their index, `docs/README.md`.

mod dependencies;
mod documents;
