/**
 * Cases of the comparison of the SQL engines (`docs/reference/SQL-COMPARISON.md`): one expression
 * each, whose value and type `run.mjs` measures on every engine.
 *
 * Each case gives a shared form, run by every engine that has no form of its own; an engine form
 * replaces it where the engine spells the same question otherwise (`SIGNED` for `INTEGER` in
 * MySQL), and `null` leaves the case out for an engine where it means nothing. A shared form
 * that an engine refuses stays as it is: its error is the measure. Each expression holds on one
 * line, as `run.mjs` finds the case of an error by its line.
 */

/**
 * @typedef {'mysql' | 'postgresql' | 'clickhouse' | 'duckdb' | 'sqlite'} Engine
 * Families of engines: `mysql` covers MySQL and MariaDB.
 */

/**
 * @typedef {object} Case
 * @property {string} key Name of the case, `<family>.<subject>`, as the tables of the document
 *     cite it.
 * @property {{ shared: string | null } & Partial<Record<Engine, string | null>>} forms
 *     Expression run by default, and the forms of the engines that spell it otherwise.
 */

/**
 * The cases, by family, in the order of the document.
 *
 * @type {Case[]}
 */
export const CASES = [
  // Settings that the results depend on
  {
    key: 'info.collation',
    forms: {
      shared: null,
      mysql: '@@collation_connection',
      postgresql: '(SELECT datcollate FROM pg_database WHERE datname = current_database())',
      duckdb: "current_setting('default_collation')",
    },
  },
  {
    key: 'info.pad_attribute',
    forms: {
      shared: null,
      // MariaDB 12.3.3 and 13.0.2 list their uca1400 collations without the character set
      mysql:
        '(SELECT PAD_ATTRIBUTE FROM information_schema.COLLATIONS WHERE COLLATION_NAME IN (@@collation_connection, SUBSTRING(@@collation_connection, 9)) LIMIT 1)',
    },
  },
  { key: 'info.sql_mode', forms: { shared: null, mysql: '@@sql_mode' } },
  { key: 'info.group_concat_max_len', forms: { shared: null, mysql: '@@group_concat_max_len' } },
  { key: 'info.default_week_format', forms: { shared: null, mysql: '@@default_week_format' } },
  {
    key: 'info.lc_time_names',
    forms: { shared: null, mysql: '@@lc_time_names', postgresql: "current_setting('lc_time')" },
  },
  {
    key: 'info.div_precision_increment',
    forms: { shared: null, mysql: '@@div_precision_increment' },
  },
  {
    key: 'info.time_zone',
    forms: {
      shared: null,
      mysql: '@@time_zone',
      postgresql: "current_setting('TimeZone')",
      duckdb: "current_setting('TimeZone')",
      clickhouse: 'timezone()',
    },
  },
  {
    key: 'info.null_order',
    forms: { shared: null, duckdb: "current_setting('default_null_order')" },
  },
  {
    key: 'info.ieee_floating_point_ops',
    forms: { shared: null, duckdb: "current_setting('ieee_floating_point_ops')" },
  },
  // Comparison of texts
  { key: 'text.case', forms: { shared: "'FR' = 'fr'" } },
  { key: 'text.accent', forms: { shared: "'e' = 'é'" } },
  { key: 'text.trailing_space', forms: { shared: "'a' = 'a '" } },
  // Binary collations of MySQL and MariaDB, for the tests of the conformance on their servers
  {
    key: 'text.trailing_space_bin',
    forms: { shared: null, mysql: "'a' = 'a ' COLLATE utf8mb4_bin" },
  },
  {
    key: 'text.trailing_space_0900_bin',
    forms: { shared: null, mysql: "'a' = 'a ' COLLATE utf8mb4_0900_bin" },
  },
  {
    key: 'text.trailing_space_nopad_bin',
    forms: { shared: null, mysql: "'a' = 'a ' COLLATE utf8mb4_nopad_bin" },
  },
  { key: 'text.like_case', forms: { shared: "'ABC' LIKE 'abc'" } },
  { key: 'text.like_accent_case', forms: { shared: "'É' LIKE 'é'" } },
  { key: 'text.order', forms: { shared: "'a' < 'B'" } },
  { key: 'text.least', forms: { shared: "LEAST('a', 'B')", sqlite: "MIN('a', 'B')" } },
  { key: 'text.replace_case', forms: { shared: "REPLACE('aA', 'a', 'x')" } },
  { key: 'text.upper_sharp_s', forms: { shared: "UPPER('ß')" } },
  // Functions on texts
  {
    key: 'text.substring_zero',
    forms: { shared: "SUBSTRING('abc' FROM 0 FOR 2)", sqlite: "SUBSTR('abc', 0, 2)" },
  },
  { key: 'text.substring_comma_zero', forms: { shared: "SUBSTRING('abc', 0)" } },
  {
    key: 'text.position',
    forms: { shared: "POSITION('b' IN 'abc')", sqlite: "INSTR('abc', 'b')" },
  },
  {
    key: 'text.trim_both',
    forms: { shared: "TRIM(BOTH 'x' FROM 'xxaxx')", sqlite: "TRIM('xxaxx', 'x')" },
  },
  { key: 'text.overlay', forms: { shared: "OVERLAY('abcdef' PLACING 'XY' FROM 2 FOR 3)" } },
  { key: 'text.lpad_shorter', forms: { shared: "LPAD('abc', 2, 'x')" } },
  { key: 'text.left_negative', forms: { shared: "LEFT('abc', -1)" } },
  // Texts read as numbers
  { key: 'num.text_digits', forms: { shared: "'12' + 1" } },
  { key: 'num.text_prefix', forms: { shared: "'12abc' + 1" } },
  { key: 'num.text_letters', forms: { shared: "'abc' + 0" } },
  { key: 'num.text_exponent', forms: { shared: "'1e2' + 0" } },
  { key: 'num.text_spaces', forms: { shared: "' 12 ' + 0" } },
  { key: 'num.text_equals_zero', forms: { shared: "'abc' = 0" } },
  { key: 'num.text_vs_number', forms: { shared: "'10' > 9" } },
  { key: 'num.text_vs_text', forms: { shared: "'10' > '9'" } },
  // CAST
  {
    key: 'cast.int_letters',
    forms: { shared: "CAST('abc' AS INTEGER)", mysql: "CAST('abc' AS SIGNED)" },
  },
  {
    key: 'cast.int_prefix',
    forms: { shared: "CAST('12abc' AS INTEGER)", mysql: "CAST('12abc' AS SIGNED)" },
  },
  {
    key: 'cast.int_text_fraction',
    forms: { shared: "CAST('1.5' AS INTEGER)", mysql: "CAST('1.5' AS SIGNED)" },
  },
  {
    key: 'cast.int_decimal_fraction',
    forms: { shared: 'CAST(1.5 AS INTEGER)', mysql: 'CAST(1.5 AS SIGNED)' },
  },
  {
    key: 'cast.int_decimal_negative_half',
    forms: { shared: 'CAST(-2.5 AS INTEGER)', mysql: 'CAST(-2.5 AS SIGNED)' },
  },
  { key: 'cast.int_ansi_name', forms: { shared: "CAST('7' AS INTEGER)" } },
  { key: 'cast.decimal_letters', forms: { shared: "CAST('abc' AS DECIMAL(10,2))" } },
  { key: 'cast.decimal_half', forms: { shared: "CAST('1.005' AS DECIMAL(10,2))" } },
  { key: 'cast.decimal_overflow', forms: { shared: "CAST('9999' AS DECIMAL(3,1))" } },
  {
    key: 'cast.date_impossible',
    forms: { shared: "CAST('2026-02-30' AS DATE)", sqlite: "DATE('2026-02-30')" },
  },
  { key: 'cast.date_letters', forms: { shared: "CAST('abc' AS DATE)", sqlite: "DATE('abc')" } },
  {
    key: 'cast.date_short_parts',
    forms: { shared: "CAST('2026-1-5' AS DATE)", sqlite: "DATE('2026-1-5')" },
  },
  {
    key: 'cast.date_compact',
    forms: { shared: "CAST('20260115' AS DATE)", sqlite: "DATE('20260115')" },
  },
  {
    key: 'cast.date_from_timestamp_text',
    forms: { shared: "CAST('2026-01-15 10:30:00' AS DATE)", sqlite: "DATE('2026-01-15 10:30:00')" },
  },
  {
    key: 'cast.timestamp_from_date_text',
    forms: {
      shared: "CAST('2026-01-15' AS TIMESTAMP)",
      mysql: "CAST('2026-01-15' AS DATETIME)",
      sqlite: "DATETIME('2026-01-15')",
    },
  },
  {
    key: 'cast.timestamp_bad_hour',
    forms: {
      shared: "CAST('2026-01-15 25:00:00' AS TIMESTAMP)",
      mysql: "CAST('2026-01-15 25:00:00' AS DATETIME)",
      sqlite: "DATETIME('2026-01-15 25:00:00')",
    },
  },
  { key: 'cast.try_cast', forms: { shared: "TRY_CAST('abc' AS INTEGER)" } },
  {
    key: 'cast.varchar_decimal',
    forms: { shared: 'CAST(1.50 AS VARCHAR(10))', mysql: 'CAST(1.50 AS CHAR(10))' },
  },
  {
    key: 'cast.varchar_no_length',
    forms: { shared: 'CAST(12 AS VARCHAR)', mysql: 'CAST(12 AS CHAR)' },
  },
  { key: 'cast.char_no_length', forms: { shared: "CAST('abc' AS CHAR)" } },
  {
    key: 'cast.varchar_short_text',
    forms: { shared: "CAST('abc' AS VARCHAR(2))", mysql: "CAST('abc' AS CHAR(2))" },
  },
  {
    key: 'cast.varchar_short_number',
    forms: { shared: 'CAST(123 AS VARCHAR(2))', mysql: 'CAST(123 AS CHAR(2))' },
  },
  {
    key: 'cast.varchar_date',
    forms: {
      shared: "CAST(DATE '2026-01-15' AS VARCHAR(20))",
      mysql: "CAST(DATE '2026-01-15' AS CHAR(20))",
      sqlite: "CAST(DATE('2026-01-15') AS VARCHAR(20))",
    },
  },
  {
    key: 'cast.varchar_short_date',
    forms: {
      shared: "CAST(DATE '2026-01-15' AS VARCHAR(4))",
      mysql: "CAST(DATE '2026-01-15' AS CHAR(4))",
      sqlite: "CAST(DATE('2026-01-15') AS VARCHAR(4))",
    },
  },
  { key: 'cast.char_padding', forms: { shared: "CONCAT(CAST('a' AS CHAR(3)), '|')" } },
  // Division
  { key: 'div.by_zero', forms: { shared: '1 / 0' } },
  { key: 'div.modulo_zero', forms: { shared: 'MOD(1, 0)', sqlite: '1 % 0' } },
  { key: 'div.integers', forms: { shared: '7 / 2' } },
  { key: 'div.third', forms: { shared: '1 / 3' } },
  { key: 'div.decimal_third', forms: { shared: '1.0 / 3' } },
  { key: 'div.negative_modulo', forms: { shared: 'MOD(-7, 3)', sqlite: '-7 % 3' } },
  { key: 'div.decimal_modulo', forms: { shared: 'MOD(10, 3.5)', sqlite: '10 % 3.5' } },
  // Integers
  {
    key: 'int.bigint_overflow',
    forms: {
      shared: 'CAST(9223372036854775807 AS BIGINT) + 1',
      mysql: '9223372036854775807 + 1',
      sqlite: '9223372036854775807 + 1',
    },
  },
  {
    key: 'int.beyond_double',
    forms: {
      shared: 'CAST(9007199254740993 AS BIGINT) + 1',
      mysql: '9007199254740993 + 1',
      sqlite: '9007199254740993 + 1',
    },
  },
  // NULL
  { key: 'null.concat_pipes', forms: { shared: "'a' || NULL" } },
  { key: 'null.concat_function', forms: { shared: "CONCAT('a', NULL)" } },
  { key: 'null.concat_ws', forms: { shared: "CONCAT_WS(',', 'a', NULL, 'b')" } },
  { key: 'null.greatest', forms: { shared: 'GREATEST(1, NULL)', sqlite: 'MAX(1, NULL)' } },
  { key: 'null.in_list', forms: { shared: '1 IN (NULL, 2)' } },
  { key: 'null.not_in_list', forms: { shared: '1 NOT IN (NULL, 2)' } },
  { key: 'null.not_in_found', forms: { shared: '2 NOT IN (NULL, 2)' } },
  { key: 'null.not_in_of_null', forms: { shared: 'NULL NOT IN (1, 2)' } },
  { key: 'null.between_bounds_reversed', forms: { shared: '5 BETWEEN 10 AND 1' } },
  { key: 'null.not_between_bounds_reversed', forms: { shared: '5 NOT BETWEEN 10 AND 1' } },
  { key: 'null.between_includes_bounds', forms: { shared: '1 BETWEEN 1 AND 1' } },
  { key: 'null.between_of_null', forms: { shared: 'NULL BETWEEN 1 AND 10' } },
  { key: 'null.not_between_of_null', forms: { shared: 'NULL NOT BETWEEN 1 AND 10' } },
  { key: 'null.between_null_bound_inside', forms: { shared: '5 BETWEEN 1 AND NULL' } },
  { key: 'null.between_null_bound_outside', forms: { shared: '5 BETWEEN 10 AND NULL' } },
  {
    key: 'agg.group_by_repeated',
    forms: {
      shared:
        "(SELECT COUNT(*) FROM (SELECT k FROM (SELECT 'a' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'b') AS t GROUP BY k, k) AS g)",
    },
  },
  { key: 'null.is_distinct_from', forms: { shared: 'NULL IS DISTINCT FROM NULL' } },
  {
    key: 'null.sort_asc_first',
    forms: {
      shared:
        '(SELECT x IS NULL FROM (SELECT NULL AS x UNION ALL SELECT 1) AS t ORDER BY x LIMIT 1)',
    },
  },
  {
    key: 'null.sort_desc_first',
    forms: {
      shared:
        '(SELECT x IS NULL FROM (SELECT NULL AS x UNION ALL SELECT 1) AS t ORDER BY x DESC LIMIT 1)',
    },
  },
  {
    key: 'null.sort_nulls_last',
    forms: {
      shared:
        '(SELECT x IS NULL FROM (SELECT NULL AS x UNION ALL SELECT 1) AS t ORDER BY x NULLS LAST LIMIT 1)',
    },
  },
  // Aggregates
  {
    key: 'agg.listagg',
    forms: {
      shared:
        "(SELECT LISTAGG(k, ',') WITHIN GROUP (ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
    },
  },
  {
    key: 'agg.listagg_order_inside',
    forms: {
      shared:
        "(SELECT LISTAGG(k, ',' ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
    },
  },
  {
    key: 'agg.string_agg',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',' ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
    },
  },
  {
    key: 'agg.string_agg_number',
    forms: {
      shared: "(SELECT STRING_AGG(k, ',' ORDER BY k) FROM (SELECT 2 AS k UNION ALL SELECT 1) AS t)",
    },
  },
  {
    key: 'agg.group_concat',
    forms: {
      shared:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ',') FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
      sqlite:
        "(SELECT GROUP_CONCAT(k, ',' ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
      clickhouse:
        "(SELECT arrayStringConcat(arraySort(groupArray(k)), ',') FROM (SELECT 'b' AS k UNION ALL SELECT 'a') AS t)",
    },
  },
  {
    key: 'agg.default_separator',
    forms: { shared: '(SELECT GROUP_CONCAT(k) FROM (SELECT 1 AS k UNION ALL SELECT 2) AS t)' },
  },
  {
    key: 'agg.group_concat_limit',
    forms: {
      shared:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 2 OFFSET 1) FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
      clickhouse:
        "(SELECT arrayStringConcat(arraySlice(arraySort(groupArray(k)), 2, 2), ',') FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
    },
  },
  {
    key: 'agg.group_concat_offset_beyond',
    forms: {
      shared:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 2 OFFSET 5) FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
    },
  },
  {
    key: 'agg.group_concat_limit_zero',
    forms: {
      shared:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ',' LIMIT 0) FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
    },
  },
  {
    key: 'agg.group_concat_null',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',' ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT NULL UNION ALL SELECT 'a') AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ',') FROM (SELECT 'b' AS k UNION ALL SELECT NULL UNION ALL SELECT 'a') AS t)",
    },
  },
  {
    key: 'agg.group_concat_all_null',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',') FROM (SELECT CAST(NULL AS VARCHAR(5)) AS k UNION ALL SELECT NULL) AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k SEPARATOR ',') FROM (SELECT CAST(NULL AS CHAR(5)) AS k UNION ALL SELECT NULL) AS t)",
      clickhouse:
        "(SELECT groupConcat(',')(k) FROM (SELECT CAST(NULL AS Nullable(String)) AS k UNION ALL SELECT NULL) AS t)",
    },
  },
  {
    key: 'agg.group_concat_desc',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',' ORDER BY k DESC) FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k ORDER BY k DESC SEPARATOR ',') FROM (SELECT 'b' AS k UNION ALL SELECT 'a' UNION ALL SELECT 'c') AS t)",
    },
  },
  {
    key: 'agg.group_concat_order_null',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',' ORDER BY o) FROM (SELECT 'a' AS k, 2 AS o UNION ALL SELECT 'b', NULL UNION ALL SELECT 'c', 1) AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k ORDER BY o SEPARATOR ',') FROM (SELECT 'a' AS k, 2 AS o UNION ALL SELECT 'b', NULL UNION ALL SELECT 'c', 1) AS t)",
    },
  },
  {
    key: 'agg.group_concat_order_null_desc',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ',' ORDER BY o DESC) FROM (SELECT 'a' AS k, 2 AS o UNION ALL SELECT 'b', NULL UNION ALL SELECT 'c', 1) AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k ORDER BY o DESC SEPARATOR ',') FROM (SELECT 'a' AS k, 2 AS o UNION ALL SELECT 'b', NULL UNION ALL SELECT 'c', 1) AS t)",
    },
  },
  {
    key: 'agg.cut',
    forms: {
      shared:
        "(SELECT CHAR_LENGTH(STRING_AGG(k, ',')) FROM (SELECT REPEAT('x', 600) AS k UNION ALL SELECT REPEAT('x', 600)) AS t)",
      mysql:
        "(SELECT CHAR_LENGTH(GROUP_CONCAT(k)) FROM (SELECT REPEAT('x', 600) AS k UNION ALL SELECT REPEAT('x', 600)) AS t)",
      sqlite:
        "(SELECT LENGTH(STRING_AGG(k, ',')) FROM (SELECT printf('%.600c', 'x') AS k UNION ALL SELECT printf('%.600c', 'x')) AS t)",
    },
  },
  {
    key: 'agg.cut_bytes',
    forms: {
      shared:
        "(SELECT CHAR_LENGTH(STRING_AGG(k, ',')) FROM (SELECT REPEAT('é', 600) AS k UNION ALL SELECT REPEAT('é', 600)) AS t)",
      mysql:
        "(SELECT CHAR_LENGTH(GROUP_CONCAT(k)) FROM (SELECT REPEAT('é', 600) AS k UNION ALL SELECT REPEAT('é', 600)) AS t)",
      sqlite:
        "(SELECT LENGTH(STRING_AGG(k, ',')) FROM (SELECT replace(printf('%.600c', 'x'), 'x', 'é') AS k UNION ALL SELECT replace(printf('%.600c', 'x'), 'x', 'é')) AS t)",
    },
  },
  {
    key: 'agg.distinct_case',
    forms: {
      shared:
        "(SELECT STRING_AGG(DISTINCT k, ',' ORDER BY k) FROM (SELECT 'fr' AS k UNION ALL SELECT 'FR' UNION ALL SELECT 'Fr') AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(DISTINCT k ORDER BY k) FROM (SELECT 'fr' AS k UNION ALL SELECT 'FR' UNION ALL SELECT 'Fr') AS t)",
      sqlite:
        "(SELECT GROUP_CONCAT(DISTINCT k ORDER BY k) FROM (SELECT 'fr' AS k UNION ALL SELECT 'FR' UNION ALL SELECT 'Fr') AS t)",
    },
  },
  {
    key: 'agg.order_case',
    forms: {
      shared:
        "(SELECT STRING_AGG(k, ' ' ORDER BY k) FROM (SELECT 'b' AS k UNION ALL SELECT 'B' UNION ALL SELECT 'a' UNION ALL SELECT 'A') AS t)",
      mysql:
        "(SELECT GROUP_CONCAT(k ORDER BY k SEPARATOR ' ') FROM (SELECT 'b' AS k UNION ALL SELECT 'B' UNION ALL SELECT 'a' UNION ALL SELECT 'A') AS t)",
    },
  },
  {
    key: 'agg.filter',
    forms: {
      shared:
        '(SELECT SUM(k) FILTER (WHERE k > 1) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 3) AS t)',
    },
  },
  {
    key: 'agg.avg_integers',
    forms: { shared: '(SELECT AVG(k) FROM (SELECT 1 AS k UNION ALL SELECT 2) AS t)' },
  },
  {
    key: 'agg.avg_decimal',
    forms: { shared: '(SELECT AVG(k) FROM (SELECT 1.25 AS k UNION ALL SELECT 2.50) AS t)' },
  },
  {
    key: 'agg.avg_rounded',
    forms: {
      shared: '(SELECT AVG(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 2) AS t)',
    },
  },
  {
    key: 'agg.avg_rounded_negative',
    forms: {
      shared: '(SELECT AVG(k) FROM (SELECT -1 AS k UNION ALL SELECT -2 UNION ALL SELECT -2) AS t)',
    },
  },
  {
    key: 'agg.avg_half',
    forms: {
      shared:
        '(SELECT AVG(a.k * b.k * c.k * d.k * e.k) FROM (SELECT 0 AS k UNION ALL SELECT 1) AS a, (SELECT 0 AS k UNION ALL SELECT 1) AS b, (SELECT 0 AS k UNION ALL SELECT 1) AS c, (SELECT 0 AS k UNION ALL SELECT 1) AS d, (SELECT 0 AS k UNION ALL SELECT 1) AS e)',
    },
  },
  {
    key: 'agg.avg_no_value',
    forms: {
      shared: '(SELECT AVG(k) FROM (SELECT CAST(NULL AS DECIMAL(5, 2)) AS k) AS t)',
      clickhouse: '(SELECT AVG(k) FROM (SELECT CAST(NULL AS Nullable(DECIMAL(5, 2))) AS k) AS t)',
    },
  },
  {
    key: 'agg.avg_distinct',
    forms: {
      shared:
        '(SELECT AVG(DISTINCT k) FROM (SELECT 1 AS k UNION ALL SELECT 1 UNION ALL SELECT 2) AS t)',
    },
  },
  {
    key: 'agg.sum_distinct',
    forms: {
      shared:
        '(SELECT SUM(DISTINCT k) FROM (SELECT 1 AS k UNION ALL SELECT 1 UNION ALL SELECT 2) AS t)',
    },
  },
  {
    key: 'agg.sum_distinct_scale',
    forms: { shared: '(SELECT SUM(DISTINCT k) FROM (SELECT 1.0 AS k UNION ALL SELECT 1.00) AS t)' },
  },
  {
    key: 'agg.count_distinct_scale',
    forms: {
      shared: '(SELECT COUNT(DISTINCT k) FROM (SELECT 1.0 AS k UNION ALL SELECT 1.00) AS t)',
    },
  },
  {
    key: 'agg.distinct_nan',
    forms: {
      shared:
        "(SELECT COUNT(DISTINCT k) FROM (SELECT CAST('NaN' AS DOUBLE PRECISION) AS k UNION ALL SELECT CAST('NaN' AS DOUBLE PRECISION)) AS t)",
    },
  },
  {
    key: 'agg.distinct_negative_zero',
    forms: {
      shared: '(SELECT COUNT(DISTINCT k) FROM (SELECT 0e0 AS k UNION ALL SELECT -0e0) AS t)',
    },
  },
  {
    key: 'agg.max_nan',
    forms: {
      shared:
        "(SELECT MAX(k) FROM (SELECT CAST('NaN' AS DOUBLE PRECISION) AS k UNION ALL SELECT 1e0) AS t)",
    },
  },
  {
    key: 'agg.min_nan',
    forms: {
      shared:
        "(SELECT MIN(k) FROM (SELECT CAST('NaN' AS DOUBLE PRECISION) AS k UNION ALL SELECT 1e0) AS t)",
    },
  },
  {
    key: 'agg.min_text',
    forms: {
      shared:
        "(SELECT MIN(k) FROM (SELECT 'b' AS k UNION ALL SELECT 'B' UNION ALL SELECT 'a' UNION ALL SELECT 'A') AS t)",
    },
  },
  {
    key: 'agg.max_text',
    forms: {
      shared:
        "(SELECT MAX(k) FROM (SELECT 'b' AS k UNION ALL SELECT 'B' UNION ALL SELECT 'a' UNION ALL SELECT 'A') AS t)",
    },
  },
  {
    key: 'agg.having_rollup_total',
    forms: {
      shared:
        "(SELECT MAX(s) FROM (SELECT k, SUM(v) AS s FROM (SELECT 'Lille' AS k, 370 AS v UNION ALL SELECT 'Arras', 100 UNION ALL SELECT 'Nice', 350 UNION ALL SELECT 'Toulon', 30) AS t GROUP BY ROLLUP(k) HAVING SUM(v) > 100) AS r WHERE k IS NULL)",
      mysql:
        "(SELECT MAX(s) FROM (SELECT k, SUM(v) AS s FROM (SELECT 'Lille' AS k, 370 AS v UNION ALL SELECT 'Arras', 100 UNION ALL SELECT 'Nice', 350 UNION ALL SELECT 'Toulon', 30) AS t GROUP BY k WITH ROLLUP HAVING SUM(v) > 100) AS r WHERE k IS NULL)",
    },
  },
  {
    key: 'agg.having_null',
    forms: {
      shared:
        "(SELECT COUNT(*) FROM (SELECT g FROM (SELECT 'a' AS g, NULL AS v UNION ALL SELECT 'b', 1) AS t GROUP BY g HAVING SUM(v) <> 0) AS r)",
    },
  },
  // Summary of a table (docs/ideas/SUMMARY.md), over 1, 2, 4, 8 and NULL
  {
    key: 'summary.count_distinct',
    forms: {
      shared:
        '(SELECT COUNT(DISTINCT k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.null_count',
    forms: {
      shared:
        '(SELECT COUNT(*) - COUNT(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.approx_count_distinct',
    forms: {
      shared:
        '(SELECT APPROX_COUNT_DISTINCT(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      clickhouse:
        '(SELECT uniq(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.stddev_samp',
    forms: {
      shared:
        '(SELECT STDDEV_SAMP(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.stddev_samp_one',
    forms: { shared: '(SELECT STDDEV_SAMP(k) FROM (SELECT 1 AS k) AS t)' },
  },
  {
    key: 'summary.percentile_cont',
    forms: {
      shared:
        '(SELECT PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      mysql:
        '(SELECT PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY k) OVER () FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t LIMIT 1)',
      sqlite:
        '(SELECT percentile_cont(k, 0.25) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      clickhouse:
        '(SELECT quantileExactInclusive(0.25)(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.percentile_disc',
    forms: {
      shared:
        '(SELECT PERCENTILE_DISC(0.25) WITHIN GROUP (ORDER BY k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      mysql:
        '(SELECT PERCENTILE_DISC(0.25) WITHIN GROUP (ORDER BY k) OVER () FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t LIMIT 1)',
      sqlite:
        '(SELECT percentile_disc(k, 0.25) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      clickhouse:
        '(SELECT quantileExact(0.25)(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  {
    key: 'summary.median',
    forms: {
      shared:
        '(SELECT MEDIAN(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
      mysql:
        '(SELECT MEDIAN(k) OVER () FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t LIMIT 1)',
      clickhouse:
        '(SELECT median(k) FROM (SELECT 1 AS k UNION ALL SELECT 2 UNION ALL SELECT 4 UNION ALL SELECT 8 UNION ALL SELECT NULL) AS t)',
    },
  },
  // Lengths
  { key: 'len.length', forms: { shared: "LENGTH('é')" } },
  { key: 'len.char_length', forms: { shared: "CHAR_LENGTH('é')" } },
  { key: 'len.octet_length', forms: { shared: "OCTET_LENGTH('é')" } },
  { key: 'len.bytes', forms: { shared: "OCTET_LENGTH('é')", duckdb: "STRLEN('é')" } },
  { key: 'len.emoji_length', forms: { shared: "LENGTH('😀')" } },
  { key: 'len.emoji_char_length', forms: { shared: "CHAR_LENGTH('😀')" } },
  // Operators
  { key: 'pipes.text', forms: { shared: "'a' || 'b'" } },
  { key: 'pipes.number', forms: { shared: "2026 || '-T'" } },
  { key: 'text.concat_number', forms: { shared: "CONCAT(2026, '-T')" } },
  // Quoted names: an identifier that names no column, or a text
  { key: 'name.double_quotes', forms: { shared: '"x"' } },
  { key: 'name.backticks', forms: { shared: '`x`' } },
  // Weeks and days
  {
    key: 'week.extract',
    forms: {
      shared: "EXTRACT(WEEK FROM DATE '2027-01-01')",
      sqlite: "STRFTIME('%V', '2027-01-01')",
    },
  },
  {
    key: 'week.mysql_mode0',
    forms: { shared: null, mysql: "WEEK('2026-01-04')", clickhouse: "toWeek(DATE '2026-01-04')" },
  },
  {
    key: 'week.iso_year_week',
    forms: {
      shared: null,
      mysql: "DATE_FORMAT('2027-01-01', '%x-%v')",
      postgresql: "TO_CHAR(DATE '2027-01-01', 'IYYY-IW')",
      duckdb: "STRFTIME(DATE '2027-01-01', '%G-%V')",
      sqlite: "STRFTIME('%G-%V', '2027-01-01')",
      clickhouse: "formatDateTime(DATE '2027-01-01', '%G-%V')",
    },
  },
  {
    key: 'week.calendar_year_week',
    forms: {
      shared: null,
      mysql: "DATE_FORMAT('2027-01-01', '%Y-%v')",
      postgresql: "TO_CHAR(DATE '2027-01-01', 'YYYY-IW')",
      duckdb: "STRFTIME(DATE '2027-01-01', '%Y-%V')",
      sqlite: "STRFTIME('%Y-%V', '2027-01-01')",
      clickhouse: "formatDateTime(DATE '2027-01-01', '%Y-%V')",
    },
  },
  {
    key: 'week.iso_zero_date',
    forms: { shared: null, mysql: "DATE_FORMAT('0000-00-00', '%x-%v')" },
  },
  {
    key: 'week.iso_zero_day',
    forms: { shared: null, mysql: "DATE_FORMAT('2026-03-00', '%x-%v')" },
  },
  {
    key: 'week.iso_zero_month',
    forms: { shared: null, mysql: "DATE_FORMAT('2026-00-15', '%x-%v')" },
  },
  {
    key: 'week.iso_year_zero',
    forms: { shared: null, mysql: "DATE_FORMAT('0000-01-01', '%x-%v')" },
  },
  {
    key: 'week.yearweek',
    forms: {
      shared: null,
      mysql: "YEARWEEK('2027-01-01')",
      duckdb: "YEARWEEK(DATE '2027-01-01')",
      clickhouse: "YEARWEEK(DATE '2027-01-01')",
    },
  },
  {
    key: 'week.day_number_monday',
    forms: {
      shared: null,
      mysql: "DAYOFWEEK('2026-01-05')",
      postgresql: "EXTRACT(DOW FROM DATE '2026-01-05')",
      duckdb: "DAYOFWEEK(DATE '2026-01-05')",
      sqlite: "STRFTIME('%w', '2026-01-05')",
      clickhouse: "DAYOFWEEK(DATE '2026-01-05')",
    },
  },
  {
    key: 'week.iso_day_number_monday',
    forms: {
      shared: null,
      mysql: "WEEKDAY('2026-01-05')",
      postgresql: "EXTRACT(ISODOW FROM DATE '2026-01-05')",
      duckdb: "ISODOW(DATE '2026-01-05')",
      sqlite: "STRFTIME('%u', '2026-01-05')",
      clickhouse: "toDayOfWeek(DATE '2026-01-05')",
    },
  },
  {
    key: 'week.dayname',
    forms: {
      shared: null,
      mysql: "DAYNAME('2026-01-05')",
      postgresql: "TO_CHAR(DATE '2026-01-05', 'FMDay')",
      duckdb: "DAYNAME(DATE '2026-01-05')",
      clickhouse: "dateName('weekday', DATE '2026-01-05')",
    },
  },
  {
    key: 'week.dayname_locale',
    forms: { shared: null, mysql: "DATE_FORMAT('2026-01-05', '%W %M', 'fr_FR')" },
  },
  // Dates
  { key: 'date.literal', forms: { shared: "DATE '2026-01-15'" } },
  { key: 'date.literal_impossible', forms: { shared: "DATE '2026-02-30'" } },
  {
    key: 'date.impossible_plus_day',
    forms: {
      shared: "CAST('2026-02-30' AS DATE) + INTERVAL '1' DAY",
      mysql: "'2026-02-30' + INTERVAL 1 DAY",
      sqlite: "DATE('2026-02-30', '+1 day')",
    },
  },
  {
    key: 'date.add_month_end',
    forms: {
      shared: "DATE '2026-01-31' + INTERVAL '1' MONTH",
      mysql: "DATE '2026-01-31' + INTERVAL 1 MONTH",
      sqlite: "DATE('2026-01-31', '+1 month')",
    },
  },
  {
    key: 'date.date_add_month_end',
    forms: { shared: "DATE_ADD(DATE '2026-01-31', INTERVAL 1 MONTH)" },
  },
  {
    key: 'date.zero',
    forms: { shared: "CAST('0000-00-00' AS DATE)", sqlite: "DATE('0000-00-00')" },
  },
  {
    key: 'date.zero_year',
    forms: {
      shared: "EXTRACT(YEAR FROM CAST('0000-00-00' AS DATE))",
      mysql: "YEAR('0000-00-00')",
      sqlite: "STRFTIME('%Y', '0000-00-00')",
    },
  },
  { key: 'date.zero_dayname', forms: { shared: null, mysql: "DAYNAME('0000-00-00')" } },
  {
    key: 'date.zero_format',
    forms: { shared: null, mysql: "DATE_FORMAT('0000-00-00', '%Y-%m-%d')" },
  },
  {
    key: 'date.zero_datediff',
    forms: { shared: null, mysql: "DATEDIFF('0000-00-00', '2026-01-01')" },
  },
  {
    key: 'date.year_zero',
    forms: { shared: "CAST('0000-01-01' AS DATE)", sqlite: "DATE('0000-01-01')" },
  },
  {
    key: 'date.time_beyond_day',
    forms: { shared: "TIME '25:00:00'", sqlite: "TIME('25:00:00')" },
  },
  {
    key: 'date.dst_hour',
    forms: {
      shared: "EXTRACT(HOUR FROM TIMESTAMP '2026-03-29 02:30:00')",
      mysql: "HOUR('2026-03-29 02:30:00')",
      sqlite: "STRFTIME('%H', '2026-03-29 02:30:00')",
    },
  },
  {
    key: 'date.equals_text',
    forms: {
      shared: "DATE '2026-01-15' = '2026-01-15'",
      sqlite: "DATE('2026-01-15') = '2026-01-15'",
    },
  },
  {
    key: 'date.equals_timestamp_text',
    forms: {
      shared: "DATE '2026-01-15' = '2026-01-15 00:00:00'",
      sqlite: "DATE('2026-01-15') = '2026-01-15 00:00:00'",
    },
  },
  {
    key: 'date.equals_timestamp',
    forms: { shared: "DATE '2026-01-15' = TIMESTAMP '2026-01-15 00:00:00'" },
  },
  {
    key: 'date.timestamp_ge_date_text',
    forms: {
      shared: "TIMESTAMP '2026-01-15 10:00:00' >= '2026-01-15'",
      sqlite: "DATETIME('2026-01-15 10:00:00') >= '2026-01-15'",
    },
  },
  {
    key: 'date.timestamp_between_date_texts',
    forms: {
      shared: "TIMESTAMP '2026-01-15 10:00:00' BETWEEN '2026-01-01' AND '2026-01-15'",
      sqlite: "DATETIME('2026-01-15 10:00:00') BETWEEN '2026-01-01' AND '2026-01-15'",
    },
  },
  {
    key: 'date.timestamp_between_dates',
    forms: {
      shared: "TIMESTAMP '2026-01-15 10:00:00' BETWEEN DATE '2026-01-01' AND DATE '2026-01-15'",
    },
  },
  { key: 'date.extract_year', forms: { shared: "EXTRACT(YEAR FROM DATE '2026-01-15')" } },
  { key: 'date.trunc_month', forms: { shared: "DATE_TRUNC('month', DATE '2026-01-15')" } },
  {
    key: 'date.month_label',
    forms: {
      shared: null,
      mysql: "DATE_FORMAT('2026-01-15', '%Y-%m')",
      postgresql: "TO_CHAR(DATE '2026-01-15', 'YYYY-MM')",
      duckdb: "STRFTIME(DATE '2026-01-15', '%Y-%m')",
      sqlite: "STRFTIME('%Y-%m', '2026-01-15')",
      clickhouse: "formatDateTime(DATE '2026-01-15', '%Y-%m')",
    },
  },
  {
    key: 'date.month_label_ansi',
    forms: { shared: "CAST(DATE '2026-01-15' AS VARCHAR(7) FORMAT 'YYYY-MM')" },
  },
  {
    key: 'date.quarter_label',
    forms: {
      shared: null,
      mysql: "DATE_FORMAT('2026-04-15', '%Y-T%Q')",
      postgresql: "TO_CHAR(DATE '2026-04-15', 'YYYY-\"T\"Q')",
      duckdb: "STRFTIME(DATE '2026-04-15', '%Y-T%Q')",
      sqlite: "STRFTIME('%Y-T%Q', '2026-04-15')",
      clickhouse: "formatDateTime(DATE '2026-04-15', '%Y-T%Q')",
    },
  },
  // Slices of one length (Abscisse, docs/roadmaps/ABSCISSE.md, decision 10)
  {
    key: 'bucket.minutes',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '10 minutes', TIMESTAMP '2026-01-04 10:27:31')",
    },
  },
  {
    key: 'bucket.seven_minutes',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '7 minutes', TIMESTAMP '2026-01-04 10:27:31')",
    },
  },
  {
    key: 'bucket.days',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '5 days', DATE '2026-01-04')",
    },
  },
  {
    key: 'bucket.days_before_origin',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '5 days', DATE '1999-04-15')",
    },
  },
  {
    key: 'bucket.weeks',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '2 weeks', DATE '2026-01-04')",
    },
  },
  {
    key: 'bucket.months',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '5 months', DATE '2026-04-15')",
    },
  },
  {
    key: 'bucket.months_before_origin',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '5 months', DATE '1999-04-15')",
    },
  },
  {
    key: 'bucket.years',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '5 years', DATE '2026-04-15')",
    },
  },
  {
    key: 'bucket.days_origin',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '3 days', DATE '2026-01-04', DATE '2026-01-02')",
    },
  },
  {
    key: 'bucket.months_origin',
    forms: {
      shared: null,
      duckdb: "time_bucket(INTERVAL '3 months', DATE '2026-04-05', DATE '2026-01-10')",
    },
  },
  // Rounding
  { key: 'round.half_exact', forms: { shared: 'ROUND(2.5)' } },
  { key: 'round.half_exact_negative', forms: { shared: 'ROUND(-2.5)' } },
  {
    key: 'round.half_float',
    forms: {
      shared: 'ROUND(CAST(2.5 AS DOUBLE PRECISION))',
      mysql: 'ROUND(2.5e0)',
      sqlite: 'ROUND(2.5)',
    },
  },
  {
    key: 'round.half_float_odd',
    forms: {
      shared: 'ROUND(CAST(3.5 AS DOUBLE PRECISION))',
      mysql: 'ROUND(3.5e0)',
      sqlite: 'ROUND(3.5)',
    },
  },
  { key: 'round.decimal_places', forms: { shared: 'ROUND(0.125, 2)' } },
  {
    key: 'round.float_places',
    forms: {
      shared: 'ROUND(CAST(1.005 AS DOUBLE PRECISION), 2)',
      mysql: 'ROUND(1.005e0, 2)',
      sqlite: 'ROUND(1.005, 2)',
    },
  },
  {
    key: 'round.truncate_negative',
    forms: { shared: 'TRUNC(-1.999, 2)', mysql: 'TRUNCATE(-1.999, 2)' },
  },
  { key: 'round.tens', forms: { shared: 'ROUND(15, -1)' } },
  { key: 'round.ceil_negative', forms: { shared: 'CEIL(-1.5)' } },
  // Booleans and exact numbers
  { key: 'bool.comparison', forms: { shared: '(1 = 1)' } },
  { key: 'bool.comparison_plus', forms: { shared: '(1 = 1) + 1' } },
  { key: 'bool.true_plus_true', forms: { shared: 'TRUE + TRUE' } },
  { key: 'exact.decimal_sum', forms: { shared: '0.1 + 0.2 = 0.3' } },
  {
    key: 'exact.float_sum',
    forms: {
      shared:
        'CAST(0.1 AS DOUBLE PRECISION) + CAST(0.2 AS DOUBLE PRECISION) = CAST(0.3 AS DOUBLE PRECISION)',
      mysql: '0.1e0 + 0.2e0 = 0.3e0',
      sqlite: '0.1 + 0.2 = 0.3',
    },
  },
  { key: 'exact.product_scale', forms: { shared: '0.12 * 0.123' } },
  {
    key: 'exact.product_scale_wide',
    forms: { shared: 'CAST(1.5 AS DECIMAL(38,20)) * CAST(1.5 AS DECIMAL(38,20))' },
  },
  // Types of the results
  { key: 'type.case_mixed', forms: { shared: "CASE WHEN TRUE THEN 1 ELSE 'a' END" } },
  { key: 'type.power', forms: { shared: 'POWER(2, 3)' } },
  // Nested values of DuckDB, cast back from their text (the CTE of a result)
  {
    key: 'nested.list_text_back',
    forms: {
      shared: null,
      duckdb:
        "CAST(CAST(['a, b', 'it''s', 'x]y', '', NULL, 'NULL'] AS VARCHAR) AS VARCHAR[]) IS NOT DISTINCT FROM ['a, b', 'it''s', 'x]y', '', NULL, 'NULL']",
    },
  },
  {
    key: 'nested.list_nested_text_back',
    forms: {
      shared: null,
      duckdb:
        'CAST(CAST([[1, 2], [], NULL] AS VARCHAR) AS INTEGER[][]) IS NOT DISTINCT FROM [[1, 2], [], NULL]',
    },
  },
  {
    key: 'nested.array_text_back',
    forms: {
      shared: null,
      duckdb:
        'CAST(CAST([1, 2]::INTEGER[2] AS VARCHAR) AS INTEGER[2]) IS NOT DISTINCT FROM [1, 2]::INTEGER[2]',
    },
  },
  {
    key: 'nested.struct_text_back',
    forms: {
      shared: null,
      duckdb:
        "CAST(CAST({'k:': 'v}', 'q''': {'b': [1, 2]}} AS VARCHAR) AS STRUCT(\"k:\" VARCHAR, \"q'\" STRUCT(b INTEGER[]))) IS NOT DISTINCT FROM {'k:': 'v}', 'q''': {'b': [1, 2]}}",
    },
  },
  {
    key: 'nested.map_text_back',
    forms: {
      shared: null,
      duckdb:
        "CAST(CAST(MAP {'x=y': 'a, b', 'n': 'NULL', 'z': NULL} AS VARCHAR) AS MAP(VARCHAR, VARCHAR)) IS NOT DISTINCT FROM MAP {'x=y': 'a, b', 'n': 'NULL', 'z': NULL}",
    },
  },
  {
    key: 'nested.blob_list_text_back',
    forms: {
      shared: null,
      duckdb:
        "CAST(CAST([from_hex('00FF61')] AS VARCHAR) AS BLOB[]) IS NOT DISTINCT FROM [from_hex('00FF61')]",
    },
  },
  {
    key: 'nested.union_text_back',
    forms: {
      shared: null,
      duckdb:
        'CAST(CAST(union_value(i := 2)::UNION(i INTEGER, s VARCHAR) AS VARCHAR) AS UNION(i INTEGER, s VARCHAR)) IS NOT DISTINCT FROM union_value(i := 2)::UNION(i INTEGER, s VARCHAR)',
    },
  },
  {
    key: 'nested.union_text_numbers',
    forms: {
      shared: null,
      duckdb:
        'CAST(CAST(union_value(i := 2)::UNION(i INTEGER, j BIGINT) AS VARCHAR) AS UNION(i INTEGER, j BIGINT))',
    },
  },
  {
    key: 'nested.variant_text_back',
    forms: {
      shared: null,
      duckdb:
        'CAST(CAST([1, 2]::VARIANT AS VARCHAR) AS VARIANT) IS NOT DISTINCT FROM [1, 2]::VARIANT',
    },
  },
]

/**
 * The expression of a case for an engine: its own form, else the shared one.
 *
 * @param {Case} entry The case.
 * @param {Engine} engine The family of the engine.
 * @returns {string | null} The expression, or `null` when the case does not apply.
 */
export function expression(entry, engine) {
  return engine in entry.forms ? entry.forms[engine] : entry.forms.shared
}
