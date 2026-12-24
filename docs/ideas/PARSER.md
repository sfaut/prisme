# SQL parser of Prisme

This document gathers the ideas for a SQL parser written for Prisme, in place of `sqlparser` (`sqlparser-rs`), for every engine, and for the trees it would feed, up to the plan of a query over several sources. Nothing is implemented nor decided: the forms below are sketches, to be tried on hard cases first. The question itself, with its gains and its costs, is question 31 of `docs/ideas/QUESTIONS.md`; the federated engine is described in `docs/ideas/FEDERATED.md`.

## 1. Starting point: `sqlparser`

Measured on 2026-12-23 with `sqlparser` 0.64.0, the version Prisme pins.

### 1.1 What it does

It takes a text and gives a tree, or an error. Prisme draws four things from the tree:

| Use | Example |
|---|---|
| Default limit | no `LIMIT` in the tree: Prisme inserts its own in the original text |
| Beautifier | `price*2 total`: `total` is an alias, hence `price * 2 AS total` |
| Write switches | `WITH old AS (DELETE FROM product ... RETURNING id) SELECT * FROM old`: the tree holds a `Delete` |
| Errors underlined | `SELECT name, FROM product WHERE`: `Expected an expression, found: FROM at Line: 1, Column: 19` |

Its strong point is the queries and their expressions: functions nested at any depth, any number of arguments, and the priorities of the operators.

| Text | Tree |
|---|---|
| `a + b * c` | `Plus(a, Multiply(b, c))` |
| `(a + b) * c` | `Multiply(Nested(Plus(a, b)), c)` |
| `a - b - c` | `Minus(Minus(a, b), c)` |

The tree can be walked, changed and printed back as SQL. Printing loses the comments and the layout, and takes no target dialect: `` SELECT `name` ... LIMIT 5, 10 `` read as MySQL is printed as MySQL. A translation is made of rules of Prisme, whatever the parser.

### 1.2 Why Prisme works around it

It is flexible on names, as `name(...)` has one form for every function: `ROUND(price, 2, 7, 'x')` and `any_name(1, 2)` are accepted. Its grammar is fixed: a statement or a keyword it does not expect is an error. The workarounds (`docs/guides/DEVELOPER.md`, section "Workarounds") are of two sorts.

It refuses what the server accepts, and Prisme does not run what it cannot analyse:

| Engine | Statement | Answer |
|---|---|---|
| MySQL | `SELECT EXTRACT(YEAR_MONTH FROM d) FROM t` | `Expected: date/time field, found: YEAR_MONTH` |
| MySQL | `ALTER TABLE t DROP KEY i` | `Expected: end of statement, found: i` |
| MySQL | `RENAME USER a TO b` | ``Expected: KEYWORD `TABLE` after RENAME, found: USER`` |
| PostgreSQL | `REINDEX TABLE t` | `Expected: an SQL statement, found: REINDEX` |
| ClickHouse | `SELECT a ? b : c FROM t` | `Expected: end of statement, found: ?` |

It accepts and misreads, without an error, which is worse:

- `SET GLOBAL TRANSACTION READ ONLY` gives the tree of `SET TRANSACTION READ ONLY`: a setting of the whole server reads as one of the session;
- `SELECT * FROM t FINAL` (ClickHouse) reads `FINAL` as an alias of `t`.

The first measures found 196 of 576 forms of the commands of PostgreSQL and 64 of 155 statements of ClickHouse that it does not read. The code that makes up for it counts about 6,100 lines, tests included, for MySQL / MariaDB, PostgreSQL, DuckDB and SQLite; ClickHouse has a reader of its own, about 1,200 lines.

### 1.3 What its tree lacks

- One structure for every dialect: a query of MySQL carries `prewhere`, `settings` and `format_clause` of ClickHouse, `top` of SQL Server, `connect_by` of Oracle, all empty.
- Partial positions: names and values have one; operators and the keywords `FROM`, `WHERE` and `LIMIT` have none.
- No comments.
- Functions with a node of their own: `SUBSTRING(name, 1, 1)` is a `Substring`, where `UPPER(name)` is a `Function`.
- No meaning: no type, no nullability, no link between a name and its table. A CTE reads as a table, and `c.country_id` as two words.

## 2. Aims of the parser

Its aim: read exactly what the target server reads, so that Prisme knows what a statement does before sending it. It gives the tree of the text, and stops there. In order of priority:

1. **Safe**: a write is never taken for a read. In doubt, it says that it does not know.
2. **Faithful**: one dialect per engine, MySQL and MariaDB apart, the version taken into account.
3. **Lossless**: comments, case and position of every element are kept.
4. **Tolerant while typing**: an incomplete query gives a partial tree and precise errors.
5. **Extensible**: a new engine describes its differences over a common base.
6. **Fast**: enough to analyse at each keystroke without being felt; the threshold is to be set by a measure.

| Feature | Today | With this parser |
|---|---|---|
| Write switches | `sqlparser` and its workarounds | read at the head of the tree |
| Default limit | done | done, its position given by the tree |
| Beautifier | word by word when the query is not understood | on any query understood, even in part |
| Errors underlined | the first one, in English | several, in the five languages |
| Syntax too recent for the server | seen when it runs | told while typing |
| Splitting of the queries (Ctrl+Enter) | a separate crate | the same reading rules, shared |
| Completion (tables, columns, aliases) | not given by `sqlparser` | made possible, to be designed apart |

What comes after it, from its tree: the resolution of the names, the types and the NULLs; the translation between dialects; the optimisation and the execution over several sources. The server keeps the last word: a query the parser accepts can still be refused, for a table that does not exist for example.

## 3. Two trees

`sqlparser` mixes two needs. Two linked trees would serve each one fully:

- the **tree of the text**, per dialect, which loses nothing: switches, limit, beautifier, errors;
- the **tree of the meaning**, independent of the dialect: translation and federated engine. It is the logical plan of `docs/ideas/FEDERATED.md` (section 5.1), whose names of nodes prevail over those of the sketches.

`#n` is the number of a node in the tree of the text, `a..b` its position; `from: #n` in the tree of the meaning points to it. A clause that is absent is not written.

### 3.1 A simple query

```sql
SELECT `name`, IFNULL(price, 0) /* prix */ FROM product
WHERE CONCAT(name, 'x') = 'ax' LIMIT 5, 10
```

Tree of `sqlparser`, its empty fields and positions left out:

```
Query
├─ body: Select
│   ├─ projection
│   │   ├─ UnnamedExpr Identifier "name", quote '`'
│   │   └─ UnnamedExpr Function "IFNULL" (Identifier "price", Number "0")
│   ├─ from       Table "product"
│   └─ selection  BinaryOp Eq
│       ├─ Function "CONCAT" (Identifier "name", String "x")
│       └─ String "ax"
└─ limit_clause   OffsetCommaLimit { offset: 5, limit: 10 }
```

Tree of the text:

```rust
Syntax {
  dialect: MySql(8.4),
  summary: Summary { kind: Query, reads: [#5], writes: [], limit: Written(#11) },
  comments: [Comment(32..42, "/* prix */")],
  errors: [],
  root: #0 Select(0..98) {
    columns: [
      #1 Name(7..13) { text: "name", quote: Backtick },
      #2 Call(15..31) {
        name: "IFNULL"(15..21),
        args: [#3 Name(22..27) { text: "price" }, #4 Number(29..30) { text: "0" }],
      },
    ],
    from: #5 Table(48..55) { path: ["product"] },
    where: #6 Binary(62..86) {
      op: "="(80..81),
      left: #7 Call(62..79) {
        name: "CONCAT"(62..68),
        args: [#8 Name(69..73) { text: "name" }, #9 String(75..78) { value: "x" }],
      },
      right: #10 String(82..86) { value: "ax" },
    },
    limit: #11 Limit(87..98) {
      form: OffsetComma,
      offset: #12 Number(93..94) { text: "5" },
      count: #13 Number(96..98) { text: "10" },
    },
  },
}
```

Tree of the meaning, `name` being a `VARCHAR(80) NULL` and `price` a `DECIMAL(10,2) NULL`:

```rust
Plan {
  output: [
    Column { name: "name", type: Text(80), nullable: true },
    Column { name: "IFNULL(price, 0)", type: Decimal(10, 2), nullable: false },
  ],
  root: Limit {
    from: #11, skip: 5, take: 10,
    input: Project {
      from: #0,
      exprs: [
        Column { from: #1, ref: product.name, type: Text(80), nullable: true },
        Coalesce {
          from: #2, type: Decimal(10, 2), nullable: false,
          args: [
            Column { from: #3, ref: product.price, type: Decimal(10, 2), nullable: true },
            Literal { from: #4, value: 0, type: Integer, nullable: false },
          ],
        },
      ],
      input: Filter {
        from: #6,
        condition: Equal {
          type: Boolean, nullable: true,
          collation: "utf8mb4_0900_ai_ci",   // ignores the case and the accents
          left: Concat {
            from: #7, nulls: Propagate, type: Text(81), nullable: true,
            args: [
              Column { from: #8, ref: product.name, type: Text(80), nullable: true },
              Literal { from: #9, value: "x", type: Text(1), nullable: false },
            ],
          },
          right: Literal { from: #10, value: "ax", type: Text(2), nullable: false },
        },
        input: Scan { from: #5, table: product, columns: [name, price] },
      },
    },
  },
}
```

`CONCAT` shows why the second tree is needed. `CONCAT('a', NULL)` is NULL on MySQL and `a` on PostgreSQL (`docs/reference/SQL-COMPARISON.md`, `null.concat_function`): a query written the same way on both sides gives two results. `nulls: Propagate` tells Prisme to write `name || 'x'` for PostgreSQL. The collation of the comparison is told too: it is reproduced, or the translation is refused.

### 3.2 A CTE, a join and a correlated subquery

```sql
WITH big AS (
  SELECT customer_id, SUM(total) AS spent FROM orders GROUP BY customer_id
)
SELECT c.name, b.spent
FROM customer c LEFT JOIN big b ON b.customer_id = c.id
WHERE EXISTS (SELECT 1 FROM country k WHERE k.id = c.country_id AND k.zone = 'EU')
ORDER BY b.spent DESC
```

Tree of the text:

```rust
Syntax {
  dialect: MySql(8.4),
  summary: Summary {
    kind: Query,
    reads: [orders #5, customer #10, country #18],   // "big" is no table
    writes: [],
    limit: None { insert_at: 274 },
  },
  comments: [], errors: [],
  root: #0 Select(0..274) {
    with: [
      #1 Cte(5..90) {
        name: "big"(5..8),
        query: #2 Select(16..88) {
          columns: [
            #3 Name(23..34) { path: ["customer_id"] },
            #4 Call(36..46) { name: "SUM", args: [Name(40..45) { path: ["total"] }], alias: "spent"(50..55) },
          ],
          from: #5 Table(61..67) { path: ["orders"] },
          group_by: [#6 Name(77..88) { path: ["customer_id"] }],
        },
      },
    ],
    columns: [
      #7 Name(98..104) { path: ["c", "name"] },
      #8 Name(106..113) { path: ["b", "spent"] },
    ],
    from: #9 Join(119..169) {
      kind: Left,
      left: #10 Table(119..129) { path: ["customer"], alias: "c" },
      right: #11 Table(140..145) { path: ["big"], alias: "b" },
      on: #12 Binary(149..169) {
        op: "="(163..164),
        left: #13 Name(149..162) { path: ["b", "customer_id"] },
        right: #14 Name(165..169) { path: ["c", "id"] },
      },
    },
    where: #15 Exists(176..252) {
      query: #16 Select(184..251) {
        columns: [#17 Number(191..192) { text: "1" }],
        from: #18 Table(198..207) { path: ["country"], alias: "k" },
        where: #19 Binary(214..251) {
          op: "AND"(234..237),
          left: #20 Binary(214..233) {
            op: "="(219..220),
            left: Name(214..218) { path: ["k", "id"] },
            right: #21 Name(221..233) { path: ["c", "country_id"] },
          },
          right: #22 Binary(238..251) {
            op: "="(245..246),
            left: Name(238..244) { path: ["k", "zone"] },
            right: String(247..251) { value: "EU" },
          },
        },
      },
    },
    order_by: [#23 SortKey(262..274) { expr: Name(262..269) { path: ["b", "spent"] }, direction: Desc }],
  },
}
```

Tree of the meaning, the keys and `total` being `NOT NULL`, the other columns nullable. Each table read gets a number (`t1`...), so that no alias is left to interpret:

```rust
Plan {
  output: [
    Column { name: "name",  type: Text(80),       nullable: true },
    Column { name: "spent", type: Decimal(32, 2), nullable: true },
  ],
  ctes: [
    Cte {
      from: #1, name: "big", used: 1,
      columns: [
        customer_id: Integer        nullable: false,
        spent:       Decimal(32, 2) nullable: false,      // never NULL here
      ],
      plan: Aggregate {
        from: #2,
        keys: [t1.customer_id],
        measures: [Sum { from: #4, arg: t1.total, type: Decimal(32, 2), nullable: false }],
        input: Scan { from: #5, id: t1, table: orders, columns: [customer_id, total] },
      },
    },
  ],
  root: Sort {
    from: #23,
    keys: [Key { expr: t3.spent, direction: Desc, nulls: Last }],
    input: Project {
      from: #0,
      exprs: [t2.name, t3.spent],
      input: SemiJoin {                                   // the EXISTS
        from: #15,
        on: Equal { from: #20, left: t2.country_id, right: t4.id },
        left: LeftJoin {
          from: #9,
          on: Equal { from: #12, left: t2.id, right: t3.customer_id },
          left: Scan { from: #10, id: t2, table: customer, columns: [id, name, country_id] },
          right: CteScan { from: #11, id: t3, cte: "big" },   // its columns can be NULL from here
        },
        right: Filter {
          condition: Equal { from: #22, left: t4.zone, right: "EU", collation: "utf8mb4_0900_ai_ci" },
          input: Scan { from: #18, id: t4, table: country, columns: [id, zone] },
        },
      },
    },
  },
}
```

- **Names are resolved**: `big` is the CTE, `c.country_id` comes from the outer query.
- **NULLs are followed**: `spent` is never NULL in the CTE, and may be after the `LEFT JOIN`.
- **The sort is complete**: MySQL puts the NULLs last in a descending order, PostgreSQL first: `nulls: Last` asks for `ORDER BY b.spent DESC NULLS LAST` there.

## 4. Up to a plan over several sources

```
text → tree of the text → logical plan → optimised plan → execution plan
       (per dialect)      (the meaning)  (reordered)      (who does what, where)
```

The first two describe the question, the last one a way to answer it: several execution plans can be compared for one question. The logical plan is designed once, for the translation and for the federated engine.

The query of section 3.2 over three sources, with invented sizes: `customer` on MySQL (200,000 rows), `orders` on ClickHouse (80 million), `country` in a CSV file (250 rows, 27 of them in the zone `EU`).

Optimised plan, the filter on the country going before the join:

```rust
Sort { keys: [spent Desc, nulls: Last],
  input: LeftJoin { on: t2.id = t3.customer_id, rows: ~60_000,
    left: SemiJoin { on: t2.country_id = t4.id, rows: ~60_000,
      left:  Scan { source: mysql.customer,     rows: 200_000 },
      right: Filter { zone = "EU", rows: 27,
        input: Scan { source: csv.country,      rows: 250 } } },
    right: Aggregate { keys: [customer_id], measures: [Sum(total)],
      input: Scan { source: clickhouse.orders,  rows: 80_000_000 } } } }
```

Execution plan, each step reducing the next one:

```rust
Execution {
  steps: [
    #1 ReadFile { source: csv, filter: zone = "EU", keep: [id] },           // 27 keys
    #2 Query { source: mysql, keys_from: #1,                                // ~60,000 rows
         sql: "SELECT id, name FROM customer WHERE country_id IN (…)" },
    #3 Query { source: clickhouse, keys_from: #2, batches: 5_000,           // at most 60,000 rows
         sql: "SELECT customer_id, SUM(total) FROM orders
               WHERE customer_id IN (…) GROUP BY customer_id" },
  ],
  local: Sort { input: HashLeftJoin { left: #2, right: #3 } },
}
```

What the plan carries for it:

1. the source of each node, or "local";
2. what each source can do (sort, group, read a list of keys), the pendant of the capabilities of the connectors;
3. estimates: rows, distinct values, share of NULLs, indexes;
4. proven properties: unique keys, nullability, order of the rows, which tell the rewrites allowed;
5. common types: in a CSV everything is text, so `country.id` is cast before it is compared with an integer.

The best plan rests on statistics that are often approximate. A plan that adjusts itself while it runs is an idea to keep: after step 2, Prisme knows the real number of customers, and can choose between batches of keys and a whole grouping.

## 5. Moving a filter down

A filter goes down only when the rules prove that the result stays the same; otherwise it stays where it is. The query is then slower, never wrong. The rules work on the nodes of the logical plan, so a CTE, a view or nested subqueries are read alike.

Measured on 2026-12-23 on SQLite 3.50.4 (module `sqlite3` of Python), each query run with its filter in place, then moved too early:

| Filter placed after | Filter in place | Filter moved | Rule |
|---|---|---|---|
| `GROUP BY customer_id`, on `customer_id` | 1 row | the same row | allowed on a key of the group |
| `LEFT JOIN`, `o.total > 100` | 1 row | 3 rows, 2 of them wrong | refused as it is |
| `LEFT JOIN`, `o.id IS NULL` | 1 row | 3 rows, 2 of them wrong | refused |
| `ROW_NUMBER()` kept at 1, on `id` | no row | 2 rows | allowed on the keys of `PARTITION BY` only |
| `LIMIT 2`, on `total` | 1 row | 2 rows | refused |

None of these mistakes gives an error. Two ways to do better than leaving a filter in place:

- **Transform first**: `o.total > 100` removes the rows without an order, so the `LEFT JOIN` is an `INNER JOIN`, and the filter then goes down.
- **Send a wider filter**: `(c.country = 'FR' AND o.total > 100) OR (c.country = 'DE' AND o.total < 50)` cannot be cut in two, but `country IN ('FR', 'DE')` goes to one source, `total > 100 OR total < 50` to the other, and Prisme applies the whole filter again. Same rows in the measure.

What stays hard: some correlated subqueries have no form as a join; the functions of one engine, or whose result varies (`RAND()`), block the move; the order of many joins depends on statistics that can be wrong, which costs time and leaves the result right.

How the rules would be checked:

1. each rule has its conditions written and its tests, traps included;
2. queries drawn at random run with and without the optimisation, on data full of NULLs and duplicates: any difference is a bug;
3. each rule can be turned off alone, to find the one at fault;
4. an `EXPLAIN` shows which filter went where, and why another one stayed (`docs/ideas/EXPLAIN.md`).

## 6. A gradual replacement

A replacement in one go would rewrite first what `sqlparser` does well (the grammar of the queries and of the expressions, for six dialects), for a small immediate gain. The path proposed, for every engine:

1. **A base of Prisme's own**: words, then the structure of the statements (nature, objects touched, limit). It replaces most of the workarounds. `sqlparser` keeps the queries and the expressions.
2. **The queries and the expressions**, engine by engine, when the translation between dialects resumes, as the translation tells which tree is needed.
3. **`sqlparser` leaves**, once the last engine has moved.

The main risk of the first step is a write classified as a read: the old reader and the new one are compared statement by statement. `sqlparser` leaves an engine once these hold for it:

- every form of the reference files is read (`tests/fixtures/`);
- the classification of the reads and the writes is the present one, each difference examined;
- on a corpus run on the real servers, a statement refused for its syntax by the server is refused by the parser, and the other way round;
- texts drawn at random never make it crash.

## 7. Open questions

1. **Start**: is the plan of the gradual replacement written (a roadmap `PARSER.md` in `docs/roadmaps/`), and when does it start?
2. **Unknown syntax**: does a statement the parser does not know stay refused at the run, as today? Proposed: yes, as it guarantees the first aim.
3. **Forms of the trees**: to be tried on window functions, recursive CTEs, nested values, and the statements that write.
4. **Comparison of the texts** between sources: `'EU' = 'eu'` is true on MySQL by default and false on ClickHouse. A single rule is needed, as for the time zone of the dates (`docs/ideas/FEDERATED.md`, section 6) and the NULLs (its section 7).
5. **Speed**: which time of analysis is acceptable at each keystroke, on which size of text?
