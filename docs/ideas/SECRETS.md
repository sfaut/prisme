# Secrets of the engines

This document gathers the ideas for a management of the secrets (keys of a cloud storage, tokens of an HTTP service...) common to the engines, and the questions still open. Nothing is implemented. The subject was raised on 2026-12-05 for DuckDB (`docs/roadmaps/DUCKDB.md`, step 7, "Secrets saved, encrypted"), then moved here: DuckDB keeps managing its secrets itself for now, and a management of the secrets is designed later for every engine.

## 1. Secrets of DuckDB today

What Prisme does (`docs/roadmaps/DUCKDB.md`, decision 14; README, DuckDB section), read in the code and the documentation of DuckDB, not measured yet:

- A temporary secret (`CREATE SECRET`) lives in the instance of DuckDB: common to every editor of one connection, which share its instance (decision 8), gone when the instance closes; the other connections do not see it. It is free.
- A persistent secret (`CREATE PERSISTENT SECRET`, `DROP PERSISTENT SECRET`) needs the switch **Secrets enregistrés**. DuckDB writes it in clear in its folder of secrets (`secret_directory`), which Prisme sets to `duckdb/secrets/<user>` in its data folder (`FilesAccess::secrets_dir`). Every instance of DuckDB of a user reads that folder: a persistent secret serves every DuckDB connection of its user, never another user.
- `secret_directory` and the other settings of the secrets are refused under **Réglages de sécurité** (decision 3).
- The trace of the statements masks the secrets (`crates/connectors/src/secret_mask.rs`, rule 7 of `CLAUDE.md`).

The persistent secrets written in clear are the gap with rule 7 of `CLAUDE.md` (no credentials in clear), accepted for now: they are written only under a switch the user turns on, and the README says so.

## 2. Plan considered for DuckDB

Proposed on 2026-12-05, not validated:

- **Principle**: DuckDB writes no secret on disk. Prisme keeps the definition of each secret in its internal database, encrypted with `aes-gcm` as the credentials of the connections (`crates/server/src/secrets.rs`), and creates it again as a temporary secret (`CREATE TEMPORARY SECRET`) when an instance opens, before its restriction: the secret is in clear in memory only.
- **Measures first** (`bench/duckdb/`, then `docs/reference/SQL-COMPARISON.md`, section 7): the format of the files of `secret_directory`, the setting `allow_persistent_secrets = false` that would stop DuckDB from writing them, the use of a temporary secret created before the restriction to the allowed folders, what `duckdb_secrets()` shows of the values.
- **Storage**: a table `secrets` of the internal database (owner, scope, name, type `s3` / `gcs` / `azure` / `http`..., prefix of the URLs covered `SCOPE`, parameters encrypted), each column with its comment.
- **Connector**: the secrets of its scope given to the connector at the opening of an instance, created as temporary ones; `secret_directory` no longer used; a neutral contract, as for the extensions (`docs/ideas/EXTENSIONS.md`).
- **Statements**: `CREATE PERSISTENT SECRET` taken by Prisme, which saves the secret encrypted, then creates it as a temporary one; `DROP PERSISTENT SECRET` removes it the same way.

## 3. Other engines

To study: where each engine keeps credentials to reach another source (the `ATTACH ... (TYPE mysql | postgres)` of DuckDB, the foreign servers and user mappings of PostgreSQL, the engines of MariaDB that reach another server), and whether the credentials of the connections of Prisme, already encrypted, are one kind of secret among the others.

## 4. Open questions

1. Scope of a saved secret: the user (every connection of the engine, as DuckDB does today), the connection alone, or chosen at its creation?
2. Creation: in SQL as in DuckDB (`CREATE PERSISTENT SECRET` taken by Prisme), by a form (connections manager, settings of the user), or both?
3. The persistent secrets DuckDB has already written in clear in `duckdb/secrets/<user>`: taken into the internal database, then their files deleted?
4. Place of the secrets in the interface, common to the engines, perhaps with that of the settings and the extensions (`docs/ideas/SETTINGS.md`, `docs/ideas/EXTENSIONS.md`).
