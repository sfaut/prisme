# Notebook over several databases

**Status on 2026-12-25: study finished, first version to start.** Nothing is implemented.

- **First version**: its decisions and its steps are in `docs/roadmaps/NOTEBOOK.md`, which prevails over this document where they differ.
- **After the first version**: the parameters `$name` (section 3), the runs that take the dependencies with them, the locked cells and the reset (section 5), the PDF report (section 7), the Pivoteur in a cell, the results of the editors in DuckDB (section 9). The charts follow in a roadmap of their own (`docs/ideas/CHARTS.md`).
- **Still open**: the buttons of a cell, settled by the mockups of step 1 of the roadmap; the store of the rows in the page, after the first version (section 10).

This document keeps the aim of the notebook (**Carnet** in the French interface), a document whose cells query several databases and build on one another, with the reasons and the measures behind its decisions. Settled points are marked **[decided]**, the others are proposals.

## 1. Aim

- One document serves three uses that follow one another **[decided]**: explore and cross data, write an analysis others can read, run the same work again later.
- The notebook stands beside the SQL editor, which stays as it is **[decided]**: the menu **Nouveau** offers **Carnet** next to **Éditeur**, and a notebook opens in a tab of its own kind.
- Cells chain **[decided]**: a cell can query the result of another one. This crosses the databases without an optimizer, as the user chooses what is fetched from each source. A single query over several sources stays the subject of `docs/ideas/FEDERATED.md`.
- What Prisme already does is reused, and what the notebook brings also serves the editors whenever it can **[decided]** (section 8).

## 2. Cells

| Kind | Role | State |
|---|---|---|
| SQL | gives a result, which carries a name | **[decided]** |
| Markdown | quick texts, of a simple layout; the HTML it holds is shown as text **[decided]** | **[decided]** |
| HTML | texts whose layout Markdown cannot write; its scripts never run, as they would reach the API of Prisme **[decided]** | **[decided]** |
| Chart | draws a named result (`docs/ideas/CHARTS.md`) | **[decided]** |
| Pivot table | the Pivoteur on a named result | proposal |

A text cell is written in one language, Markdown or HTML, never both **[decided]**.

A chart only draws: its computations are written in SQL or made by the Pivoteur (proposal).

## 3. Source of a cell

A SQL cell has one source, a connection or the notebook itself **[decided]**:

- **a connection**: the query runs on that database, in its dialect, as in an editor;
- **Carnet**: the query runs in a DuckDB of the notebook, and reads the results of the other cells by their names.

```sql
-- Cell "clients", source: a MySQL connection
SELECT id, nom, pays FROM customers;

-- Cell "ventes", source: a ClickHouse connection
SELECT client_id, sum(montant) AS total FROM sales GROUP BY client_id;

-- Cell "ca_par_pays", source: Carnet
SELECT c.pays, sum(v.total) AS ca
FROM clients c JOIN ventes v ON v.client_id = c.id
GROUP BY c.pays;
```

The rows of a database are thus never sent to another one. The cells of one connection share one session (proposal): temporary tables and transactions work across them.

### Several queries in a cell

A cell may need several queries for one result: `CREATE TABLE`, `INSERT`, then `SELECT`, in a locked cell that holds a dictionary. Its name stands for one result, so two `SELECT` in a cell would mislead: which one do the other cells read? A cell therefore holds any number of queries, of which one at most returns rows; a second one is refused before the run, by a message that says so **[decided]**. No action splits the cell: the user does it.

### Parameters

A parameter belongs to its document **[decided]**: an editor, whose other tabs do not see it, or a notebook, all of whose cells see it. None is common to several documents. In a notebook, the parameters are at the top of the document, apart from the cells **[decided]**.

A query reads a parameter by `$name` **[decided]**, the form of DuckDB, the local engine. Reasons:

- DuckDB and SQLite read it themselves (measured on 2026-12-25 with DuckDB 2.0.1 and SQLite 3.53.4; [documentation of SQLite](https://www.sqlite.org/lang_expr.html#parameters)).
- It stands beside the other uses of the colon in DuckDB without ambiguity: `[10, 20, 30][1:$n]`, `[10, 20, 30][:$n]`, `{'a':$n}` (measured). `:name`, considered first, is an error in DuckDB, and `[:n]` would read as a slice or as a parameter.

The dollar has other uses, told apart as follows (proposal):

| Use | Engines | Rule |
|---|---|---|
| Inside a name (`a$n`) | [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html), [MariaDB](https://mariadb.com/docs/server/reference/sql-structure/sql-language-structure/identifier-names), [ClickHouse](https://clickhouse.com/docs/sql-reference/syntax), DuckDB (measured) | no parameter right after a character of a name |
| Quoted text (`$n$text$n$`) | PostgreSQL and ClickHouse (same pages), DuckDB (measured) | no parameter when a second dollar closes the tag |
| Start of a name (`$n`) | MySQL, deprecated on 26.10.0 (warning 1681), and MariaDB (measured) | a parameter only when one of the notebook has this name |

A `$name` in a string or a comment is text. On the engines that do not read `$name`, Prisme writes the parameter in their own form, as a value, never pasted into the text of the query (proposal).

**What a parameter brings beside the variables of the engines.** For a value on a single MySQL or MariaDB session, `SET @pays = 'FR'` does the same. Measured on 2026-12-25 on MySQL 8.0.11 and 26.10.0, MariaDB 10.6.3 and 13.0.2 (the four alike), PostgreSQL 19.0, ClickHouse 26.12.4.14 and DuckDB 2.0.1:

| Use | MySQL, MariaDB (`@v`) | PostgreSQL (`current_setting`) | ClickHouse (`{v:Type}`) | DuckDB (`getvariable`) | SQLite |
|---|---|---|---|---|---|
| Value | yes | yes, as text | yes | yes | no variable |
| Name of a table | syntax error | no | yes, `Identifier` | `query_table()` | no |
| Name of a column | no: gives the text of the variable, without an error | no | yes, `Identifier` | `COLUMNS()` | no |
| `LIMIT` | syntax error | yes, with a cast | yes | yes | no |
| List of `IN` | **wrong without an error**: `2 IN (@l)` is false for `'1,2'` | not measured | yes, `Array` | yes | no |

Proposal: beside the values, a parameter has two types that the variables lack on most engines.

- **Name** (table, column): written quoted in the dialect of the query, before its analysis, so that the switches of the writes and the dependencies see the real name.
- **List**: written as the values of an `IN ($pays)`.

A parameter also serves cells on several engines at once, and keeps **Exécuter tout** in parallel, where a `SET` in the text makes the queries run in sequence (`docs/roadmaps/V1.md`, section 2.6). A free fragment of SQL is not a type: nothing would tell a value from code.

## 4. Local engine

DuckDB is the engine of the notebook **[decided]**, in place of the SQLite workspace of `docs/ideas/FEDERATED.md` (section 9): it has more types, and it is made for analysis (compared in `docs/ideas/INTERNAL-DATABASE.md`, sections 2 and 4). A Prisme built without the feature `duckdb` has no chaining.

- A column takes the DuckDB type of its original type. The connectors must hand typed values: a cell today is a text or NULL, and a text cast to `VARIANT` stays a `VARCHAR` (`docs/reference/SQL-COMPARISON.md`, section 7).
- `VARIANT` holds the columns without a single type: the values of SQLite, the `Variant` and `Dynamic` of ClickHouse. For JSON, it is to compare with the type `JSON`.

`VARIANT` exists since DuckDB 1.5.0 (2026-03-09, [release notes](https://github.com/duckdb/duckdb/releases/tag/v1.5.0)), and 2.0.0 extended it ([release notes](https://github.com/duckdb/duckdb/releases/tag/v2.0.0)). Measured on 2026-12-24 with `@duckdb/node-api` 2.0.1-r.1 (DuckDB 2.0.1), on a column holding `1`, `2.50`, `'abc'`, a date and NULL:

- each value keeps its type (`variant_typeof`: `INT32`, `DECIMAL(5, 2)`, `VARCHAR`, `DATE`, `VARIANT_NULL`);
- `v = i` joins with an `INTEGER` without a cast, and `ORDER BY v` and `GROUP BY v` run;
- `sum(v)` fails on the date ("Can't convert VARIANT(DATE) value"), where `sum(TRY_CAST(v AS DECIMAL(18,2)))` gives `3.50`;
- the field of a JSON object is read by its path (`v.a.b`) and has a type of its own.

The cost of `VARIANT` against native types is not measured.

## 5. Running

- A notebook adds no row limit **[decided]**; a limit written by the user goes through as is.
- A query can be stopped **[decided]**, as in the editors. A result stopped stays shown, marked as incomplete, and the other cells cannot read it (proposal).
- While a query runs, the cell shows the rows received and the progress told by the engine, as the exports do (`crates/server/src/progress.rs`); once it ends, the exact total **[decided]**. SQLite tells no progress. No `COUNT(*)` is run: it can cost as much as the query, and differ from it when the table changes.
- **Exécuter** on a cell runs that cell alone **[decided]**, on the results its dependencies have, and tells which ones are out of date. The cells that depend on it become out of date.
- Two more actions run its dependencies with it, over all their levels (proposal): those out of date only, or the whole branch. Their place is open (section 10, question 1): the buttons of a cell would differ from those that run the whole notebook.
- **Tout exécuter** follows the order of the dependencies (proposal).
- **Tout exécuter** asks for a confirmation when a cell writes in the database of a connection, and names these cells; the writes in the DuckDB of the notebook run without asking **[decided]**. The switches of the writes apply as in the editors.
- Two buttons run the whole notebook **[decided]**: **Tout exécuter** keeps the tables created by the user in its DuckDB, so that a notebook can gather a history, one more day at each run, or load only what is new; **Réinitialiser et tout exécuter** empties its DuckDB first, so that an `INSERT` run again does not double its rows. The result of a cell is replaced by its new run in both cases.
- **Réinitialiser et tout exécuter** asks for a confirmation when the notebook holds tables created by the user, and names them **[decided]**.
- A cell can be locked **[decided]**. A locked cell never runs, whatever the button, until it is unlocked: the other cells read its result as it is, it is shown as locked rather than out of date, and the reset keeps the tables it created. A cell that creates a history table is locked, the one that adds a day to it is not.
- A statement of a Carnet cell that writes a file (`COPY ... TO`) or attaches another database reaches outside the notebook: it counts as an external write (proposal).

### Saved results

- The results are saved with the notebook, which opens again without running anything **[decided]**.
- No result is deleted automatically; the size of a notebook is shown, and an action empties its results while its queries stay **[decided]**. A run that fails keeps the last successful result, shown with its date and the error **[decided]**; the editors should do the same **[decided]** (section 8). A button at the top of the notebook empties them all but those of the locked cells **[decided]**, another one on a cell empties its own, for a very large result or after an error. An emptied cell reads as never run for those that depend on it (proposal).
- Each cell carries its dates and its dependencies **[decided]** (section 6).
- The PDF report prints these dates (proposal).

## 6. Dates and dependencies

| Date of a cell | Use |
|---|---|
| creation | information |
| last change | the change of the query is told apart from that of the name or the layout: it alone puts the result out of date (proposal) |
| last run | with its outcome: a run that failed or was stopped does not renew the data (proposal) |
| oldest dependency | date of the data: that of the oldest result read, directly or not; computed, never saved (proposal) |

- The dependencies of a Carnet cell are the results its query names, read from its SQL. They are listed both ways, what the cell reads and what reads it, to know what to refresh and to find a fault **[decided]**.
- Each dependency shows its state and the reason (proposal): up to date, never run, query changed, dependency run again since, failed, incomplete.
- **Out of date** is said only of what Prisme knows for certain (proposal). Each run saves what it ran, the text of the query, its connection, the values of its parameters, and the number of the run of each result it read. A cell is out of date when one of them differs from the present state, or when a cell it reads is itself out of date. The numbers of the runs are compared, never the dates.
- **A change in the source database is unknown to Prisme**: a table changed since the run leaves the cell up to date, and only the date of its data tells its age (proposal).
- The cell shows its state and the date of its data; the other dates and the list are in its details (proposal).
- A cycle is refused, with the names of its cells (proposal).
- Limit: what the cells of one connection share through its session (temporary tables, variables) is not read from the SQL; these cells keep the order of the document (proposal).

## 7. Report

- A notebook is exported as PDF **[decided]**, first through the print dialog of the browser **[decided]**: no dependency, and the charts of the screen.
- The styles must therefore provide for printing **[decided]**: Prisme has no print style today.
- The grid only holds the visible rows in the page: a report needs plain tables, in light colors, with a number of rows chosen per cell (proposal).

## 8. Shared with the editors

| Subject | Existing part reused | Gain for the editors |
|---|---|---|
| Queries | session, splitter, SQL editor, stop | |
| Progress | progress of the engines, counters of the exports | the same display for a result without a limit |
| Results | grid, Pivoteur, data explorer, exports | results larger than the page can hold, if they take the same store |
| Charts | | a chart of a result tab, beside the Pivoteur |
| Parameters | | the same `$name` in the queries of an editor (proposal, below) |
| Failed run | a failed **Rafraîchir** keeps the result of its tab | the same for a new run (below) |
| Saving | library, folders, badges | |

**Fields of the parameters**: Prisme finds the `$name` of the text and shows a field for each: name, type (text, number, date, boolean, list, name), value or NULL. Nothing is declared in the SQL, and no window opens at the run. The values are saved with the document. Without a `$name`, no field is shown. A `$name` without a value stops the run, with a message that names it. They are aligned above the SQL, the name and the type over the value **[decided]**: as clear as a panel on the right, without taking the width of the editor.

While a string, a comment or a quoted name is not closed, the text that follows is read as its content, and the parameters in it would vanish at each quote typed: the fields then stay as they were until the text is whole again (proposal). A field that leaves with its `$name` gives its type and its value back when the name returns (proposal).

**Failed run in an editor**: a new run removes the unpinned tabs of the previous one as it starts (`crates/server/src/recorder.rs`, `web/src/api/querySession/reducer.ts`), so an error leaves nothing of the previous result. A failed run is shown as a failed **Rafraîchir** already is **[decided]**: one tab, the error above the previous result. No button, and no second tab. Two additions, for **Rafraîchir** too: the previous result is dimmed, and a line above it gives its date. A cell of a notebook shows its error the same way.

## 9. Store of the results

- The results of the notebooks go into DuckDB first, behind an interface of storage common to the notebooks and the editors; the editors follow once it has proved itself **[decided]**. Until then, their rows stay in chunks of JSON (`result_chunks`).
- DuckDB stores the results alone, the rest of the internal database staying in SQLite **[decided]**: the reasons, their measures and their sources are in `docs/ideas/INTERNAL-DATABASE.md`.

## 10. Open questions

1. **Buttons of a cell**: one button **Exécuter** with a menu for the runs of the dependencies, or a button for each? To settle on a mock-up, together with the buttons that run the whole notebook **[decided]**.
2. **Store in the page**: settled on 2026-12-25 for the first version, which takes the grid of the editors as it is and frees the rows of a folded grid. Later, for the editors too: the store in columns of `docs/ideas/QUESTIONS.md` (section 2, "Single store of the results in the page"), or windows of rows read from DuckDB on the server?
