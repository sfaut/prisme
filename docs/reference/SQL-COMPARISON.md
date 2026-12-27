# Comparison of the SQL engines

Reference of the behaviours that vary from one SQL engine to another: the SQL standard, MySQL, MariaDB, PostgreSQL, SQLite, DuckDB and ClickHouse. The dialect of the Pivoteur (ANSI SQL first, the rest borrowed from the other engines, `docs/roadmaps/PIVOTER.md`) decides its rules from it, and the translation between dialects finds its differences in it.

Each value is measured on the engine (`node bench/sql/run.mjs`, section 2) or quoted from a source given with its link (section 5): nothing is written from memory. The file is a reference kept up to date: a new case, a new version of an engine or a new source updates its entry, with the date of the measure.

## 1. Engines and sources

Measured on 2026-11-02, on 2026-11-05 for the cases of `GROUP_CONCAT` added to section 3.6 (`agg.group_concat_*`, `agg.cut_bytes`), and on 2026-12-05 for the cases of the summary of a table (section 3.20, `summary.*`):

| Engine | Versions | Where |
|---|---|---|
| MySQL | 8.0.11, 9.7.4, 26.10.0 | servers `mysql-oldest`, `mysql-lts`, `mysql-latest` of `compose.yaml` |
| MariaDB | 10.6.3, 12.3.3, 13.0.2 | servers `mariadb-oldest`, `mariadb-lts`, `mariadb-latest` of `compose.yaml` |
| PostgreSQL | 18.6 | container `prisme-probe-postgresql-18.6` (image `postgres:latest` of 2026-10-06) |
| SQLite | 3.53.4 | `node:sqlite` of Node 26.7.0, in memory; Prisme bundles SQLite 3.54.1 (`libsqlite3-sys` 0.40.0), measured in section 6 |
| ClickHouse | 26.12.4.14 | container `prisme-probe-clickhouse-26.12.4.14`, measured on 2026-12-22 (compared from its documentation alone before); through Prisme's client in section 9 |
| DuckDB | 2.0.0, 2.0.1 | `@duckdb/node-api` 2.0.0-r.1, in memory; 2.0.1-r.1 measured again on 2026-12-02: the same values; Prisme embeds 2.0.1, measured in section 7 |

Settings the values depend on, as the engines start (cases `info.*`):

| Setting | MySQL | MariaDB | PostgreSQL | DuckDB |
|---|---|---|---|---|
| Collation of the connection | `utf8mb4_0900_ai_ci` | `utf8mb4_general_ci` (10.6.3), `utf8mb4_uca1400_ai_ci` (12.3.3, 13.0.2) | `en_US.utf8` (collation of the database) | none (`default_collation` empty) |
| Pad attribute of that collation | `NO PAD` | no column `PAD_ATTRIBUTE` (10.6.3), `PAD SPACE` (12.3.3, 13.0.2) | | |
| `sql_mode` | `ONLY_FULL_GROUP_BY, STRICT_TRANS_TABLES, NO_ZERO_IN_DATE, NO_ZERO_DATE, ERROR_FOR_DIVISION_BY_ZERO, NO_ENGINE_SUBSTITUTION` | `STRICT_TRANS_TABLES, ERROR_FOR_DIVISION_BY_ZERO, NO_AUTO_CREATE_USER, NO_ENGINE_SUBSTITUTION` | | |
| `group_concat_max_len` | 1024 | 1048576 | | |
| `default_week_format` | 0 | 0 | | |
| `div_precision_increment` | 4 | 4 | | |
| Names of days and months | `en_US` | `en_US` | `en_US.utf8` (`lc_time`) | |
| Time zone | `SYSTEM` (UTC in the container) | `SYSTEM` (UTC in the container) | `Etc/UTC` | `Europe/Paris` (the machine) |
| Order of NULL | | | | `NULLS_LAST` (`default_null_order`) |
| `ieee_floating_point_ops` | | | | `true` |

The SQL standard (ISO/IEC 9075) is not free: its text is read in a public draft of SQL-92 and in the grammars of SQL:1999, SQL:2003 and SQL:2016, cited by these abbreviations:

- **SQL-92**: draft of July 1992 ("Second Informal Review Draft"), with its subclause, General Rule (GR) or Syntax Rule (SR);
- **BNF99**, **BNF2003**: the grammars of SQL:1999 and SQL:2003;
- **G2016**: the grammar of the Foundation of SQL:2016. A grammar gives the syntax, without the semantics: "absent from G2016" means absent from the grammar of the Foundation.

## 2. Measuring again

From the root of the repository, the development servers started (`docker compose up --detach --wait`):

```
node bench/sql/run.mjs
```

`bench/sql/cases.mjs` lists the cases: a key, the expression run by default, and the form of each engine that writes the same question otherwise (`CAST(x AS SIGNED)` in MySQL for `CAST(x AS INTEGER)`, `STRFTIME` in SQLite). An engine that refuses the default form keeps it: its error is the measure. The command starts the containers of PostgreSQL and of ClickHouse when they are stopped, then stops them again; it installs `@duckdb/node-api` in `target/sql-comparison/` on its first run, outside the dependencies of Prisme. It prints the table of the values, one column per server, and writes the values, the types, the warnings and the errors to `target/sql-comparison/results.json`.

A new case goes into `bench/sql/cases.mjs`, then its values into this file, with the standard when a source covers it.

The progress of a running statement (section 3.19), measured by two connections at once, has its own script:

```
node bench/sql/progress.mjs
node bench/sql/progress-postgresql.mjs
```

## 3. Comparison by subject

Notation: `1` and `0` are the integers that MySQL, MariaDB and SQLite give for true and false, `true` and `false` the booleans of PostgreSQL and DuckDB. "warning" means a value given with a warning of the server. "error" is the error of the engine, with its code for MySQL and MariaDB. One value for MySQL or MariaDB means the same value on its three versions. The expression is the default form of `bench/sql/cases.mjs`.

### 3.1 Comparison of texts

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `text.case` | `'FR' = 'fr'` | collation (SQL-92 4.2, 8.2) | `1` | `1` | `false` | `0` | `false` | `0` |
| `text.accent` | `'e' = 'é'` | collation | `1` | `1` | `false` | `0` | `false` | `0` |
| `text.trailing_space` | `'a' = 'a '` | true with `PAD SPACE`, false with `NO PAD` (SQL-92 8.2 GR 3) | `0` | `1` | `false` | `0` | `false` | `0`: a prefix is shorter |
| `text.trailing_space_bin` | `'a' = 'a ' COLLATE utf8mb4_bin` | | `1` | `1` | | | | |
| `text.trailing_space_0900_bin` | `'a' = 'a ' COLLATE utf8mb4_0900_bin` | | error 1273 on 8.0.11, `0` on 9.7.4 and 26.10.0 | error 1273 on 10.6.3, `0` on 12.3.3 and 13.0.2 | | | | |
| `text.trailing_space_nopad_bin` | `'a' = 'a ' COLLATE utf8mb4_nopad_bin` | | error 1273 | `0` | | | | |
| `text.like_case` | `'ABC' LIKE 'abc'` | collation | `1` | `1` | `false` | `1` | `false` | `0` |
| `text.like_accent_case` | `'É' LIKE 'é'` | collation | `1` | `1` | `false` | `0` | `false` | `0` |
| `text.order` | `'a' < 'B'` | collation | `1` | `1` | `true` | `0` | `false` | `0`: byte order |
| `text.least` | `LEAST('a', 'B')` | `GREATEST` / `LEAST`: SQL:2023 | `a` | `a` | `a` | `B` (`MIN`) | `B` | `B` |
| `text.replace_case` | `REPLACE('aA', 'a', 'x')` | | `xA` | `xA` | `xA` | `xA` | `xA` | `xA` |
| `text.upper_sharp_s` | `UPPER('ß')` | `SS`, an example named by the standard according to PostgreSQL (section 5); its text is not read | `ß` | `ß` | `ß` | `ß` | `ẞ` (U+1E9E) | `ß` |
| `agg.distinct_case` | distinct aggregated texts of `fr`, `FR`, `Fr` | | `fr` | `fr` | `fr,Fr,FR` | `FR,Fr,fr` | `FR,Fr,fr` | error 62 (`SYNTAX_ERROR`) |
| `agg.order_case` | aggregated texts of `b`, `B`, `a`, `A` in order | | `A a B b` | `A a B b` | `a A b B` | `A B a b` | `A B a b` | error 62 (`SYNTAX_ERROR`): refused as `agg.string_agg` |

The standard leaves case, accents and trailing spaces to the collation; the default collation of an implementation-defined repertoire is implementation-defined (SQL-92 4.2). MySQL and MariaDB compare by their collation, insensitive to case and accents by default, and differ on trailing spaces: the collation of MySQL is `NO PAD`, that of MariaDB `PAD SPACE` (section 1; MariaDB 10.6.3 does not show the attribute, and ignores trailing spaces as well). Under these collations, `DISTINCT` keeps one value of `fr`, `FR` and `Fr` (`fr` in the measure). PostgreSQL orders by the locale of the database (`en_US.utf8`: lower case first), and stays exact on equality. SQLite and DuckDB compare the bytes, as ClickHouse; `LIKE` of SQLite ignores the case of the ASCII letters only: `'É' LIKE 'é'` is false. The binary collation `utf8mb4_bin` ignores trailing spaces (`PAD SPACE`) on MySQL and MariaDB; the binary collations without padding are `utf8mb4_0900_bin` (MySQL 9.7.4 and 26.10.0, MariaDB 12.3.3 and 13.0.2) and `utf8mb4_nopad_bin` (MariaDB), and MySQL 8.0.11 has none.

### 3.2 Texts read as numbers

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `num.text_digits` | `'12' + 1` | error: operands of an arithmetic must be numeric (SQL-92 6.12 SR 4) | `13` (DOUBLE) | `13` (DOUBLE) | `13` (integer) | `13` | error: no best candidate for `+(STRING_LITERAL, INTEGER_LITERAL)` | error 43 (`ILLEGAL_TYPE_OF_ARGUMENT`) |
| `num.text_prefix` | `'12abc' + 1` | error | `13`, warning | `13`, warning | error: invalid input syntax for type integer | `13` | error | error 43 (`ILLEGAL_TYPE_OF_ARGUMENT`) |
| `num.text_letters` | `'abc' + 0` | error | `0`, warning | `0`, warning | error | `0` | error | error 43 (`ILLEGAL_TYPE_OF_ARGUMENT`) |
| `num.text_exponent` | `'1e2' + 0` | error | `100` | `100` | error | `100.0` | error | error 43 (`ILLEGAL_TYPE_OF_ARGUMENT`) |
| `num.text_spaces` | `' 12 ' + 0` | error | `12` | `12` | `12` | `12` | error | error 43 (`ILLEGAL_TYPE_OF_ARGUMENT`) |
| `num.text_equals_zero` | `'abc' = 0` | error: text and number are not comparable (SQL-92 8.2 SR 3) | `1`, warning | `1`, warning | error | `0` | error: could not convert string `'abc'` to INT32 | error 53 (`TYPE_MISMATCH`) |
| `num.text_vs_number` | `'10' > 9` | error | `1` | `1` | `true` | `1` | `true` | `1` (UInt8) |
| `num.text_vs_text` | `'10' > '9'` | false (texts) | `0` | `0` | `false` | `0` | `false` | `0` (UInt8) |

PostgreSQL reads an untyped literal with the type of the other operand (`'12'` as an integer), and refuses a text that is no integer. DuckDB refuses the arithmetic between a text literal and a number, but converts the text to compare it.

### 3.3 Conversions (`CAST`)

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `cast.int_letters` | `CAST('abc' AS INTEGER)` | exception 22018, invalid character value for cast (SQL-92 6.10 GR 3b) | `0`, warning (`AS SIGNED`) | `0`, warning | error | `0` | error | error 6 (`CANNOT_PARSE_TEXT`): `toInt32OrNull` gives NULL |
| `cast.int_prefix` | `CAST('12abc' AS INTEGER)` | exception 22018 | `12`, warning | `12`, warning | error | `12` | error | error 6 (`CANNOT_PARSE_TEXT`) |
| `cast.int_text_fraction` | `CAST('1.5' AS INTEGER)` | as `CAST(1.5 AS INTEGER)` (SQL-92 6.10 GR 3b) | `1`, warning | `1`, warning | error | `1` | `2` | error 6 (`CANNOT_PARSE_TEXT`) |
| `cast.int_decimal_fraction` | `CAST(1.5 AS INTEGER)` | rounding or truncation, implementation-defined (SQL-92 6.10 GR 3a) | `2` | `2` | `2` | `1` | `2` | `1` |
| `cast.int_decimal_negative_half` | `CAST(-2.5 AS INTEGER)` | implementation-defined | `-3` | `-3` | `-3` | `-2` | `-3` | `-2` |
| `cast.int_ansi_name` | `CAST('7' AS INTEGER)` | valid | error 1064: `INTEGER` refused, `SIGNED` expected | `7` | `7` | `7` | `7` | `7` |
| `cast.decimal_letters` | `CAST('abc' AS DECIMAL(10,2))` | exception 22018 | `0.00`, warning | `0.00`, warning | error | `0` | error | error 6 (`CANNOT_PARSE_TEXT`) |
| `cast.decimal_half` | `CAST('1.005' AS DECIMAL(10,2))` | implementation-defined | `1.01` | `1.01` | `1.01` | `1.005` (no decimal type) | `1.01` | `1` |
| `cast.decimal_overflow` | `CAST('9999' AS DECIMAL(3,1))` | exception 22003, numeric value out of range (SQL-92 6.10 GR 3a) | `99.9`, warning: the largest value | `99.9`, warning | error: numeric field overflow | `9999` | error | `9999`: the precision is not checked |
| `cast.date_impossible` | `CAST('2026-02-30' AS DATE)` | exception 22018 (SQL-92 6.10 GR 9) | NULL, warning | NULL, warning | error: date/time field value out of range | `2026-03-02` (`DATE()`, day carried over) | error | `2026-03-02`: the days beyond the month go on into the next one |
| `cast.date_letters` | `CAST('abc' AS DATE)` | exception 22018 | NULL, warning | NULL, warning | error | NULL | error | error 38 (`CANNOT_PARSE_DATE`) |
| `cast.date_short_parts` | `CAST('2026-1-5' AS DATE)` | | `2026-01-05` | `2026-01-05` | `2026-01-05` | NULL | `2026-01-05` | `2026-01-05` |
| `cast.date_compact` | `CAST('20260115' AS DATE)` | | `2026-01-15` | `2026-01-15` | `2026-01-15` | NULL | error: expected format is YYYY-MM-DD | `2026-01-15` |
| `cast.date_from_timestamp_text` | `CAST('2026-01-15 10:30:00' AS DATE)` | | `2026-01-15` | `2026-01-15` | `2026-01-15` | `2026-01-15` | `2026-01-15` | `2026-01-15` |
| `cast.timestamp_from_date_text` | `CAST('2026-01-15' AS TIMESTAMP)` | | `2026-01-15 00:00:00` (`AS DATETIME`) | `2026-01-15 00:00:00` | `2026-01-15 00:00:00` | `2026-01-15 00:00:00` | `2026-01-15 00:00:00` | `2026-01-15 00:00:00` |
| `cast.timestamp_bad_hour` | `CAST('2026-01-15 25:00:00' AS TIMESTAMP)` | exception 22018 | NULL, warning | NULL, warning | error | NULL | error | `2026-01-16 01:00:00`: goes on into the next day |
| `cast.try_cast` | `TRY_CAST('abc' AS INTEGER)` | absent from G2016 | error 1064 | error 1064 | error: syntax | error: syntax | NULL | NULL: NULL, a Nullable(Int32) |
| `cast.varchar_decimal` | `CAST(1.50 AS VARCHAR(10))` | | `1.50` (`AS CHAR(10)`) | `1.50` | `1.50` | `1.5` | `1.50` | `1.5` |
| `cast.varchar_no_length` | `CAST(12 AS VARCHAR)` | `VARCHAR` takes a length (SQL-92 6.1) | `12` (`AS CHAR`) | `12` | `12` | `12` | `12` | `12` |
| `cast.char_no_length` | `CAST('abc' AS CHAR)` | `CHAR(1)`: a length of 1 when it is omitted (SQL-92 6.1 SR 4) | `abc` | `abc` | `a` (character) | `abc` | `abc` | `abc` |
| `cast.varchar_date` | `CAST(DATE '2026-01-15' AS VARCHAR(20))` | `DATE '2026-01-15'`: the shortest literal of the value (SQL-92 6.10 GR 6e); later versions not read | `2026-01-15` (`AS CHAR(20)`) | `2026-01-15` | `2026-01-15` | `2026-01-15` (`DATE('2026-01-15')`) | `2026-01-15` | `2026-01-15` |
| `cast.varchar_short_text` | `CAST('abc' AS VARCHAR(2))` | `ab`, warning 01004, string data, right truncation (SQL-92 6.10 GR 6c) | `ab`, warning (`AS CHAR(2)`) | `ab`, warning | `ab` | `abc` | `abc` | `abc`: the length is ignored |
| `cast.varchar_short_number` | `CAST(123 AS VARCHAR(2))` | exception 22001, string data, right truncation (SQL-92 6.10 GR 6a) | `12`, warning (`AS CHAR(2)`) | `12`, warning | `12` | `123` | `123` | `123` |
| `cast.varchar_short_date` | `CAST(DATE '2026-01-15' AS VARCHAR(4))` | exception 22001 (SQL-92 6.10 GR 6e) | `2026`, warning (`AS CHAR(4)`) | `2026`, warning | `2026` | `2026-01-15` (`DATE('2026-01-15')`) | `2026-01-15` | `2026-01-15` |
| `cast.char_padding` | `CONCAT(CAST('a' AS CHAR(3)), '\|')` | completed with spaces (SQL-92 6.10 GR 5c); no `CONCAT` | `a\|` | `a\|` | `a  \|` | `a\|` | `a\|` | `a\|` |

MySQL and MariaDB never stop on an invalid value: they give 0 or NULL, with a warning, and keep the prefix of a text that starts with digits. PostgreSQL and DuckDB raise an error, as the standard. SQLite converts what it can, without a warning. DuckDB offers `TRY_CAST` for NULL; ClickHouse, the functions `…OrNull`, `…OrZero` and `…OrDefault`.

Beyond the length of a `CAST`, the standard cuts a text with a warning, and stops on a number or a date. MySQL, MariaDB and PostgreSQL cut all three, the first two with a warning; SQLite and DuckDB ignore the length.

### 3.4 Division and integers

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `div.by_zero` | `1 / 0` | exception 22012, division by zero (SQL-92 6.12 GR 4) | NULL, warning | NULL, warning | error: division by zero | NULL | `inf` (DOUBLE) | `inf` (Float64) |
| `div.modulo_zero` | `MOD(1, 0)` | `MOD`: SQL:1999 (BNF99) | NULL, warning | NULL, warning | error | NULL (`1 % 0`) | error: division by zero | error 153 (`ILLEGAL_DIVISION`) |
| `div.integers` | `7 / 2` | exact numeric, precision and scale implementation-defined (SQL-92 6.12 SR 1d) | `3.5000` (DECIMAL) | `3.5000` (DECIMAL) | `3` (integer) | `3` | `3.5` (DOUBLE) | `3.5` (Float64) |
| `div.third` | `1 / 3` | implementation-defined | `0.3333` | `0.3333` | `0` | `0` | `0.3333333333333333` | `0.3333333333333333` (Float64) |
| `div.decimal_third` | `1.0 / 3` | implementation-defined | `0.33333` | `0.33333` | `0.33333333333333333333` (numeric) | `0.33333333333333332` (REAL) | `0.3333333333333333` (DOUBLE) | `0.3333333333333333` (Float64) |
| `div.negative_modulo` | `MOD(-7, 3)` | | `-1` | `-1` | `-1` | `-1` (`%`) | `-1` | `-1` (Int16) |
| `div.decimal_modulo` | `MOD(10, 3.5)` | | `3.0` | `3.0` | `3.0` | `1.0` (`%` reads integers) | `3.0` | `3` (Float64) |
| `int.bigint_overflow` | `CAST(9223372036854775807 AS BIGINT) + 1` | exception 22003 (SQL-92 6.12 GR 5a) | error 1690 | error 1690 | error: bigint out of range | `9.2233720368547758e+18` (REAL) | error: overflow | `-9223372036854775808` (Int64) |
| `int.beyond_double` | `CAST(9007199254740993 AS BIGINT) + 1` | | `9007199254740994` | `9007199254740994` | `9007199254740994` | `9007199254740994` | `9007199254740994` | `9007199254740994` (Int64) |

The scale of a division of MySQL and MariaDB is that of the dividend plus `div_precision_increment` (4). DuckDB divides integers in floating point, as ClickHouse: `7 / 2` gives a DOUBLE, and `1 / 0` gives `inf`. Its `MOD(1, 0)` raises an error, whose message proposes `TRY(…)` to get NULL.

### 3.5 NULL

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `null.concat_pipes` | `'a' \|\| NULL` | NULL (SQL-92 6.13 GR 2a) | NULL, warning (`\|\|` is `OR`) | NULL, warning | NULL | NULL | NULL | NULL |
| `null.concat_function` | `CONCAT('a', NULL)` | no `CONCAT` (absent from G2016) | NULL | NULL | `a` | `a` | `a` | NULL |
| `null.concat_ws` | `CONCAT_WS(',', 'a', NULL, 'b')` | | `a,b` | `a,b` | `a,b` | `a,b` | `a,b` | NULL |
| `null.greatest` | `GREATEST(1, NULL)` | NULL (SQL:2023, feature T054) | NULL | NULL | `1` | NULL (`MAX(1, NULL)`) | `1` | `1`: NULL before 24.12 |
| `null.in_list` | `1 IN (NULL, 2)` | unknown | NULL | NULL | NULL | NULL | NULL | `0` |
| `null.not_in_list` | `1 NOT IN (NULL, 2)` | unknown: `NOT (x IN …)` (SQL-92 8.4) | NULL | NULL | NULL | NULL | NULL | `1` |
| `null.not_in_found` | `2 NOT IN (NULL, 2)` | false | `0` | `0` | `false` | `0` | `false` | `0` |
| `null.not_in_of_null` | `NULL NOT IN (1, 2)` | unknown | NULL | NULL | NULL | NULL | NULL | NULL |
| `null.between_includes_bounds` | `1 BETWEEN 1 AND 1` | true: `x >= a AND x <= b` (SQL-92 8.3) | `1` | `1` | `true` | `1` | `true` | `1` |
| `null.between_bounds_reversed` | `5 BETWEEN 10 AND 1` | false | `0` | `0` | `false` | `0` | `false` | `0` |
| `null.not_between_bounds_reversed` | `5 NOT BETWEEN 10 AND 1` | true | `1` | `1` | `true` | `1` | `true` | `1` |
| `null.between_of_null` | `NULL BETWEEN 1 AND 10` | unknown | NULL | NULL | NULL | NULL | NULL | NULL |
| `null.not_between_of_null` | `NULL NOT BETWEEN 1 AND 10` | unknown | NULL | NULL | NULL | NULL | NULL | NULL |
| `null.between_null_bound_inside` | `5 BETWEEN 1 AND NULL` | unknown | NULL | NULL | NULL | NULL | NULL | NULL |
| `null.between_null_bound_outside` | `5 BETWEEN 10 AND NULL` | false: `5 >= 10` is false | `0` | `0` | `false` | `0` | `false` | `0` |
| `null.is_distinct_from` | `NULL IS DISTINCT FROM NULL` | false (distinct predicate, BNF99) | error 1064 | error 1064 | `false` | `0` | `false` | `0` |
| `null.sort_asc_first` | NULL first in `ORDER BY x` | implementation-defined, all NULLs on one side (SQL-92 13.1) | yes | yes | no | yes | no | `0`: values, then NaN, then NULL |
| `null.sort_desc_first` | NULL first in `ORDER BY x DESC` | implementation-defined | no | no | yes | no | no | `0` |
| `null.sort_nulls_last` | `ORDER BY x NULLS LAST` | SQL:2003 (BNF2003, absent from BNF99) | error 1064 | error 1064 | accepted | accepted | accepted | `0` |

MySQL, MariaDB and SQLite take NULL as the smallest value, PostgreSQL as the largest. DuckDB and ClickHouse put NULL last in both directions. PostgreSQL ignores NULL in `GREATEST` and `LEAST` on purpose, against the standard, which it says in its documentation.

`BETWEEN` and `NOT IN` give the same answers everywhere, measured on 2026-11-02. Their conditions keep a row only when they are true: `x NOT IN (…)` leaves out the rows where `x` is NULL, whatever the list, and a NULL in the list leaves nothing. The filters of the Pivoteur follow them; the list of `Hors de la liste` does not offer NULL, which would empty the table.

### 3.6 Aggregates

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `agg.group_by_repeated` | Number of groups of `GROUP BY k, k` of `a`, `a` and `b` | | `2` | `2` | `2` | `2` | `2` | `2` |
| `agg.listagg` | `LISTAGG(k, ',') WITHIN GROUP (ORDER BY k)` | SQL:2016, feature T625; its argument is a text, a `<character value expression>` (10.9) | error 1064 | error 1305 (10.6.3), 1064 (12.3.3, 13.0.2) | error: function `listagg` does not exist | error: syntax | error: unknown ordered aggregate | error 62 (`SYNTAX_ERROR`): no `ORDER BY` inside an aggregate: `groupConcat`, `arraySort(groupArray(k))` |
| `agg.listagg_order_inside` | `LISTAGG(k, ',' ORDER BY k)` | | error 1064 | error 1064 | error | error: no such function | `a,b` | error 62 (`SYNTAX_ERROR`) |
| `agg.string_agg` | `STRING_AGG(k, ',' ORDER BY k)` | | error 1064 | error 1064 | `a,b` | `a,b` | `a,b` | error 62 (`SYNTAX_ERROR`) |
| `agg.string_agg_number` | `STRING_AGG(k, ',' ORDER BY k)` of 2 and 1 | | error 1064 | error 1064 | error: function `string_agg(integer, unknown)` does not exist | `1,2` | `1,2` | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat` | `GROUP_CONCAT(k ORDER BY k SEPARATOR ',')` | | `a,b` | `a,b` | error: syntax | `a,b` (`GROUP_CONCAT(k, ',' ORDER BY k)`) | error: syntax | `a,b`: form `arrayStringConcat(arraySort(groupArray(k)), ',')` |
| `agg.default_separator` | `GROUP_CONCAT(k)` of 1 and 2 | | `1,2` | `1,2` | error: function `group_concat` does not exist | `1,2` | `1,2` | `12` |
| `agg.group_concat_limit` | `GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 2 OFFSET 1)` of `b`, `a`, `c` | | error 1064 | `b,c` | error: syntax | error: syntax | error: syntax | `b,c` |
| `agg.group_concat_offset_beyond` | `GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 2 OFFSET 5)` of `b`, `a`, `c` | | error 1064 | empty, not NULL | error: syntax | error: syntax | error: syntax | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat_limit_zero` | `GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 0)` of `b`, `a`, `c` | | error 1064 | empty, not NULL | error: syntax | error: syntax | error: syntax | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat_null` | `b`, NULL and `a` aggregated in order (`GROUP_CONCAT`, `STRING_AGG`) | `LISTAGG` removes NULL (modern-sql.com) | `a,b` | `a,b` | `a,b` | `a,b` | `a,b` | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat_all_null` | two NULL aggregated | NULL when no value remains (modern-sql.com) | NULL | NULL | NULL | NULL | NULL | NULL |
| `agg.group_concat_desc` | `b`, `a` and `c` aggregated in descending order | | `c,b,a` | `c,b,a` | `c,b,a` | `c,b,a` | `c,b,a` | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat_order_null` | `a`, `b` and `c` aggregated in the order of the keys 2, NULL and 1 | | `b,c,a` | `b,c,a` | `c,a,b` | `b,c,a` | `c,a,b` | error 62 (`SYNTAX_ERROR`) |
| `agg.group_concat_order_null_desc` | the same, in descending order of the keys | | `a,c,b` | `a,c,b` | `b,a,c` | `a,c,b` | `a,c,b` | error 62 (`SYNTAX_ERROR`) |
| `agg.cut` | length of two texts of 600 characters aggregated | `ON OVERFLOW ERROR` by default, exception 22001 | `1024`, warning (`group_concat_max_len`) | `1201` | `1201` | `1201` | `1201` | `1201` |
| `agg.cut_bytes` | length of two texts of 600 `é` aggregated (two bytes each) | | `512`, warning (`group_concat_max_len`, in bytes) | `1201` | `1201` | `1201` | `1201` | `1201` |
| `agg.filter` | `SUM(k) FILTER (WHERE k > 1)` | SQL:2003, feature T612 | error 1064 | error 1064 | `5` | `5` | `5` | `5`: `sumIf` too |
| `agg.avg_integers` | `AVG(k)` of 1 and 2 | exact numeric, precision and scale implementation-defined (SQL-92 6.5 GR) | `1.5000` (DECIMAL) | `1.5000` (DECIMAL) | `1.5000000000000000` (numeric) | `1.5` (REAL) | `1.5` (DOUBLE) | `1.5` |
| `agg.avg_decimal` | `AVG(k)` of 1.25 and 2.50 | | `1.875000` (DECIMAL) | `1.875000` (DECIMAL) | `1.8750000000000000` (numeric) | `1.875` (REAL) | `1.875` (DOUBLE) | `1.875` |
| `agg.avg_rounded` | `AVG(k)` of 1, 2 and 2 | | `1.6667` | `1.6667` | `1.6666666666666667` | `1.6666666666666667` | `1.6666666666666667` | `1.6666666666666667` |
| `agg.avg_rounded_negative` | `AVG(k)` of -1, -2 and -2 | | `-1.6667` | `-1.6667` | `-1.6666666666666667` | `-1.6666666666666667` | `-1.6666666666666667` | `-1.6666666666666667` |
| `agg.avg_half` | `AVG(k)` of 1 and 31 times 0 | | `0.0313` | `0.0313` | `0.03125000000000000000` | `0.03125` | `0.03125` | `0.03125` |
| `agg.avg_no_value` | `AVG(k)` of NULL | | NULL | NULL | NULL | NULL | NULL | NULL |
| `agg.avg_distinct` | `AVG(DISTINCT k)` of 1, 1 and 2 | | `1.5000` | `1.5000` | `1.5000000000000000` | `1.5` | `1.5` | `1.5` |
| `agg.sum_distinct` | `SUM(DISTINCT k)` of 1, 1 and 2 | | `3` | `3` | `3` | `3` | `3` | `3` |
| `agg.sum_distinct_scale` | `SUM(DISTINCT k)` of 1.0 and 1.00 | | `1.00` | `1.00` | `1.0` | `1.0` | `1.00` | `1` |
| `agg.count_distinct_scale` | `COUNT(DISTINCT k)` of 1.0 and 1.00 | | `1` | `1` | `1` | `1` | `1` | `1` |
| `agg.distinct_nan` | `COUNT(DISTINCT k)` of two `NaN` | | error 1064 (8.0.11), `1`, warning (9.7.4, 26.10.0) | error 1064 | `1` | `1` | `1` | `1` |
| `agg.distinct_negative_zero` | `COUNT(DISTINCT k)` of `0e0` and `-0e0` | | `2` (8.0.11), `1` (9.7.4, 26.10.0) | `2` (10.6.3), `1` (12.3.3, 13.0.2) | `1` | `1` | `1` | `1` |
| `agg.max_nan` | `MAX(k)` of `NaN` and 1 | | error 1064 (8.0.11), `1`, warning (9.7.4, 26.10.0) | error 1064 | `NaN` | `1.0` | `nan` | `1` |
| `agg.min_nan` | `MIN(k)` of `NaN` and 1 | | error 1064 (8.0.11), `0`, warning (9.7.4, 26.10.0) | error 1064 | `1` | `0.0` | `1.0` | `1` |
| `agg.min_text` | `MIN(k)` of `b`, `B`, `a`, `A` | | `a` | `a` | `a` | `A` | `A` | `A` |
| `agg.max_text` | `MAX(k)` of `b`, `B`, `a`, `A` | | `b` | `b` | `B` | `b` | `b` | `b` |
| `agg.having_rollup_total` | Total line of `GROUP BY ROLLUP(k) HAVING SUM(v) > 100` of 370, 100, 350 and 30 (`GROUP BY k WITH ROLLUP` on MySQL and MariaDB) | `ROLLUP`: SQL:1999, feature T431; `HAVING` keeps or drops the total as one more group | `850` | `850` | `850` | error: no such function: `ROLLUP` | `850` | `0` |
| `agg.having_null` | Number of groups left by `HAVING SUM(v) <> 0`, of a group of NULL and of a group of 1 | a group whose condition is not true leaves | `1` | `1` | `1` | `1` | `1` | `1` |

On exact numbers, MySQL and MariaDB give `AVG` at the scale of the column + 4 (`div_precision_increment`), rounded away from zero, a tie included (`agg.avg_half`). `DISTINCT` compares numbers by value: `1.0` and `1.00` are one value on every engine. `MIN` and `MAX` of texts follow the collation of the connection on MySQL, MariaDB and PostgreSQL, the code points on SQLite and DuckDB. Only PostgreSQL and DuckDB read a `NaN`: it is one value under `DISTINCT`, and comes after every number; MySQL reads it as 0 with a warning, and SQLite as 0. `0` and `-0` are one value, except on MySQL 8.0.11 and MariaDB 10.6.3.

`HAVING` reads the groups once `ROLLUP` has computed them: the total keeps the rows of the groups it drops (`850`, the 100 and the 30 included), and no longer adds up. The filters on a measure of the Pivoteur keep rows, and the table is computed from those that remain: the same condition gives a total of `720`. A group whose measure is NULL leaves under any comparison, as under `HAVING` (`agg.having_null`).

The standard `LISTAGG` aggregates a text, takes a literal separator and `WITHIN GROUP`, both required, and ignores NULL; none of the engines measured accepts this form. DuckDB accepts `LISTAGG` with its `ORDER BY` inside the parentheses, as `STRING_AGG`.

`GROUP_CONCAT` (MySQL, MariaDB) and `STRING_AGG` (PostgreSQL, SQLite, DuckDB) skip NULL, and give NULL without any value (`agg.group_concat_null`, `agg.group_concat_all_null`), as `LISTAGG` does. `DISTINCT` tells the texts apart by the collation of the connection: one value of `fr`, `FR` and `Fr` on MySQL and MariaDB, three on PostgreSQL, SQLite and DuckDB (`agg.distinct_case`, section 3.1). A NULL key of the `ORDER BY` follows the order of NULL of each engine (`null.sort_asc_first`, section 3.5): first in ascending order and last in descending order on MySQL, MariaDB and SQLite, last in ascending order and first in descending order on PostgreSQL, last both ways on DuckDB (`NULLS_LAST`, section 1). The separator of `GROUP_CONCAT` is a comma by default (`agg.default_separator`). Only MariaDB takes `LIMIT` and `OFFSET`, after the order (`agg.group_concat_limit`); an offset beyond the values, or `LIMIT 0`, gives an empty text, not NULL. MySQL cuts the result at `group_concat_max_len`, 1024 bytes by default, with a warning: two texts of 600 characters of two bytes keep 512 characters (`agg.cut_bytes`); the limit of MariaDB, 1048576 bytes (section 1), stays above the measures. With `ON OVERFLOW TRUNCATE` (SQL:2016), `LISTAGG` keeps the values the result can hold and adds a filler as its last element, three periods by default; with `WITH COUNT`, "the number of omitted values is put in brackets and appended to the result" (modern-sql.com, section 5). Its default is `ON OVERFLOW ERROR`.

### 3.7 Lengths

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `len.length` | `LENGTH('é')` | no `LENGTH` (absent from G2016 as a function) | `2` (bytes) | `2` | `1` | `1` | `1` | `2`: bytes |
| `len.char_length` | `CHAR_LENGTH('é')` | `1` (SQL-92 6.6) | `1` | `1` | `1` | error: no such function | `1` | `1` |
| `len.octet_length` | `OCTET_LENGTH('é')` | `2` (SQL-92 6.6) | `2` | `2` | `2` | `2` | error: no best candidate for `octet_length(STRING_LITERAL)` | `2` |
| `len.bytes` | bytes of `'é'`, in the form of each engine | `2` (SQL-92 6.6) | `2` | `2` | `2` | `2` | `2` (`STRLEN`) | `2` |
| `len.emoji_length` | `LENGTH('😀')` | | `4` | `4` | `1` | `1` | `1` | `4` |
| `len.emoji_char_length` | `CHAR_LENGTH('😀')` | `1` | `1` | `1` | `1` | error | `1` | `1` |

### 3.8 Functions on texts

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `pipes.text` | `'a' \|\| 'b'` | `ab` (SQL-92 6.13) | `0`, warnings: `\|\|` is `OR` | `0`, warnings | `ab` | `ab` | `ab` | `ab` |
| `pipes.number` | `2026 \|\| '-T'` | error: the operands are texts (SQL-92 6.13 SR 1) | `1` (`OR`), warning on 9.7.4 and 26.10.0 | `1` (`OR`), warning on 10.6.3 | `2026-T` | `2026-T` | `2026-T` | `2026-T` |
| `text.concat_number` | `CONCAT(2026, '-T')` | no `CONCAT` | `2026-T` | `2026-T` | `2026-T` | `2026-T` | `2026-T` | `2026-T` |
| `text.substring_zero` | `SUBSTRING('abc' FROM 0 FOR 2)` | `a`: positions 0 and 1, of which only 1 exists (SQL-92 6.7 GR 1) | empty | empty | `a` | `a` (`SUBSTR`) | `a` | empty |
| `text.substring_comma_zero` | `SUBSTRING('abc', 0)` | | empty | empty | `abc` | `abc` | `abc` | empty |
| `text.position` | `POSITION('b' IN 'abc')` | `2` (SQL-92 6.6) | `2` | `2` | `2` | `2` (`INSTR`) | `2` | `2` |
| `text.trim_both` | `TRIM(BOTH 'x' FROM 'xxaxx')` | `a` (SQL-92 6.7) | `a` | `a` | `a` | `a` (`TRIM(x, 'x')`) | `a` | `a` |
| `text.overlay` | `OVERLAY('abcdef' PLACING 'XY' FROM 2 FOR 3)` | `aXYef` (BNF99) | error 1064 | error 1064 | `aXYef` | error: syntax | `aXYef` | `aXYef` |
| `text.lpad_shorter` | `LPAD('abc', 2, 'x')` | | `ab` | `ab` | `ab` | error: no such function | `ab` | `ab` |
| `text.left_negative` | `LEFT('abc', -1)` | | empty | empty | `ab`: all but the last | error: no such function | `ab` | `ab`: counts from the end |

`||` is `OR` in MySQL and MariaDB under their default `sql_mode` (section 1); MySQL 9.7.4 and 26.10.0 warn that this synonym is deprecated. PostgreSQL, SQLite and DuckDB write a number joined to a text by `||` as a text.

### 3.9 Booleans

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `bool.comparison` | `(1 = 1)` | `TRUE` (BOOLEAN, SQL:1999, feature T031) | `1` (BIGINT) | `1` (INT) | `true` | `1` | `true` | `1` (UInt8) |
| `bool.comparison_plus` | `(1 = 1) + 1` | error: arithmetic on numbers only | `2` | `2` | error: no operator `boolean + integer` | `2` | error | `2` (UInt16) |
| `bool.true_plus_true` | `TRUE + TRUE` | error | `2` | `2` | error | `2` | error | `2` (UInt16) |

### 3.10 Exact numbers and rounding

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `exact.decimal_sum` | `0.1 + 0.2 = 0.3` | true: exact literals | `1` | `1` | `true` | `0` (REAL) | `true` | `0` (UInt8) |
| `exact.float_sum` | the same in DOUBLE PRECISION | | `0` | `0` | `false` | `0` | `false` | `0` (UInt8) |
| `exact.product_scale` | `0.12 * 0.123` | scale S1 + S2 (SQL-92 6.12 SR 1c): 5 | `0.01476` | `0.01476` | `0.01476` | `0.014759999999999999` (REAL) | `0.01476` (DECIMAL(7,5)) | `0.014759999999999999` (Float64) |
| `exact.product_scale_wide` | `CAST(1.5 AS DECIMAL(38,20)) * CAST(1.5 AS DECIMAL(38,20))` | scale 40 | `2.25`, 30 decimals | `2.25`, 38 decimals | `2.25`, 40 decimals | `2.25` (REAL) | error: scale 40 needed, beyond the DECIMAL type | error 69 (`ARGUMENT_OUT_OF_BOUND`) |
| `round.half_exact` | `ROUND(2.5)` | no `ROUND` (absent from G2016) | `3` | `3` | `3` | `3.0` | `3` | `2` (Float64): a literal is a Float64, rounded to even; a Decimal rounds away from zero |
| `round.half_exact_negative` | `ROUND(-2.5)` | | `-3` | `-3` | `-3` | `-3.0` | `-3` | `-2` (Float64) |
| `round.half_float` | `ROUND(2.5)` in DOUBLE PRECISION | | `2` | `2` | `2` | `3.0` | `3.0` | `2` (Float64) |
| `round.half_float_odd` | `ROUND(3.5)` in DOUBLE PRECISION | | `4` | `4` | `4` | `4.0` | `4.0` | `4` (Float64) |
| `round.decimal_places` | `ROUND(0.125, 2)` | | `0.13` | `0.13` | `0.13` | `0.13` | `0.13` | `0.12` (Float64) |
| `round.float_places` | `ROUND(1.005, 2)` in DOUBLE PRECISION | | `1.00` (8.0.11), `1` (9.7.4, 26.10.0) | `1.00` | error: no `round(double precision, integer)` | `1.0` | `1.0` | `1` (Float64) |
| `round.truncate_negative` | `TRUNC(-1.999, 2)` | | `-1.99` (`TRUNCATE`) | `-1.99` | `-1.99` | error: `TRUNC` takes one argument | `-1.99` | `-1.99` (Float64) |
| `round.tens` | `ROUND(15, -1)` | | `20` | `20` | `20` | `15.0`: negative digits read as 0 | `20` | `20` (UInt8) |
| `round.ceil_negative` | `CEIL(-1.5)` | `CEILING`: SQL:2003 (BNF2003) | `-1` | `-1` | `-1` | `-1.0` | `-1` | `-1` (Float64) |
| `type.power` | `POWER(2, 3)` | `POWER`: SQL:2003 (BNF2003) | `8` (DOUBLE) | `8` (DOUBLE) | `8` (double precision) | `8.0` | `8.0` (DOUBLE) | `8` (Float64) |

The standard rounds only in `CAST` and assignments, rounding or truncating as the implementation chooses (SQL-92 4.6, 6.10). In floating point, `ROUND(1.005, 2)` gives 1 to two decimals wherever it runs (PostgreSQL has no `ROUND` with digits for a `DOUBLE PRECISION`), as the double nearest 1.005 lies below it; the three versions of MySQL write the same value differently.

Text of a `DOUBLE` as the server sends it (text protocol), measured on 2026-11-22 on MySQL 8.0.11 and 26.10.0 and MariaDB 10.6.3 and 13.0.2, the same on the four: `1e20` gives `1e20`, `1.5e300` gives `1.5e300`, `123456789012345678e0` gives `1.2345678901234568e17`, `1e-7` gives `0.0000001`, `100e0` gives `100`, `PI()` gives `3.141592653589793`. SQLite writes its real numbers otherwise (`1.0e+20`, `100.0`, section 6). Prisme shows every number in plain decimal, without scientific notation (`docs/roadmaps/SQLITE.md`, decision 14).

### 3.11 Dates

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `date.literal` | `DATE '2026-01-15'` | valid (SQL-92 5.3) | `2026-01-15` | `2026-01-15` | `2026-01-15` | error: syntax | `2026-01-15` | `2026-01-15` |
| `date.literal_impossible` | `DATE '2026-02-30'` | syntax error: the natural rules of the Gregorian calendar (SQL-92 5.3 SR 22) | error 1525 | error 1525 | error | error: syntax | error | `2026-03-02` |
| `date.impossible_plus_day` | `CAST('2026-02-30' AS DATE) + INTERVAL '1' DAY` | exception 22018 | NULL, warning | NULL, warning | error | `2026-03-03` | error | `2026-03-03` |
| `date.add_month_end` | `DATE '2026-01-31' + INTERVAL '1' MONTH` | exception 22008, datetime field overflow: the day is kept, and 31 February is invalid (SQL-92 6.14 GR 3) | `2026-02-28` | `2026-02-28` | `2026-02-28 00:00:00` (timestamp) | `2026-03-03` (`DATE(…, '+1 month')`) | `2026-02-28 00:00:00` (TIMESTAMP) | `2026-02-28` |
| `date.date_add_month_end` | `DATE_ADD(DATE '2026-01-31', INTERVAL 1 MONTH)` | no `DATE_ADD` | `2026-02-28` | `2026-02-28` | error: syntax | error: syntax | `2026-02-28 00:00:00` (TIMESTAMP) | `2026-02-28` |
| `date.zero` | `CAST('0000-00-00' AS DATE)` | exception 22007: years 0001 to 9999 (SQL-92 6.1, table 10) | NULL, warning | `0000-00-00` | error | NULL | error | `1970-01-01`: the first day of Date |
| `date.zero_year` | `YEAR('0000-00-00')` | | NULL, warning (BIGINT on 8.0.11, YEAR on 9.7.4 and 26.10.0) | `0` | error | NULL | error | `1970` |
| `date.zero_dayname` | `DAYNAME('0000-00-00')` | | NULL, warning | NULL, warning | | | | |
| `date.zero_format` | `DATE_FORMAT('0000-00-00', '%Y-%m-%d')` | | NULL, warning | `0000-00-00` | | | | |
| `date.zero_datediff` | `DATEDIFF('0000-00-00', '2026-01-01')` | | NULL, warning | NULL, warning | | | | |
| `date.year_zero` | `CAST('0000-01-01' AS DATE)` | exception 22007 | `0000-01-01` | `0000-01-01` | error: out of range | `0000-01-01` | `0001-01-01 (BC)` | `1970-01-01`: the first day of Date; Date32 accepts `0000-01-01` (documentation) |
| `date.time_beyond_day` | `TIME '25:00:00'` | invalid: hours 00 to 23 (SQL-92 6.1, table 10) | `25:00:00` (TIME) | `25:00:00` | error: field value out of range | NULL (`TIME()`) | error: time field value out of range | error 62 (`SYNTAX_ERROR`) |
| `date.dst_hour` | `EXTRACT(HOUR FROM TIMESTAMP '2026-03-29 02:30:00')` | | `2` (`HOUR`) | `2` | `2` | `02` (`STRFTIME('%H')`) | `2` | `2` |
| `date.equals_text` | `DATE '2026-01-15' = '2026-01-15'` | error: a date and a text are not comparable (SQL-92 4.5) | `1` | `1` | `true` | `1` (two texts) | `true` | `1` |
| `date.equals_timestamp_text` | `DATE '2026-01-15' = '2026-01-15 00:00:00'` | error | `1` | `1` | `true` | `0` (two texts) | `true` | error 53 (`TYPE_MISMATCH`) |
| `date.equals_timestamp` | `DATE '2026-01-15' = TIMESTAMP '2026-01-15 00:00:00'` | error: comparable only with the same fields (SQL-92 4.5) | `1` | `1` | `true` | error: syntax | `true` | `1` |
| `date.timestamp_ge_date_text` | `TIMESTAMP '2026-01-15 10:00:00' >= '2026-01-15'` | error | `1` | `1` | `true` | `1` | `true` | `1` |
| `date.timestamp_between_date_texts` | `TIMESTAMP '2026-01-15 10:00:00' BETWEEN '2026-01-01' AND '2026-01-15'` | error | `0` | `0` | `false` | `0` | `false` | `0` |
| `date.timestamp_between_dates` | the same, bounds `DATE '…'` | error | `0` | `0` | `false` | error: syntax | `false` | `0` |
| `date.extract_year` | `EXTRACT(YEAR FROM DATE '2026-01-15')` | `2026` (SQL-92 6.6) | `2026` | `2026` | `2026` (numeric) | error: syntax | `2026` | `2026` |
| `date.trunc_month` | `DATE_TRUNC('month', DATE '2026-01-15')` | absent from G2016 | error 1046: read as a stored function | error 1305: no such function | `2026-01-01 00:00:00+00` (timestamp with time zone) | error: syntax | `2026-01-01 00:00:00` (TIMESTAMP) | `2026-01-01` |
| `date.month_label` | the month `2026-01` as a text | `CAST(d AS VARCHAR(7) FORMAT 'YYYY-MM')` (SQL:2016) | `2026-01` (`DATE_FORMAT`, `%Y-%m`) | `2026-01` | `2026-01` (`TO_CHAR`, `YYYY-MM`) | `2026-01` (`STRFTIME`) | `2026-01` (`STRFTIME`) | `2026-01`: `formatDateTime`; `%M` is the name of the month since 23.4, the minutes before |
| `date.month_label_ansi` | `CAST(DATE '2026-01-15' AS VARCHAR(7) FORMAT 'YYYY-MM')` | valid (SQL:2016, G2016) | error 1064 | error 1064 | error: syntax | error: syntax | error: syntax | error 62 (`SYNTAX_ERROR`) |
| `date.quarter_label` | the quarter `2026-T2` as a text | | `2026-TQ` (`DATE_FORMAT`, `%Y-T%Q`): `%Q` writes a `Q` | `2026-TQ` | `2026-T2` (`TO_CHAR`, `YYYY-"T"Q`) | NULL (`STRFTIME`, `%Q`) | error: unrecognized format `%Q` (`STRFTIME`) | `2026-T2` |

Every engine measured compares a date with a text by reading the text as a date (SQLite compares two texts), and a date with a timestamp as two instants: a date upper bound excludes the hours of its day. The standard refuses both comparisons without a `CAST`.

### 3.12 Weeks and days

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `week.extract` | `EXTRACT(WEEK FROM DATE '2027-01-01')` | no `WEEK` field (SQL-92, G2016) | `0` (mode 0) | `0` | `53` (ISO) | `53` (`STRFTIME('%V')`) | `53` | `53` |
| `week.mysql_mode0` | `WEEK('2026-01-04')`, a Sunday | | `1` | `1` | | | | `1`: `toWeek`, modes 0 to 9 |
| `week.iso_year_week` | ISO year and week of 2027-01-01 | | `2026-53` (`%x-%v`) | `2026-53` | `2026-53` (`IYYY-IW`) | `2026-53` (`%G-%V`) | `2026-53` (`%G-%V`) | `2026-53` |
| `week.calendar_year_week` | calendar year and ISO week of 2027-01-01 | | `2027-53` (`%Y-%v`) | `2027-53` | `2027-53` (`YYYY-IW`) | `2027-53` (`%Y-%V`) | `2027-53` (`%Y-%V`) | `2027-53` |
| `week.iso_zero_date` | ISO year and week of `0000-00-00` (`%x-%v`) | | NULL, warning | `0001-01` | | | | |
| `week.iso_zero_day` | ISO year and week of `2026-03-00` (`%x-%v`) | | `2026-09` | `2026-09` | | | | |
| `week.iso_zero_month` | ISO year and week of `2026-00-15` (`%x-%v`) | | `2026-613566755` | `2026-613566755` | | | | |
| `week.iso_year_zero` | ISO year and week of `0000-01-01` (`%x-%v`) | | `4294967295-52` | `4294967295-52` | | | | |
| `week.yearweek` | `YEARWEEK('2027-01-01')` | | `202652` (mode 0) | `202652` | | | `202653` (ISO) | `202652` |
| `week.day_number_monday` | number of Monday 2026-01-05 | | `2` (`DAYOFWEEK`, Sunday = 1) | `2` | `1` (`EXTRACT(DOW)`, Sunday = 0) | `1` (`%w`) | `1` (`DAYOFWEEK`, Sunday = 0) | `1` |
| `week.iso_day_number_monday` | ISO number of Monday 2026-01-05 | | `0` (`WEEKDAY`, Monday = 0) | `0` | `1` (`ISODOW`) | `1` (`%u`) | `1` (`ISODOW`) | `1` |
| `week.dayname` | name of the day of 2026-01-05 | | `Monday` (`DAYNAME`) | `Monday` | `Monday` (`TO_CHAR`, `FMDay`) | | `Monday` (`DAYNAME`) | `Monday` |
| `week.dayname_locale` | `DATE_FORMAT('2026-01-05', '%W %M', 'fr_FR')` | | error 1582: wrong number of arguments | `lundi janvier` | | | | |

`%Y-%v` (calendar year, ISO week) gives `2027-53` for 1 January 2027, which belongs to week 53 of 2026: the year of an ISO week is `%x` in MySQL, `IYYY` in PostgreSQL, `%G` in SQLite and DuckDB.

MySQL and MariaDB give nothing usable for the ISO week of a date without a day in the calendar: `0000-00-00` differs from one to the other, `2026-00-15` gives a week out of range, and the year -1 of `0000-01-01` comes back as an unsigned underflow (`4294967295`). The precisions "Année" and "Semaine" of the Pivoteur give NULL for such a date, and `-001-S52` for `0000-01-01` (`crates/pivot/src/dates.rs`).

### 3.13 Types of results

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `type.case_mixed` | `CASE WHEN TRUE THEN 1 ELSE 'a' END` | error: the types of the branches must be comparable (SQL-92 6.9 SR 7, 9.3) | `1` (VARCHAR) | `1` (VARCHAR) | error: invalid input syntax for type integer | `1` | `1` (INTEGER) | `1` (Variant(String, UInt8)) |

### 3.14 Quoted names

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `name.double_quotes` | `"x"` | a delimited identifier (SQL-92 5.2) | `x`: a text | `x`: a text | error: column `x` does not exist | error: no such column, with the hint of single quotes | error: column `x` not found | a name |
| `name.backticks` | `` `x` `` | | error 1054: unknown column | error 1054 | error: syntax | error: no such column | error: column `x` not found | a name |

The expression names no column: an error on the column shows that the engine reads a name. MySQL and MariaDB read double quotes as a text under their default `sql_mode`; SQLite, DuckDB and ClickHouse accept both quotes for a name, PostgreSQL only the double quotes.

### 3.15 Origin of the columns of a result

What the metadata of a result tell of the column a result column reads, measured on 2026-11-01 by the test `tells_the_origin_of_the_columns_of_a_result` of `crates/connectors/src/mysql/tests.rs`, on the six servers of `compose.yaml`, and by `mysql --column-type-info`. This is the protocol of MySQL and MariaDB, without a case in `bench/sql/cases.mjs`, which compares expressions; SQLite counts otherwise (section 6), and the other engines have no connector yet, and are not measured.

| Column of the result | `org_table`, `org_name` | `PRI_KEY_FLAG` |
|---|---|---|
| `id` of `SELECT id, v FROM t`, alias included | `t`, `id` | yes, on each column of a composite key |
| `t.id` through a `JOIN` | `t`, `id` | yes; its values can then repeat, or be NULL through a `LEFT JOIN` |
| `id` of a view | the view, `id` | yes |
| `id` of a derived table or of a CTE | MySQL: `t`, `id`; MariaDB: the alias, `id` | yes |
| `id` of `SELECT id, COUNT(*) … GROUP BY id` | `t`, `id` | yes, except on MySQL 8.0.11 |
| `id + 1` | empty | no |
| `id` of a `UNION` | empty | no |
| A column of a `UNIQUE` index, or of another index | `t`, the column | no |

`UNIQUE_KEY_FLAG` and `MULTIPLE_KEY_FLAG` tell the other indexes. A foreign key has no flag of its own: a column `p_id` referencing a table and a column `amount` under a plain index both give `MULTIPLE_KEY_FLAG`, and only `information_schema.KEY_COLUMN_USAGE` tells them apart.

### 3.16 Outcome of a write

What the server reports at the end of a statement without rows, in its OK packet, measured on 2026-11-21 by the test `reports_the_outcome_of_writes` of `crates/connectors/src/mysql/tests.rs` (through `mysql_async`, without `CLIENT_FOUND_ROWS`), on the six servers of `compose.yaml`, and by `mysql -vvv`. This is the protocol of MySQL and MariaDB, without a case in `bench/sql/cases.mjs`, which compares expressions; the other engines have no connector yet, and are not measured. The connector turns it into the neutral counts of `StatementOutcome` (`crates/connectors/src/mysql/outcome.rs`).

The table `t (id INT AUTO_INCREMENT PRIMARY KEY, a INT)` holds `(1, 1)`, `(2, 2)`, `(3, 3)` before the upsert and the `REPLACE`.

| Statement | Affected rows | Info text | Meaning of the counts |
|---|---|---|---|
| `INSERT` of one row | 1 | none | |
| `INSERT` of three rows, `INSERT ... SELECT` | 3 | `Records: 3  Duplicates: 0  Warnings: 0` | |
| `INSERT IGNORE` of `(1, 9), (10, 10)` | 1 | `Records: 2  Duplicates: 1  Warnings: 1` | `Duplicates`: rows skipped, each with a warning 1062 |
| `INSERT ... ON DUPLICATE KEY UPDATE a = VALUES(a)` of `(1, 1), (2, 7), (20, 20)` | 3 | `Records: 3  Duplicates: 1  Warnings: 0` | a new row counts 1, an updated row 2, a row found with the same values 0; `Duplicates`: the updated rows only |
| The same upsert of one row | 1 (new), 2 (updated), 0 (unchanged) | none | |
| `REPLACE` of `(3, 30), (30, 30)` | 3 | `Records: 2  Duplicates: 1  Warnings: 0` | a replaced row counts 2 (deleted, then inserted); `Duplicates`: the replaced rows |
| `UPDATE` of 3 rows, 2 of them changed | 2 | `Rows matched: 3  Changed: 2  Warnings: 0` | the affected rows are the changed ones, 0 when the values were already the new ones |
| `DELETE` | rows deleted | none | |
| `CREATE TABLE ... SELECT` of 6 rows | 6 | `Records: 6  Duplicates: 0  Warnings: 0` | |
| `ALTER TABLE ... ADD` | 0 | `Records: 0  Duplicates: 0  Warnings: 0` | `Records`: the rows copied, the same label as an insertion |
| `TRUNCATE TABLE`, `DROP TABLE` | 0 | none | |
| `DROP TABLE IF EXISTS` of a missing table | 0 | none | 1 warning: the note 1051 (`Unknown table`) |
| `INSERT IGNORE` of `'abcdef'` into a `VARCHAR(3)` | 1 | none | 1 warning: 1265 (`Data truncated`); without `IGNORE`, strict mode gives error 1406 |

The last auto-increment id of the packet is the id of the first row inserted: generated (`1` for the three rows inserted into the empty table), or written by the statement (`40` for an upsert that inserts `(40, 1)`); absent (0) for an `UPDATE`. MySQL and MariaDB give the same texts and the same counts on their three versions; only the warnings differ (section 4).

### 3.17 Table options of `ALTER TABLE`

What MySQL and MariaDB accept as table options in `ALTER TABLE t <option>`, measured on 2026-11-24 with the `mysql` and `mariadb` clients on the six servers of `compose.yaml`, on an InnoDB table, and read in their grammars ([MySQL `ALTER TABLE`](https://dev.mysql.com/doc/refman/8.4/en/alter-table.html), [MySQL `CREATE TABLE`](https://dev.mysql.com/doc/refman/8.4/en/create-table.html), [MariaDB `CREATE TABLE`, table options](https://mariadb.com/kb/en/create-table/#table-options), [MariaDB `ALTER TABLE`](https://mariadb.com/kb/en/alter-table/)). This is a syntax of MySQL and MariaDB, without a case in `bench/sql/cases.mjs`, which compares expressions. Prisme parses these options in `crates/dialects/src/mysql/table_options.rs`, one list per engine. "Syntax" is error 1064, "Unknown option" error 1911.

| Option | MySQL 8.0.11 | MySQL 9.7.4, 26.10.0 | MariaDB 10.6.3 | MariaDB 12.3.3, 13.0.2 |
|---|---|---|---|---|
| `COMMENT = 'x'`, `COMMENT 'x'`, `ENGINE = InnoDB`, `ENGINE = 'InnoDB'` | accepted | accepted | accepted | accepted |
| `[DEFAULT] {CHARSET \| CHARACTER SET} [=] name [COLLATE name]`, `[DEFAULT] COLLATE [=] 'name'` | accepted | accepted | accepted | accepted |
| `CONVERT TO {CHARACTER SET \| CHARSET} name [COLLATE name]` | accepted | accepted | accepted | accepted |
| Two options separated by a space, or by a comma; an option before or after another operation (`ADD c INT, COMMENT = 'z'`) | accepted | accepted | accepted | accepted |
| `ROW_FORMAT = DYNAMIC`, `STATS_SAMPLE_PAGES = DEFAULT`, `STATS_PERSISTENT = DEFAULT`, `PACK_KEYS = DEFAULT`, `CHECKSUM = 1`, `TABLE_CHECKSUM = 1`, `MAX_ROWS`, `AVG_ROW_LENGTH`, `DELAY_KEY_WRITE`, `INSERT_METHOD = NO`, `PASSWORD = 'x'`, `STATS_AUTO_RECALC`, `AUTO_INCREMENT`, `TABLESPACE innodb_file_per_table` | accepted | accepted | accepted | accepted |
| `CONNECTION = 'x'` | accepted | accepted | accepted | Unknown option |
| `ROW_FORMAT = 'DYNAMIC'`, `KEY_BLOCK_SIZE = '8'` (value between quotes) | syntax | syntax | syntax | syntax |
| `STORAGE ENGINE = InnoDB` | syntax | syntax | syntax | syntax |
| `AUTOEXTEND_SIZE = 4M`, `AUTOEXTEND_SIZE = 0` | syntax | accepted | Unknown option | Unknown option |
| `COMPRESSION = 'NONE'`, `ENCRYPTION = 'N'` | accepted | accepted | Unknown option | Unknown option |
| `ENGINE_ATTRIBUTE = '{}'` | syntax | error 3981: InnoDB does not support it | Unknown option | Unknown option |
| `PAGE_CHECKSUM = 1`, `TRANSACTIONAL = 0`, `ENCRYPTED = NO`, `PAGE_COMPRESSED = 0`, `SEQUENCE = 0`, `WITH SYSTEM VERSIONING` | syntax | syntax | accepted | accepted |
| `DROP SYSTEM VERSIONING` | syntax | syntax | error 4124: table not versioned | error 4124 |
| `IETF_QUOTES = NO`, `ADAPTIVE_HASH_INDEX = DEFAULT` (MariaDB 13.1.1, after 13.0.2), `UNKNOWN_OPTION = 1` | syntax | syntax | Unknown option | Unknown option |

MySQL knows a closed list of options: any other name is a syntax error. MariaDB reads any other `name [=] value` as an option of a storage engine, and refuses it after its grammar ("Unknown option", a warning under the `IGNORE_BAD_TABLE_OPTIONS` mode): its grammar accepts `IETF_QUOTES` or `COMPRESSION` on InnoDB, which does not know them. Prisme follows the grammars: it parses the options of each engine whatever the version, and leaves to the server the options of a version it does not have.

### 3.18 Comments of the objects

Where each engine keeps the comment of an object, read by the navigator (`docs/guides/DEVELOPER.md`, section "Comments of the objects"). Measured on 2026-11-24: MySQL and MariaDB with their clients on the six servers of `compose.yaml`, and by the test `reads_the_catalog_schema_by_schema` of `crates/connectors/src/mysql/tests.rs`; SQLite 3.54.1 (`rusqlite` 0.43.0, `bundled`) by the test `reads_the_comments_of_the_create_statements` of `crates/connectors/src/sqlite/catalog.rs`. Sources: [MySQL `INFORMATION_SCHEMA` tables](https://dev.mysql.com/doc/refman/8.4/en/information-schema-introduction.html), [MariaDB `CREATE DATABASE`, `COMMENT`](https://mariadb.com/kb/en/create-database/#comment), [SQLite `sqlite_schema`](https://www.sqlite.org/schematab.html).

| Object | MySQL 8.0.11, 9.7.4, 26.10.0 | MariaDB 10.6.3, 12.3.3, 13.0.2 | SQLite 3.54.1 |
|---|---|---|---|
| Database (schema) | none: `SCHEMATA.SCHEMA_COMMENT` is an unknown column (1054) | `SCHEMATA.SCHEMA_COMMENT` | none |
| Table | `TABLES.TABLE_COMMENT` | `TABLES.TABLE_COMMENT` | in the text of its `CREATE` |
| View | none: `TABLE_COMMENT` reads `VIEW` | none: `TABLE_COMMENT` reads `VIEW` | in the text of its `CREATE` |
| Column | `COLUMNS.COLUMN_COMMENT` | `COLUMNS.COLUMN_COMMENT` | in the text of the `CREATE` of its table |
| Index | `STATISTICS.INDEX_COMMENT` | `STATISTICS.INDEX_COMMENT` | in the text of its `CREATE INDEX` |
| Procedure, function | `ROUTINES.ROUTINE_COMMENT` | `ROUTINES.ROUTINE_COMMENT` | none (no routines) |
| Event | `EVENTS.EVENT_COMMENT` | `EVENTS.EVENT_COMMENT` | none (no events) |
| Trigger | none | none | in the text of its `CREATE TRIGGER` |

SQLite has no `COMMENT` clause. It keeps in `sqlite_schema.sql` the text of each `CREATE` statement as written, its comments included, from the word `CREATE` to the last token of the statement: a comment written before `CREATE`, or after the closing parenthesis of a table or the `END` of a trigger, is not kept. The comments `-- ...` and `/* ... */` are kept alike, on one line or several.

### 3.19 Progress of a running statement

What a second connection of the same account reads of the progress of a statement while it runs, before its first row: the progress bar of a query. Measured on 2026-12-04 by `bench/sql/progress.mjs`, on the six servers of `compose.yaml`, through an account whose rights are those of its own database only, as Prisme connects; a table of 2,000,000 rows, a reading every 300 ms. DuckDB: section 7, "Through `duckdb-neo`".

| Statement | MySQL 8.0.11, 9.7.4, 26.10.0 | MariaDB 10.6.3 | MariaDB 12.3.3, 13.0.2 |
|---|---|---|---|
| `ALTER TABLE t FORCE` (in place) | `STATE` only (`altering table`) | `PROGRESS` 0 | `PROGRESS` 0 |
| `ALTER TABLE t FORCE, ALGORITHM = COPY` | `STATE` only (`copy to tmp table`) | stage 1 of 2, `PROGRESS` from 0.3 to 96.7 | stage 1 of 4, `PROGRESS` from 6.2 to 94.5, then stage 2 of 4 (`Enabling keys`) at 0 |
| `ALTER TABLE t ADD INDEX` | `STATE` only (`altering table`) | stage 1 of 1 in its last part only, `PROGRESS` from 0 to 95.9; before, `STAGE` and `MAX_STAGE` 0 | `PROGRESS` 0 |
| `CREATE TABLE u AS SELECT ...` | `STATE` only (`Sending data`, `System lock`) | `PROGRESS` 0 | `PROGRESS` 0 |
| Long `SELECT` | `STATE` only (`Sending data`, `executing`) | `PROGRESS` 0 | `PROGRESS` 0 |

- MariaDB: `information_schema.PROCESSLIST` has `STAGE`, `MAX_STAGE` and `PROGRESS`, which the account reads for its own connections. `PROGRESS` is the share of the current stage, in percent: it starts again from 0 at each stage; the share of the statement is (`STAGE` - 1 + `PROGRESS` / 100) / `MAX_STAGE`. Outside the stages it reports, `STAGE` and `MAX_STAGE` are 0.
- MySQL: `PROCESSLIST` has no progress column. `performance_schema.events_stages_current` (`WORK_COMPLETED`, `WORK_ESTIMATED`) is refused to the account (1142, "SELECT command denied"), and its consumer is off by default (`setup_consumers`: `events_stages_current=NO`); MariaDB starts with `performance_schema` off.
- On every server, `STATE` names what the statement does, in the words of the server.
- MariaDB 10.6.3, an index added to a table of 3,000,000 rows (measured on 2026-12-04, a reading every 0.7 s by a second client): `STAGE`, `MAX_STAGE` and `PROGRESS` stay 0 for about two thirds of the statement, then tell stage 1 of 1 until its end; Prisme keeps the last share told (`crates/server/src/progress.rs`).

PostgreSQL, measured on 2026-12-17 by `bench/sql/progress-postgresql.mjs` on 12.0 and 19.0 (`postgresql-oldest`, `postgresql-latest`), through an account that owns its own database only, a table of 2,000,000 rows, a reading every 300 ms. The account reads `pg_stat_activity` and the views `pg_stat_progress_*` of its own sessions; the commands that have such a view are listed in [section 27.4 of the documentation](https://www.postgresql.org/docs/devel/progress-reporting.html), and no view tells the progress of a read.

| Statement | 12.0 | 19.0 |
|---|---|---|
| `CREATE INDEX` | `pg_stat_progress_create_index`: `building index: scanning table`, `blocks_done` / `blocks_total` from 0 to 18692 / 18692; then `building index: loading tuples in tree`, `tuples_done` / `tuples_total` from 46201 to 2000000 / 2000000 | the same, and `building index: sorting live tuples` between them, without counters (`blocks_done` stays at `blocks_total`) |
| `VACUUM` | `pg_stat_progress_vacuum`: `scanning heap`, `heap_blks_scanned` / `heap_blks_total` | the same |
| `VACUUM FULL`, `CLUSTER` | `pg_stat_progress_cluster`: `seq scanning heap` (`VACUUM FULL`), `heap_blks_scanned` / `heap_blks_total`; `index scanning heap` (`CLUSTER`), `heap_tuples_scanned` without a total (`heap_blks_total` 0); then `rebuilding index`, without counters | the same, and the same line in `pg_stat_progress_repack` |
| `ANALYZE` | no view: the wait alone (`IO: DataFileRead`) | `pg_stat_progress_analyze`: `acquiring sample rows`, `sample_blks_scanned` / `sample_blks_total` |
| `COPY t TO STDOUT` | no view: the wait alone | `pg_stat_progress_copy`: `command` `COPY TO`, `tuples_processed` and `bytes_processed`, `bytes_total` 0 (it is known when a file is read) |
| `CREATE TABLE u AS SELECT ...`, long `SELECT` | the wait alone, now and then (`IO: DataFileExtend`, `LWLock: WALWriteLock`, `IO: WALSync`); nothing while it computes | the same (`IO: WalSync`, `LWLock: WALWrite`) |
| `SELECT * FROM t ORDER BY b` | the workers of the parallel plan (same text, other processes) wait on `IPC: MessageQueueSend`; then `idle`, `Client: ClientRead`, while the client reads the rows | the same, and `Client: ClientWrite` when the client reads slower than the server writes |
| `SELECT count(*) FROM t`, the table locked by another session | `Lock: relation` until the lock is released | the same |

- `state` is `active` while the statement runs; the wait (`wait_event_type`, `wait_event`) is empty when the process computes without waiting.
- The counters of a view count the work of its current phase, from 0 again at each phase; some phases count nothing (`sorting live tuples`, `rebuilding index`).
- Prisme reads the process of the session only (`pg_backend_pid()` of its connection, from `BackendKeyData`), not the workers of a parallel plan: the phase and the share of the phase come first, else the wait, written `Lock: relation` (`crates/connectors/src/postgresql/progress.rs`); a share told at a phase is kept while the stage stays the same, not into the next phase.

### 3.20 Summary of a table

What the statistics of a summary of a table need on each engine (`docs/ideas/SUMMARY.md`), measured on 2026-12-05 over the values 1, 2, 4, 8 and NULL (`summary.*`). MySQL and MariaDB measured as the six servers of `compose.yaml` answered, the same on the three versions of each; the window form (`... OVER ()`) for MariaDB, which has `PERCENTILE_CONT`, `PERCENTILE_DISC` and `MEDIAN` as window functions only. SQLite is that of Node (3.53.4), whose library has the percentile functions; the SQLite that Prisme ships has none of them (section 6).

| Case | Expression | Standard | MySQL | MariaDB | PostgreSQL | SQLite | DuckDB | ClickHouse |
|---|---|---|---|---|---|---|---|---|
| `summary.count_distinct` | `COUNT(DISTINCT k)` | | `4` | `4` | `4` | `4` | `4` | `4` |
| `summary.null_count` | `COUNT(*) - COUNT(k)` | | `1` | `1` | `1` | `1` | `1` | `1` |
| `summary.approx_count_distinct` | `APPROX_COUNT_DISTINCT(k)` | | error 1046 (read as a stored function, no database selected) | error 1305 | error: function does not exist | error: no such function | `4` | `4` |
| `summary.stddev_samp` | `STDDEV_SAMP(k)` | | `3.095695936834452` (DOUBLE) | `3.0957` (DOUBLE) | `3.0956959368344517` (numeric) | error: no such function | `3.0956959368344514` (DOUBLE) | `3.095695936834452` |
| `summary.stddev_samp_one` | `STDDEV_SAMP(k)` of a single value | | NULL | NULL | NULL | error: no such function | NULL | `nan` |
| `summary.percentile_cont` | `PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY k)` (`percentile_cont(k, 0.25)` on SQLite) | | error 1064 | `1.7500000000` (window) | `1.75` | `1.75` | `1.75` | `1.75` |
| `summary.percentile_disc` | `PERCENTILE_DISC(0.25) WITHIN GROUP (ORDER BY k)` | | error 1064 | `1` (window) | `1` | `1.0` | `1` | `2` |
| `summary.median` | `MEDIAN(k)` | | error 1064 | `3.0000000000` (window) | error: function does not exist | `3.0` | `3.0` | `3` |

`COUNT(DISTINCT)` and the count of NULL are common to every engine; `APPROX_COUNT_DISTINCT` is DuckDB's alone, whose `SUMMARIZE` gives an estimate (98 distinct values for 100, DuckDB 1.4.4). MySQL has neither percentile nor median; MariaDB has them as window functions, which give one value per row; PostgreSQL has the percentiles as ordered aggregates, without `MEDIAN`. `STDDEV_SAMP` of a single value is NULL wherever it exists; MariaDB gives it at 4 decimals, MySQL at the full precision of a `DOUBLE`.

### 3.21 Bytes and bits in a result

What the metadata of a result tell of a byte string, a bit field and a text of a binary collation, and the bytes the server sends for them in the text protocol, measured on 2026-12-13 by `mysql --column-type-info` (`mariadb` for MariaDB), on the six servers of `compose.yaml`, after `SET NAMES utf8mb4`, as Prisme connects. This is the protocol of MySQL and MariaDB, without a case in `bench/sql/cases.mjs`, which compares expressions. The six servers give the same answers, except where the table says otherwise; "63" is the collation `binary`, "conn." the collation of the connection (255 `utf8mb4_0900_ai_ci` on MySQL, 45 `utf8mb4_general_ci` on MariaDB 10.6.3, 224 on MariaDB 12.3.3 and 13.0.2, whose collation of the connection is `utf8mb4_uca1400_ai_ci`, section 1).

| Result column | Type code | Collation | Flags | Bytes sent |
|---|---|---|---|---|
| `0b0`, `0b1`, `0b111`, `0b11111111` | `VAR_STRING`, length 1 | 63 | `BINARY` (MariaDB: also `UNSIGNED`) | `00`, `01`, `07`, `FF` |
| `0x41` | `VAR_STRING` | 63 | `UNSIGNED BINARY` | `41` |
| `CAST('a' AS BINARY)`, `CONCAT('a', 0x01)` | `VAR_STRING` | 63 | `BINARY` | `61`, `61 01` |
| `VARBINARY(4)`, `BINARY(2)`, `BLOB` columns | `VAR_STRING`, `STRING`, `BLOB` | 63 | `BINARY` | their bytes |
| `BIT(1)`, `BIT(8)`, `BIT(64)` columns | `BIT`, length 1, 8, 64 (the number of bits) | 63 | `UNSIGNED` | the value in big-endian bytes, as many as the bits need (`01`, `07`, `FF FF FF FF FF FF FF FF`) |
| `VARCHAR … COLLATE utf8mb4_bin`, `latin1_bin`, `CHAR(5) BINARY`, `TEXT … COLLATE utf8mb4_bin` | `VAR_STRING`, `STRING`, `BLOB` | conn. | `BINARY` | the text, converted to utf8mb4 |
| The same, after `SET character_set_results = binary` | the same | 63, and so is `'x'` | `BINARY` (`'x'`: none) | the text, unconverted |
| The same, after `SET character_set_results = NULL` | the same | that of the column (46 `utf8mb4_bin`, 47 `latin1_bin`) | `BINARY` | the text in the character set of the column |

A byte string is told by its collation, 63, and not by the flag `BINARY`, which the server also sets on a text of a binary collation (`_bin`). A bit field has collation 63 too, and its own type code; its length is its number of bits. Under `character_set_results = binary`, every text comes as a byte string, and the client cannot tell them apart. The connector writes a byte string in hexadecimal and a bit field in binary digits at its width, checked on the six servers by the test `writes_bytes_and_bits_alike` of the contract suite (`crates/connectors/tests/integration/contract/suite.rs`).

A vector of MySQL (9.0 and later, measured on 2026-12-16 on `mysql-lts` and `mysql-latest`, through the connector, `reads_a_vector_as_a_list` in `crates/connectors/src/mysql/tests.rs`) has the type code `VECTOR`; its length is in bytes, 4 per dimension: 12 for a column `VECTOR(3)`, 65532 (`VECTOR(16383)`, the largest) for an expression such as `STRING_TO_VECTOR('[1, 2.5]')`. Its value comes as 4-byte floats, the least significant byte first: `STRING_TO_VECTOR('[1, 2.5, -3.1, 1e20]')` sends `00 00 80 3F 00 00 20 40 66 66 46 C0 EC 78 AD 60`, which `VECTOR_TO_STRING` writes `[1.00000e+00,2.50000e+00,-3.10000e+00,1.00000e+20]`. Prisme writes it as a list, `[1, 2.5, -3.1, 100000000000000000000]`. MariaDB (11.7 and later) sends its vectors as a `VARBINARY` of the same bytes: without the extended metadata of MariaDB, which `mysql_async` does not ask for, nothing tells them from bytes.

### 3.22 Files of `LOAD DATA` and `SELECT ... INTO`

Measured on 2026-12-15 through `mysql_async` 0.37.1, without a handler of local files (`OptsBuilder::local_infile_handler`), on MariaDB 12.3.3 and MySQL 9.7.4 (`mariadb-lts` and `mysql-lts` of `compose.yaml`), root account:

| | MariaDB 12.3.3 | MySQL 9.7.4 |
|---|---|---|
| `local_infile` | `ON` | `OFF` |
| `secure_file_priv` | empty (every folder the server reaches) | `/var/lib/mysql-files/` |
| `LOAD DATA LOCAL INFILE 'C:/nope.csv' INTO TABLE t` | the server asks the client for the file; the driver fails (`LocalInfile(NoHandler)`) and the connection is closed: the next query gets `ConnectionClosed` | 3948 "Loading local data is disabled; this must be enabled on both the client and server sides"; the session goes on |
| `LOAD DATA INFILE '/nope.csv' INTO TABLE t` (a file of the server) | 13 "Can't get stat of '/nope.csv' (Errcode: 2 "No such file or directory")" | 1290 "The MySQL server is running with the --secure-file-priv option so it cannot execute this statement" |

`SELECT ... INTO OUTFILE 'file'` and `INTO DUMPFILE 'file'` write a new file of the server, with the privilege `FILE`, in the folder `secure_file_priv` names when it is not empty; `INTO @v` sets variables of the session. One `INTO` per query, before the `FROM`, before a locking clause (deprecated) or at the end of the query, after it ([SELECT ... INTO](https://dev.mysql.com/doc/refman/8.4/en/select-into.html), read on 2026-12-15).

### 3.23 Commands of MySQL and MariaDB

Measured on 2026-12-15 on MySQL 8.0.11 and 26.10.0, and MariaDB 10.6.3 and 13.0.2 (`mysql-oldest`, `mysql-latest`, `mariadb-oldest`, `mariadb-latest` of `compose.yaml`). The topics of `HELP 'contents'` (700 lines on MySQL 26.10.0, 839 on MariaDB 13.0.2) give the commands; each has one form or more, with its clauses and options, in `tests/fixtures/mysql/commands.sql` (412 forms) and `tests/fixtures/mariadb/commands.sql` (450 run, 444 kept). Each form ran as an account without privileges: the server reports a syntax error (1064) before it checks a privilege, so 1064 tells a form it does not know, and any other error one it reads.

| Server | Syntax errors | Forms refused |
|---|---|---|
| MySQL 26.10.0 | 5 of 412 | the forms it removed: `FLUSH HOSTS`, `RESET MASTER`, `CHANGE MASTER TO`, `START SLAVE`, `STOP SLAVE` |
| MySQL 8.0.11 | 43 of 412 | the forms of later versions: `TABLE`, `VALUES ROW(...)`, `LATERAL`, `EXCEPT` and `INTERSECT`, `INSERT ... AS n ON DUPLICATE KEY UPDATE`, `EXPLAIN ANALYZE`, `CREATE ... IF NOT EXISTS` of routines and triggers, an index on an expression, `CHECK ... NOT ENFORCED`, undo tablespaces, `CLONE INSTANCE`, `ALTER INSTANCE RELOAD TLS`, the words `REPLICA` and `SOURCE` of the replication, `RANDOM PASSWORD`, `ATTRIBUTE`, `REVOKE IF EXISTS` |
| MariaDB 13.0.2 | 11 of 450 | `FLUSH DES_KEY_FILE`, the tablespaces and log file groups (InnoDB and NDB), `CHANGE REPLICATION SOURCE`; and, refused by 10.6.3 too, so dropped from the corpus: `SHOW LOCALES`, `SHOW QUERY_RESPONSE_TIME` (plugins not loaded), `ALTER` and `DROP TABLESPACE`, a labelled `LOOP` outside a block, `CHANGE REPLICATION SOURCE` |
| MariaDB 10.6.3 | 16 of 450 | the packages outside `sql_mode = ORACLE` (`CREATE`, `DROP PACKAGE`, `GRANT ... ON PACKAGE`), `SHOW ANALYZE`, `SHOW EXPLAIN FORMAT=JSON`, `SHOW WSREP_*`, `EXPLAIN FOR CONNECTION` |

A form refused by both versions of an engine left its corpus; each one left is read by one version at least. Prisme parses every form of both corpora into one statement (`crates/dialects/src/mysql.rs`, test `parses_every_command_measured_on_the_servers`), and gives each one the switch of what it does (`crates/dialects/src/mysql/classify.rs`):

| Statements | Need |
|---|---|
| `SHOW`, `HELP`, `DESCRIBE t col`, `EXPLAIN FOR CONNECTION`, `CHECKSUM TABLE`, `CHECK VIEW`, `HANDLER ... READ`, `EXECUTE`, `NEXT VALUE FOR` | read |
| `SET CHARACTER SET`, `SET ROLE`, `SET RESOURCE GROUP g`, `DO`, `LOCK` / `UNLOCK TABLES`, `HANDLER ... OPEN` / `CLOSE`, `DEALLOCATE PREPARE`, `PREPARE` of a read | setting of the session |
| `PREPARE s FROM 'text'`, `EXECUTE IMMEDIATE 'text'`, `ANALYZE statement`, `SET STATEMENT ... FOR statement` | what the statement held needs |
| a compound statement of MariaDB (`BEGIN NOT ATOMIC`, `IF`, `CASE`, `WHILE`, `REPEAT`, `LOOP`, `FOR`) | what its statements need, a handler's included |
| `DELETE` / `UPDATE ... FOR PORTION OF` | its own switch and **INSERT**, for the parts of the rows outside the portion ([application-time periods](https://mariadb.com/docs/server/reference/sql-structure/temporal-tables/application-time-periods), read on 2026-12-15) |
| `ANALYZE`, `OPTIMIZE`, `REPAIR`, `CHECK TABLE`, `FLUSH`, `CACHE INDEX`, `LOAD INDEX`, `RESET QUERY CACHE` | **Maintenance** |
| `INSTALL` / `UNINSTALL PLUGIN`, `SONAME`, `COMPONENT`, `CREATE FUNCTION ... SONAME` | **Extensions** |
| `CHANGE REPLICATION SOURCE`, `CHANGE MASTER`, `START` / `STOP REPLICA`, `RESET REPLICA` | **ALTER** of the replication |
| `RESET REPLICA ALL`, `PURGE BINARY LOGS`, `RESET MASTER`, `RESET BINARY LOGS AND GTIDS` | **DROP** of the replication |
| `KILL` | **KILL** (sessions) |
| `SHUTDOWN`, `RESTART`, `ALTER INSTANCE`, `CLONE INSTANCE`, `LOCK` / `UNLOCK INSTANCE`, `BACKUP STAGE`, `BACKUP LOCK` | **SHUTDOWN** (server) |
| `CLONE LOCAL DATA DIRECTORY` | **Écriture de fichiers** |
| resource groups, `RESET PERSIST`, `SET GLOBAL` | **GLOBAL** |
| sequences of MariaDB, spatial reference systems of MySQL; `IMPORT TABLE` | switches of the tables; **CREATE TABLE** |
| packages of MariaDB | switches of the functions and of the procedures |
| `SET PASSWORD` | **ALTER** of the roles |
| `BINLOG 'event'`, which replays any write; `PREPARE` / `EXECUTE IMMEDIATE` of a text computed; `LOAD DATA LOCAL` (section 3.22) | refused |

### 3.24 Slices of dates of one length

`time_bucket` of DuckDB cuts the time in slices of one length, the rule that the charts follow (`docs/roadmaps/ABSCISSE.md`, decision 10). Measured on 2026-12-27, DuckDB 2.0.1 (`@duckdb/node-api` 2.0.1-r.1).

| Case | Expression | DuckDB |
|---|---|---|
| `bucket.minutes` | `time_bucket(INTERVAL '10 minutes', TIMESTAMP '2026-01-04 10:27:31')` | `2026-01-04 10:20:00` |
| `bucket.seven_minutes` | `time_bucket(INTERVAL '7 minutes', TIMESTAMP '2026-01-04 10:27:31')` | `2026-01-04 10:21:00` |
| `bucket.days` | `time_bucket(INTERVAL '5 days', DATE '2026-01-04')` | `2026-01-01` |
| `bucket.days_before_origin` | `time_bucket(INTERVAL '5 days', DATE '1999-04-15')` | `1999-04-13` |
| `bucket.weeks` | `time_bucket(INTERVAL '2 weeks', DATE '2026-01-04')` | `2025-12-29` |
| `bucket.months` | `time_bucket(INTERVAL '5 months', DATE '2026-04-15')` | `2026-04-01` |
| `bucket.months_before_origin` | `time_bucket(INTERVAL '5 months', DATE '1999-04-15')` | `1999-03-01` |
| `bucket.years` | `time_bucket(INTERVAL '5 years', DATE '2026-04-15')` | `2025-01-01` |
| `bucket.days_origin` | `time_bucket(INTERVAL '3 days', DATE '2026-01-04', DATE '2026-01-02')` | `2026-01-02` |
| `bucket.months_origin` | `time_bucket(INTERVAL '3 months', DATE '2026-04-05', DATE '2026-01-10')` | `2026-04-01` |

- Days, weeks and shorter units are counted from 2000-01-03, a Monday, months and longer units from 2000-01-01, before the origin as after it.
- An origin given replaces it. For months, only its month counts: from 2026-01-10, slices of 3 months still start on the first of the month.
- An interval that mixes months and days is refused ("Month intervals cannot have day or time component"), as is one of 0 ("Period must be greater than 0").
- `date_trunc('century', …)` starts a century at a year in 00 (2000-01-01 for 2000-06-01 and for 2001-06-01), and a decade at a year in 0.

## 4. Differences between versions of one engine

| Engine | Subject | Versions |
|---|---|---|
| MySQL | warning of `VALUES(a)` in `ON DUPLICATE KEY UPDATE` (deprecated) | none on 8.0.11, 1 on 9.7.4 and 26.10.0; none on MariaDB |
| MySQL | `UPDATE IGNORE` that would duplicate a key | 1 warning on MySQL, none on MariaDB, on their three versions |
| MySQL | type of `YEAR('0000-00-00')` | BIGINT on 8.0.11, YEAR on 9.7.4 and 26.10.0 |
| MySQL | writing of `ROUND(1.005e0, 2)` | `1.00` on 8.0.11, `1` on 9.7.4 and 26.10.0 |
| MySQL | `PRI_KEY_FLAG` of a column under `GROUP BY` | absent on 8.0.11, present on 9.7.4 and 26.10.0 |
| MySQL | table options `AUTOEXTEND_SIZE` and `ENGINE_ATTRIBUTE` (section 3.17) | syntax error on 8.0.11, known on 9.7.4 and 26.10.0 |
| MariaDB | default collation | `utf8mb4_general_ci` on 10.6.3, `utf8mb4_uca1400_ai_ci` on 12.3.3 and 13.0.2 |
| MariaDB | error of `LISTAGG … WITHIN GROUP` | 1305 (no such function) on 10.6.3, 1064 (syntax) on 12.3.3 and 13.0.2 |
| MariaDB | table option `CONNECTION` on an InnoDB table (section 3.17) | accepted on 10.6.3, Unknown option on 12.3.3 and 13.0.2 |
| ClickHouse | `%M` of `formatDateTime` | the minutes before 23.4, the name of the month since |
| ClickHouse | NULL in `greatest` and `least` | NULL before 24.12, ignored since (`least_greatest_legacy_null_behavior` restores the old behaviour) |
| ClickHouse | `groupConcat` | since 24.8 |

## 5. Sources

SQL standard, read on 2026-11-01 and 2026-11-02:

- [SQL-92, draft of July 1992](https://gist.github.com/zeroidentidad/e3d046f4c678c668cc8428c0fe39d1af), also [at Carnegie Mellon](https://www.contrib.andrew.cmu.edu/~shadow/sql/sql1992.txt): subclauses 4.2, 4.5, 4.6, 5.3, 6.1, 6.5, 6.6, 6.7, 6.9, 6.10, 6.12, 6.13, 6.14, 8.2, 9.3, 13.1, 22.1.
- [Grammar of SQL:1999](https://ronsavage.github.io/SQL/sql-99.bnf.html) and [of SQL:2003](https://ronsavage.github.io/SQL/sql-2003-2.bnf.html): `IS DISTINCT FROM`, `OVERLAY`, `NULLS FIRST | LAST`, `FILTER`, `CEILING`, `BIGINT`.
- [Grammar of the Foundation of SQL:2016](https://jakewheat.github.io/sql-overview/sql-2016-foundation-grammar.html): functions present and absent, `CAST … FORMAT`, `LISTAGG` (10.9).
- [LISTAGG](https://modern-sql.com/feature/listagg), [FILTER](https://modern-sql.com/feature/filter) and [GREATEST / LEAST](https://modern-sql.com/caniuse/greatest-least), on modern-sql.com.
- [SQL:2023 is finished: here is what's new](https://peter.eisentraut.org/blog/2023/04/04/sql-2023-is-finished-here-is-whats-new), P. Eisentraut, and [SQL:2023](https://en.wikipedia.org/wiki/SQL:2023), [SQL:2016](https://en.wikipedia.org/wiki/SQL:2016), [Null (SQL)](https://en.wikipedia.org/wiki/Null_(SQL)) on Wikipedia.

PostgreSQL: [conditional expressions](https://www.postgresql.org/docs/current/functions-conditional.html) (`GREATEST` and `LEAST` against the standard), and [a commit on full case mapping](https://postgresql.org/message-id/E1tYwFg-0029Dk-Lm%40gemulon.postgresql.org), read on 2026-11-02, which says that the standard names `ß` uppercased as `SS`.

ClickHouse, current documentation, read on 2026-11-01, for what its column says beside the values measured:

- [comparison functions](https://clickhouse.com/docs/sql-reference/functions/comparison-functions), [ORDER BY](https://clickhouse.com/docs/sql-reference/statements/select/order-by), [operators](https://clickhouse.com/docs/sql-reference/operators), [syntax](https://clickhouse.com/docs/sql-reference/syntax);
- [arithmetic functions](https://clickhouse.com/docs/sql-reference/functions/arithmetic-functions), [rounding functions](https://clickhouse.com/docs/sql-reference/functions/rounding-functions), [type conversion functions](https://clickhouse.com/docs/sql-reference/functions/type-conversion-functions), [conditional functions](https://clickhouse.com/docs/sql-reference/functions/conditional-functions);
- [string functions](https://clickhouse.com/docs/sql-reference/functions/string-functions), [array functions](https://clickhouse.com/docs/sql-reference/functions/array-functions), [splitting and merging functions](https://clickhouse.com/docs/sql-reference/functions/splitting-merging-functions);
- [date and time functions](https://clickhouse.com/docs/sql-reference/functions/date-time-functions), [Date](https://clickhouse.com/docs/sql-reference/data-types/date), [Date32](https://clickhouse.com/docs/sql-reference/data-types/date32), [Bool](https://clickhouse.com/docs/sql-reference/data-types/boolean), [Array](https://clickhouse.com/docs/sql-reference/data-types/array);
- [groupConcat](https://clickhouse.com/docs/sql-reference/aggregate-functions/reference/groupconcat), [groupArray](https://clickhouse.com/docs/sql-reference/aggregate-functions/reference/grouparray), [combinators](https://clickhouse.com/docs/sql-reference/aggregate-functions/combinators), [filtered aggregates](https://clickhouse.com/docs/resources/support-center/knowledge-base/queries-sql/filtered-aggregates).


## 6. SQLite embedded in Prisme

Behaviours of the SQLite library that the SQLite connector relies on (`docs/roadmaps/SQLITE.md`): those of the engine Prisme ships, measured through `rusqlite` as the connector will call it, rather than SQL compared between engines. Measured on 2026-11-22 with SQLite 3.54.1 (`rusqlite` 0.41.1, `bundled`), on Windows 11, by `bench/sqlite/` (`docs/guides/DEVELOPER.md`, section "SQLite embedded in Prisme"). Measured again on 2026-11-24 with `rusqlite` 0.43.0 (`libsqlite3-sys` 0.40.0, the same SQLite 3.54.1): the same results, but for the `prepare` of a comment alone (below).

Read-only and attachments:

- A connection opened read-only (`SQLITE_OPEN_READ_ONLY`) attaches an existing file, then refuses to write in it as in `main`: "attempt to write a readonly database". Its attachments inherit its mode.
- A connection opened read-write attaches a file read-only with the URI `file:<path>?mode=ro`: the same error on a write.

Attaching a missing file:

- An attachment inherits the flags of its connection: without `SQLITE_OPEN_CREATE`, `ATTACH` of a missing path fails ("unable to open database") and creates nothing, read-only or not. `?mode=rw` in a URI refuses it the same way. Opening a missing path without `SQLITE_OPEN_CREATE` fails too ("unable to open database file"). A connection of Prisme opened without that flag therefore never creates a file, its attachments included.
- `ATTACH` of a file that is not a database (text) fails: "file is not a database".

Databases in memory:

- `file:/<name>?vfs=memdb` (URI) opens a database in memory that every connection of the process opening the same name shares: a table created by one is seen by the other, also after the first one closed. Once every connection closed, the database is gone. The same name attached (`ATTACH 'file:/<name>?vfs=memdb' AS s`) is shared the same way.
- `ATTACH ':memory:'` gives each connection a database of its own: another connection attaching `:memory:` sees none of its tables.

Text of a `REAL`:

| Value | `CAST(x AS TEXT)` in SQLite | Shortest text that reads back the same value (Rust) |
|---|---|---|
| 0.1 | `0.1` | `0.1` |
| 1.0 | `1.0` | `1` |
| 1e20 | `1.0e+20` | `100000000000000000000` |
| 1e-7 | `1.0e-07` | `0.0000001` |
| 0.1 + 0.2 | `0.30000000000000004` | `0.30000000000000004` |
| π | `3.1415926535897931` | `3.141592653589793` |
| `f64::MAX` | `1.7976931348623157e+308` | 309 digits |

SQLite writes up to 17 significant digits (`printf('%!.17g')` gives the same texts), always with a decimal point, in exponent form from 10¹⁷ on and below 10⁻⁴ (`1e16` gives `10000000000000000.0`); the shortest text sometimes has one digit less (π).

Values written into an `INT`, a `NUMERIC` and a `REAL` column: the storage class SQLite keeps, then the text it gives for the value. SQLite returns an INTEGER as a 64-bit integer and a REAL as a 64-bit binary floating-point number, without text: the text is the one SQLite writes when asked for it (`sqlite3_column_text`, as `CAST(x AS TEXT)`).

| Written | `INT` | `NUMERIC` | `REAL` |
|---|---|---|---|
| `1e2` | INTEGER `100` | INTEGER `100` | REAL `100.0` |
| `1e10`, `1.0e+10`, `'1e10'` | INTEGER `10000000000` | INTEGER `10000000000` | REAL `10000000000.0` |
| `10.0` | INTEGER `10` | INTEGER `10` | REAL `10.0` |
| `1.5`, `'1.50'` | REAL `1.5` | REAL `1.5` | REAL `1.5` |
| `0.1` | REAL `0.1` | REAL `0.1` | REAL `0.1` |
| `1e20` | REAL `1.0e+20` | REAL `1.0e+20` | REAL `1.0e+20` |
| `12345678901234567890` | REAL `1.2345678901234567e+19` | REAL `1.2345678901234567e+19` | REAL `1.2345678901234567e+19` |
| `9223372036854775807` | INTEGER `9223372036854775807` | INTEGER `9223372036854775807` | REAL `9.2233720368547758e+18` |
| `9223372036854775808` | REAL `9.2233720368547758e+18` | REAL `9.2233720368547758e+18` | REAL `9.2233720368547758e+18` |
| `'abc'` | TEXT `abc` | TEXT `abc` | TEXT `abc` |

`INT` and `NUMERIC` columns behave alike: a real number without a fractional part that fits in 64 bits is kept as an integer (`1e2` gives `100`, never `1e2`); a fractional or larger number is kept as a real number (`1.5`, `1.0e+20`); a text that reads as a number is converted, another text stays as it is. A `REAL` column keeps every number as a real number, written with a decimal point (`100.0`).

Statistics of `ANALYZE` (`sqlite_stat1`), measured on 2026-11-24 with SQLite 3.54.1 by the test `estimates_the_rows_of_the_analyzed_tables` of `crates/connectors/src/sqlite/catalog.rs` ([`ANALYZE`](https://www.sqlite.org/lang_analyze.html), [`sqlite_stat1`](https://www.sqlite.org/fileformat2.html#stat1tab)):

- `sqlite_stat1` exists only once a first `ANALYZE` ran in the database (in each schema: `main`, an attached database).
- A table with indexes gets one row per index (`indexed`, `indexed_b`, `5000 100`); a table without an index gets one row without index (`plain`, `NULL`, `300`). The first number of `stat` is the count of the rows of the table; `CAST(stat AS INTEGER)` reads it.
- The count is that of the last `ANALYZE`: a row inserted after it does not change `sqlite_stat1`. A table never analyzed has no row.
- `PRAGMA optimize=0x10002` ([`PRAGMA optimize`](https://www.sqlite.org/pragma.html#pragma_optimize), the form recommended when a connection that lasts opens, since SQLite 3.46.0 the recommended way to run `ANALYZE`, with a limit of rows it sets itself) analyzes a table never analyzed: on a table of 2,000 rows with an index, `sqlite_stat1` then holds `2000 200`. On a connection opened read-only, it fails: "attempt to write a readonly database". Measured by the test `refreshes_the_statistics_of_the_local_files_only` of `crates/connectors/src/sqlite/statistics.rs`.

Interruption (`sqlite3_interrupt`, `InterruptHandle` of `rusqlite`), from another thread:

- An endless `WITH RECURSIVE` stops at once (0.2 ms after the call) with the error "interrupted"; the connection stays usable.
- Interrupted inside an explicit transaction, an endless `INSERT` rolls the whole transaction back: `is_autocommit` is true again, and the rows inserted before it in the transaction are gone.

Transaction after an error:

- A broken constraint or a syntax error inside a transaction fails the statement alone: `is_autocommit` stays false, the transaction is still open.
- `INSERT OR ROLLBACK` that breaks a constraint rolls the transaction back: `is_autocommit` is true again.

`DETACH` while in use:

- Inside a transaction that read the attached database, and while a read of it is open: "database other is locked".
- Inside a transaction that did not touch it, and once its read is finished: accepted.

Paths on Windows: a path written with `\`, with `/`, the URI `file:///C:/...` and the URI `file:C:\...` open and attach the same file.

Lexical rules of a text, which the splitter of the editor follows (`crates/splitter`), and where `sqlite3_complete`, which tells the `sqlite3` shell that a statement ended, sees one end:

| Text | SQLite | `sqlite3_complete` |
|---|---|---|
| `SELECT 1 # comment` | error: unrecognized token `#` | `SELECT 1 # ;` complete: `#` opens no comment |
| `SELECT 1 --comment` | `1`: `--` opens a comment without a space after it | `SELECT 1 -- ;` not complete |
| `SELECT 1 /* comment` | `1`: a block comment left open ends with the text | `SELECT 1 /* ; */` not complete |
| `SELECT 1 /* outer /* inner */ */` | error: block comments do not nest | |
| `SELECT 'a\'` | the text `a\`: the backslash escapes nothing | `SELECT 'a\';` complete |
| `SELECT 'it''s'` | the text `it's`: a doubled quote | |
| `"a b"`, `` `a b` ``, `[a b]` | the same name | `SELECT [;]` not complete |
| `"a""b"` | the name `a"b` | |
| `[a]]b]` | error: a bracket does not double | |
| `SELECT "no_such_column"` | the text `no_such_column`: a name in double quotes that names no column is read as a text | |
| `x'41'` | a BLOB | |

Triggers, whose body holds statements each ended by `;`:

| Text | `sqlite3_complete` |
|---|---|
| `CREATE TRIGGER tr AFTER INSERT ON t BEGIN SELECT 1;` | not complete |
| `… BEGIN SELECT 1; END` | not complete |
| `… BEGIN SELECT 1; END;` | complete |
| `CREATE TEMP TRIGGER … END;`, `CREATE TEMPORARY TRIGGER … SELECT 1;` | complete; not complete |
| `EXPLAIN CREATE TRIGGER … BEGIN SELECT 1;` | not complete |
| `… BEGIN SELECT CASE WHEN 1 THEN 2 END;` | not complete: `END` closes the body only right after a `;` |
| `… BEGIN SELECT CASE WHEN 1 THEN 2 END; END;` | complete |
| `CREATE TABLE trigger_log (a); SELECT 1;` | complete: a name holding `trigger` opens no body |

A trigger whose body holds `CASE … END;` is created, and runs: SQLite ends the body at the `END` that follows a `;`.

`LIMIT` after a `VALUES`, where Prisme adds its default limit (`crates/dialects/src/limit.rs`):

| Query | SQLite |
|---|---|
| `VALUES (1), (2) LIMIT 1` | error: near `LIMIT` |
| `SELECT 1 UNION VALUES (2) LIMIT 1` | error: near `LIMIT` |
| `VALUES (2) UNION SELECT 1 LIMIT 1` | 1 row |
| `SELECT * FROM (VALUES (1), (2)) LIMIT 1` | 1 row |

A `LIMIT` follows a `SELECT` only: a query whose last term is a `VALUES` takes none, and Prisme stops reading it after the extra row.

Pragmas, which the classification gives a role by a closed list of those of the library (`crates/dialects/src/sqlite/pragmas.rs`):

- `pragma_list` names 67 pragmas on Windows, 66 on Linux (measured on 2026-11-24 by the tests of the CI): `data_store_directory` exists in the SQLite of Windows only ([PRAGMA statements](https://sqlite.org/pragma.html#pragma_data_store_directory)). 59 of them have a table function `pragma_<name>`, all but `case_sensitive_like`, `data_store_directory`, `incremental_vacuum`, `mmap_size`, `shrink_memory`, `temp_store_directory`, `wal_autocheckpoint` and `wal_checkpoint`. Of the three pragmas that write in the file (`optimize`, `wal_checkpoint`, `incremental_vacuum`), only `optimize` has one: `SELECT * FROM pragma_optimize` runs it.
- `PRAGMA no_such_pragma` and `PRAGMA no_such_pragma = 1` run without an error, and return nothing.
- `PRAGMA table_info = t` and `PRAGMA table_info(t)` return the same rows: the value of a pragma that reads is its argument, in either form.
- `PRAGMA foreign_keys(1)` sets the pragma as `PRAGMA foreign_keys = 1` does (`PRAGMA foreign_keys` then gives `1`); `PRAGMA main.cache_size(-100)` likewise.
- A table function takes no value to set: `pragma_journal_mode('wal')` reads `'wal'` as a schema ("unknown database 'wal'"), `pragma_foreign_keys(1)` fails ("too many arguments on pragma_foreign_keys() - max 0").
- On a read-only connection: `PRAGMA user_version = 3` and `PRAGMA incremental_vacuum` fail ("attempt to write a readonly database"); `PRAGMA optimize`, `PRAGMA wal_checkpoint` (which gives `0, -1, -1`), `PRAGMA foreign_keys = 1` and `PRAGMA cache_size = 10` run.
- On a read-only connection, `ATTACH 'file:...?mode=rw'` fails: "access mode not allowed: rw".

Outcome of a write, as `changes()`, `total_changes()` and `last_insert_rowid()` report it once the statement ran, measured on 2026-11-23. The table `t (id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INTEGER)` has a trigger that inserts into another table after each `DELETE`; the statements run in this order.

| Statement | `changes()` | `total_changes()` grows by | `last_insert_rowid()` |
|---|---|---|---|
| `INSERT` of three rows | 3 | 3 | the id of the last one (3) |
| `INSERT OR IGNORE` of a duplicate and a new row | 1 | 1 | the id of the new row |
| `INSERT OR REPLACE` of a duplicate and a new row | 2 | 2 | the id of the last row written |
| `INSERT ... ON CONFLICT (k) DO UPDATE` of a duplicate and a new row | 2 | 2 | the id of the new row |
| The same upsert of a duplicate alone, with its values unchanged | 1 | 1 | unchanged |
| `UPDATE t SET v = v` on 7 rows | 7 | 7 | unchanged |
| `UPDATE` that finds no row | 0 | 0 | unchanged |
| `UPDATE OR REPLACE` that deletes a row of the same key | 1 | 1 | unchanged |
| `DELETE` of one row, its trigger inserting one | 1 | 2 | unchanged |
| `INSERT ... RETURNING id` | 1 | 1 | the id of the row |
| `CREATE TABLE`, `CREATE TABLE ... AS SELECT`, `SELECT` | that of the statement before (1) | 0 | unchanged |

`changes()` counts the rows the statement wrote itself: an `UPDATE` counts the rows found, changed or not, an upsert its rows inserted and updated together, a replacement its rows written without the rows it deleted; the rows written by triggers are left out. After a statement that writes no row, it still gives the count of the last write: only a growth of `total_changes()` tells that the statement wrote.

Compared with MySQL and MariaDB (section 3.16), SQLite does not tell the rows of an `UPDATE` changed from those found with the same values, the rows inserted by an upsert from those it updated, the rows a replacement deleted, the rows an `INSERT OR IGNORE` skipped, nor any warning. The connector reports what `changes()` tells, and leaves the other counts absent.

The update hook (`sqlite3_update_hook`, feature `hooks` of `rusqlite`), called for each row written, measured on 2026-11-23 by `bench/sqlite` (section 15), on the same table `t` and a table `w (k TEXT PRIMARY KEY, v INTEGER) WITHOUT ROWID`:

| Statement | `changes()` | Rows the hook reports |
|---|---|---|
| Upsert of a duplicate and a new row | 2 | 1 update, 1 insert |
| `INSERT OR REPLACE` of a duplicate and a new row | 2 | 2 inserts, without the row deleted |
| `INSERT OR IGNORE` of a duplicate and a new row | 1 | 1 insert |
| `UPDATE t SET v = v` on 6 rows | 6 | 6 updates, changed or not |
| `DELETE` of one row, its trigger inserting one | 1 | 1 delete of `t`, 1 insert of `log` |
| Upsert, then `INSERT OR REPLACE`, into the `WITHOUT ROWID` table | 1 each | none |
| `DELETE FROM log`, without `WHERE` | 1 | none |

The hook tells the rows inserted from the rows updated of an upsert, but it reports nothing for a `WITHOUT ROWID` table nor for a `DELETE` without `WHERE` (truncate optimization), nothing of the rows a replacement deletes, and it mixes the rows of the triggers with those of the statement: its counts would be false without telling it, so the connector does not use it. The pre-update hook (`sqlite3_preupdate_hook`), which would give the depth of a trigger and the old and new values, needs a SQLite built with `SQLITE_ENABLE_PREUPDATE_HOOK`: the feature `preupdate_hook` of `rusqlite` 0.41.1 then generates its bindings with `bindgen`, whose build stops without libclang ("Unable to find libclang"); it is not measured. Cost of the update hook: `docs/reference/PERFORMANCES.md`, chapter 18.

A session stays on `main`: SQLite has no statement that changes the current database. A name without a schema is searched in `temp`, then `main`, then the attached databases in the order of their attachment, and an object created without a schema goes into `main` (`temp` for a temporary one) ([ATTACH DATABASE](https://sqlite.org/lang_attach.html)). The connector refuses `switch_namespace` (`Capabilities::switch_namespace` false), and the navigator shows no **Utiliser cette base** on the schemas of SQLite.

Opening of the databases of a connection, measured on 2026-11-23:

- A database in memory (`file:/<name>?vfs=memdb`, or `:memory:`) opens without `SQLITE_OPEN_CREATE`, and takes tables. Opened read-only, a new one refuses its first table ("attempt to write a readonly database"); an existing one, opened read-only by another connection, gives its rows and refuses an `INSERT`.
- A connection attaches 10 databases at most besides `main` (`SQLITE_MAX_ATTACHED`, 10 unless SQLite is built with another value: `#define SQLITE_MAX_ATTACHED 10` in the `sqlite3.c` of `libsqlite3-sys` 0.40.0, which `rusqlite` 0.43.0 builds; [Limits In SQLite](https://sqlite.org/limits.html), section 11). A connection of Prisme saves as many.
- `ATTACH ?1 AS ?2` takes the file and the name of the schema as bound parameters: `ATTACH ?1 AS ?2` with the name `other db` gives a schema read as `"other db".t`.
- An attachment opens in the file system (VFS) of its connection: on a connection whose main database is in `memdb`, `ATTACH` of the path of a file gives an empty database in memory ("no such table" on its tables); the URI `file:///<path>?vfs=win32` (`unix` on Linux and macOS) reads the file, and so do `file:/<path>?vfs=win32`, `file:<path>?vfs=win32` and `file://localhost/<path>?vfs=win32` (`<path>` written `D:/data/v.db` on Windows), the forms of URI that the classification of `ATTACH` accepts.
- On Windows, the URI `file:////<server>/<share>/<path>` (an empty authority) reads a file of a network share: `file:////localhost/C$/.../opening.db` gives its rows.
- `pragma_database_list` gives `main` (seq 0, file empty for a database in memory), then `temp` (seq 1) only once the connection created a temporary table, then the attached databases (seq 2 on), with the path of their file.
- On a connection whose main database is in `memdb`, `pragma_database_list` gives an empty file for `main`, for a database in memory private to the connection (`:memory:`), for one shared (`file:/<name>?vfs=memdb`) and for a plain path, opened in memory; only a URI naming its file system gives the path of the file (`C:\...\opening.db`, and `\\localhost\C$\...` for a network share). An empty file does not tell a private database in memory from a shared one.
- `pragma_table_list` lists the tables and views of every schema, `sqlite_schema` (`sqlite_temp_schema` in `temp`) included, with their type (`table`, `view`, `virtual`, `shadow`) and `wr` (1 for a table `WITHOUT ROWID`).
- An interruption (`sqlite3_interrupt`) sent while no statement runs stops nothing: the next statement runs.
- `prepare` takes a statement followed by a comment (`SELECT 1; -- end`). A comment alone prepared a statement without columns with `rusqlite` 0.41.1; with 0.43.0, it fails ("SQL is empty or comment only"). Prisme never sends one: the editor answers **Aucune requête à exécuter** (No query to run).

Literals of the rows of a result that the interface writes (a CTE of `VALUES`, the `IN` clause of a selection, `web/src/components/result/cte.ts`), measured on 2026-11-24 by `bench/sqlite` (section 16):

| Text | SQLite |
|---|---|
| `WITH ds (id, name, total, ratio, at, t, data) AS (VALUES (1, 'Ada', 12.50, 1.5E0, '2026-10-12 09:32:00', '12:00:00', X'FF001A'), (2, NULL, …))` | the two rows, rows written `(…)`, without `ROW` |
| `typeof()` of `1`, `'Ada'`, `12.50`, `1.5E0`, `'2026-10-12'`, `X'FF'` in that CTE | `integer`, `text`, `real`, `real`, `text`, `blob` |
| `DATE '2026-10-12'`, `TIMESTAMP '…'`, `TIME '12:00:00'` | error: no such column `DATE` (`TIMESTAMP`, `TIME`) |
| `_binary'abc'`, `b'101'` | error: no such column `_binary` (`b`) |
| `X'616263' = CAST('abc' AS BLOB)` | `1` |
| `length('a\b')` | `3`: the backslash is an ordinary character |
| `2 IN (1, 2)` | `1` |
| `(1, 'a') IN ((1, 'a'), (2, 'b'))`, `(1, 'a') IN (VALUES (1, 'a'), (2, 'b'))` | `1` |
| `(1, NULL) IN (VALUES (1, NULL))` | NULL |

SQLite has no typed literal of a date or of a time, nor of a binary string: a date, a date-time and a time are written as texts, which SQLite stores as texts, and bytes as a hexadecimal literal `X'…'`, read as a BLOB. A decimal number (`12.50`) is read as a `REAL`, the class that a `NUMERIC` column gives it too.

Operations on an index, which the navigator writes (`web/src/components/navigator/indexOperations.ts`), measured on 2026-11-24 by `bench/sqlite` (section 17), on a database attached as `other` holding `t (id INTEGER PRIMARY KEY, name TEXT UNIQUE, code TEXT)` and `k (a TEXT, b TEXT, PRIMARY KEY (a, b))`:

| Text | SQLite |
|---|---|
| `CREATE INDEX "other"."i" ON "t" (code)` | created: the schema goes on the index, the table stays unqualified |
| `CREATE INDEX j ON other.t (code)` | error: syntax, near `.` |
| `CREATE UNIQUE INDEX other.u ON t (code, name)`, `CREATE INDEX other.p ON t (code) WHERE code IS NOT NULL` | created |
| `CREATE INDEX other.sqlite_mine ON t (code)` | error: object name reserved for internal use |
| `REINDEX "other"."i"`, `REINDEX other.sqlite_autoindex_t_1` | done |
| `DROP INDEX "other"."i"` | dropped |
| `DROP INDEX other.sqlite_autoindex_t_1` (of `UNIQUE`), `DROP INDEX other.sqlite_autoindex_k_1` (of the primary key) | error: index associated with UNIQUE or PRIMARY KEY constraint cannot be dropped |
| `ALTER INDEX other.u RENAME TO v` | error: syntax, near `INDEX` |

`pragma_index_list` gives the index of a constraint under the name `sqlite_autoindex_<table>_<n>`, with its origin (`u` for `UNIQUE`, `pk` for a primary key that is not an `INTEGER PRIMARY KEY`), and the others with the origin `c` and `partial` 1 for a partial index. SQLite reserves the names that start with `sqlite_`: an index of that name is always one of a constraint. Its `ALTER TABLE` neither adds nor drops a key ([ALTER TABLE](https://sqlite.org/lang_altertable.html)), and an index is neither renamed nor hidden.
Functions of a summary of a table (`docs/ideas/SUMMARY.md`), measured on 2026-12-05 with SQLite 3.54.1 (`rusqlite` 0.43.0, `bundled`) by `bench/sqlite/`, over 1, 2, 4, 8 and NULL: `COUNT(DISTINCT k)` gives `4`, `COUNT(*) - COUNT(k)` `1`, `AVG(k)` `3.75`; `STDDEV_SAMP`, `STDDEV`, `median`, `percentile`, `percentile_cont` and `percentile_disc` fail with "no such function". The SQLite of Node has the percentile functions and `median` (section 3.20); the library built by `rusqlite` has none of them.

CSV files, read by the extension `csv` of SQLite ([`ext/misc/csv.c`](https://github.com/sqlite/sqlite/blob/master/ext/misc/csv.c), read on 2026-12-03 in its master branch, functions `csvtabNext` and `csvtabColumn`); the extension is not built into the library, Prisme has a module of its own (`docs/roadmaps/SQLITE.md`, decision 22) which reads the rows as it does by default (`flexible = yes`), and refuses a row of another width with `flexible = no`:

- the width of the table is `columns = N`, or the count of values of the first line, whatever `schema` declares;
- a row with fewer values than the width is read, each missing value an empty text (`''`), not `NULL`;
- a row with more values than the width is read, the values beyond ignored, without an error;
- a column a `schema` declares beyond the width is `NULL`;
- no parameter changes this.

## 7. DuckDB embedded in Prisme

Behaviours of the DuckDB library that the DuckDB connector will rely on (`docs/roadmaps/DUCKDB.md`, step 0): those of the engine Prisme will ship, measured through the crate `duckdb` as the connector will call it. Measured on 2026-12-02 with DuckDB 2.0.1 (`duckdb` 1.20001.0, features `bundled`, `json`, `parquet`, `bundled-icu`), on Windows 11, by `bench/duckdb/` (`docs/guides/DEVELOPER.md`, section "DuckDB embedded in Prisme"), and `sqlparser` 0.64.0 for its DuckDB dialect.

Build: the first build of the crate (`release`, 22 threads) takes 27 minutes, nearly all of it the C++ of DuckDB (`libduckdb-sys`); the next builds reuse it. A `--target-dir` of 33 characters (`target/duckdb-measures`, under `C:\dev\projects\app-prisme`) builds without the error of the long paths of MSVC.

Connections and instances:

- A clone of a connection (`try_clone`) shares its instance: the tables of the database in memory, the databases attached by the other connection, and their writes. It has its own temporary tables (the schema `temp` of each connection) and its own current database: a `USE` on one does not move the other. The database stays open as long as one connection of the instance lives.
- A file opened by an instance cannot be opened by another instance of the same process, whatever their modes ("File is already open in ... (PID n)"), but for two instances that both only read. `ATTACH` of that file by another instance fails the same way; by a clone of the instance that holds it, it fails with "Unique file handle conflict". One file under two aliases of one instance: the same refusal.
- An instance in read-only mode (`access_mode = READ_ONLY`) refuses every write in its main database ("attached in read-only mode") and attaches its databases read-only, without `READ_ONLY` written (`duckdb_databases().readonly` true). It refuses `ATTACH ':memory:'` ("Cannot launch in-memory database in read-only mode"), but writes in its temporary tables. An option of the attachment prevails over the mode of the instance: `ATTACH ':memory:' AS m (READ_WRITE)` passes and takes tables, and `ATTACH '<missing path>' AS g (READ_WRITE)` creates the file (measured on 2026-12-27, DuckDB 2.0.1, through `duckdb-neo`). `access_mode` cannot change once the instance runs.

Cost of the instances: `duckdb-measures instances <n>` opens `n` instances, each on a file of its own with a table of a million rows read once, and the memory and the threads of the process are read from outside (`Get-Process`), on 22 cores:

| Instances | Working set | Private memory | Threads |
|---|---|---|---|
| 0 | 8 MB | 2 MB | 4 |
| 1 | 41 MB | 31 MB | 113 |
| 2 | 55 MB | 44 MB | 222 |
| 5 | 104 MB | 105 MB | 549 |
| 10 | 176 MB | 182 MB | 1094 |

Each instance adds about 15 to 20 MB at rest and 110 threads; each one has its own limit of memory (`memory_limit`, 80 % of the memory of the machine by default, [configuration](https://duckdb.org/docs/2.0/configuration/overview.html)), not measured under load.

Files:

- An empty file (0 bytes) is not a database: "exists, but it is not a valid DuckDB database file". A text file: the same error. A folder: "Accès refusé" (the message of the system).
- Opening a missing file read-only fails ("database does not exist") and creates nothing; read-write creates it. `ATTACH` of a missing path creates the file; with `READ_ONLY`, it fails and creates nothing.
- A file that starts as a SQLite database (`SQLite format 3`) is opened through the extension `sqlite`, which DuckDB installs by itself from the network by default (`autoinstall_known_extensions`); without automatic installation, the opening fails, naming the extension to install. `ATTACH` of such a file gives a catalog of `type` `sqlite`.

Names of the catalogs:

- The catalog of a file is named after the name of the file up to its first dot, its leading dots skipped (`shop.duckdb` and `shop.v2.duckdb` give `shop`, `.hidden.duckdb` gives `hidden`); a file named `main`, `temp` or `system`, whatever its case, gives that name followed by `_db` (`main.duckdb` gives `main_db`, `Temp.x.duckdb` gives `Temp_db`), and `memory.duckdb` gives `memory` (measured on 2026-12-03, DuckDB 2.0.1, through `duckdb-neo`). A database in memory is named `memory`; the current schema is `main`. `duckdb_databases()` also lists `system` and `temp` (`internal` true).
- `main`, `system` and `temp` are reserved names ("cannot be used because it is a reserved name"); `memory` is taken by the database in memory. An alias can hold a space (quoted). Two aliases that differ by their case collide: names of catalogs are compared without their case.
- The current database cannot be detached ("it is the default database", `USE` another first).
- Nested schemas (2.0): `CREATE SCHEMA finance.reports` creates `reports` in `finance`; `duckdb_schemas()` gives its parent (`parent_schema`).

Interruption:

- The `InterruptHandle` stops a running query at once ("INTERRUPT Error: Interrupted!", 301 ms for an interruption sent at 300 ms); the connection stays usable. An interruption sent while nothing runs stops nothing.
- Interrupted inside a transaction, the query leaves the transaction aborted: the next statement fails until a `ROLLBACK` (or a `COMMIT`, which rolls back: the rows inserted before are gone).
- A stream of batches interrupted between two batches gives the error of the interruption at the next batch.

Transactions:

- DuckDB 2.0 invalidates a transaction on any error (`default_transaction_invalidation_policy` `ALL_ERRORS_INVALIDATE_TRANSACTION`): after a failed statement, every statement fails with "Current transaction is aborted (please ROLLBACK)"; `COMMIT` then succeeds and rolls everything back. An error outside a transaction leaves the connection usable.
- `is_autocommit()` of the crate always answers true, in a transaction too (its code returns `true`). `txid_current()` tells a transaction: two calls in a row give the same identifier inside a transaction, two different ones outside; in an aborted transaction it fails like any statement.
- `BEGIN` inside a transaction, `COMMIT` without one: errors. `START TRANSACTION` works; `BEGIN TRANSACTION READ ONLY` refuses the writes. `SAVEPOINT` is a syntax error.
- A result dropped before its end: a read is stopped; a write with `RETURNING` already wrote all its rows (100,000 inserted after one batch read), in a transaction as in autocommit.

Outcome of a statement (columns of its result read as a stream):

| Statement | Result |
|---|---|
| `INSERT` (3 rows), `UPDATE` (2 rows found, unchanged), `DELETE`, `TRUNCATE` (4 rows) | one column `Count` (`Int64`) and one row: `3`, `2`, `1`, `4`; an `UPDATE` that finds nothing gives `0` |
| `INSERT ... ON CONFLICT DO UPDATE` (1 updated), `INSERT OR REPLACE` (1 replaced), `INSERT OR IGNORE` (1 of 2 inserted) | `Count` `1`, `1`, `1` |
| `INSERT ... RETURNING id` | the column `id` and its rows, no count |
| `CREATE TABLE`, `CREATE VIEW` | a column `Count` without a row |
| `SET`, `CHECKPOINT`, `BEGIN`, `COMMIT` | a column `Success` (`Boolean`) without a row |
| `PRAGMA version` | `library_version`, `source_id`, `codename`: `v2.0.1`, `8d78114e90`, `Cyanoptera` |
| `DESCRIBE t` | `column_name`, `column_type`, `null`, `key`, `default`, `extra` |
| `EXPLAIN SELECT 1` | `explain_key`, `explain_value` (the plan drawn as a text of several lines) |
| `SUMMARIZE` | 12 columns, from `column_name` to `null_percentage` |

DuckDB gives no identifier of an inserted row, and no origin of the columns of a result.

Errors: the crate gives every error of the engine the same code (`Unknown`, extended code 1); the message starts with the type of the error: `Catalog Error`, `Binder Error`, `Parser Error`, `Constraint Error`, `Conversion Error`, `Invalid Input Error`, `IO Error`, `Permission Error`, `TransactionContext Error`, `INTERRUPT Error`, `Resource In Use Error`. The message of a syntax or name error holds its line (`LINE 1: ...`) and a caret under the place. `SET errors_as_json = true` gives them as JSON (`exception_type`, `exception_message`, `error_subtype`, `position`...).

Text of the values: the batches of Arrow (`stream_arrow`), their type, the text of the formatter of Arrow, against the text of DuckDB (`CAST (... AS VARCHAR)`), with `SET TimeZone = 'Europe/Paris'`:

| Value | Arrow type | Arrow text | DuckDB text |
|---|---|---|---|
| `true`, `42::TINYINT`, `18446744073709551615::UBIGINT` | `Boolean`, `Int8`, `UInt64` | the same as DuckDB | `true`, `42`, `18446744073709551615` |
| `HUGEINT` max | `Decimal128(38, 0)` | `170141183460469231731687303715884105727` | the same |
| `UHUGEINT` max | `Decimal128(38, 0)` | `-1` (wrong) | `340282366920938463463374607431768211455` |
| `123.4500::DECIMAL(10,4)`, `DECIMAL(38,9)` | `Decimal128` | the same as DuckDB | `123.4500`, `12345678901234567890.123456789` |
| `0.1`, `1e20`, `1e-7`, `1.5e300` (`DOUBLE`) | `Float64` | `0.1`, `1e20`, `1e-7`, `1.5e300` | `0.1`, `1e+20`, `1e-07`, `1.5e+300` |
| `'nan'`, `'inf'` (`DOUBLE`) | `Float64` | `NaN`, `inf` | `nan`, `inf` |
| `'\xFF\x00\x41'::BLOB` | `Binary` | `ff0041` | `\xFF\x00A` |
| `'101'::BIT` | `Binary` | `05fd` | `101` |
| `DATE '-0044-03-15'`, `'infinity'::DATE` | `Date32` | `-0044-03-15`, an error of the formatter | `0045-03-15 (BC)`, `infinity` |
| `'13:45:30+02:00'::TIMETZ` | `Time64(µs)` | `13:45:30` (offset lost) | `13:45:30+02` |
| `TIMESTAMP '2026-12-02 13:45:30.123456'` (and `_S`, `_MS`, `_NS`) | `Timestamp(µs)` (`s`, `ms`, `ns`) | `2026-12-02T13:45:30.123456` | `2026-12-02 13:45:30.123456` |
| `TIMESTAMPTZ '2026-12-02 13:45:30+00'` | `Timestamp(µs, "Europe/Paris")` | an error of the formatter (named time zones need `chrono-tz`) | `2026-12-02 14:45:30+01` |
| `INTERVAL '1 year 2 months 3 days 04:05:06.789'` | `Interval(MonthDayNano)` | `14 mons 3 days 4 hours 5 mins 6.789000000 secs` | `1 year 2 months 3 days 04:05:06.789` |
| `UUID` | `Utf8` | the same as DuckDB | `550e8400-e29b-41d4-a716-446655440000` |
| `ENUM` | `Dictionary(UInt8, Utf8)` | the same as DuckDB | `happy` |
| `[1, 2, NULL]`, `['a', 'b''c']` | `List` | `[1, 2, ]`, `[a, b'c]` | `[1, 2, NULL]`, `[a, 'b\'c']` |
| `{'a': 1, 'b': 'x'}`, `MAP {'k': 1, 'l': 2}` | `Struct`, `Map` | `{a: 1, b: x}`, `{k: 1, l: 2}` | `{'a': 1, 'b': x}`, `{k=1, l=2}` |
| `UNION(num INTEGER, str VARCHAR)` of 2 | `Union(Sparse)` | `{num=2}` | `2` |
| `BIGNUM` of 60 digits | `Binary` | the bytes in hexadecimal | the 60 digits |
| `'POINT (1 2)'::GEOMETRY` | `Binary` | the bytes of the WKB in hexadecimal | `POINT (1 2)` |
| `42::VARIANT` | | the stream fails: "decoding Variant columns is not supported" (the crate) | |
| `NULL` | `Null` | | `NULL` (type `"NULL"`) |

With `arrow_lossless_conversion = true` (false by default), `UUID` becomes `FixedSizeBinary(16)` (`arrow.uuid`), `HUGEINT` and `UHUGEINT` `FixedSizeBinary(16)`, `BIGNUM`, `BIT` and `TIMETZ` opaque binary values named by their type (`arrow.opaque`, `{"vendor_name":"DuckDB","type_name":"bignum"}`), `TIMESTAMPTZ` carries its zone; `VARIANT` still fails. `duckdb_value_varchar` of a materialized result (C interface, deprecated) writes `UHUGEINT` as DuckDB, but gives NULL for `VARIANT`, `TIMETZ` and a list. The text of a value as DuckDB writes it is therefore not given by the formatter of Arrow, which loses or misreads some types (`UHUGEINT`, `TIMETZ`) and fails on others (`TIMESTAMPTZ`, infinite dates).

Lexical rules:

| Text | DuckDB |
|---|---|
| `SELECT /* a /* nested */ b */ 1` | `1`: block comments nest |
| `SELECT 1 --no space after` | `1`; `# hash` is a syntax error |
| `SELECT $$it's$$`, `SELECT $tag$a $$ b$tag$` | `it's`, `a $$ b`: strings in dollars, tagged or not |
| `SELECT E'a\nb'` | a line break: the backslash escapes in an `E''` string |
| `SELECT length('a\nb')` | `4`: the backslash is an ordinary character elsewhere |
| `SELECT 'it''s'` | `it's` |
| `"col"`, `` `col` `` | a name; `[col]` is a list |
| `SELECT 'a' 'b'` | syntax error; `'a'` and `'b'` on two lines are joined (`ab`) |
| `X'FF'`, `B'101'` | a `BLOB`, a `BIT` (2.0) |
| `FROM range(2)` | the two rows: a query may start with `FROM` |
| `2 ** 3`, `7 // 2`, `'abc' ~ 'b'`, `'abc' ^@ 'a'` | `8.0`, `3`, `true` (partial match, 2.0), `true` |
| `?`, `$1`, `$name` | parameters, refused without a value |
| `SET VARIABLE x = 5; SELECT getvariable('x')` | `5` |
| `x -> x + 1` | a column `x` (the arrow lambda is off in 2.0); `lambda x: x + 1` works |

Where a text ends a statement, measured on 2026-12-02 by the value of a text whose `;` stands in a string, a name or a comment (`prepare` runs the statements before the last one, so a text split there would fail or give another value):

| Text | DuckDB |
|---|---|
| `SELECT $$a;b$$`, `SELECT $t$a;$$;b$t$` | `a;b`, `a;$$;b`: a string in dollars ends only at its own tag |
| `SELECT $T$a;b$T$`, `SELECT $t1$a;b$t1$` | `a;b`: a tag may hold capitals and digits |
| `SELECT 1 /* a /* ; */ ; */` | `1`: the `;` of a nested comment ends nothing |
| `SELECT E'\';'`, `SELECT e'\';'` | `';`: in an `E` string, of either case, `\'` is a quote |
| `SELECT 'a\'` | `a\`: elsewhere the backslash escapes nothing |
| `SELECT E'a' 'b'` | syntax error |
| `SELECT 1 AS a$b`, `a$b$c`, `x$$` | names: `$` is a character of a name, and `$$` after a name opens no string |
| `SELECT 1 AS E`, `SELECT 1 AS e1` | names |

Triggers (2.0): the body of a `CREATE TRIGGER` is one statement, without `BEGIN ... END` (a syntax error at `BEGIN`), so no `;` stands inside a trigger. A trigger `FOR EACH ROW` must name a column of `NEW` or `OLD` ("must reference at least one NEW or OLD column"), and the triggers `FOR EACH STATEMENT` and `FOR EACH ROW` cannot mix on one table ("not yet supported"). `duckdb_triggers()` lists them with the text of their `CREATE TRIGGER`.

Keywords: `duckdb_keywords()` lists 508 rows: 75 `reserved`, 342 `unreserved`, 55 `column_name`, 36 `type_function`; six words stand in both `column_name` and `type_function` (`columns`, `generated`, `map`, `struct`, `try_cast`, `tuple`), hence 502 keywords. Several names of types are keywords (`int`, `integer`, `varchar`, `time`: `column_name`; `double`, `text`, `enum`, `json`: `unreserved`), `array` and `union` reserved words. `duckdb_types()` gives 85 names of the catalog `system` (aliases included: `int4`, `string`, `datetime`...), among them the internal `TYPE`, `TUPLE`, `PARQUET_VARIANT` and the two names of several words `TIME WITH TIME ZONE`, `TIMESTAMP WITH TIME ZONE`. `current_date`, `current_time`, `current_timestamp`, `localtime`, `localtimestamp`, `current_catalog`, `current_schema`, `current_user`, `current_role`, `session_user` and `user` give a value without parentheses, and only `user` is a keyword; `today` and `now` need theirs.

What the dialect of Prisme needs, measured on 2026-12-02:

| Text | DuckDB |
|---|---|
| `VALUES (1), (2), (3) LIMIT 1`, `SELECT 1 UNION ALL VALUES (2), (3) LIMIT 1` | 1 row: a `LIMIT` follows a `VALUES` |
| `FROM t LIMIT 1`, `FROM t SELECT a LIMIT 1` | 1 row |
| `PIVOT t ON a USING sum(b) LIMIT 1`, `UNPIVOT t ON a, b INTO NAME n VALUE v LIMIT 1` | 1 row |
| `SUMMARIZE SELECT * FROM t LIMIT 1` | 2 rows: the `LIMIT` belongs to the `SELECT` |
| `DESCRIBE t LIMIT 1`, `SHOW TABLES LIMIT 1`, `SUMMARIZE t LIMIT 1` | "... with ORDER BY not allowed - wrap the statement in a subquery instead" |
| `CALL range(5) LIMIT 1`, `PRAGMA table_info('t') LIMIT 1` | syntax error at `LIMIT` |
| `EXPLAIN SELECT 1 LIMIT 1` | the plan |
| `SELECT * FROM t WHERE a > 0 USING SAMPLE 50% (bernoulli, 3) LIMIT 1`, `... USING SAMPLE reservoir(2 ROWS) REPEATABLE (1) ORDER BY a LIMIT 1`, `... USING SAMPLE 2 ROWS LIMIT 1` | rows: `USING SAMPLE` comes after `WHERE`, before `ORDER BY` and `LIMIT` |
| `SELECT * FROM t USING SAMPLE 50% (bernoulli) WHERE a > 0` | syntax error at `WHERE` |
| `SELECT * FROM t TABLESAMPLE 50%`, `TABLESAMPLE reservoir(2 ROWS)` | rows: the sample of one table |
| `x ASOF JOIN y ON x.a >= y.a`, `x ASOF LEFT JOIN y USING (a)` | rows; `x LEFT ASOF JOIN y` is a syntax error |
| `SELECT 2 ** 3 ** 2`, `SELECT -2 ** 2`, `SELECT 2 * 3 ** 2` | a value |
| `CREATE TABLE temp.t1 (a INTEGER)`, `CREATE TABLE temp.main.t2`, `CREATE VIEW temp.v1` | "Only TEMPORARY table names can use the "temp" catalog" |
| `CREATE SCHEMA temp.s` | "Cannot create non-temporary entry "s" in temporary catalog" |
| `WITH x AS (DELETE FROM t WHERE a = 5 RETURNING *) SELECT * FROM x`, `WITH x AS (INSERT INTO t VALUES (7, 8) RETURNING *) SELECT * FROM x` | the row deleted, the row inserted: a CTE writes |
| `SELECT * FROM (DELETE FROM t WHERE a = 3 RETURNING *)` | syntax error at `FROM`: a subquery does not write |
| `MERGE INTO t USING (...) AS s ON t.a = s.a WHEN MATCHED THEN UPDATE SET ... WHEN NOT MATCHED THEN INSERT VALUES (...)`, `... WHEN MATCHED THEN DELETE`, `... WHEN NOT MATCHED BY SOURCE THEN DELETE` | the count of the rows written |
| `CREATE TEMP TABLE t3`, `CREATE TEMP VIEW v2`, `CREATE TEMP SEQUENCE q1`, `CREATE TEMP MACRO m1(x) AS x` | created: the tables and views in the catalog `temp`, schema `main` (`duckdb_tables().temporary` true); `t3`, `temp.t3` and `temp.main.t3` name the same table |

Folders allowed, external access off and the configuration locked (`SET allowed_directories = ['<folder>\']`, `SET enable_external_access = false`, `SET lock_configuration = true`, in that order on an open connection):

- In the allowed folder: `read_csv`, a glob, `COPY ... TO`, `ATTACH` of a new file work. Elsewhere, a relative path, or a path leaving the folder through `..`: "Permission Error: ... file system operations are disabled by configuration", for `read_csv`, `glob`, `COPY ... TO`, `ATTACH`, `EXPORT DATABASE`. `ATTACH ':memory:'` works. A clone is bound the same way.
- `allowed_directories` also holds the folder of the temporary files of the database (`<file>.tmp/`), added by DuckDB.
- Once locked, every setting is refused ("the configuration has been locked"), those of a session too (`TimeZone`, `Calendar`, `default_collation`, `errors_as_json`, `enable_progress_bar`, `explain_output`, `profiling_mode`, `preserve_insertion_order`, `arrow_lossless_conversion`...), but `search_path`, `schema` and the variables (`SET VARIABLE`); `INSTALL` fails as it writes outside the allowed folders. A setting made before the lock stays. `duckdb_settings()` gives 147 settings of scope `GLOBAL` and 17 `LOCAL`.
- `allowed_directories` given at the opening (`Config::with`) is refused, as a list or as a path: it is set by `SET` once the instance is open.
- Without the lock, the external access off cannot be turned on again ("Cannot enable external access while database is running"), nor `allowed_directories` changed ("Cannot change allowed_directories when enable_external_access is disabled"); `SET SESSION enable_external_access` is refused, the setting being global only (measured on 2026-12-03, DuckDB 2.0.1, through `duckdb-neo`). A new instance starts with `extension_directory` empty and `autoinstall_known_extensions`, `autoload_known_extensions` true.

Extensions:

- Built in (`install_mode` `STATICALLY_LINKED`): `core_functions`, `icu`, `json`, `parquet`. By default, the extensions go to `~/.duckdb/extensions/v2.0.1/windows_amd64/`, the known ones are installed and loaded on their first use (`autoinstall_known_extensions`, `autoload_known_extensions` true), the repository `community` is allowed (`allow_community_extensions` true), and the unsigned extensions are refused.
- With `extension_directory` set and automatic installation off, a function of an extension not installed fails, naming the `INSTALL` to run. `INSTALL h3 FROM community` with `allow_community_extensions` false: "doesn't have a valid signature". `INSTALL httpfs` downloads the extension (26.7 s) into `<extension_directory>/v2.0.1/windows_amd64/` (the extension and its `.info`); `LOAD httpfs` then reads a remote Parquet file. `LOAD` of an extension built in works once the configuration is locked.

Extensions once the external access is off (`SET allowed_directories = ['<data>']`, `SET enable_external_access = false`, without the lock; `extension_directory` set to an empty folder, automatic installation off; measured on 2026-12-04, DuckDB 2.0.1 through `@duckdb/node-api`, and DuckDB 1.4.4 on the command line, alike):

- `duckdb_extensions()` fails ("Permission Error: Cannot access directory "<extension_directory>\v2.0.1\windows_amd64\repositories" - file system operations are disabled by configuration"); with the folder of the extensions among the allowed directories, it answers.
- `INSTALL excel` fails, the folder of the extensions allowed or not (the second time on "Cannot access directory "C:\Users\<user>"").
- `LOAD excel`, the extension installed beforehand in the same folder, fails: "Permission Error: Loading external extensions is disabled through configuration"; so does its automatic loading on the reading of an `.xlsx` file ("Extension Autoloading Error").
- `duckdb_functions()` answers: the reading function of an extension (`read_xlsx`) is listed once the extension is loaded, before the restriction (Prisme, `crates/connectors/src/duckdb/folder_files.rs`, test `installs_and_loads_excel_before_the_restriction`).
- `SELECT current_setting('extension_directory')`, `pragma_version()`, `pragma_platform()` answer.

Nested values as text and as Parquet (measured on 2026-12-05, DuckDB 2.0.1 through `@duckdb/node-api`; for `docs/ideas/PARQUET.md`):

- `CAST(... AS VARCHAR)` of a nested value quotes a string only when it holds a special character, its quote escaped by a backslash: `['a', 'b,c', 'd''e', '[x]', 'NULL', NULL, '', ' sp ']` gives `[a, 'b,c', 'd\'e', '[x]', 'NULL', NULL, '', ' sp ']`; a backslash is doubled inside quotes (`'back\\slash'`), a tab or a line feed stays bare and raw. A structure gives `{'k': 'v,w', 'n': NULL}`, a map `{'a=b'='c, d', e=NULL}`, a list of dates `[2026-01-02, NULL]`.
- A union gives the text of its member alone: `union_value(n := 3)::UNION(n INTEGER, s VARCHAR)` gives `3`, as the string `'3'` would.
- `COPY ... TO (FORMAT parquet)` writes a list as `LIST`, a map as `MAP` (`key_value`, its key required), a structure as a group; a union as a group of its tag (`INT32`, `UINT_8`) then one field per member; a variant as a group `metadata`, `value` (`BYTE_ARRAY`) and `typed_value`. A file of 300,000 rows holds row groups of 122,880 rows.

Copy of a database in memory into a file: `ATTACH '<new file>' AS copy; COPY FROM DATABASE memory TO copy; DETACH copy` copies its tables, views, sequences and macros. Into an existing database, it works too.

Progress of a query (`set_query_progress_tracking(true)`, `progress_handle()` read from another thread every 150 ms): the percentage, the rows processed and the rows to process (`0.44 %`, `13160448 / 3000000001`), growing along the query.

`sqlparser` 0.64.0, `DuckDbDialect`, on 121 statements of DuckDB 2.0: 98 read, 23 not read:

| Statement | Error of `sqlparser` |
|---|---|
| `SET VARIABLE x = 1` | expected an equals sign or `TO` |
| `SELECT * FROM t1 ASOF JOIN t2 USING (k, ts)` | expected `MATCH_CONDITION` |
| `PIVOT t ON a USING sum(b)`, `UNPIVOT t ON a, b INTO NAME n VALUE v` | expected a statement |
| `CREATE TRIGGER g AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (NEW.a)` | expected an object type after `CREATE` |
| `COMMENT ON TABLE t IS 'x'`, `COMMENT ON COLUMN t.a IS 'x'` | expected a statement |
| `ATTACH 'ducklake:x.ducklake' AS l (DATA_PATH 'd')` | expected `READ_ONLY` or `TYPE` |
| `CONNECT 'quack:host' AS r` | expected a statement |
| `INSTALL h3 FROM community`, `FORCE INSTALL httpfs`, `UPDATE EXTENSIONS` | expected the end of the statement, a statement, `SET` |
| `SUMMARIZE t`, `SUMMARIZE SELECT 1` | expected a statement |
| `COPY FROM DATABASE a TO b` | expected `FROM` or `TO` |
| `EXPORT DATABASE 'dir' (FORMAT parquet)`, `IMPORT DATABASE 'dir'` | expected `DATA`, a statement |
| `CHECKPOINT`, `FORCE CHECKPOINT`, `CHECKPOINT x` | expected a statement |
| `VACUUM ANALYZE t` | expected the end of the statement |
| `SELECT * FROM t USING SAMPLE 10%` | expected the end of the statement |
| `SELECT 2 ** 3` | expected an expression |

Read, among others: `FROM` first, `EXCLUDE`, `REPLACE`, `COLUMNS`, `GROUP BY ALL`, structures, lists and maps, lambdas, `$x`, `POSITIONAL JOIN`, `NEAREST JOIN`, `QUALIFY`, macros, sequences, types, nested schemas, `CREATE SECRET`, `ATTACH` (`READ_ONLY`, `TYPE`, `IF NOT EXISTS`), `DETACH`, `USE`, `INSTALL`, `LOAD`, `PRAGMA`, `SET` (`GLOBAL`, `SESSION`), `RESET`, `SHOW`, `DESCRIBE`, `EXPLAIN ANALYZE`, `COPY`, `VACUUM`, `ANALYZE`, `MERGE`, CTEs that write, `PREPARE` / `EXECUTE`, nested comments and strings in dollars.

Other forms not read by `sqlparser`, found while writing the dialect: `RESET GLOBAL x`, `DROP MACRO`, `DROP MACRO TABLE`, `ALTER SEQUENCE`, `INSTALL x FROM core`, `ATTACH OR REPLACE`, `EXPORT DATABASE`, `TABLESAMPLE 50%` and `TABLESAMPLE reservoir(...)`, `ASOF JOIN ... ON`, `POSITIONAL JOIN` after an alias, `LIMIT 10%`, `#1`, `GLOB` as an operator, the list comprehensions (`[x * 2 FOR x IN l]`), `AT (VERSION => 1)`, and the generated column without its type (`b GENERATED ALWAYS AS (a + 1)`).

Pragmas (`duckdb-measures pragmas`): the library has 38 pragma functions (`duckdb_functions()`, `function_type = 'pragma'`):

- reading: `collations`, `database_list`, `database_size`, `extension_versions`, `functions`, `metadata_info`, `platform`, `show`, `show_databases`, `show_tables`, `show_tables_expanded`, `storage_info`, `table_info`, `user_agent`, `version`;
- switching a setting: `enable_` and `disable_` of `checkpoint_on_shutdown`, `object_cache`, `optimizer`, `print_progress_bar`, `profile`, `profiling`, `progress_bar`, `verification`, then `disable_verify_parallelism`, `verify_parallelism`, `add_parquet_key`;
- writing: `force_checkpoint`, `copy_database`, `import_database`;
- running a statement written in JSON: `json_execute_serialized_sql`.

`PRAGMA threads = 3` sets the setting, as `SET threads = 3` does (`current_setting('threads')` gives 3), and fails on an unknown setting ("unrecognized configuration parameter"). `PRAGMA threads` and `PRAGMA threads(2)` fail: a setting is no pragma function ("Pragma Function with name threads does not exist"). `PRAGMA enable_profiling` writes the plan of each query on the standard output of the process. `CALL pragma_version()` reads as `PRAGMA version`.

Settings (`duckdb_settings()`): 164, of which 15 have the scope `LOCAL` (of the connection: `enable_profiling`, `enable_progress_bar`, `profiling_output`, `schema`, `search_path`, `streaming_buffer_size`...) and the others `GLOBAL`, shared by the connections of the instance (`threads`, `memory_limit`, `TimeZone`, `Calendar`, `enable_external_access`, `allowed_directories`...). Several name a file DuckDB writes by itself: `log_query_path`, `profiling_output`, `profile_output`, `temp_directory`, `secret_directory`.

Search path (test `looks_up_a_name_among_the_tables_then_the_results`, measured on 2026-12-26): after `SET search_path = 'notebook.main,notebook.results'`, a name without a schema is looked up in `main`, then in `results`; a table created without a schema goes to `main`, the first one. The setting is that of the connection.

Table functions: 103 in the library, of which these do more than read: `checkpoint`, `force_checkpoint` (write the file); `enable_logging`, `disable_logging`, `enable_profiling`, `disable_profiling`, `truncate_duckdb_logs` (journal and profiling); `add_grammar_extension`, `remove_grammar_extension` (change the parser); `query` (runs a text); `json_execute_serialized_sql`; `arrow_scan`, `arrow_scan_dumb` (read a stream of Arrow by its address in memory); `register_external_resource`, `register_external_resource_type`, `create_external_resource`, `destroy_external_resource`, `deregister_external_resource` (new in 2.0, without documentation). `query` reads a single `SELECT`: `query('INSERT ...')` fails ("Expected a single SELECT statement"), a CTE that writes too ("must be at the top level"); its text can be computed (`query('SELECT ' || '1')`). Of the scalar functions, `nextval` and `setval` change a sequence: `nextval` fails in a read-only transaction ("transaction is launched in read-only mode").

Functions of the extensions that write outside DuckDB or run a text on another engine, from their documentation (<https://duckdb.org/docs/2.0/core_extensions/overview>, read on 2026-12-02): `postgres_execute`, `postgres_query` (runs its text as written, read-only by convention only), `postgres_configure_pool`, `mysql_execute`, `mysql_query`, `sqlite_attach` (replaced by `ATTACH`); `ducklake_expire_snapshots`, `ducklake_cleanup_old_files`, `ducklake_merge_adjacent_files`, `ducklake_delete_orphaned_files`, `ducklake_flush_inlined_data`, `ducklake_rewrite_data_files`, `ducklake_set_option`, `ducklake_set_commit_message`; `set_iceberg_table_properties`, `remove_iceberg_table_properties`, `set_iceberg_schema_properties`, `remove_iceberg_schema_properties`, `iceberg_rollback_to_snapshot`, `iceberg_rewrite_data_files`, `iceberg_to_ducklake`; the pragmas `create_fts_index`, `drop_fts_index` (full-text search) and `hnsw_compact_index` (vector search).

External resources (new in 2.0, from the documentation, <https://duckdb.org/docs/2.0/resources/overview>, read on 2026-12-02): a type of resource (`register_external_resource_type(name, kind := ..., create_function := ..., status_function := ..., destroy_function := ..., list_function := ...)`) names table functions or table macros, its callbacks, which DuckDB calls on an internal connection of its own to create, follow, list and destroy a resource outside DuckDB (a bucket, a database server). `create_external_resource(type, params := ...)` creates one and waits for it (300 seconds at most by default), `destroy_external_resource(deleter_function, payload)` destroys it, `register_external_resource(type, name, handle)` and `deregister_external_resource(name)` record a resource or forget it without calling any callback; `duckdb_external_resources()` and `duckdb_external_resource_types()` list them. Types and records belong to the instance, shared by its connections, in memory, outside the transactions (a `ROLLBACK` keeps them). With `enable_external_access = false`, the statements `CREATE`, `REGISTER`, `DESTROY EXTERNAL RESOURCE` and the forms `ATTACH TO` / `CONNECT TO ... EXTERNAL RESOURCE` are refused before any callback; the documentation does not say clearly whether the functions are.

Literals of a CTE of a result (`duckdb-measures literals`, measured on 2026-12-02), as the interface writes them (`web/src/components/result/cte.ts`): `WITH t (a, b) AS (VALUES (1, 'x'), (2, 'y'))` is read; `VALUES ROW (1)` is a syntax error. `DATE '2024-01-02'`, `TIMESTAMP '...'` and `TIME '...'` give the types `DATE`, `TIMESTAMP` and `TIME`; `DATE '2024-00-00'` fails ("date field value out of range"). `X'FF00'` is a `BLOB`; `_binary'abc'` fails (no type `_binary`), and `b'101'` gives the blob `05fd`, not a bit value. `CAST('{"a": 1}' AS JSON)` is a `JSON`. `1.5E0` is a `DOUBLE`, `1.5` a `DECIMAL(2,1)`. The backslash escapes nothing in a string (`'a\b'` has 3 characters); a quote doubles (`'it''s'`).

Indexes (same measure): `CREATE [UNIQUE] INDEX i ON s.t (c)` names its index unqualified, in the schema of its table: `CREATE INDEX s.i ON t (c)` and `CREATE INDEX memory.s.i ON memory.s.t (c)` are syntax errors. `DROP INDEX s.i` and `DROP INDEX memory.s.i` work. `ALTER INDEX ... RENAME` and `REINDEX` are syntax errors. `duckdb_indexes()` lists the indexes created, not those of the constraints: a `PRIMARY KEY` and a `UNIQUE` are in `duckdb_constraints()` (`t_a_pkey`, `t_b_key`).

Nested values cast back from their text (cases `nested.*` of `bench/sql/cases.mjs`, `@duckdb/node-api` 2.0.1-r.1, whose `version()` reads `v2.0.0`, measured on 2026-12-04), for the CTE of a result (`web/src/components/result/cte.ts`): `CAST(CAST(x AS VARCHAR) AS <type of x>) IS NOT DISTINCT FROM x`.

| Case | Value cast back | Result |
|---|---|---|
| `nested.list_text_back` | `['a, b', 'it''s', 'x]y', '', NULL, 'NULL']` as `VARCHAR[]` | `true`: the text quotes the strings that need it (`['a, b', 'it\'s', 'x]y', '', NULL, 'NULL']`) |
| `nested.list_nested_text_back` | `[[1, 2], [], NULL]` as `INTEGER[][]` | `true` |
| `nested.array_text_back` | `[1, 2]` as `INTEGER[2]` | `true` |
| `nested.struct_text_back` | `{'k:': 'v}', 'q''': {'b': [1, 2]}}` as `STRUCT("k:" VARCHAR, "q'" STRUCT(b INTEGER[]))` | `true` |
| `nested.map_text_back` | `MAP {'x=y': 'a, b', 'n': 'NULL', 'z': NULL}` as `MAP(VARCHAR, VARCHAR)` | `true`: the text writes it `{'x=y'='a, b', n='NULL', z=NULL}` |
| `nested.blob_list_text_back` | `[from_hex('00FF61')]` as `BLOB[]` | `true` (`['\\x00\\xFFa']`) |
| `nested.union_text_back` | `union_value(i := 2)` as `UNION(i INTEGER, s VARCHAR)` | `false`: the text `2` comes back as the member `s` |
| `nested.union_text_numbers` | `union_value(i := 2)` as `UNION(i INTEGER, j BIGINT)` | error: "VARCHAR can't be implicitly cast to any of the union member types" |
| `nested.variant_text_back` | `[1, 2]::VARIANT` as `VARIANT` | `false`: the text comes back as a `VARCHAR` variant |

The same probe gives `true` for lists of `DATE`, `TIME`, `TIMESTAMP WITH TIME ZONE`, `INTERVAL`, `UUID`, `ENUM`, `BIT`, `BOOLEAN`, `HUGEINT`, `DECIMAL(5,2)` and `DOUBLE` (`-0.0`, `nan`, `inf`, `1.5e+300`), for a map whose keys are structures, and for strings holding a line feed, a tab, a double quote or non-ASCII letters. The CTE of a result casts lists, structures and maps from their text to the type of their column; unions and variants stay strings.

### Through `duckdb-neo`

The same library read through `duckdb-neo` 0.20001.0 (features `bundled-json`, `bundled-parquet`, `bundled-icu`), the crate of the connector (`docs/roadmaps/DUCKDB.md`, decision 38), which wraps the C interface v2 of DuckDB 2.0: `duckdb-measures neo`, measured on 2026-12-02 with DuckDB 2.0.1, on Windows 11.

Text of the values, read from the data chunks of a result (`get_value_slow`, then `duckdb_v2_value_to_string`), against `CAST (... AS VARCHAR)`: the same text for every value of the list measured through Arrow above, `UHUGEINT`, `BIT`, `TIMETZ`, `BIGNUM`, `GEOMETRY`, `VARIANT` (`42`, `{'a': [1, 2]}`), the dates before the era (`0045-03-15 (BC)`), `infinity`, the nested lists, structs, maps and unions included, but one: `TIMESTAMPTZ '2026-12-02 13:45:30+00'` gives `2026-12-02 13:45:30+00` (in UTC), where `CAST` gives `2026-12-02 14:45:30+01`, in the time zone of the session (`SET TimeZone = 'Europe/Paris'`). Every column tells its logical type (`LogicalTypeID` and its text, `DECIMAL(38,9)`, `ENUM('sad', 'happy')`, `STRUCT(a INTEGER, b VARCHAR)`, `JSON` as a `VARCHAR` of alias `JSON`).

Bytes and bits, measured on 2026-12-13 by the tests `writes_the_values_as_duckdb_writes_them` of `crates/connectors/src/duckdb/statement.rs` and `writes_bytes_and_bits_alike` of the contract suite: the text of a `BLOB` writes a byte that is not printable as `\x..` and the others as they are (`'\x00'::BLOB` gives `\x00`, `'abc'::BLOB` gives `abc`), while `get::<BlobValue>` gives its bytes (`00`, `61 62 63`); a `BIT` is written in binary digits, as many as it holds (`'00000111'::BIT` gives `00000111`), and `CAST('00000111' AS BIT)` reads them back.

Types of statement and of result (`statement_type`, `result_type`), with the rows changed that `drain` gives:

| Statement | Type of statement | Type of result | `drain` |
|---|---|---|---|
| `CREATE TABLE`, `DROP TABLE` | `Create`, `Drop` | `Nothing` | 0 |
| `INSERT` (2 rows), `UPDATE` (3 rows), `COPY ... TO` (2 rows) | `Insert`, `Update`, `Copy` | `ChangedRows` | 2, 3, 2 |
| `INSERT ... RETURNING`, `DELETE ... RETURNING` | `Insert`, `Delete` | `QueryResult` | 0 |
| `SELECT`, `FROM t`, `DESCRIBE`, `SUMMARIZE`, `PRAGMA version` | `Select` | `QueryResult` | 0 |
| `EXPLAIN`, `CALL duckdb_settings()`, `CHECKPOINT` | `Explain`, `Call`, `Call` | `QueryResult` | 0 |
| `SET`, `BEGIN`, `COMMIT` | `Set`, `Transaction`, `Transaction` | `Nothing` | 0 |

Interruption: a long query run step by step (`step`, `wait` while it waits) and interrupted from another thread after 300 ms ends with the step `Canceled` after 4 steps, 302 ms after its start; the connection runs the next query; interrupting an idle connection does nothing.

A result given up (dropped) before its end:

- a write whose result is never read (`INSERT ... SELECT` of 100,000 rows, with or without `RETURNING`) is aborted: no row is kept;
- the same `INSERT ... RETURNING` dropped after its first chunk (2,048 rows) keeps its 100,000 rows: the statement had run to its end before its first rows came;
- drained (`drain`), it keeps its 100,000 rows;
- inside a transaction, a write dropped unread aborts the transaction: every next statement fails ("Current transaction is aborted (please ROLLBACK)", code `DatabaseTransaction`), `COMMIT` included, until a `ROLLBACK`, which undoes the writes of the transaction;
- inside a transaction, a read dropped after its first chunk, or unread, aborts nothing: the writes before it are committed.

Errors: each one carries a code besides its message, which keeps the type DuckDB writes at its start:

| Statement | Code | Start of the message |
|---|---|---|
| `SELECT * FROM missing_table`, `SET missing_setting = 1` | `DatabaseCatalog` | `Catalog Error` |
| `SELECT missing_column FROM t` | `QueryBinder` | `Binder Error` |
| `SELEC 1` | `QueryParser` | `Parser Error` |
| `INSERT` of a duplicate key | `DatabaseConstraint` | `Constraint Error` |
| `SELECT 'x'::INTEGER` | `TypeConversion` | `Conversion Error` |
| `read_csv` of a missing file, `ATTACH` in a missing folder, `LOAD` of a missing extension | `IoGeneral` | `IO Error` |
| a statement after a write given up in a transaction | `DatabaseTransaction` | `TransactionContext Error` |

`SELECT 1 / 0::INTEGER` is no error: its value is `NULL`.

Instances (an `Environment` holds the instances of the process), measured on 2026-12-02 and 2026-12-03:

- two connections of one instance that update the same row, each in its transaction: the second `UPDATE` fails at once ("TransactionContext Error: Conflict on update!"), its transaction then aborted, and its `COMMIT` rolls it back; the first one commits;
- `SET threads = 3` on a connection is seen by the others (scope `GLOBAL`); `SET TimeZone = 'UTC'` on a connection leaves the others in their time zone;
- an open database tells no mode of journal: DuckDB always writes a WAL (`<file>.wal`), checkpointed by itself past `checkpoint_threshold` (16 MiB by default); `pragma_database_size()` gives its size (`wal_size`);

- two connections of one instance see the tables of each other;
- the main catalog is named `memory` in memory, after its file without extension for a file (`neo_shop`), or after the alias it is attached under (`AttachBuilder::alias`, `shop`);
- a second instance of the same environment on a file the first one holds fails ("Unique file handle conflict", code `ResourceInUse`); an instance of another environment fails as through `duckdb` ("File is already open in ... (PID n)", code `IoGeneral`);
- an instance with the option `access_mode = READ_ONLY` reads its file and refuses a write ("attached in read-only mode", `Invalid Input Error`).

Progress of a running query (`QueryProgressTracker`, read from another thread every 150 ms while the result is read step by step), measured on 2026-12-04:

- the tracker turns the progress of its connection on (`enable_progress_bar`, without its printing), and reads it from another thread; it gives the percentage, the rows processed and the rows to process, `None` while nothing runs, before the first query as after each one;
- it reads the query of its own connection only: a second connection of the instance, read by the tracker of the first, gives `None` all along; with a tracker of its own, its progress;
- an aggregate (`SELECT count(*) FROM range(3000000000) WHERE ...`), a scan read slowly, `CREATE TABLE ... AS` and the aggregate of a table: a percentage growing along the query (`0.6 %`, `1.0 %`, `1.7 %`...);
- a filter under a limit (`... WHERE range % 1000003 = 0 LIMIT 1001`), its chunks read every 100 ms: the share of the scan grows up to `33 %`, when the limit is reached, then `None` while the last chunks are read;
- a recursive CTE: `0 %` all along (`0 / 1003`): DuckDB announces a total it never moves.

## 8. PostgreSQL through Prisme

Measured on 2026-12-13 by `bench/postgresql` (`tokio-postgres` 0.7.19, `docs/guides/DEVELOPER.md`, section "PostgreSQL through Prisme"), on the containers of the version research `prisme-probe-postgresql-<version>` of PostgreSQL 12.22, 13.23, 14.25, 15.20, 18.7 and 19.0 (images `postgres:<version>`), on the database `postgres`, without TLS. One value means the same value on the six versions.

### Settings of a new server

`server_encoding` and `client_encoding` `UTF8`, `standard_conforming_strings` `on`, `TimeZone` `Etc/UTC`, `DateStyle` `ISO, MDY`, `IntervalStyle` `postgres`, `extra_float_digits` `1`, `ssl` `off`; `password_encryption` `md5` on 12 and 13, `scram-sha-256` from 14. `application_name` given at connection is read back by `current_setting('application_name')`. `server_version_num` gives `120022` to `190000`.

### What `tokio-postgres` 0.7.19 gives

Read in its source (`src/simple_query.rs`, `src/query.rs`, `src/statement.rs`):

- the simple protocol (`simple_query`, `simple_query_raw`) gives each value as the text of the server, and columns that only have their name (`SimpleColumn::name`): neither type nor origin;
- the extended protocol (`query_raw`, `query_typed_raw`) gives each column its type (`Column::type_`) and origin (`table_oid`, `column_id`), but asks every result in binary format (`src/query.rs`, line 324): each type, those of the extensions included, has to be decoded by the client;
- the message `ReadyForQuery` ends each statement, its transaction state (`I`, `T`, `E`) read and dropped: the client does not expose it.

### Text of the values, simple protocol

| Expression | Text |
|---|---|
| `2147483647::int4`, `9223372036854775807::int8` | `2147483647`, `9223372036854775807` |
| `12345678901234567890.123456789::numeric` | `12345678901234567890.123456789` |
| `'NaN'::numeric` | `NaN` |
| `'Infinity'::numeric` | `Infinity` from 14; error 22P02 on 12 and 13 |
| `1e20::float8`, `1e-7::float8`, `1.5e300::float8` | `1e+20`, `1e-07`, `1.5e+300`: scientific notation |
| `0.1::float8`, `0.1::float4` | `0.1` |
| `'NaN'::float8`, `'-Infinity'::float8` | `NaN`, `-Infinity` |
| `12.34::money` | `$12.34`: the currency of `lc_monetary` |
| `true` | `t` |
| `'texte é'::text` | `texte é` |
| `'\xDEADBEEF'::bytea` | `\xdeadbeef` |
| `'2026-12-13 BC'::date`, `'infinity'::date` | `2026-12-13 BC`, `infinity` |
| `'14:45:30+01'::timetz` | `14:45:30+01` |
| `'2026-12-13 14:45:30+01'::timestamptz` | `2026-12-13 13:45:30+00`, in the time zone of the session |
| `'1 year 2 mons 3 days 04:05:06'::interval` | `1 year 2 mons 3 days 04:05:06` (`IntervalStyle` `postgres`) |
| `'{"b": 1, "a": [1, 2]}'::json` | as written |
| `'{"b": 1, "a": [1, 2]}'::jsonb` | `{"a": [1, 2], "b": 1}`: keys sorted, spaces of PostgreSQL |
| `'192.168.0.1/24'::inet`, `cidr`, `macaddr`, `macaddr8` | as written |
| `B'101'::bit(3)`, `B'10'::varbit` | `101`, `10` |
| `ARRAY[1, 2, NULL]`, `ARRAY[[1, 2], [3, 4]]` | `{1,2,NULL}`, `{{1,2},{3,4}}` |
| `'[0:1]={1,2}'::int[]` | `[0:1]={1,2}`: the bounds written when they do not start at 1 |
| `ARRAY['a b', 'c"d', 'e,f', NULL, '']` | `{"a b","c\"d","e,f",NULL,""}` |
| `ROW(1, 'a b', NULL)` | `(1,"a b",)`: a `NULL` field is empty |
| `int4range(1, 10)`, a `daterange` | `[1,10)`, `[2026-01-01,2026-12-31)` |
| `'{[1,3), [5,8)}'::int4multirange` | `{[1,3),[5,8)}` from 14; error 42704 on 12 and 13 |
| `tsvector`, `tsquery`, `point`, `polygon`, `regclass`, `pg_lsn` | as PostgreSQL writes them (`'a' 'cat' 'fat'`, `(1,2)`, `pg_class`) |
| `NULL::int4` | `NULL` (no text) |

### Columns described by `prepare`

`prepare` (the extended protocol, `Parse` and `Describe`, without running the statement) describes the columns of the statement that the simple protocol then runs:

| Statement | Columns |
|---|---|
| `SELECT a, b, a + 1 AS c, now() FROM t` | `a int4 (t.1)`, `b text (t.2)`, `c int4` and `now timestamptz` without origin |
| `SELECT o.a AS renamed FROM t o` | `renamed int4 (t.1)` |
| `SELECT * FROM v` (a view) | the origin is the view (`v.1`, `v.2`) |
| a column of a domain over `int4` | `int4`: the base type of the domain |
| an enumeration | its own OID (`16400`, `16401`), to read in `pg_type` |
| `SELECT NULL` | `text` |
| `ROW(...)`, `ARRAY[1]`, `int4range` | `record`, `_int4`, `int4range` |
| `TABLE t`, `VALUES`, `SHOW`, `EXPLAIN`, `INSERT ... RETURNING` | their columns |
| `CREATE TABLE`, `VACUUM`, `BEGIN` | no column |
| `SELECT 1; SELECT 2` | error 42601 "cannot insert multiple commands into a prepared statement" |

### Transaction state

`SELECT now() <> statement_timestamp()` answers `f` outside a transaction, `t` inside one (after `BEGIN`, `START TRANSACTION READ ONLY`), and fails with 25P02 ("current transaction is aborted, commands ignored until end of transaction block") in a failed transaction: after an error, after a cancelled statement, and after `BEGIN; SELECT 1 / 0` sent as one text. Every statement but `ROLLBACK` (or `COMMIT`, which rolls back) fails with 25P02 there.

### Cancellation and end of a session

- `CancelToken::cancel_query`, 300 ms after `SELECT pg_sleep(5)`: the statement fails with 57014 ("canceling statement due to user request") 304 to 311 ms after it started; the connection stays usable (`SELECT 1`). Inside a transaction, the cancelled statement leaves it failed (25P02).
- `pg_terminate_backend(pid)` from a second connection: the running statement fails with 57P01 ("terminating connection due to administrator command"); `Client::is_closed` still answers `false` right after the error.

### Counts of a statement

The simple protocol gives the count of `CommandComplete` (`SimpleQueryMessage::CommandComplete`), without the verb of its tag: `INSERT` of 3 rows `3`, `UPDATE` `2` (or `0`), `MERGE` `2` (15 and later; a syntax error before), `INSERT ... RETURNING` `1`, `SELECT` the count of its rows, `DELETE` `1`, `CREATE TABLE`, `TRUNCATE`, `DROP TABLE` `0`; a text of two statements gives two counts.

### Notices

Received from the connection (`AsyncMessage::Notice`) before the end of their statement: `RAISE NOTICE` (`NOTICE 00000`), `RAISE WARNING` (`WARNING 01000`), `DROP TABLE IF EXISTS` of a missing table (`NOTICE 00000 ... does not exist, skipping`). After `SET client_min_messages = warning`, a `RAISE NOTICE` sends nothing.

### Fields of the errors

| Statement | Code | Detail, hint, position |
|---|---|---|
| `SELEC 1` | 42601 | position 1 |
| `SELECT nope` | 42703 | position 8 |
| `SELECT 'é', 'ü', nope` | 42703 | position 18: a count of characters, not of bytes (20) |
| `SELECT 1` and `FROM nowhere` on the next line | 42P01 | position 15, the line break counted |
| `INSERT` of a duplicate key | 23505 | detail "Key (a)=(1) already exists." |
| `SELECT 1 / 0` | 22012 | none |
| a PL/pgSQL function that fails | 42703 | an internal position in the query of the function (16 in `SELECT (SELECT nope ...)` on 12 and 13, 9 in `(SELECT nope ...)` from 14), and `where` "PL/pgSQL function measures_fail() line 1 at RETURN" |

### Read-only session

After `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY`:

- `CREATE TABLE`, `CREATE TEMPORARY TABLE` and `nextval()` fail with 25006 ("cannot execute ... in a read-only transaction"): a temporary table cannot be created either;
- `BEGIN READ WRITE` opens a transaction that writes;
- `SELECT set_config('default_transaction_read_only', 'off', false)` and `SET default_transaction_read_only = off` lift the mode for the next statements, without an error.

### Protocols

`bench/postgresql protocols` compares, on the six servers, the way (a) of `docs/roadmaps/POSTGRESQL.md`, decision 3 (`prepare` of `tokio-postgres`, then the simple protocol, then `SELECT now() <> statement_timestamp()` for the transaction state), with the way (c), a prototype of Prisme over `postgres-protocol` 0.6.13 (`bench/postgresql/src/protocol.rs`): `Parse`, `Bind` with every result as text, `Describe` of the portal, `Execute` and `Sync` sent at once, read up to `ReadyForQuery`.

- **Text of the values**: the 50 expressions of "Text of the values, simple protocol" give the same text through both ways, on every version.
- **Statements**: the way (c) runs `SHOW`, `EXPLAIN` (a column `QUERY PLAN`), `VACUUM`, `CREATE DATABASE` and `DROP DATABASE`, `LISTEN`, `DO`, and gives the tag of each (`SHOW`, `VACUUM`, `COPY 1`...); `RowDescription` gives the type OID, the table OID and the column number of each column. A text of two statements fails (42601 "cannot insert multiple commands into a prepared statement"); an empty text gives `EmptyQueryResponse`, without a tag. `COPY (SELECT 1) TO STDOUT` sends its data as `CopyData` (tag `COPY 1`), not as rows.
- **Transaction state**: `ReadyForQuery` gives `I` after `SHOW`, `T` after `BEGIN`, `E` after `SELECT 1 / 0` and the next statement (25P02), `I` after `ROLLBACK`.
- **`money`**: `scale(1::money::numeric)` gives `2`; the texts `$1,234.50`, `-$5.00`, `$0.00`, `$9.00`, `-$1,000.00`, `$0.01` (with `lc_monetary` `en_US.utf8` and `C` alike) read as `1234.50`, `-5.00`, `0.00`, `9.00`, `-1000.00`, `0.01` by keeping their digits, the last 2 after the point, negative with a `-` or parentheses (`protocol::money_decimal`).

Times (`docs/reference/PERFORMANCES.md`, section 20).

### Connections: TLS, authentication, cancellation

`bench/postgresql connections`, through the prototype of the way (c) (`src/protocol.rs`, TLS by `rustls` 0.23 and its provider `aws-lc-rs`, `src/tls.rs`), on the six servers made ready by `bench/postgresql/servers.sh`: TLS on, a certificate of the server for `localhost` and `127.0.0.1` signed by an authority of the measure, and accounts that each authenticate their own way.

| Connection | Answer, the same on the six versions unless written |
|---|---|
| `trust`, without TLS | open; `pg_stat_ssl.ssl` `f` |
| `require` (nothing checked) | open, TLSv1.3, `TLS_AES_256_GCM_SHA384` |
| `verify-ca`, the right name or a wrong one | open: the chain checked, not the name |
| `verify-full`, `127.0.0.1` or `localhost` | open |
| `verify-full`, a wrong name | refused by `rustls`: "certificate not valid for name "wrong.example"; certificate is only valid for DnsName("localhost") or IpAddress(127.0.0.1)" |
| `verify-full` without the authority | refused by `rustls`: `UnknownIssuer` |
| an account of `hostssl` only, without TLS | 28000 "pg_hba.conf rejects connection for host "172.17.0.1", user "measures_tls", database "postgres"", then "SSL off" on 12 and 13, "no encryption" from 14 |
| an account of `hostssl`, with TLS | open, `SCRAM-SHA-256-PLUS` (offered: `SCRAM-SHA-256-PLUS`, `SCRAM-SHA-256`) |
| `scram-sha-256`, without TLS | open, `SCRAM-SHA-256` (only one offered) |
| `scram-sha-256`, with TLS | open, `SCRAM-SHA-256-PLUS`: the channel binding `tls-server-end-point` |
| `md5` | open |
| `password` (in clear) | open |
| a wrong password, whatever the method | 28P01 "password authentication failed for user ..." |

- An account that does not exist answers, under a rule `scram-sha-256` of `pg_hba.conf`, the same 28P01 as a wrong password ("password authentication failed for user "measures_ghost""); under a rule `trust`, 28000 "role "nobody" does not exist".
- Setting an `md5` password on 18 and 19 gives a warning of deprecation, its hint "Refer to the PostgreSQL documentation for details about migrating to another password type."; the account still connects.
- A cancel request, on a connection of its own, stops a statement of a session opened with TLS (57014, 306 to 331 ms after the start of a `pg_sleep(5)` cancelled at 300 ms), whether the request goes with TLS or without, and even for a session of an account that `pg_hba.conf` only accepts over TLS: a cancel request is not checked by `pg_hba.conf`.

### Dialect: `sqlparser` and the keywords

`bench/postgresql corpus` reads 168 statements of PostgreSQL, written from the syntax of its documentation, with the `PostgreSqlDialect` of `sqlparser` 0.64.0, and runs each on the six servers, in a transaction rolled back after it (outside one for `CREATE INDEX CONCURRENTLY`, `DROP INDEX CONCURRENTLY`, `DISCARD ALL` and `VACUUM`), on objects of a schema `corpus` made for it. `COPY ... STDIN` / `STDOUT`, `ALTER SYSTEM` and `CREATE DATABASE` are read, not run. A statement that `sqlparser` reads is printed again (`to_string`) and read a second time: all 135 give the same tree.

Statements that every server, or the servers from a version, accept, and that `sqlparser` refuses (30); Prisme refuses today a statement it cannot read (`UnparsedQueryRefused`):

| Group | Statements refused by `sqlparser` |
|---|---|
| Statements unknown to it | `TABLE t`, `DO $$ ... $$` (with or without `LANGUAGE`), `MOVE LAST IN c`, `CLUSTER t USING i`, `REINDEX TABLE t`, `CHECKPOINT`, `VACUUM (VERBOSE, ANALYZE) t` (the options in parentheses), `PREPARE TRANSACTION 'x'` |
| `CREATE` of a kind unknown to it | `CREATE EVENT TRIGGER`, `CREATE PUBLICATION`, `CREATE STATISTICS`, `CREATE RECURSIVE VIEW`, `CREATE OPERATOR === (...)` |
| Clauses of a definition | `CREATE VIEW ... WITH LOCAL CHECK OPTION`, `CREATE MATERIALIZED VIEW ... WITH NO DATA`, `CREATE SCHEMA s AUTHORIZATION r CREATE TABLE ...`, `CREATE DOMAIN d AS int NOT NULL CHECK (...)`, `CREATE TABLE i (LIKE t INCLUDING ALL)`, a column `GENERATED ALWAYS AS (...) VIRTUAL` (servers from 18), `DROP INDEX CONCURRENTLY`, `ALTER TABLE t SET SCHEMA s`, `BEGIN ISOLATION LEVEL SERIALIZABLE, READ ONLY, DEFERRABLE` |
| Clauses of a query | `FOR NO KEY UPDATE`, a window frame with `EXCLUDE TIES`, `ROWS FROM (...)`, `SEARCH DEPTH FIRST BY` of a recursive `WITH` (servers from 14), `GROUP BY DISTINCT` (from 14), `AT LOCAL` (from 18), `xmlelement(name a, ...)` |

- Accepted by `sqlparser` and refused by the older servers, the version from which the server accepts them: `FETCH FIRST ... WITH TIES` 13; `CREATE FUNCTION ... RETURN expr` and `CREATE PROCEDURE ... BEGIN ATOMIC` 14; `MERGE` and `CREATE UNIQUE INDEX ... NULLS NOT DISTINCT` 15; `JSON_OBJECT`, `JSON_ARRAY`, `IS JSON`, `JSON_TABLE`, `JSON_VALUE`, `JSON_EXISTS`, `any_value`, `MERGE ... WHEN NOT MATCHED BY SOURCE ... RETURNING merge_action()`, `EXPLAIN (GENERIC_PLAN)`: refused up to 15, accepted on 18 and 19 (16 and 17 are not measured).
- `SELECT 1_000_000, 0x1F` answers `1` and `0` on 12 to 14, under the column names `_000_000` and `x1f`: the digits end the number, the rest is a label. 15 refuses it (42601 "trailing junk after numeric literal"), 18 and 19 answer `1000000` and `31`.
- `LIMIT ALL` is the same as no `LIMIT`, and so is `LIMIT NULL`; a `TABLE t` takes the clauses of a `SELECT * FROM t`, `ORDER BY` and `LIMIT` among them ([LIMIT and OFFSET](https://www.postgresql.org/docs/current/queries-limit.html), [SELECT, the TABLE command](https://www.postgresql.org/docs/current/sql-select.html#SQL-TABLE), read on 2026-12-15).
- `\d t`, a command of psql: `sqlparser` `Expected: an SQL statement, found: \`; the server 42601 `syntax error at or near "\"`.
- Statements of the corpus refused by the server for another reason than their syntax keep their code: `ROLLBACK TO SAVEPOINT a` and `RELEASE a` 3B001 without the savepoint, `FETCH` and `MOVE` 34000 without the cursor, `PREPARE TRANSACTION` 55000 "prepared transactions are disabled" (`max_prepared_transactions = 0`), `COPY t FROM 'file'` 58P01 without the file.

Every command of PostgreSQL, measured on 2026-12-15 on 19.0 and 12.22: the 186 commands that psql lists (`\h`; 183 on 12, `MERGE`, `REPACK` and `WAIT` being newer), in 576 forms with their clauses and options (`tests/fixtures/postgresql/commands.sql`), each run inside `BEGIN ... ROLLBACK`. 19 raised no syntax error (42601 "syntax error"); 12 raised one on the forms of later versions only (`CREATE OR REPLACE TRIGGER`, `DROP DATABASE ... WITH (FORCE)`, `ALTER TABLE ... DETACH PARTITION ... CONCURRENTLY`, `ALTER STATISTICS ... SET STATISTICS`, `COMPRESSION`, `NULLS NOT DISTINCT`, `BEGIN ATOMIC`, `GRANT SET ON PARAMETER`...). The `PostgreSqlDialect` of `sqlparser` 0.64.0 refused 196 of these forms: most `ALTER` (of a database, a domain, an extension, a sequence, a server, a type, a column of a table...), the `CREATE` and `DROP` of the kinds it does not know (access methods, casts, conversions, languages, operators, publications, subscriptions, tablespaces, transforms, text search, user mappings, foreign data wrappers), `COMMENT ON` a function or an object of a table, `SECURITY LABEL`, `GRANT` on a type, a domain or a server, and clauses of `CREATE TABLE`, `CREATE INDEX` and `CREATE FUNCTION` (`TABLESPACE`, `USING`, `COMPRESSION`, `COST`). Prisme reads them itself (`crates/dialects/src/postgresql/statements.rs`).

Writes in the query of a definition, measured on 19.0 and 12.22:

- `CREATE TABLE y AS WITH d AS (DELETE FROM x RETURNING *) SELECT * FROM d` deletes the rows of `x`;
- a view and a materialized view refuse it: 0A000 "views must not contain data-modifying statements in WITH", "materialized views must not use data-modifying statements in WITH";
- `COPY (DELETE FROM x RETURNING *) TO STDOUT` deletes;
- `EXPLAIN ANALYZE CREATE TABLE w AS SELECT 1` creates the table;
- `PREPARE p AS CREATE TABLE q (a int)` is a syntax error: a prepared statement is a query, an `INSERT`, an `UPDATE`, a `DELETE`, a `MERGE` or a `VALUES`.

psql keeps a body `BEGIN ATOMIC ... END` in one statement by counting its blocks in a `CREATE [OR REPLACE] FUNCTION` or `PROCEDURE`: a `BEGIN` outside parentheses opens one, a `CASE` inside a block too, an `END` closes one ([`src/fe_utils/psqlscan.l`](https://github.com/postgres/postgres/blob/master/src/fe_utils/psqlscan.l), read on 2026-12-15).

`bench/postgresql keywords` reads `pg_get_keywords()` on the six servers:

| Category | 12.22 | 13.23 | 14.25 | 15.20 | 18.7 | 19.0 |
|---|---|---|---|---|---|---|
| U (unreserved) | 292 | 299 | 306 | 309 | 330 | 335 |
| C (column name) | 50 | 51 | 51 | 51 | 63 | 63 |
| T (type or function name) | 23 | 23 | 23 | 23 | 23 | 23 |
| R (reserved) | 77 | 77 | 77 | 77 | 78 | 78 |
| all | 442 | 450 | 457 | 460 | 494 | 499 |

- 13 adds `expression`, `nfc`, `nfd`, `nfkc`, `nfkd`, `normalized`, `uescape` (U), `normalize` (C).
- 14 adds `asensitive`, `atomic`, `breadth`, `compression`, `depth`, `finalize`, `return` (U).
- 15 adds `matched`, `merge`, `parameter` (U).
- 18 adds 23 unreserved words (`absent`, `conditional`, `empty`, `enforced`, `error`, `format`, `indent`, `keep`, `keys`, `nested`, `objects`, `omit`, `path`, `period`, `plan`, `quotes`, `scalar`, `source`, `string`, `target`, `unconditional`, `virtual`), 12 column names (`json`, `json_array`, `json_arrayagg`, `json_exists`, `json_object`, `json_objectagg`, `json_query`, `json_scalar`, `json_serialize`, `json_table`, `json_value`, `merge_action`), the reserved word `system_user`, and drops `recheck`.
- 19 adds `ignore`, `lsn`, `repack`, `respect`, `wait` (U).

Each keyword of 19.0 is put in five places of a query, run on the server (accepted, or refused for an unknown column, table or function only: 42703, 42P01, 42883) and read by `sqlparser`:

| Place | Query | Accepted by the server, refused by `sqlparser` |
|---|---|---|
| column | `SELECT k FROM corpus.t` | 3: `exists`, `interval`, `trim` (C) |
| table | `SELECT * FROM k` | none |
| label after `AS` | `SELECT 1 AS k` | none |
| label without `AS` | `SELECT 1 k` | 19: `analyze`, `and`, `collate`, `in`, `lateral`, `or`, `select` (R), `between`, `values` (C), `ilike`, `is`, `like`, `similar` (T), `cluster`, `exclude`, `explain`, `match`, `operator`, `view` (U) |
| function | `SELECT k()` | none |

The other way, `sqlparser` accepts keywords the server refuses (a reserved word as a column or a table name, `SELECT 1 day`): the server's error then reaches the user, as for any other mistake.

### Catalog

`bench/postgresql catalogs` reads the columns of the 37 system catalogs the object navigator will read (`pg_class`, `pg_attribute`, `pg_proc`, `pg_type`, `pg_constraint`, `pg_index`, `pg_inherits`, `pg_policy`, `pg_statistic_ext`, `pg_publication`, `pg_subscription`, the catalogs of foreign data and of text search...): 405 columns on 12.22. What each version adds or drops:

- 13: `pg_publication.pubviaroot`, `pg_statistic_ext.stxstattarget`, `pg_trigger.tgparentid`.
- 14: `pg_attribute.attcompression`, `pg_inherits.inhdetachpending`, `pg_proc.prosqlbody`, `pg_statistic_ext.stxexprs`, `pg_type.typsubscript`, `pg_subscription.subbinary`, `pg_subscription.substream`.
- 15: `pg_index.indnullsnotdistinct`, `pg_constraint.confdelsetcols`, `pg_database.datlocprovider`, `pg_database.daticulocale`, `pg_database.datcollversion`, `pg_collation.colliculocale`, `pg_publication_rel.prattrs`, `pg_publication_rel.prqual`, three columns of `pg_subscription`; drops `pg_database.datlastsysoid`.
- 18: `pg_constraint.conenforced`, `pg_constraint.conperiod`, `pg_class.relallfrozen`, `pg_collation.colllocale`, `pg_collation.collicurules`, `pg_database.datlocale`, `pg_database.daticurules`, `pg_database.dathasloginevt`, `pg_publication.pubgencols`, four columns of `pg_subscription`; drops `pg_attribute.attcacheoff`, `pg_collation.colliculocale`, `pg_database.daticulocale` (renamed `colllocale` and `datlocale`).
- 19: `pg_foreign_data_wrapper.fdwconnection`, `pg_publication.puballsequences`, `pg_publication_rel.prexcept`, five columns of `pg_subscription`.

`bench/postgresql inventory` creates on each server a database `measures_catalog` holding an object of every kind (schema `demo`), reads each kind by its own query of the catalog, then drops the database. The same answer on the six versions, except where written:

| Kind | Read in | Answer |
|---|---|---|
| databases, roles, tablespaces | `pg_database` (not templates, connections allowed), `pg_roles` (not `pg_*`), `pg_tablespace` | `measures_catalog`, `postgres`; the accounts; `pg_default`, `pg_global` |
| schemas, with their comment | `pg_namespace`, `obj_description` | `demo`, `public` ("standard public schema") |
| extensions | `pg_extension` | `plpgsql` 1.0 in `pg_catalog`; `pg_trgm` in `demo`: 1.4 on 12, 1.5 on 13, 1.6 from 14 |
| event triggers, publications, subscriptions | `pg_event_trigger`, `pg_publication`, `pg_subscription` | one each (a subscription made `WITH (connect = false)`) |
| foreign-data wrappers, servers, user mappings | `pg_foreign_data_wrapper`, `pg_foreign_server`, `pg_user_mappings` | the options in clear: `host=example`, and `password=secret` for the mapping read by the superuser |
| procedural languages | `pg_language` (`lanispl`) | `plpgsql` |
| casts of the user | `pg_cast`, OID from 16384 | `pair -> text`; from 14, also `fr -> fr_multirange`, made with the range |
| tables, unlogged | `pg_class` `r`, `relpersistence` `u` | `child`, `inh`, `t`, `ul (unlogged)` |
| partitioned tables, partitions on two levels | `relkind` `p`, `relispartition`, `pg_inherits`, `pg_get_partkeydef`, `pg_get_expr(relpartbound)` | `p RANGE (at)`, `p1 LIST (id)`; `p1 FOR VALUES FROM (...) TO (...)`, `p1a FOR VALUES IN (1)`, `p_default DEFAULT` |
| inheritance children | `pg_inherits`, not `relispartition` | `inh of t` |
| views, materialized views, foreign tables, sequences | `relkind` `v`, `m`, `f` (`pg_foreign_table`), `S` (`pg_sequence`) | one each; `child_y_seq integer` (identity), `s bigint` |
| indexes | `relkind` `i`, `I` (of a partitioned table), `pg_am` | 9: `btree`, `brin`, `gist` (of the `EXCLUDE`), `I` for `p_at` and `p1_at_idx` |
| estimated rows of a table never analyzed | `reltuples` | `0` on 12 and 13, `-1` from 14; on 12, an empty table analyzed, a table made by `CREATE TABLE ... AS` of 1,000 rows and a table given 1,000 rows by `INSERT`, none of them analyzed, all give `reltuples = 0` and `relpages = 0` |
| routines | `pg_proc.prokind` | `f`, `p`, `a`, `w`; the constructors of the range `fr` are functions (2), from 14 with those of `fr_multirange` (3) |
| routines of an extension | `pg_depend` `deptype = 'e'` | `pg_trgm`: 30 on 12, 31 from 13 |
| types | `pg_type.typtype`, the `relkind` of `typrelid`, not `_*` (arrays) | `e` enum, `c` composite (standalone `c`, or the row type of every table, view, materialized view, foreign table), `d` domain, `r` range, from 14 `m` multirange; a sequence has a row type up to 13, none from 14 |
| collations, operators, operator classes and families, extended statistics, text search configurations, dictionaries, parsers and templates, conversions | `pg_collation`, `pg_operator`, `pg_opclass`, `pg_opfamily`, `pg_statistic_ext`, `pg_ts_*`, `pg_conversion` | one each made by the demonstration; `pg_trgm` adds 10 operators and 2 classes and families in `demo` |
| columns: identity, generated | `pg_attribute.attidentity`, `attgenerated` | `d` (by default), `s` (stored) |
| constraints | `pg_constraint.contype` | `p`, `u`, `f`, `c`, `x`; from 18, also `n` for each `NOT NULL` (`t_id_not_null`, of the primary key too) |
| constraints of a domain | `pg_constraint.contypid` | `c` |
| triggers | `pg_trigger` | `t_trg`, and 2 internal triggers (`RI_ConstraintTrigger_*`) of the foreign key on each of its two tables |
| rules, policies, row security | `pg_rewrite` (not `_RETURN`), `pg_policy`, `relrowsecurity` / `relforcerowsecurity` | `ul_rule`; `t_policy`, command `*`; `true`, not forced |
| comments | `obj_description`, `col_description` | the table's and the column's |

- From 15, a column `"char"` (`relkind`, `prokind`, `contype`, `typtype`...) no longer joins a text by `||`: 42725 "operator is not unique: name || "char"" (`SELECT relname || relkind FROM pg_class`); 14 answers `pg_classr`. Cast to `text` (`relkind::text`), the query works on every version.

`bench/postgresql postgis` reads the server `prisme-probe-postgresql-18.7-postgis` (image `postgis/postgis:18-3.7`: PostgreSQL 18.7, PostGIS 3.7.0, GEOS 3.15.1, PROJ 9.9.0). The image creates the extensions `postgis` and `postgis_topology` in the database `postgres`, and a database `template_postgis`.

- Objects of the extension `postgis` (`pg_depend`, `deptype = 'e'`): 809 routines (779 functions, 21 aggregates, 9 window functions), 52 operators, 26 types, 26 casts, 14 operator classes, 14 operator families, 3 relations (the table `spatial_ref_sys`, the views `geometry_columns` and `geography_columns`).
- Its types have OIDs given at its installation (`geometry` 17706, `geography` 18426 on this server): a client knows them by their name.
- Text of the values through the simple protocol: `geometry` and `geography` in hexadecimal EWKB (`'SRID=4326;POINT(1 2)'::geometry` gives `0101000020E6100000000000000000F03F0000000000000040`, the SRID inside); `box2d` in its own text (`BOX(0 0,1 1)`); `ST_AsText` gives `POINT(1 2)`, `ST_AsEWKT` `SRID=4326;POINT(1 2)`.

### Encodings

`bench/postgresql encodings` creates on each server a database in `LATIN1` and one in `SQL_ASCII` (`TEMPLATE template0`, locale `C`), and reads each value three ways: the simple protocol of `tokio-postgres`, its extended protocol (a `String` read from the binary format), and the prototype, which decodes the text with `String::from_utf8_lossy`. Every session asks `client_encoding = UTF8`. The same answer on the six versions and the three ways, except where written:

| Case | Answer |
|---|---|
| `LATIN1` database: encodings of the server and of the client | `LATIN1 / UTF8` |
| `LATIN1`: `'é'`, `chr(233)` | `é` (C3 A9): the server converts both ways |
| `LATIN1`: `'ω'`, outside `LATIN1` | 22P05 "character with byte sequence 0xcf 0x89 in encoding "UTF8" has no equivalent in encoding "LATIN1"" |
| `SQL_ASCII` database: encodings | `SQL_ASCII / UTF8` |
| `SQL_ASCII`: `'é'` | `é` (C3 A9): the bytes go through unchanged; `length('é')` is 2, the bytes |
| `SQL_ASCII`: `E'\xe9'`, or the byte E9 stored by a session in `LATIN1` and read in `UTF8` | 22021 "invalid byte sequence for encoding "UTF8": 0xe9": the server checks what it sends to a client in `UTF8` |
| `SQL_ASCII`, the session in `LATIN1`: `E'\xe9'` | the byte E9: `tokio-postgres` "error deserializing column 0" on both protocols; the prototype `�` (EF BF BD) |
| `UTF8` database, the session set to `LATIN1` by `SET client_encoding`: `chr(233)` | the byte E9: `tokio-postgres` "error deserializing column 0"; the prototype `�` |
| the same: `chr(969)`, `ω` | 22P05, as above |
| `UTF8` database, the session set to `SQL_ASCII`: `chr(233)` | `é` (C3 A9), unchanged |

- A multi-statement text is decoded under the `client_encoding` it arrives with: a `SET client_encoding` inside it applies to the statements sent after it, not to its own text. Written by hand with `psql` (`PGCLIENTENCODING`) on 19.0: a session in `LATIN1` or `SQL_ASCII` stores the byte E9 in a database in `SQL_ASCII` (`encode(convert_to(v, 'SQL_ASCII'), 'hex')` gives `e9`); a session in `UTF8` reading it gets 22021.

### PgBouncer in transaction mode

`bench/postgresql pgbouncer` goes through `prisme-probe-pgbouncer-1.26.1` (image `edoburu/pgbouncer:v1.26.1-p0`: PgBouncer 1.26.1, `pool_mode = transaction`, `auth_type = trust`) in front of the server 18.7. Its console sets `max_prepared_statements` to 0, then to 200; `KILL postgres` then `RESUME postgres` close its connections to the server before each series, so that each one starts on new server processes. Two runs give the same answers, but for the process numbers and the times.

| Case | Answer |
|---|---|
| `server_version`, `application_name` | `18.7 (...)`, `Prisme`: the startup parameter goes through |
| process (`pg_backend_pid()`) of session A, of session B, of A again, one after the other | the same process for all three |
| A: `SET work_mem = '77MB'`, then `SHOW work_mem` in A, then in B | `77MB` in A, and `77MB` in B: the setting of A stays on the process, which B gets next |
| B, while a transaction of a third session holds that process | `4MB`, from another process |
| A: `CREATE TEMPORARY TABLE measures_temp`, then B: `SELECT count(*) FROM measures_temp` | `0`: B reads the temporary table of A |
| in a transaction of A: process of A, of B, of A | A keeps its process (241, 241), B gets another (242) |
| `prepare` then `query` of `tokio-postgres`, the same process | works, with 0 as with 200 |
| `prepare` on a process, then `query` while a transaction of another session holds it | with 0: 26000 "prepared statement "s5" does not exist"; with 200: works, on the other process (PgBouncer prepares it again) |
| the prototype, statements without a name (`Parse` of `""`), and while that process is held | works, with 0 as with 200, on the other process |
| transaction state of the prototype after `SELECT 1`, `BEGIN`, `SELECT 1/0`, `SELECT 1`, `ROLLBACK` | `I`, `T`, `E`, `E`, `I` |
| `RAISE NOTICE` | the notice arrives (`NOTICE 00000: through PgBouncer`) |
| cancel request sent to PgBouncer, 300 ms into `pg_sleep(5)`: the prototype's, the `CancelToken` of `tokio-postgres` | 57014 after 312 to 322 ms, both |

- `tokio-postgres` names its statements from one counter of the program (`s0`, `s1`...; the third `prepare` of a session gave `s5`). Before the series started on new server processes, a second run of the program, its counter starting again, found the statement `s3` left on a server process by the first run and ran it: with `max_prepared_statements = 0`, a named statement of one client can meet the same name from another client on a shared process.
- The image writes no `auth_file` when no password is given, and PgBouncer refuses then `trust` ("no such user"); the server is reached by the IPv4 address of its container, the resolver of PgBouncer failing on `host.docker.internal`, which Docker Desktop resolves in IPv6 only ("server DNS lookup failed").

### CTE of a result

Literals of the rows of a result that the interface writes for PostgreSQL (a CTE of `VALUES`, the `IN` clause of a selection, `web/src/components/result/cte.ts`), measured on 2026-12-16 on PostgreSQL 12.0 and 19.0 (`postgresql-oldest`, `postgresql-latest` of `compose.yaml`) by the test `postgresql_reads_back_the_cte` (`crates/connectors/tests/integration/cte.rs`), on the reference `tests/fixtures/export/cte/input-postgresql.json`: 22 columns of the types `integer`, `bigint`, `numeric(10,2)`, `double precision`, `real`, `timestamp with time zone`, `timestamp without time zone`, `date`, `time without time zone`, `interval`, `text`, `character varying(20)`, `jsonb`, `bytea`, `bit(3)`, `bit varying(8)`, `boolean`, `uuid`, `integer[]`, `text[]`, `int4range` and `inet`, with `NaN`, `Infinity`, `empty`, empty bytes and bits, arrays with NULL and quotes, `::1`.

| Text | PostgreSQL 12.0 and 19.0 |
|---|---|
| each value cast from the text the connector gives to the type of its column, `format_type` writing it (`'12.50'::numeric(10,2)`, `'{1,2,NULL}'::integer[]`, `NULL::date`, `'t'::boolean`) | the same text back, and the same type, modifier included (`numeric(10,2)`, `character varying(20)`, `bit(3)`), in the CTE alone and in the table it fills |
| bytes cast from their hexadecimal text (`'\xff001a'::bytea`, `'\x'::bytea`) | the same bytes (`0xFF001A`, `0x`) |

A column whose values are all cast to one type keeps it, modifier included, on both versions. Two literals are no help there (https://www.postgresql.org/docs/current/sql-syntax-lexical.html#SQL-SYNTAX-CONSTANTS):

- `X'…'` is a bit string, not bytes;
- a number with a decimal point or an exponent is first a `numeric` (`1.5E0` is no `double precision`).

The CTE therefore casts every value; a result of another engine casts its floats, temporals, JSON, bytes and bits to the type of their family (`double precision`, `date`, `timestamp`, `time`, `json`, `bytea`, `bit varying`), and writes its integers and decimals as numbers and its other values as strings.

## 9. ClickHouse through Prisme

Measured on 2026-12-22 by `bench/clickhouse` (`docs/guides/DEVELOPER.md`, section "ClickHouse through Prisme"), on the containers of the version research `prisme-probe-clickhouse-<version>` of ClickHouse 25.3.14.14, 25.8.33.6, 26.3.83.10, 26.8.72.6 and 26.12.4.14 (images `clickhouse/clickhouse-server:<version>`), account `default`. One value means the same value on the five versions.

### Text of the values

In `TabSeparatedWithNamesAndTypes`: a line of the names, a line of the types, then the rows. Tabs, line breaks and backslashes are escaped by a backslash, in the types too (`DateTime(\'UTC\')`); NULL is `\N`, the text `\N` is `\\N`. The other bytes go as they are, those that are not UTF-8 included (`unhex('00ff80')` gives `\0` then the bytes `ff 80`). A nested value (`Array`, `Tuple`, `Map`) is written as is: its strings carry the escapes of its own text only, `['it\'s','n\nl']`, where `toString()` of the same value escapes them twice; a `Variant` that holds one writes it so too, a `Dynamic` escapes it as a text (25.3.1.2703, 26.8.72.6 and 26.12.4.14, measured on 2026-12-23).

| Type | Text |
|---|---|
| `Bool` | `true` |
| `UInt64`, `Int256`, `UInt256` | every digit |
| `Float64`, `Float32` | shortest text: `1e300`, `1e-7`, `0.1`; `inf`, `-inf`, `nan` |
| `Decimal(18, 4)` of 12.5 | `12.5`: the trailing zeros are left out (`output_format_decimal_trailing_zeros`) |
| `FixedString(4)` of `ab` | `ab\0\0` |
| `Date`, `Date32`, `DateTime`, `DateTime64(6)` | `2026-12-22`, `1900-01-01`, `2026-12-22 14:45:30`, `2026-12-22 14:45:30.123456`, in the zone of the type |
| `IntervalDay` | `3` |
| `UUID`, `IPv4`, `IPv6`, `Enum8` | `61f0c404-...`, `10.0.0.1`, `2001:db8::1`, the label |
| `LowCardinality(T)`, `Nullable(T)` | the text of `T`; the type names the wrapper |
| `Array`, `Tuple`, `Map`, `Nested` | `[1,NULL,3]`, `(1,'a',NULL)`, `{'k':1}`, `[(1,'a'),(2,'b')]`; the names of the fields of a tuple are in the type only |
| `JSON` | `{"a":{"b":1},"c":[1,2]}`; on 25.3, the integers as texts (`"1"`) |
| `Dynamic`, `Point` | `42`, `(1.5,2.5)` |
| `AggregateFunction(sum, UInt8)` | the bytes of the state |

`Variant(String, UInt64)` holding 42 gives `42`; a bare `NULL` is a column `Nullable(Nothing)`; `Time64(3)` is known to 26.12 and not to 25.3 (measured on 25.3.14.14 and 26.12.4.14).

### CTE of a result

Measured on 25.3.1.2703, 26.8.72.6 and 26.12.4.14 on 2026-12-23, for the CTE of a result (`web/src/components/result/cte.ts`); `clickhouse_reads_back_the_cte` (`crates/connectors/tests/integration/cte.rs`) runs its reference on the three servers.

| Form | 25.3 | 26.8, 26.12 |
| --- | --- | --- |
| `WITH ds (a, b) AS (VALUES (1, 'x'), (2, 'y')) SELECT ...` | syntax error | read |
| `WITH ds (a, b) AS (SELECT * FROM VALUES ((1, 'x'), (2, 'y'))) SELECT ...` | read | read |
| `SELECT 1 AS réel` | syntax error: a name without quotes holds ASCII letters only, `$` accepted | the same |
| `'1500-01-01'::Date32`, `'1800-01-01 00:00:00'::DateTime64(6)` | brought back to 1900 without an error | kept |

- The text of a value cast back to the type of its column gives the same value and the same type: integers up to 256 bits, `Decimal`, floats (`nan`, `inf`), dates, `UUID`, `IPv6`, `Enum`, `Array`, `Interval`, `LowCardinality`, `Nullable`.
- `'{\'k\':1}'::Map(String, UInt8)` is an error (53), though the same map is read inside an `Array`. `'1'::Variant(String, UInt8)` gives the member `UInt8`, whatever the member of the value. A `Tuple` or a `Point` alone in its row is spread over the columns, an error (36). Their values are written as texts.
- A bare number changes type: `340282366920938463463374607431768211455` and `12345678901234567.89` become `Float64`.
- A cast to `Nullable(...)` of a value out of range gives NULL without an error (a number of 45 digits to `Nullable(Decimal(76, 38))`); the types without `Nullable` are the ones cast to for the values of another engine.
- A statement holds 262144 bytes (`max_query_size`): the CTE of a larger result is refused, with an error that names the setting.
- A `String` whose bytes are not UTF-8 shows in hexadecimal (`0xFF00`): its CTE holds that text, not the bytes.

### Impossible dates

Measured on 25.3.14.14 and 26.12.4.14:

| Text | `toDate`, `CAST(... AS Date)` | `toDateTime`, `toDateTime64` with `10:00:00` |
|---|---|---|
| `2026-02-30` | `2026-03-02` | `2026-03-02 10:00:00` on 25.3; error 41 on 26.12 |
| `2026-04-31` | `2026-05-01` | not measured |
| `2026-02-32`, `2026-13-01`, `2026-00-10` | `1970-01-01` | not measured |

`toDate32` and `makeDate(2026, 2, 30)` carry the day over too, and so do `toDateOrNull` and `accurateCastOrNull`, which do not give NULL. `parseDateTime(text, '%Y-%m-%d')` and `parseDateTimeBestEffort(text)` refuse the date (41): they are the strict forms.

Its maintainers hold it for expected, not for a bug: "We explicitly allow implementation defined behaviour on incorrect data for performance reasons" ([issue 2420](https://github.com/ClickHouse/ClickHouse/issues/2420)); the same report was closed as invalid ([issue 36703](https://github.com/ClickHouse/ClickHouse/issues/36703)). The one on `toDateOrNull` is open, without an answer of theirs ([issue 53140](https://github.com/ClickHouse/ClickHouse/issues/53140)). Read on 2026-12-22.

### `WITH TOTALS` and `extremes`

`GROUP BY ... WITH TOTALS` adds one row after the others, separated by an empty line in `TabSeparated`: the aggregates over every group, and the default value of the type for the keys (an empty text, 0), not NULL. `LIMIT` does not change it: it still counts the groups left out. `HAVING` does: the groups it removes are not counted (`totals_mode` by default). The setting `extremes=1` adds the minimum and the maximum of each column the same way. The same on both versions.

`WITH ROLLUP` gives ordinary rows, without an empty line, the key of a total being 0, not NULL. With `output_format_tsv_crlf_end_of_line=1`, each row ends with `\r\n`, and the line before the totals is a lone `\n`: it is then told from an empty text. A `\r` inside a value is escaped.

### Sessions

- `session_id` keeps `USE`, `SET` and the temporary tables from one request to the next. The parameter `database` applies to its request alone.
- A second request on a session whose statement runs is refused at once: 373 `SESSION_IS_LOCKED`.
- With `session_check=1`, an expired session answers 372 `SESSION_NOT_FOUND`; without it, a new one is created silently. `session_timeout` goes up to 3600 s (`max_session_timeout`), beyond: 374.
- Without a session, `CREATE TEMPORARY TABLE` succeeds, and its table is lost.
- `close_session=1` ends the session after its request; the next one answers 372.
- `SET readonly = 2` holds for the session: a write and `SET readonly = 0` answer 164, the other settings pass.

### Errors

The header `X-ClickHouse-Exception-Code` gives the code, the body `Code: 62. DB::Exception: <message>. (SYNTAX_ERROR) (version ...)`. A syntax error tells its position from 1 (`failed at position 15 (2) (line 2, col 8)`), counted in bytes; the other errors tell none. A final `;` is accepted, a second statement is refused (62).

An error after the first rows keeps the status 200 and no code in the headers. The body ends with `__exception__`, then the message, and the connection breaks, which `reqwest` reports (`UnexpectedEof`). From 26.3, the header `X-ClickHouse-Exception-Tag` gives a tag that frames the message, after an empty line; 25.3 and 25.8 send no tag. The lines of the mark end with `\r\n`, whatever the line break of the rows. A statement that fails while its first rows are still in the memory of the server answers 500, its body holding those rows before the message.

### Cancellation

`KILL QUERY WHERE query_id = '...' ASYNC` stops the statement within 40 ms, which answers 394 `QUERY_WAS_CANCELLED`. When the client closes its connection, the statement goes on; `cancel_http_readonly_queries_on_client_close=1` stops it only together with `readonly=2`, on a `POST`.

`KILL QUERY` waits while the server is blocked writing rows that the client does not receive, up to 30 s: the client receives them while it asks. It needs the right to read `system.processes`, even for the own statement of an account (497). A statement that writes rows to a closed connection fails at once, and frees its session within 100 ms; one that writes nothing goes on (measured on 25.3.1.2703, 26.8.72.6 and 26.12.4.14).

### Read-only

| Statement under `readonly=2` | 25.3 to 26.8 | 26.12 |
|---|---|---|
| `INSERT`, `CREATE TABLE`, `SYSTEM FLUSH LOGS` | 164 `READONLY` | 164 |
| `SET readonly = 0`, `SETTINGS readonly = 0` | 164 | 164 |
| other settings, `CREATE TEMPORARY TABLE` | accepted | accepted |
| `INSERT INTO FUNCTION file(...)` | **accepted, the file is written on the server** (file seen on the four) | 164 |
| `KILL QUERY` | accepted | accepted; 785 `NOTHING_TO_KILL` when no statement matches |

An account in `readonly=1` accepts `default_format`, `query_id`, `session_id`, `database` and `wait_end_of_query`; it refuses `readonly=2`, `max_threads` and `send_progress_in_http_headers` (164). `getSetting('readonly')` tells its mode.

### Outcome of a write, mutations

`X-ClickHouse-Summary` gives `written_rows` for an `INSERT`, with or without `wait_end_of_query=1`. When the table feeds a materialized view, 25.3 and 25.8 add the rows of the view (4 for 2 rows inserted); from 26.3, the count is that of the table. It gives 0 for `ALTER TABLE ... UPDATE`, `ALTER TABLE ... DELETE` and `DELETE`: the server tells no count.

`ALTER TABLE ... UPDATE` answers 200 before its mutation runs (`mutations_sync` is 0). A mutation that fails afterwards answered 200 too: only `system.mutations` tells it (`is_done`, `latest_fail_reason`). `DELETE FROM` waits for its end (`lightweight_deletes_sync` is 2). `UPDATE ... SET` is a syntax error on 25.3; from 25.8, it asks for a table with `enable_block_number_column` (48).

`ALTER TABLE ... UPDATE`, `DELETE`, `MATERIALIZE` and `APPLY DELETED MASK` answer before their end; `CLEAR COLUMN`, `CLEAR INDEX`, `CLEAR PROJECTION` and `MODIFY COLUMN` wait for it (`alter_sync` is 1), though `system.mutations` lists them too.

For a `SELECT`, the header leaves with the first rows, often before the end of the reading (`read_rows` 130818 of `total_rows_to_read` 1000000): its counts are whole when `read_rows` reaches `total_rows_to_read`, and always with `wait_end_of_query=1`, which keeps the result on the server until its end.

### Progress

`system.processes` gives, by `query_id`, `elapsed`, `read_rows`, `read_bytes`, `total_rows_approx` and `memory_usage`. The headers `X-ClickHouse-Progress` give the same, only before the first rows.

### Rows read by a statement

ClickHouse counts the rows it reads in every case. What varies is what it tells over HTTP: the header `X-ClickHouse-Summary` leaves once, when the server starts to send its answer, and holds the count of that moment. Measured on 2026-12-22 on 25.3.1.2703, 26.8.72.6 and 26.12.4.14, on a table `t (a UInt64, b String) ORDER BY a` of 3,000,000 rows, each statement 5 times, against the count of `system.query_log` once the statement has ended:

| Statement | Rows really read | Header |
|---|---|---|
| `SELECT max(b)`, `GROUP BY` | 3,000,000 | exact: everything is read before the first row |
| `ORDER BY b`, with or without `LIMIT 1001` | 3,000,000 (3,032,768 with the limit, from 26.8) | exact, for the same reason |
| `WHERE a < 50000`, on the sorting key | 57,344 | exact: read before the answer leaves |
| `LIMIT 1001` alone | 2,002 | exact, but the total expected says 1,001 |
| a table of 8 rows | 8 | exact |
| `SELECT *` | 3,000,000 | partial, 475,136 to 1,990,656 |
| `WHERE sipHash64(b) % 2 = 0`, many rows | 3,000,000 | partial, 147,456 to 1,056,514 |
| `UNION ALL` of two readings | 6,000,000 | partial, 1,701,396 to 3,724,503 |
| `WHERE b = '77'`, one row | 3,000,000, or 8,192 on 26.8 and 26.12 from the second run | partial on 25.3 (1,588,740 to 2,311,745) and at the first run of the others, then exact |

The size of the result does not tell the two cases apart: the last statement gives one row. Neither does the total expected (`total_rows_to_read`), which is sometimes 0 or absent beside a partial count (286,720 of 3,000,000).

The other sources of the count:

- `system.processes`: exact at the moment it is read, but the statement leaves it as it ends.
- `wait_end_of_query=1`: exact in every case, the server keeping the whole result before it sends the first row.
- `system.query_log`: exact in every case, once written: 0.9 to 7.2 s after the statement in 6 tries. An account needs a right on it (497 without it), `SYSTEM FLUSH LOGS`, which writes it at once, asks for another one (497) and is refused under `readonly=2` (164), and a server can run without this log.

### Protocols

Statement of 1 million rows of 5 columns, and its times: `docs/reference/PERFORMANCES.md`, section 22. The native protocol cancels in about 100 ms on its own connection, and sends its errors as packets. It names a type differently from one version to another: `DateTime` on 26.3, `DateTime('UTC')` on 26.12 for the same expression, which stopped the prototype.

### Connections: TLS and accounts

TLS answers on its own port (8443), through `reqwest` and `rustls`:

| Case | Answer |
|---|---|
| `require`, without checking | connected |
| `verify-ca`, certificate of another name | connected |
| `verify-full` | connected; `NotValidForNameContext` for another name |
| certificate of an unknown authority | `UnknownIssuer` |
| HTTP on the port of TLS | connection closed without an answer |
| TLS on the port in clear | `InvalidContentType` |
| HTTP on the native port | 400, `You must use port 8123 for HTTP` |

The accounts with `sha256_password`, `double_sha1_password`, `bcrypt_password`, `scram_sha256_password` (a syntax error on 25.3) and `no_password` connect by the headers `X-ClickHouse-User` and `X-ClickHouse-Key`. A wrong password, a host refused and an expired account get the same answer: 403, 516 `AUTHENTICATION_FAILED`. An unknown database: 404, 81.

Names, measured on 2026-12-23 on 25.3.1.2703, 26.8.72.6 and 26.12.4.14: a database of 240 characters is created, one of 251 is refused (458, the name of its file being too long); past 206 to 213 characters, no table can be created in it any more (69). An account of 1,000 characters is created and connects.

Connection URL, measured with the `clickhouse-client` of 26.12.4.14: `?secure` and `?s`, written alone, ask for TLS (port 9440), and `?secure=1` is an error (36, `secure URI query parameter does not allow value`). Its [documentation](https://clickhouse.com/docs/interfaces/client) gives the form `clickhouse://localhost/my_database?s`; the client for Go writes [`secure=true`](https://clickhouse.com/docs/integrations/language-clients/go/configuration).

### Dialect

`bench/clickhouse corpus` first read 156 statements with the `ClickHouseDialect` of `sqlparser` 0.64.0, and with the parser of the server (`EXPLAIN AST`). Of the 155 that 26.3 reads, `sqlparser` misses 64:

- queries: `LIMIT n BY` followed by `LIMIT`, `LIMIT ... WITH TIES`, `INTO OUTFILE`, `ASOF JOIN ... ON`, `GLOBAL ANY JOIN`, `USING id` without parentheses, `a ? b : c`, `* APPLY(f)`, `WITH 1 AS x`, `WITH (SELECT 1) AS x`;
- `EXPLAIN AST` and the settings of `EXPLAIN`, `EXISTS`, `CHECK TABLE`, `KILL`, `SYSTEM`, `BACKUP`, `RESTORE`, `ATTACH`, `DETACH`, `EXCHANGE`, `UNDROP`, `MOVE`, `WATCH` (gone from 26.12);
- `CREATE` of a dictionary, function, row policy, quota, settings profile and named collection, `CREATE DATABASE ... ENGINE`, `CREATE TABLE` with `CODEC` and `TTL` on a column, an index or a projection, `REFRESH` and `ENGINE` of a materialized view;
- most operations of `ALTER TABLE` (`UPDATE`, `DELETE`, `COMMENT`, `MATERIALIZE`, partitions, `MODIFY TTL`, `MODIFY SETTING`), `DROP ... SYNC`, `INSERT ... SETTINGS`, `INSERT ... FROM INFILE`.

`system.keywords` holds 580 keywords on 25.3, 589 on 25.8, 609 on 26.3, 658 on 26.8 and 675 on 26.12.

Prisme reads the statements itself (`crates/dialects/src/clickhouse/`), from these behaviours, measured on 25.3.14.14 and 26.12.4.14 on 2026-12-22:

- **Comments**: `--` with or without a space, `# `, `#!`, `//`, and `/* */`, which nest. `#c` is refused.
- **Strings and names**: `'a\'b'` and `'a''b'`; `$$a$$`, `$tag$a$tag$`; no `E'...'`. A name stands between double quotes or backticks, the quote doubled or escaped by a backslash.
- **Case**: keywords in any case; names, most functions (`arrayMap`, `any`) and the types (`String`) in theirs only: `ARRAYMAP(...)` and `CAST(1 AS STRING)` are refused. Some functions take any case (`COUNT`, `MIN`, `LEFT`, `IF`).
- **Order of the clauses**: `LIMIT n BY`, `LIMIT`, `OFFSET`, `SETTINGS` or `FORMAT` in either order. `OFFSET 2 LIMIT 1` and `SETTINGS ... LIMIT 2` are refused. `LIMIT 1 BY a OFFSET 7` is read from 26.12, `LIMIT -2` and `LIMIT 0.5` by 26.12 and not by 25.3.
- **Set operations**: the clauses at the end of a `UNION` are those of its last `SELECT`: `SELECT number FROM numbers(3) UNION ALL SELECT number FROM numbers(3) LIMIT 1` gives 4 rows. `(SELECT ...) LIMIT 1` is refused.
- **`PARALLEL WITH`** joins several statements in one (`DROP TABLE a PARALLEL WITH DROP TABLE b`); one with a result is refused there. `WITH c AS (...) INSERT INTO t SELECT ...` writes. `EXPLAIN AST DROP TABLE t` drops nothing. `EXECUTE AS u SELECT 1` runs on 26.12 and not on 25.3.
- **Files of the client**, over HTTP: `INTO OUTFILE` is refused by 25.3 (error 358), ignored by 26.12, which answers the rows and writes no file; `FROM INFILE` is refused by both (error 78).
- **`TRUNCATE DATABASE`** drops the tables of the database.
- **Transactions**: `BEGIN TRANSACTION` is refused (error 48).

The text the beautifier gives, and the one with the default limit, were read again by 26.12 (`EXPLAIN AST`) for each statement of `tests/fixtures/clickhouse/commands.sql`, as written and in lower case: the same tree each time, but for the `TRUE` the beautifier adds to the conditions of a join, without effect on the rows (`ASOF`, `ANY`, `SEMI`, `LEFT` joins compared on both versions).

### Catalog

The queries of the navigator (`system.databases`, `tables`, `columns`, `data_skipping_indices`, `projections`, `dictionaries`, `functions`) run unchanged on the five versions and give the same answers, sizes aside. A materialized view without `TO` keeps its rows in a table `.inner_id.<uuid>`. The TTL of a column is only in `create_table_query`. `total_rows` gives the 100 rows of the demo table, NULL for a view and a dictionary.
