# Extensions of the engines

This document gathers the ideas for showing the extensions of the engines (DuckDB extensions, MySQL and MariaDB plugins, PostgreSQL extensions, SQLite loadable extensions) and for installing and loading them, and the questions still open. The subject was raised on 2026-12-05 for DuckDB (`docs/roadmaps/DUCKDB.md`, decisions 53 and 54). A first display, a folder **Extensions** in the object navigator, was withdrawn the same day: the navigator shows the objects of the databases, and every engine has extensions, so their display is designed once for all of them, probably at the same place as the settings (`docs/ideas/SETTINGS.md`). Settled points are marked **[decided]**, the others stay open (section 4).

## 1. What each engine offers

| Engine | Extensions | Listing | Installing, loading |
|---|---|---|---|
| DuckDB | extensions, built in (`json`, `parquet`, `icu`) or from the repository `core` | `duckdb_extensions()`: name, loaded, installed, mode, version, description | `INSTALL x`, `LOAD x` |
| MySQL | plugins, components | `information_schema.PLUGINS`, table `mysql.component` | `INSTALL PLUGIN`, `INSTALL COMPONENT` |
| MariaDB | plugins | `information_schema.PLUGINS` (loaded), `information_schema.ALL_PLUGINS` (available) | `INSTALL SONAME`, `INSTALL PLUGIN` |
| PostgreSQL | extensions, each created in one database; PL/pgSQL built in (in `template1`, hence in every new database) | `pg_available_extensions`: name, `installed_version` (`NULL` while not created in the database), `default_version`, comment | `CREATE EXTENSION x`, `ALTER EXTENSION x UPDATE`, `DROP EXTENSION x`; `LOAD 'library'` for a library of the server without an extension (`auto_explain`) |
| SQLite | loadable extensions | none known: to measure | `load_extension()`, off by default |

The rows of DuckDB and PostgreSQL are measured (`docs/reference/SQL-COMPARISON.md`, sections 7 and 8, "Catalog": `plpgsql` 1.0 in `pg_catalog` on every version, `pg_trgm` 1.4 on 12, 1.5 on 13, 1.6 from 14); the others follow the documentation of each engine, to measure and record there before any rule relies on them.

## 2. What Prisme already has

- A contract common to the connectors **[decided]**: the trait `ExtensionReader` (`crates/connectors/src/api.rs`), its neutral type `ExtensionInfo` (name, state `loaded` / `installed` / `available`, built in, version, description), the capability `extensions`, and `NoExtensions` for the engines without a reader yet (MySQL, MariaDB, SQLite). DuckDB reads `duckdb_extensions()`; an instance restricted to its allowed folders keeps the list read before its restriction.
- PostgreSQL reads its extensions too (`crates/connectors/src/postgresql/extensions.rs`, `docs/roadmaps/POSTGRESQL.md`, decisions 25 and 46), in one query of `pg_available_extensions`: an extension created in the database of the session is `loaded`, with its version, one whose files the server has is `installed`, and PL/pgSQL is the built-in one. Nothing else is `available`: an extension comes with the files of the server (its distribution, `contrib`, or added to it), never from Prisme.
- PostgreSQL also shows its extensions as **objects of a database** in the navigator, in the folder **Extensions** of the database, after its schemas and beside its event triggers (`docs/roadmaps/POSTGRESQL.md`, decision 50): there an extension is created by DDL in one database, as a schema, unlike those of DuckDB, which belong to its instance. Each object an extension made is marked by its name in the catalog (`ObjectInfo::extension`, from `pg_depend`, `deptype = 'e'`), which the interface does not use yet: PostGIS 3.7 alone makes 809 routines, 52 operators and 26 types (`docs/reference/SQL-COMPARISON.md`, section 8, "PostGIS").
- The route `GET /api/connections/{id}/extensions?editor=` (`ExtensionsList`: the list, and whether the connection is restricted to its allowed folders), its client and its store in the page (`web/src/api/extensions.ts`, `web/src/stores/extensions.ts`).
- The statement of the gesture (`extensionStatement`): `INSTALL x` for an extension not installed, `LOAD x` for one installed and not loaded, none for a loaded one or on a restricted connection **[decided]**.
- The withdrawn display (commits 2daeb29 and 878bbcf), to reuse at the new place: the extensions installed first, with their version (**intégrée** for a built-in one) and a check mark once loaded, the others greyed, their description as comment; Ctrl+click, Enter or the button of a line appends the statement after the last query of the editor and runs it, then the list is read again once its batch is over.

## 3. Rules kept

- `INSTALL` needs the switch **Extensions**; `LOAD` needs none (README, DuckDB section).
- With **Dossiers autorisés**, DuckDB installs and loads nothing once the session is open; `excel` is prepared at the opening (`docs/roadmaps/DUCKDB.md`, decision 52).
- PostgreSQL: `CREATE EXTENSION`, `ALTER EXTENSION`, `DROP EXTENSION`, `CREATE LANGUAGE`, the access methods and `LOAD` need the switch **Extensions** (`crates/dialects/write_kinds.yaml`). The types of an extension are known by their name and schema, as their OIDs change from one database to the next (`docs/roadmaps/POSTGRESQL.md`, decision 41).
- The inventory of the types (`crates/connectors/tests/integration/type_families.rs`) creates every extension the development servers of PostgreSQL have (`CREATE EXTENSION IF NOT EXISTS ... CASCADE`), in a database of its own: a ready list of what the images `postgres:12.0` and `postgres:19.0` ship.

## 4. Open questions

1. Place in the interface, common to the engines and probably to the settings: a panel of the activity bar, a window of the source, the connections manager?
2. MySQL and MariaDB: plugins and components in one list? Their states (`ACTIVE`, `INACTIVE`, `DISABLED`) against the three of the contract?
3. SQLite: can the loaded extensions be listed at all? Is `load_extension()` allowed, under which switch?
4. The gesture for the other engines: `INSTALL PLUGIN` / `INSTALL SONAME` need a library name, which the list must give.
5. PostgreSQL: does the common display replace the folder **Extensions** of each database, or keep it beside, an extension being an object of its database there? Does the gesture of an extension installed write `CREATE EXTENSION x` (in which schema: the current one, its own, chosen?), and that of an extension created whose `default_version` is newer `ALTER EXTENSION x UPDATE`?
6. PostgreSQL: are the objects of an extension grouped under it in the navigator, or hidden by a switch as the schemas of the system, so that those of PostGIS do not hide those of the user?
