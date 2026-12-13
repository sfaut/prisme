# Extensions of the engines

This document gathers the ideas for showing the extensions of the engines (DuckDB extensions, MySQL and MariaDB plugins, PostgreSQL extensions, SQLite loadable extensions) and for installing and loading them, and the questions still open. The subject was raised on 2026-12-05 for DuckDB (`docs/ROADMAP-DUCKDB.md`, decisions 53 and 54). A first display, a folder **Extensions** in the object navigator, was withdrawn the same day: the navigator shows the objects of the databases, and every engine has extensions, so their display is designed once for all of them, probably at the same place as the settings (`docs/IDEAS-SETTINGS.md`). Settled points are marked **[decided]**, the others stay open (section 4).

## 1. What each engine offers

| Engine | Extensions | Listing | Installing, loading |
|---|---|---|---|
| DuckDB | extensions, built in (`json`, `parquet`, `icu`) or from the repository `core` | `duckdb_extensions()`: name, loaded, installed, mode, version, description | `INSTALL x`, `LOAD x` |
| MySQL | plugins, components | `information_schema.PLUGINS`, table `mysql.component` | `INSTALL PLUGIN`, `INSTALL COMPONENT` |
| MariaDB | plugins | `information_schema.PLUGINS` (loaded), `information_schema.ALL_PLUGINS` (available) | `INSTALL SONAME`, `INSTALL PLUGIN` |
| PostgreSQL (later) | extensions | `pg_extension` (created), `pg_available_extensions` | `CREATE EXTENSION` |
| SQLite | loadable extensions | none known: to measure | `load_extension()`, off by default |

Only the row of DuckDB is measured (`docs/SQL-COMPARISON.md`, section 7); the others follow the documentation of each engine, to measure and record there before any rule relies on them.

## 2. What Prisme already has

- A contract common to the connectors **[decided]**: the trait `ExtensionReader` (`crates/connectors/src/api.rs`), its neutral type `ExtensionInfo` (name, state `loaded` / `installed` / `available`, built in, version, description), the capability `extensions`, and `NoExtensions` for the engines without a reader yet (MySQL, MariaDB, SQLite). DuckDB reads `duckdb_extensions()`; an instance restricted to its allowed folders keeps the list read before its restriction.
- The route `GET /api/connections/{id}/extensions?editor=` (`ExtensionsList`: the list, and whether the connection is restricted to its allowed folders), its client and its store in the page (`web/src/api/extensions.ts`, `web/src/stores/extensions.ts`).
- The statement of the gesture (`extensionStatement`): `INSTALL x` for an extension not installed, `LOAD x` for one installed and not loaded, none for a loaded one or on a restricted connection **[decided]**.
- The withdrawn display (commits 2daeb29 and 878bbcf), to reuse at the new place: the extensions installed first, with their version (**intégrée** for a built-in one) and a check mark once loaded, the others greyed, their description as comment; Ctrl+click, Enter or the button of a line appends the statement after the last query of the editor and runs it, then the list is read again once its batch is over.

## 3. Rules kept

- `INSTALL` needs the switch **Extensions**; `LOAD` needs none (README, DuckDB section).
- With **Dossiers autorisés**, DuckDB installs and loads nothing once the session is open; `excel` is prepared at the opening (`docs/ROADMAP-DUCKDB.md`, decision 52).

## 4. Open questions

1. Place in the interface, common to the engines and probably to the settings: a panel of the activity bar, a window of the source, the connections manager?
2. MySQL and MariaDB: plugins and components in one list? Their states (`ACTIVE`, `INACTIVE`, `DISABLED`) against the three of the contract?
3. SQLite: can the loaded extensions be listed at all? Is `load_extension()` allowed, under which switch?
4. The gesture for the other engines: `INSTALL PLUGIN` / `INSTALL SONAME` need a library name, which the list must give.
