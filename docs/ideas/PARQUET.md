# Export as Parquet

This document gathers the ideas kept for exporting results as Parquet files, and the questions still open. Nothing is implemented: the export was postponed on 2026-12-05, before any code, as its open questions reach beyond Parquet (the path of every export format, the cells of the union and variant types). Until then, a DuckDB session writes a Parquet file by hand, under the switch **Écriture de fichiers** and within its allowed folders: `COPY (SELECT ...) TO 'D:\data\ventes.parquet' (FORMAT parquet)`. Settled points are marked **[decided]**, the others stay open (section 5).

## 1. Scope

- Every source exports as Parquet: MySQL, MariaDB, SQLite and DuckDB **[decided]**.
- The export menu offers Parquet wherever it offers CSV: the selection, the displayed result, the full result **[decided]**. Columns sharing a name refuse the export, as in CSV (`docs/ideas/EXPORTS.md`, section 2).

## 2. Writer

- The crate `parquet` (Apache, <https://crates.io/crates/parquet>, 60.2.0 on 2026-12-05) writes the files **[decided]**, through its low-level writer (`SerializedFileWriter`, a writer per column), without its default features: without Arrow, with the compression Snappy alone, in pure Rust, also the default of DuckDB and Spark. Its logical types include `VARIANT`; the encoding of a variant value would come from the crate `parquet-variant` of the same project, to check.
- Rejected: the `COPY (query) TO` of the DuckDB session of the source. It serves DuckDB alone, and the session would need to write in the exports folder, which **Dossiers autorisés** closes: the queries of the user could then read or overwrite the other exports.
- Rejected: an instance of DuckDB of Prisme, apart from the sessions, fed with the rows then `COPY ... TO`: the crate writes the file directly.

## 3. One path for every format

- The server writes every format, for the selection and the displayed result too, from the cells the page sends to a route that returns the file **[decided]**: CSV and Parquet, and the formats to come. `web/src/components/result/csv.ts` then leaves the page, and the reference files of `tests/fixtures/export/` serve the Rust tests alone.
- The clipboard follows the same path **[decided]**: Ctrl+C on the selection, the CTE and the `IN` clause are written by the server. A browser lets a page write in the clipboard only during the gesture of the user: the page hands the answer of the server to the clipboard as a promise (`navigator.clipboard.write([new ClipboardItem({ 'text/plain': promise })])`), which Chrome, Firefox and Safari accept; to check in the three.

## 4. Types

Each column takes the Parquet type of its original type, nullable (a NULL is an absent value):

| Original type | Parquet type |
|---|---|
| boolean | `BOOLEAN` |
| integer | `INT64` (`UINT64` for a `BIGINT UNSIGNED`) |
| decimal | `DECIMAL(p, s)`, read in the name of the type |
| float | `DOUBLE` |
| date, time, timestamp | `DATE`, `TIME`, `TIMESTAMP` in microseconds, adjusted to UTC with a time zone |
| UUID | `UUID` |
| binary | `BYTE_ARRAY` |
| JSON | `JSON` |
| text and the rest (enum, set, bit, geometry, interval) | `STRING`, the text the grid shows |

- The nested types of DuckDB keep their structure **[decided]**: a list becomes a `LIST`, a map a `MAP`, a structure a group, as DuckDB writes them. Their text, the one the grid shows, reads back without ambiguity once the full type of the column is known (`STRUCT(a INTEGER, b DECIMAL(2,1)[])[]`): a string is quoted when it holds a special character, its quote escaped by a backslash, and a NULL stays bare where the string `'NULL'` is quoted (`docs/reference/SQL-COMPARISON.md`, section 7).
- The union and variant types are kept too **[decided]**: DuckDB writes a union as a group, the tag of its member then a field per member, and a variant as the `VARIANT` of Parquet (a binary value, its metadata and a typed value, section 7). Their text does not tell the member of a union (`3` for the integer 3 as for the string `'3'` of a `UNION(n INTEGER, s VARCHAR)`), nor the type of a variant (`42`), which changes from one row to the other: the column type alone does not give them.

## 5. Open questions

1. How the DuckDB connector hands the member of a union and the type of a variant, for each value, to the page and to the server (a cell today is a text or NULL, `string | null`):
   - (a) beside the text: a cell of these columns carries its text and its type (`{ text: '3', type: 'n' }`), the grid showing `3`, the exports reading the type; the cells change in the connector, the store of the results and the page, for these two families alone;
   - (b) in the text, as DuckDB writes a literal (`union_value(n := 3)`, `42::INTEGER`): the grid shows the longer text, nothing else changes.
2. The route of the formats: its name, the size of the selection it takes (a displayed result of a million cells), and whether the page sends the cells or the server reads them again from the rows of the result saved in the internal database (`crates/server/src/recorder.rs`).
3. The size of a row group of the full export, written as the rows arrive (DuckDB writes 122,880 rows per group, `docs/reference/SQL-COMPARISON.md`, section 7).
