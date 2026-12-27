# Performance problems and measures

This document describes the performance problems met in Prisme: what could
be seen, how they were measured, why they appeared and how they were fixed.
It also keeps every measure made to compare options (benchmarks), with their
numbers and the decision they led to. It serves as a guide to measure again.
One chapter per problem or per measure.

## 1. Interface frozen while running: the grid drew every row

Problem met in October 2026 in the result grid.

### 1.1 Symptom

While several queries ran in parallel (Ctrl+Shift+Enter), the result tabs
froze: a click on a tab took several seconds to be taken into account, and the
whole interface seemed blocked until the end of the run.

A first fix (commit `6176cca`) grouped the messages received from the server
to redraw the interface at most once every 100 ms. It changed nothing visible:
it targeted a real but secondary cost, and it was written without measuring.

### 1.2 Measurement

The problem was then measured in a real browser:

- isolated environment: MariaDB 11.3 in Docker, a Prisme and a Vite server on
  other ports and a throwaway data folder, so as not to touch the development
  instance;
- headless Edge, driven by Playwright (`playwright-core`, which uses the
  installed browser);
- scenario: 8 queries in parallel, 4 of 50,000 rows and 4 of 1,250 rows, then
  12 clicks on tabs during the run;
- indicators: delay between the click and the tab shown, browser "long tasks"
  (blocks of more than 50 ms, collected by a `PerformanceObserver`), CPU
  profile (`Profiler` of the Chrome DevTools protocol), number of elements in
  the page.

| Measure | Before | After the 1st fix (`a91fd29`) | After the 2nd fix (`d0534f6`) |
|---|---|---|---|
| Total run time | 118 s | 6 s | 4.5 s |
| Delay of a click on a tab | 6 to 22 s | 0.07 to 0.5 s | 0.04 to 0.18 s |
| Long tasks (count, total) | 65, 110 s | 13, 1.2 s | 2, 0.14 s |
| Longest task | 13.5 s | 131 ms | 78 ms |
| Elements in the page (2 results of 20,000 rows) | 100,400 | 548 | 548 |

The profile before showed 53% of the time in the browser engine (style and
layout computation), 14% in garbage collection, and the rest in rendering the
grid's rows. The number of elements gave the key: the grid of a single tab
contained 20,000 drawn rows, for a result of 20,000 rows.

### 1.3 Main cause: virtual scrolling was bypassed

#### 1.3.1 The principle of virtual scrolling

The result grid (`web/src/components/result/ResultGrid.vue`) shows tens of thousands
of rows while drawing only a few dozen: those visible in its scroll area, plus
a margin. The `@tanstack/vue-virtual` library computes these rows from the
height of the scroll area.

```text
 Expected behaviour (600 px scroll area, 22 px rows)

 ┌───────────────────── scroll area: 600 px ──────────────────┐
 │ row 1,040   ◄── drawn                                      │
 │ row 1,041   ◄── drawn                                      │
 │ …           ◄── ~27 visible rows + 20 of margin            │
 │ row 1,067   ◄── drawn                                      │
 └────────────────────────────────────────────────────────────┘
   rows 1 to 1,019 and 1,088 to 20,000: only an empty space
   of the right height, so that the scroll bar is correct
```

#### 1.3.2 What was happening

The computation assumes that the scroll area has a height **bounded** by its
container. But nothing bounded it: it took the height of its content. For
20,000 rows of 22 pixels, it measured 440,022 pixels. For the library, all
the rows were therefore "visible", and it drew them all.

```text
 Before the fix                              After the fix

 window (900 px)                             window (900 px)
 ┌───────────────────────────┐               ┌───────────────────────────┐
 │ layout: 274 px            │               │ layout: 900 px            │
 │ ┌───────────────────────┐ │               │ ┌───────────────────────┐ │
 │ │ editor, buttons       │ │               │ │ editor, buttons       │ │
 │ │ tabs                  │ │               │ │ tabs                  │ │
 │ │ ┌───────────────────┐ │ │               │ │ ┌───────────────────┐ │ │
 │ │ │ grid              │ │ │               │ │ │ grid: 640 px      │ │ │
 │ │ │ 440,022 px        │ │ │               │ │ │ (remaining space) │ │ │
 │ │ │ = 20,000 rows     │ │ │               │ │ │ ~30 rows          │ │ │
 │ │ │   drawn           │ │ │               │ │ │   drawn           │ │ │
 ┆ ┆ ┆                   ┆ ┆ ┆               │ │ └───────────────────┘ │ │
 ┆ ┆ ┆  (overflows the   ┆ ┆ ┆               │ └───────────────────────┘ │
 ┆ ┆ ┆   page)           ┆ ┆ ┆               └───────────────────────────┘
```

Each batch of rows received then redrew tens of thousands of elements, in each
open tab. The browser spent its time recomputing styles and layout, and no
longer handled clicks.

#### 1.3.3 Why it happened

Three elements combined:

1. **The layout did not fill the window.** The `NLayout` component of
   Naive UI, used for the overall layout (`web/src/App.vue`), takes the height
   of its content by default, not that of the window. The screen was only 274
   pixels high: there was therefore no "remaining space" to share.
2. **The chain of heights was broken.** For an element to take the remaining
   space without exceeding it, in CSS, each level must be a flexible container
   (`display: flex`) with `flex: 1` and `min-height: 0`. Without
   `min-height: 0`, a flexible element never shrinks below the height of its
   content. The result tabs (`NTabs`), added for parallel execution,
   introduced more levels in this chain, without these rules.
3. **Nothing reported it.** The interface tests run in jsdom, a simulated
   browser without a layout engine: all heights are 0 there, and an unbounded
   grid costs nothing. The defect only shows with many rows, in a real
   browser. With a query of 1,000 rows (the default limit), it went almost
   unnoticed.

### 1.4 Secondary cause: reactivity on each row

Once the grid was bounded, the profile showed another cost: 11% of the time in
Vue's change tracking (`set`). Received rows were added one by one to a
reactive array, and Vue intercepted each addition, whereas only their count
matters to redraw the grid.

### 1.5 Fixes

| Commit | Fix |
|---|---|
| `a91fd29` | The layout fills the window (`position="absolute"` on `NLayout`). Each level, down to the grid, takes the remaining space without exceeding it (`flex: 1`, `min-height: 0`). **Safeguard**: the grid's scroll area cannot exceed the window's height (`max-height: 100vh`), so that virtual scrolling can no longer be bypassed, even if the chain of heights is broken again. |
| `d0534f6` | Received rows are kept in a plain array (`markRaw`), outside Vue's tracking. Only their count (`rowCount`) is reactive: the grid and the counters read it to redraw. |
| `6176cca` | Kept: the server's messages are applied in batches, every 100 ms, and the duration clock only redraws the dots of the running queries. |

### 1.6 Takeaways

- **A virtualised grid needs a bounded height.** Any new container placed
  between the layout and the grid must extend the `flex: 1` / `min-height: 0`
  chain. The `max-height: 100vh` safeguard limits the damage, but does not
  replace a correct chain.
- **Measure before fixing.** The first fix, made without measuring, treated a
  secondary cost. Measuring in a real browser pointed to the cause in a few
  minutes: the number of elements in the page.
- **Tests in jsdom validate the logic, not the display.** For display
  performance, only a real browser is authoritative.

### 1.7 Measuring again

1. Start the latest MariaDB LTS of the development servers: `docker compose up --detach --wait mariadb-lts` (`docs/guides/DEVELOPER.md`, section "Development servers").
2. Start an isolated Prisme: `cargo run -- --listen 127.0.0.1:8599 --data-dir ./tmp/perf`, then save a connection to `127.0.0.1:3322` in it (user `root` without a password, database `shop`).
3. Start Vite on another port, with a proxy to `127.0.0.1:8599`.
4. With Playwright (`playwright-core`, `msedge` or `chrome` browser already installed): open the interface, choose the connection, type several queries on `seq_1_to_200000` (MariaDB's sequence table), click **Exécuter tout** (Run all), then click on the tabs during the run while measuring the delay, and collect the long tasks with a `PerformanceObserver` of type `longtask`.
5. Most telling indicator: `document.querySelectorAll('.grid-row').length` during the run. It must stay in the order of a few dozen per visible tab, whatever the number of rows received.

## 2. Navigator frozen during the initial load: the catalog was reactive

Problem met in October 2026 in the object navigator.

### 2.1 Symptom

On choosing a connection, the navigator stayed inert: a click on the connected
database did not open it, whereas it should be available right away. The more
databases and tables the server had, the longer the wait.

### 2.2 Measurement

Same isolated environment as for chapter 1 (section 1.7), with a large
catalog: 20 databases of 50 tables, that is 1,000 tables of 15 columns, each
with an index and a foreign key.

The server was not at fault: read directly, the catalog stream delivers the
databases in 48 ms, the objects of the current database in 49 ms, and the
whole catalog (1.7 MB) in 0.5 s.

| Measure, during the initial load | Before | After (`9f8707a`) |
|---|---|---|
| Databases shown | ~3 min, page frozen | 0.5 to 0.6 s |
| Opening a database, "Tables", a table | more than 30 s (measurement given up) | 0.05 to 0.16 s |
| Whole catalog shown | ~3 min | 2.6 to 2.9 s |
| Longest blocking task | ~3 min | 0.14 to 0.41 s |

The profile before was unambiguous: 98% of the time in Vue's change tracking,
of which 94% in `traverse`, the function that walks an object in depth for a
"deep" watch.

### 2.3 Cause

```text
 Before: each message received starts a walk of the whole catalog

 message 1 (databases)      ──► walk of       20 objects
 message 2 (db00 objects)   ──► walk of      ~70 objects
 …
 message 20 (db19 details)  ──► walk of  ~40,000 objects
 …                              (and each message adds more)
```

The catalog (databases, tables, columns, indexes, foreign keys) was a Vue
reactive object, filled as the server's messages came. Vue tracked each of its
tens of thousands of objects. A deep watch of the store (probably that of the
Vue and Pinia devtools, active with `npm run dev`) walked it entirely on each
message: the work grew with the catalog, and the browser no longer handled
clicks.

The defect did not show on a test database of a few tables: a catalog of real
size is needed for it to appear.

### 2.4 Fix

The principle is the same as for the grid's rows (section 1.5):

- the catalog is a plain object (`markRaw`), outside Vue's tracking;
- only a revision number per connection is reactive. It increases at most
  every 100 ms during reception, then at the end;
- the navigator reads the catalog through `catalogOf()`, which also reads this
  number: the tree is rebuilt on each revision.

### 2.5 Takeaways

- **A large data structure received from the server stays outside Vue's
  reactivity.** Only a light signal (a counter, a revision) tells the
  interface that it changed.
- **Test with a realistic volume.** A catalog of a few tables reveals nothing.
- **Remaining limit**: the whole tree is rebuilt on each revision (0.4 s at
  most over 1,000 tables). With many sources and tables, only the modified
  databases will have to be rebuilt (question 26 of `docs/ideas/QUESTIONS.md`).

### 2.6 Measuring again

As in section 1.7, with a large catalog generated by a script (`CREATE
DATABASE` and `CREATE TABLE` in a loop) then loaded through
`docker exec -i … mariadb < catalog.sql`. Scenario: choose the connection,
measure the delay before the databases show, then open the current database,
its "Tables" folder and a table during the load. Wait for the end of a node's
opening animation (about 0.5 s) before clicking one of its children: a click
during the animation is ignored by the tree.

## 3. Sorted result: the view was sorted again on each batch

### 3.1 Symptom

With a sort active while a large result is received, the interface froze
during the reception. A result of 50 000 rows, sorted on a text column, took
about 15 s of main thread in total, spread over the batches.

### 3.2 Measurement

The functions of `resultGrid.ts` run on 50 000 rows, in a test in the
project, with a 4-column result (identifier, text, decimal number, date
with some `NULL`), the rows arriving by batches of 500 in one array that
grows, as the store does with `push`. Without a sort, the whole view takes
under 1 ms per computation. With the sort, the view is recomputed on each
batch:

| Scenario (50 000 rows, 100 batches)     | Time  |
|-----------------------------------------|-------|
| Full sort on each batch (before)        | 15.4 s |
| Incremental view (after)                | 1.5 s  |

A single sort of 50 000 text values takes about 0.2 s.

### 3.3 Cause

`ResultGrid.vue` computed its view with `visibleRows` on the whole array,
each time `rowCount` changed, that is on each batch. The sort is O(n log n)
collator comparisons, so the total cost grew with the square of the number of
batches.

### 3.4 Fix

The view is kept from one computation to the next (`updateView`, with its
`ViewMemory`). Each update filters and sorts only the rows received since,
then merges them into the view already sorted. The merge keeps the server's
order for equal values, as the full sort does. A new array, a new filter or
a new sort starts again from the first row.

### 3.5 Takeaways

- **Measure with the real data flow.** A benchmark that copies the array on
  each batch resets the memory each time and measures the wrong path: the
  fix was first measured that way and looked slower.
- **A memoised value that changes in place must return a new array**, or Vue
  does not see the change and the virtual list keeps its old length.
- **Remaining cost**: 1.5 s over 50 000 rows, spread over the reception
  (about 15 ms per batch of 500 rows). The comparisons of the merge are the
  largest part.

## 4. Long single-line SQL: beautifying was quadratic

### 4.1 Symptom

The beautifier, and the analysis that runs after each pause of the typing,
slowed down sharply on a query written on one line, such as an `INSERT` with
thousands of rows. A 16 KB query took 5 s to beautify, a 138 KB one 203 s.

### 4.2 Measurement

A temporary integration test of `prisme-dialects` calls `beautify_with` on
`INSERT INTO t (a, b, c, d) VALUES (…), (…)` of growing sizes, all on one
line (4 values per row, about 9 tokens per row):

| Size (rows)      | Before   | After   |
|------------------|----------|---------|
| 500 (16 KB)      | 5.0 s    | 0.3 s   |
| 2 000 (67 KB)    | 54.5 s   | 1.2 s   |
| 4 000 (138 KB)   | 202.8 s  | 1.8 s   |
| 16 000 (582 KB)  | not run  | 8.7 s   |

### 4.3 Cause

Each token position given by `sqlparser` (line and column) was converted into
a byte offset by `byte_offset`, which scanned the text from the start of its
line, character by character, and counted the lines before it. On one long
line, each conversion costs the length of the line, and the conversions
of all the tokens make the total quadratic in the length of the query.

### 4.4 Fix

`OffsetIndex` (module `offsets.rs`) is built once per text, in one pass: the
byte offset of each character, and the index of the first character of each
line. A conversion is then a lookup. The five modules that converted positions
(`alias`, `analysis`, `beautify`, `functions`, `layout`, and `limit` for the
insertion point of a `LIMIT`) build the index once, before their loops.

### 4.5 Takeaways

- **A conversion done per token must not scan the text.** Build the index
  once, then look up.
- **Long single-line texts are a case of their own**: a scan per line hides
  behind the usual short lines of a query.
- **Remaining cost**: about 1.8 s for 138 KB, still growing a little faster
  than linearly. Section 4.6 covers the two scans on the list of tokens that
  were fixed after this one; the remaining growth is not explained yet.

### 4.6 Two scans on the list of tokens

Two functions searched the list of tokens for each alias (`preceded_by_as`,
module `alias`) and for each function (the token of each function start,
module `functions`): a scan of the whole list for each of them. Both now use a
table of the tokens by position, built once.

Measured with `SELECT` lists of growing size, each column
written with an alias (`c1 a1, …`) or inside a function (`upper(c1), …`),
on one line:

| Columns | Aliases: before | Aliases: after | Functions: before | Functions: after |
|---------|-----------------|----------------|-------------------|------------------|
| 2 000   | 1.07 s          | 0.41 s         | 0.78 s            | 0.46 s           |
| 4 000   | 1.56 s          | 1.27 s         | 1.35 s            | 1.64 s (noise)   |

The gain is clear at 2 000 columns and within the noise at 4 000: the time of
the other passes dominates there, and it is not explained yet.

## 5. Resumed result: the view was computed in one go

### 5.1 Symptom

When a query session resumes after a reconnection, its rows come back at once.
The grid then computed its whole view in one call: with a sort active, a sort
of 50 000 rows (0.2 s), which froze the interface for the duration.

### 5.2 Measurement

On 50 000 rows sorted on a text column, a single call of `updateView` takes
about 0.2 s. Computed by chunks of 2 000 rows, one per frame (25 frames), the
longest frame takes 41 ms and the total is 0.55 s: the merge of each chunk
compares the rows already sorted, which grows with the result.

### 5.3 Cause

The view was a `computed` over the whole array of rows, so Vue ran it in the
frame that changed the rows, without a break.

### 5.4 Fix

`updateView` takes a `chunk` argument: a call examines at most that many rows.
The grid (`ResultGrid.vue`) computes its view with `refreshView`: the first
chunk at once, then one chunk per animation frame, until every row is in the
view. A newer computation stops the previous one. A small result is still
computed at once, in its first chunk. Without a user filter nor a sort, the
whole view is computed at once: examining a row then costs only its addition
to the view, while each chunk costs an update of the grid and a drawing,
several per batch during the reception of a large result.

### 5.5 Takeaways

- **A computation that can grow with the data must be split by frames** when
  it can take longer than a frame. Splitting it costs a little more in total.
- **The merge of a chunk is linear in the rows already sorted**: a much
  larger result would need a different split, or a worker.

## 6. Keyword lookups allocated for each entry

### 6.1 Symptom

Beautifying a multi-line `INSERT` of 4 000 rows (146 KB) took 3.2 s, and its
analysis took 1.0 s. The time grew linearly with the query, but with a large
constant factor.

### 6.2 Measurement

On the same query, measured with a temporary test of `prisme-dialects`:
analysis 0.97 s → 0.67 s, beautifying 3.17 s → 1.19 s.

### 6.3 Cause

Each keyword check (`is_keyword`, `is_known_in_version`,
`is_structural_keyword`) compared the word with every entry of the dialect's
keyword file, and each comparison built the entry's name again, in capitals,
in a new `String`. Several checks run for each token, in several passes.

### 6.4 Fix

`Entry::name` returns the name as written in the file, and the comparisons
ignore its case (`eq_ignore_ascii_case`): no allocation. The list of keywords
for the editor (`keywords()`) still returns its names in capitals.

### 6.5 Takeaways

- **A helper called per token must not allocate.** Check the cost of the
  helpers of a hot loop before the loop.
- **A lookup in a list of several hundred entries per token is still linear.**
  A map built once would remove it; not done here, as the gain is already
  measured on the allocations.

## 7. Identifiers by visitor, keywords by index

### 7.1 Measurement

On a multi-line `INSERT` of 4 000 rows (146 KB), measured with a temporary
test of `prisme-dialects`:

| Step                          | Before | After  |
|-------------------------------|--------|--------|
| Analysis of the text          | 0.67 s | 0.21 s |
| Beautifying                   | 1.19 s | 0.82 s |

### 7.2 Identifiers: visitor instead of the JSON of the tree

The analysis found the position of each identifier by serialising the whole
syntax tree to JSON, then looking for the objects that had the shape of an
identifier. The serialisation took 0.18 s on this query, and the shape test
could match any other node of the same form. The visitor of `sqlparser`
(`pre_visit_ident`) reaches each identifier directly. A test compared the two
methods on eight queries (joins, CTEs, subqueries, `UPDATE`, `INSERT`,
`CREATE`, quoted names): the same positions. The `serde_json` dependency and
the `serde` option of `sqlparser` are removed from `prisme-dialects`.

### 7.3 Keywords: index instead of a walk

Each keyword check walked the list of the dialect's words, several hundred
entries. The words are now indexed once by their name in capitals, and the
values in a set. A lookup is a hash, and the words are compared without
allocating.

### 7.4 Takeaways

- **Prefer the visitor of a parser to the shape of a serialised tree**: the
  visitor says what a node is, the shape only suggests it.
- **A table of words read once is the normal form of a keyword list**: a
  scan per token only makes sense for a handful of words.

## 8. Navigator without virtual scrolling: a trial measured

Trial made in October 2026 on the object navigator, without a commit: should
the tree keep its virtual scrolling?

### 8.1 Question

The navigator draws only its visible lines (`TreeVirtualizer` of Reka UI).
The lines pinned at the top while the tree scrolls (`stickyRows.ts`) are
therefore computed from the scroll position, then drawn a second time in a
layer above the tree. Without virtual scrolling, a nested tree, where each
open node is a section holding its line and its children, gets the same
behaviour from CSS alone: each line is `position: sticky` at
`calc((var(--level) - 1) * var(--row-height))`, and a sticky element never
leaves its containing block, so the line stays at the top while its section
scrolls. The code of `stickyRows.ts`, the second layer and their tests would
go. Reka UI allows it: `TreeItem` only needs its value and its level, and the
keyboard navigation reads the lines in the order of the page.

### 8.2 Measurement

- MariaDB 11.8.9 in Docker: 10 databases of 3,000 tables of 100 columns, that
  is 30,000 tables and 3 million columns.
- Prisme v0.7.0 built in release, on another port and a throwaway data folder.
- Headless Chrome, window of 1,600 × 1,000, driven over the DevTools protocol;
  long tasks collected by a `PerformanceObserver` of type `longtask`.
- Two variants of the same build: the current tree (virtual), and a nested
  prototype without virtual scrolling, its lines sticky in CSS.
- Scenario: open the source, then `perf00`, its "Tables (3000)" folder, the
  table `t0000` and its "Colonnes (100)" folder, during the reception of the
  catalog then once it is complete; last, open the "Tables" folders of nine
  databases (27,000 lines).

| Measure | Virtual | Nested |
|---|---|---|
| Opening "Tables (3000)" during the reception | 0.14 s | 6.2 s |
| Opening `t0000` during the reception | 3.0 s (waiting for its details) | 20.6 s |
| Longest blocking task during the reception | 4.7 s | 12.8 s |
| Opening "Tables (3000)", catalog complete | 0.07 s | 1.9 s |
| Opening a table, then its columns (3,000 lines open) | 0.08 s, 0.06 s | 2.6 s, 2.4 s |
| Opening the ninth "Tables" folder (24,000 lines open) | under 0.1 s | 431 s |
| Elements in the page, 27,000 lines open | 6,600 | 466,000 |
| Duration of a frame while scrolling, 27,000 lines (median) | 67 ms | 513 ms |
| JavaScript memory used | 1.3 GB | 2.0 GB |

Headless Chrome draws in software: even the virtual tree stays above 40 ms per
frame. The durations of frames are only compared between the two variants.

### 8.3 Cause

Without virtual scrolling, each open line is a `TreeItem` of Reka UI, with its
focus management and its entry in the collection: about 0.6 ms per line on
mounting. The cost also grows faster than the number of lines: each
`TreeItem` computes whether it is open by looking for its key in the list of
the open keys, so an opening costs the number of lines times the number of
open nodes. The prototype added its own share, a context rebuilt on each
opening that redrew every branch; an optimised version would reduce the gap
without closing it.

### 8.4 Decision

The navigator keeps its virtual scrolling, and the pinned lines stay computed
by `stickyRows.ts`. Sticky lines in CSS need a nested tree, which a virtual
list, flat by nature, cannot give.

### 8.5 Takeaways

- **A tree whose lines come from the catalog keeps a virtual scrolling**: a
  single database can open thousands of lines.
- **The catalog itself weighs at this volume**, virtual scrolling or not:
  279 MB of JSON, received in 27 to 63 s, about 1.4 GB of memory, and blocking
  tasks of 4.7 to 10 s during the reception (question 26 of
  `docs/ideas/QUESTIONS.md`).

### 8.6 Measuring again

1. Generate the catalog: one SQL file per database, `CREATE TABLE tNNNN (id
   INT NOT NULL PRIMARY KEY, c001 …, c099 …)` with types in rotation (`INT`,
   `VARCHAR(50)`, `DECIMAL(12,2)`, `DATETIME`).
2. Load it into the latest MariaDB LTS of the development servers
   (`docker compose up --detach --wait mariadb-lts`, port 3322;
   `docs/guides/DEVELOPER.md`, section "Development servers"): first
   `SET GLOBAL innodb_flush_log_at_trx_commit = 0, innodb_file_per_table = OFF, table_definition_cache = 40000, table_open_cache = 40000`,
   then the ten files in parallel
   (`docker exec -i prisme-mariadb-lts mariadb < perfNN.sql`): about 15
   minutes. Once measured, create the server again, with its demo databases
   only (`docker compose rm --stop --force --volumes mariadb-lts`, then
   `docker compose up --detach --wait mariadb-lts`).
3. Start Prisme in release on a throwaway data folder (`--listen`,
   `--data-dir`), and save the connection through `POST /api/connections`.
4. Start Chrome headless with `--window-size=1600,1000`: the interface folds
   the navigator in a narrow window and keeps it folded (in `localStorage`,
   `prisme.navigator.open`, at the time of the measure; now in the display
   of the editor, `editors.display`). Check the height of the tree
   (`[role=tree]`) before measuring.
5. Time each click until the expected line is in the page, then one frame.
   In the virtual tree, the number of lines in the page does not grow when a
   folder opens: wait for a given line, or read the long tasks.

## 9. Engine of the Pivoteur: native, WebAssembly, JavaScript

Benchmark of 2026-10-31, before the specification of the Pivoteur (the local
pivot table under the result grid, `docs/roadmaps/PIVOTER.md`).

### 9.1 Question

The Pivoteur groups and aggregates a result already received. Where, and in
what, should its engine run (point A1 of the specification): in the server,
in Rust, or in the page, in Rust compiled to WebAssembly or in TypeScript,
both run by V8?

### 9.2 Measurement

- `node bench/pivot/run.mjs [rows]` (`docs/guides/DEVELOPER.md`, section "Engine of
  the Pivoteur"): three sides, in processes of their own, on the same rows.
- Intel Core Ultra 7 155H (22 logical cores), 33.8 GB, Windows 11, Node
  26.7.0, Rust 1.99.1.
- Rows generated alike on every side (Mulberry32, seed 42), as text cells,
  the way they arrive: `pays` (10 values), `region` (50), `categorie` (20),
  `produit` (1,000), `canal` (4), `d` (datetime, 2024 to 2026), `qte`
  (integer, 5 % of NULL), `montant` (decimal with 2 digits), `remise`
  (float), `client` (100,000).
- Pivot: columns `YEAR(d)`, `MONTH(d)`; rows on 4 levels, in two profiles,
  "high" (`pays`, `region`, `categorie`, `produit`) and "low" (`canal` in place
  of `produit`); all the subtotals and totals, that is 15 grouping sets;
  12 measures (`COUNT(*)`, `COUNT(qte)`, `SUM(qte)`, `SUM(montant)`,
  `AVG(montant)`, `AVG(remise)`, `MIN` and `MAX` of `montant`, `d` and
  `client`).
- Preparation once per result (dictionaries of the texts, exact numbers
  scaled to integers), first pass measured; pivot, best of 3 passes. The
  WebAssembly side measures apart the copy of the cells into the memory of
  the module. Every side gives the same pivot (groups, sizes of the grouping
  sets, checksums of the states, grand total).

10 million rows:

| Step | Native, one thread | Native, all threads | WebAssembly | JavaScript |
|---|---|---|---|---|
| Copy of the cells into the module | | | 11.3 s | |
| Preparation | 15.0 s | 6.1 s | 8.0 s | 41.9 s |
| Pivot "high" (2,035,319 groups) | 5.2 s | 2.3 s | 4.9 s | 33.3 s |
| Pivot "low" (202,440 groups) | 1.6 s | 0.95 s | 1.8 s | 9.4 s |
| Peak memory | 7.25 GB | | 3.47 GB, module 1.13 GB | 4.02 GB |
| JSON of the whole pivot, "high" / "low" | 304 MB in 4.1 s / 31 MB in 0.35 s | | | |

1 million rows:

| Step | Native, one thread | Native, all threads | WebAssembly | JavaScript |
|---|---|---|---|---|
| Copy of the cells into the module | | | 0.63 s | |
| Preparation | 1.15 s | 0.47 s | 0.60 s | 1.25 s |
| Pivot "high" (1,009,005 groups) | 0.39 s | 0.21 s | 0.46 s | 1.73 s |
| Pivot "low" (202,290 groups) | 0.22 s | 0.11 s | 0.22 s | 0.58 s |
| Peak memory | 1.27 GB | | 0.64 GB, module 0.23 GB | 0.86 GB |
| JSON of the whole pivot, "high" / "low" | 144 MB in 1.6 s / 30 MB in 0.38 s | | | |

Memory: private bytes for the native side, resident set for the others. The
rows as JavaScript strings take 2.05 GB of V8 heap at 10 million rows
(0.23 GB at 1 million); the typed columns of the module, 0.92 GB (0.09 GB).
The memory of a WebAssembly module never shrinks. Timings vary up to 40 %
from one run to the next on this laptop: the sides are compared within the
same run.

### 9.3 Analysis

- **WebAssembly on one thread runs as fast as native on one thread** for
  the pivot (4.9 s against 5.2 s at 10 million rows), and prepares faster
  (8.0 s against 15.0 s): it reads each column from contiguous bytes, where
  the native side reads its cells row by row, one string allocated per cell.
- **JavaScript is 4 to 7 times slower than WebAssembly** on the pivot, and 5
  times on the preparation at 10 million rows.
- **Native on all threads halves the time of one thread**, but its pivot
  must then reach the page: 304 MB of JSON for "high" at 10 million rows,
  4.1 s to write alone, or windows of the visible lines asked as the user
  scrolls.
- **The copy of the cells into the module costs about as much as the
  preparation** (11.3 s at 10 million rows). A first version took 1.85 s at
  1 million rows: a first pass summed the lengths of the cells (0.42 s), on
  top of the reading of the cells themselves (0.42 s for 10 columns). The
  size reserved is now estimated from the first block, then grows if needed:
  0.63 s. SIMD (`simd128`) gave no measurable gain at 1 million rows, and is
  not enabled.

### 9.4 Decision

Engine in Rust compiled to WebAssembly, run in a Worker of the page, on the
rows the page already holds (2026-10-31). Prisme runs locally, so an engine
in the server spares no network; a server and a client of Prisme are
expected in the long run, the client doing this work. The engine stays a
crate independent of its target (native and `wasm32`), as in `bench/pivot`
(`engine/` shared by `native/` and `wasm/`).

### 9.5 Takeaways

- **The layout of the data weighs as much as the language**: columns of
  contiguous bytes beat cells allocated one by one.
- **WebAssembly runs on one thread** here: the parallelism of the native
  side is lost (2.3 s against 4.9 s for "high" at 10 million rows).
- **The copy of the cells is the remaining cost**: it goes once the rows
  reach the memory of the module directly (single store of the results,
  `docs/ideas/QUESTIONS.md`, section 2).

### 9.6 Measuring again

`node bench/pivot/run.mjs` (10 million rows, several minutes, up to 8 GB of
memory) or `node bench/pivot/run.mjs 1000000`, from the root of the
repository. The command builds the Rust sides, adds the WebAssembly target
of the toolchain when missing, checks the pivots, prints the table and
writes the results to `target/pivot-bench/results-<rows>.json`.

## 10. Saved results: their save and their reading again

Benchmark of 2026-10-31, on the real server; measured again on 2026-11-04,
with the rows saved in chunks (section 10.7).

### 10.1 Question

The rows of a result exist in three places: in the page (every result tab of
every open editor; the editors stay mounted, so coming back to a tab reads
nothing again); in the memory of the server, for the last batch of each
editor (`recorder.rs`); in the internal database, for every tab, as one JSON
value (`rows` of `result_tabs`). The page reads them again on opening, on a
reload and on a reconnection: all the tabs of the editor, with all their
rows, in one answer (`GET /api/editors/{id}/results`). What do the save and
this reading cost, for large results?

### 10.2 Measurement

- `node bench/reload/run.mjs [rows...]` (`docs/guides/DEVELOPER.md`, section "Saved
  results"): Prisme v0.8.0 built in release, on a throwaway data folder;
  MariaDB 12.3.3 of the development servers (port 3322); a query of N rows
  of 10 columns like those of chapter 9 (`seq_1_to_N` of the sequence
  engine), with its own `LIMIT`; client under Node, over the WebSocket of
  the session.
- Same machine as chapter 9.

| Step | 100,000 rows | 1,000,000 rows | 10,000,000 rows |
|---|---|---|---|
| JSON of the rows | 10.4 MB | 104 MB | about 1.04 GB |
| Rows received (last batch) | 0.43 s | 8.3 s | 68 to 72 s |
| Save, before `done` | 0.36 s | 3.3 s | fails after 37 to 46 s |
| Reading again: answer of the server | 0.26 s | 3.0 s | empty tab |
| Reading again: download | 0.05 s | 0.55 s | |
| Reading again: parsing by the client | 0.18 s | 2.5 s | |
| Peak memory of the server | | 1.3 GB | 10.8 GB |

The answer of the server includes the reading of the internal database, the
parsing of the JSON and its writing again. The 10 million rows were measured
twice.

### 10.3 Causes

- **The save fails beyond 1,000,000,000 bytes**: SQLite caps a value at this
  size (`SQLITE_MAX_LENGTH`, "string or blob too big"). The recorder only
  logs a warning ("result not saved"); the tab keeps no rows, and the
  result is gone at the next opening of Prisme.
- **Even saved, it could not be read again in one answer**: 1.04 GB exceeds
  the maximum length of a string in V8, 536,870,888 characters
  (`buffer.constants.MAX_STRING_LENGTH` under Node 26).
- **The memory of the server** holds the rows of the last batch, their copy
  for the save, then their JSON: 10.8 GB at 10 million rows.
- **The save delays `done`**: the server ends it before announcing the end
  of the query, so the interface shows the query as running 3.3 s longer
  per million rows.

### 10.4 Decision

Question 32 of `docs/ideas/QUESTIONS.md`, first left for later, settled on
2026-11-04 after a query of several million rows stopped Prisme (ticket
[#31](https://github.com/sfaut/prisme/issues/31)): the rows are saved in
chunks as they arrive, and read again chunk by chunk (section 10.7). For the
Pivoteur, the engine runs in the page on the rows it holds (chapter 9):
nothing to read again as long as the page is open.

### 10.5 Takeaways

- **Reading a saved tab again costs about 6 s per million rows** of this
  shape (3.0 + 0.55 + 2.5 s), at each opening of Prisme, for each large tab
  of the open editors.
- **A failed save must not stay silent**: the user learns it only at the
  next opening, when the tab comes back empty.

### 10.6 Measuring again

The development servers started (`docker compose up --detach --wait`) and
the interface built (`npm run build` in `web/`), from the root of the
repository: `node bench/reload/run.mjs` (1 then 10 million rows, several
minutes) or `node bench/reload/run.mjs 100000`. The results go to
`target/reload-bench/results.json`, with the log of each server
(`server-<rows>.log`).

### 10.7 Rows saved in chunks

On 2026-11-04, a query of several million rows stopped Prisme: "memory
allocation of 1073741824 bytes failed". `serde_json` writes into a buffer of
128 bytes that it doubles when full: a JSON of more than 512 MiB, about 5
million rows of this shape, asks for 1 GiB at once, and Rust stops the
process when the system refuses it. Three paths built the JSON of all the
rows of a result in one block: the save of the tab, the answer that read the
tabs again, and the message of the last batch sent to a WebSocket that
reattaches.

The rows now go to the internal database in chunks of 10,000 rows (about
1 MB of JSON for this shape), or 8 MB of messages for wide rows, written as
they arrive (table `result_chunks`, `crates/server/src/recorder.rs`). The
page reads the list of the tabs, then their chunks one by one; a WebSocket
that reattaches receives the rows in `resumed_rows` messages, a chunk each.
The server keeps in memory only the chunk being filled and the one being
written.

Measured with Prisme v0.9.0 and its chunks, built in release, otherwise as
in section 10.2:

| Step | 100,000 rows | 1,000,000 rows | 10,000,000 rows |
|---|---|---|---|
| Chunks | 10 | 100 | 1,000 |
| Rows received (last batch) | 0.68 s | 8.0 s | 82 s |
| End of the save, before `done` | 0.06 s | 0.09 s | 0.09 s |
| Reading again: list of the tabs | 0.02 s | 0.01 s | 0.02 s |
| Reading again: download of the chunks | 0.22 s | 1.8 s | 14.1 s |
| Reading again: parsing by the client | 0.40 s | 2.4 s | 29.0 s |
| Reattaching: last batch and its rows | 0.37 s | 3.2 s | 31 s |
| Peak memory of the server | 0.04 GB | 0.05 GB | 0.06 GB |

The 10 million rows are saved (1.04 GB of chunks, the largest of 1.04 MB)
and read again whole. The download of the chunks includes the answer of the
server, one request after the other.

**A chunk written while the next one fills.** A first version waited for
each write before relaying the next message. Inserting a chunk of 1 MB into
the internal database (WAL, `synchronous` at FULL, its default) takes 32 ms
on average on this machine, with peaks beyond 75 ms when the WAL is
checkpointed; at NORMAL, 23 ms, with the same peaks (200 inserts measured
with Python's `sqlite3`, SQLite 3.50.4). Each chunk then held the relay
back, and the rows of the target server waited in the channel behind it.
The chunk is now written in a task of its own, one at a time: the relay
waits only if the previous chunk is still being written when the next one is
full. Rows received, in seconds:

| Prisme | 1,000,000 rows | 10,000,000 rows |
|---|---|---|
| Write awaited, with `--verbose` | 8.6 | 89.6 |
| Write awaited, without `--verbose` | 9.3 | 85.7 |
| Write in a task, with `--verbose` | 8.0 | 82.4 |
| Write in a task, without `--verbose` | 8.2 | 72.2 |

With `--verbose`, the console saves each line of the log in the internal
database (`debug_log`), 20,000 lines "sent rows" for 10 million rows, under
the same lock as the chunks: the benchmark, which reads the times of the
server from this log, then slows the reception it measures. Without it, the
reception of 10 million rows takes as long as before the chunks (68 to 72 s,
section 10.2). Each figure comes from a single run.

Takeaways:

- **A value written in one block grows with the data**: beyond a few
  hundred megabytes, its buffer alone can stop the process. A result is
  written and read in pieces of a fixed size, whatever its size.
- **A write on the path of the messages delays them all**: it goes to a task
  of its own, and the path waits only when the writes fall behind.
- **A benchmark that reads the log of the server pays for that log**:
  `--verbose` slows the reception by about 15 % at 10 million rows.

## 11. Reception of a result, and a store of the rows in a Worker

Benchmark of 2026-10-31, on the real server and in Chrome, before the
specification of the single store of the results (`docs/ideas/QUESTIONS.md`,
section 2).

### 11.1 Question

Where does the time of the reception of a large result go: database, server,
transport, page? And can a Worker that holds the rows answer the grid fast
enough, when it asks for the rows it shows?

### 11.2 Measurement

- `node bench/store/run.mjs [rows...]` (`docs/guides/DEVELOPER.md`, section "Store of
  the results"): Prisme v0.8.0 built in release, on a throwaway data folder;
  MariaDB 12.3.3 of the development servers; Chrome 156 without a window,
  1,600 × 1,000, driven over the DevTools protocol; same machine as
  chapter 9.
- The query of chapter 10 (10 columns, 104 MB of JSON per million rows), run
  five times: by the client of MariaDB in its container, the rows thrown away
  (database alone); in the interface of Prisme, run by Ctrl+Enter once the
  interface is quiet; in a page that recognises the messages of rows by their
  start and throws them away (server and transport); in a page that handles
  them as `querySession.ts` does, without the interface; in a Worker that
  keeps them in columns (UTF-8 bytes, offsets, validities, the layout of
  `bench/pivot/js/transfer.mjs`), while the page asks it, at each frame, for
  a window of rows at a random place.
- Processor time of Prisme sampled every 100 ms, that of MariaDB read before
  and after; main thread of the page by `Performance.getMetrics`, long tasks
  by a `PerformanceObserver`; memory of the page after a garbage collection.
- `node bench/store/trace.mjs` traces the interface during the same reception
  (200,000 rows): own time of each kind of event of the main thread.

1 million rows:

| Step | Interface | Page, rows thrown away | Page, rows handled as the interface | Worker, store in columns |
|---|---|---|---|---|
| Last rows received | 33.2 s | 6.6 s | 7.5 s | 7.7 s |
| `done` received | 37.7 s | 10.3 s | 11.4 s | 11.7 s |
| Processor of Prisme, rows / save | 10.6 / 4.0 s | 9.4 / 3.3 s | 10.5 / 3.7 s | 11.2 / 3.7 s |
| Processor of MariaDB | 6.0 s | 5.0 s | 7.4 s | 5.6 s |
| Handling of the messages | | 0.07 s | 4.4 s | 2.8 s parsing, 1.3 s store |
| Main thread busy | 34.0 s, scripts 5.1 s, layout 2.0 s | | | |
| Long tasks: number, longest | 147, 0.17 s | none | 2, 0.10 s | none |
| Memory of the page, before / after | 10 / 164 MB | 1 / 1 MB | 1 / 139 MB | 1 / 1 MB |
| Store in columns, used / reserved | | | | 122 / 161 MB |

The database alone runs the query in 3.6 s, with 3.5 s of processor. A first
run gave 36.6 s for the interface and 6.9 to 7.5 s for the other steps.

Windows of visible rows asked to the Worker (1 million rows, 1,002 frames):

| Windows | Number | Median | 95th percentile | 99th percentile | Longest |
|---|---|---|---|---|---|
| 50 rows, during the reception | 429 | 2.0 ms | 9.7 ms | 16.1 ms | 20.1 ms |
| 50 rows, Worker idle | 391 | 0.6 ms | 1.2 ms | 1.5 ms | 22.1 ms |
| 1,000 rows, Worker idle | 168 | 3.0 ms | 7.3 ms | 10.8 ms | 10.8 ms |

Main thread of the interface while it receives 200,000 rows (last rows after
5.4 s, main thread busy 5.8 s):

| Work | Events | Own time | Share |
|---|---|---|---|
| Microtasks (updates of Vue) | 157 | 1.45 s | 25 % |
| Layers (`Layerize`) | 181 | 1.06 s | 18 % |
| Scripts called by the page (messages, timers) | 1,361 | 0.95 s | 16 % |
| Painting | 535 | 0.68 s | 12 % |
| Layout | 246 | 0.42 s | 7 % |
| Running of the tasks | 2,126 | 0.31 s | 5 % |
| Styles, pre-painting, commit, messages of the browser | | 0.64 s | 12 % |

### 11.3 Analysis

- **The server sets the floor**: 6.6 s per million rows, rows thrown away by
  the page. Through the network of Docker, the thread of MariaDB works 5.0 to
  7.4 s, against 3.5 s when its client runs in the container: it is busy 73 to
  98 % of the reception. Prisme works 9.4 to 11.2 s over the same time, on
  several threads. The share of each in the floor is not told apart here.
- **Parsing in a page does not lengthen the reception**: 4.4 s of main thread
  per million rows, done while the server sends (7.5 s, within the spread of
  the steps, 6.6 to 7.7 s).
- **The interface makes the reception 5 times slower** (33.2 s). Its main
  thread is busy 34 s of the 39.7 s from Ctrl+Enter to the drawing after
  `done`, and Chrome reads the WebSocket only as fast as the page takes its
  messages: the server waits, its processor time is the same as elsewhere,
  spread over 33 s. The page applies a batch every 100 ms, but draws about 30
  frames per second (181 in 5.8 s for 200,000 rows, chapter 12 says why):
  updates of Vue (25 %), drawing (layers, painting, layout, styles: about
  45 %) and handling of the messages (16 %). The interface stays usable
  (longest task 0.17 s), and slows down.
- **The Worker receives at the speed of the server** (7.7 s), parses and
  stores on its own thread (4.2 s), and leaves the main thread without any
  long task. It answers a window of 50 rows in 0.6 ms (median), 2.0 ms during
  the reception, where a window can wait for the batch being stored (20 ms at
  most); 1,000 rows, 3.0 ms. A frame lasts 16.7 ms.
- **Stored as text, the cells save little memory**: 122 MB in columns against
  139 MB as JavaScript rows (164 MB with the interface). The offsets weigh
  40 MB (4 bytes per cell). The typed columns of the Pivoteur take 0.09 GB per
  million rows of its data (chapter 9), but the store must give back the exact
  text of each cell.
- Chrome without a window draws in software (chapter 8): the figures of the
  drawing compare steps measured alike.

### 11.4 Consequences

- The second stage of the single store (the Worker owns the WebSocket of the
  session) takes the reception off the main thread: it no longer waits for
  the interface.
- The cost of each update of the interface during a reception (Vue, drawing)
  remains, with or without the store; it is a lead of its own (chapter 12).
- The layout of the cells in the store (text, dictionary of the repeated
  values, typed values that give back their exact text) is set with the lot 1
  of the Pivoteur.

These points are open in `docs/ideas/QUESTIONS.md` (section 2, single store of the
results).

### 11.5 Takeaways

- **Measure in the real interface**: a page that does the same handling
  without the interface receives 5 times faster, and hides the cost.
- **The slowest reader sets the pace**: the WebSocket of Chrome holds the
  server back as long as the main thread is busy.
- **A store in a Worker answers within a frame**, even while it receives.

### 11.6 Measuring again

The development servers started (`docker compose up --detach --wait`) and
the interface built (`npm run build` in `web/`), from the root of the
repository: `node bench/store/run.mjs` (1 million rows, a few minutes) or
`node bench/store/run.mjs 100000`; `node bench/store/trace.mjs` for the
trace of the interface (200,000 rows). The results go to
`target/store-bench/results-<rows>.json`, the trace to
`target/store-bench/trace-<rows>.json`, which the Performance panel of
DevTools opens.

## 12. Updates of the interface during a reception

Study of 2026-10-31, after chapter 11: where the main thread of the interface
goes while it receives a large result, and what five changes of the interface,
tried as prototypes, give.

### 12.1 Question

The interface receives 1 million rows 4 to 5 times slower than a bare page
that handles them the same way (chapter 11): its main thread is saturated,
and Chrome reads the WebSocket only as fast as the page takes its messages.
Which work of the interface fills the main thread, and how much does each
change save?

### 12.2 Measurement

- `node bench/store/profile.mjs` (`docs/guides/DEVELOPER.md`, section "Store of the
  results"): the interface built without minification, sampled every 200 µs
  from Ctrl+Enter to the drawing after `done`; own time and total time of
  each function. The sampling slows the reception down (31.6 s against 25 to
  40 s without it): the profile gives the shares, not the durations.
- `node bench/store/trace.mjs`: kinds of work of the main thread
  (chapter 11), 200,000 rows.
- `node bench/store/run.mjs --interface`: the database alone and the
  interface, 1 million rows, the query of chapter 10. Each prototype is built
  once, then named by `PRISME_EXECUTABLE`; the builds of a series run in
  turns, three rounds each.
- Same machine, Chrome 156, MariaDB 12.3.3, Prisme v0.8.0 and its prototypes,
  built in release. Over the evening, the database alone took 2.6 to 8.5 s for
  the same query: the machine changes speed from one run to the next, and
  only builds measured in the same round compare.

Profile of the interface as it is, 1 million rows (main thread busy 32.3 s):

| Work | Own time | Share |
|---|---|---|
| Work of the browser outside JavaScript (styles, layout, painting, layers) | 12.3 s | 38 % |
| `getMeasurements` of the virtualizer of TanStack | 7.6 s | 24 % |
| `parseMessage` (`JSON.parse` of the messages) | 3.2 s | 10 % |
| Garbage collection | 1.9 s | 6 % |
| `utf8Length` (bytes of each message) | 0.9 s | 3 % |
| `setStyle` of Vue (styles of the rows drawn) | 0.9 s | 3 % |
| `updateView` (copy of the view) | 0.7 s | 2 % |

The updates of Vue take 13.0 s in all, the virtualizer included, called by
the render of the grid. At 200,000 rows, `getMeasurements` takes 0.40 s: 5
times more rows, 19 times more time. The page has 10 composited layers
during the reception, the grid included.

Prototypes, each one on top of the previous:

- **P1**: the grid places its rows itself: they all have the same height,
  so the first row drawn is the scroll position divided by the height of a
  row, plus 20 rows on each side, in place of the virtualizer of TanStack;
  the view grows in place (`triggerRef`), in place of a copy at each update.
- **P2**: `v-memo` on each row drawn: a row whose source row, columns,
  widths, selection and recognized contents did not change is not patched
  again.
- **P3**: the progress bar of the tab grows by a transform
  (`transform: scaleX()`, drawn by the compositor), in place of a transition
  of its width.
- **P4**: without a filter nor a sort, the view takes all the new rows at
  once, in place of 2,000 rows per frame (chapter 5).
- **P5**: the bytes of each message are counted by `TextEncoder.encodeInto`,
  by pieces of a buffer of 64 kB, in place of a loop over the characters.

Last rows received, 1 million rows, three rounds per series:

| Build | Series 1 | Series 2 | Series 3 | Long tasks |
|---|---|---|---|---|
| Interface as it is | 40.1, 34.7, 31.5 s | 26.2, 39.0, 38.1 s | | 53 to 191 |
| P1 | 26.7, 17.9, 24.4 s | | | 8 to 12 |
| P2 | 23.8, 16.5, 24.1 s | 22.7, 21.6, 23.2 s | | 5 to 14 |
| P3 | | 17.1, 17.9, 19.4 s | 20.0, 19.7, 18.4 s | 7 to 14 |
| P4 | | | 10.4, 12.3, 10.3 s | 4 to 7 |
| P5 | | | 10.2, 10.1, 9.9 s | 5 to 6 |

Whole benchmark of chapter 11 with P5, in one run (database alone 4.8 s):

| Step | Interface (P5) | Page, rows thrown away | Page, rows handled as the interface | Worker, store in columns |
|---|---|---|---|---|
| Last rows received | 10.4 s | 8.0 s | 9.8 s | 11.2 s |
| `done` received | 18.2 s | 13.4 s | 19.5 s | 19.3 s |
| Long tasks: number, longest | 6, 0.13 s | none | 1, 0.14 s | 1, 0.05 s |

Main thread of P3 while it receives 200,000 rows (last rows after 4.2 s,
main thread busy 4.6 s): 129 frames, against 181 for the interface as it is
(chapter 11); scripts 1.03 s, layers 0.73 s, updates of Vue 0.73 s (against
1.45 s), painting 0.51 s, layout 0.37 s.

Profile of P5, 1 million rows (main thread busy 13.1 s): work of the browser
outside JavaScript 5.1 s (39 %), `parseMessage` 4.5 s (34 %), updates of Vue
1.5 s (11 %), garbage collection 0.9 s, `encodeInto` 0.7 s.

### 12.3 Analysis

- **The virtualizer of TanStack costs the rows received so far at each
  update.** When the number of rows changes, `getMeasurements` computes again
  the position of every row (`@tanstack/virtual-core` 3.19.8, same code in
  3.19.9): at 1 million rows, 7.6 s, quadratic in the rows, and its arrays
  feed the garbage collection. The rows of the grid have a fixed height,
  which its own windowing turns into two divisions.
- **The copy of the view is linear at each update too**: 0.7 s.
- **The progress bar of the tab made the page draw at every frame.** Its
  width changes with each batch, every 100 ms, and each change starts a
  transition of 0.3 s: a width is animated by the main thread (styles,
  layout, painting, layers at each frame) during the whole reception. A
  transform is animated by the compositor. P3 saves 3.7 to 5.6 s.
- **Chunks of 2,000 rows multiplied the frames.** At 50,000 rows per second,
  a batch of 100 ms takes three frames of the view, each with an update of
  Vue and a drawing (about 16 ms of drawing per frame at 200,000 rows).
  Without a filter nor a sort, examining a row costs a `push`: P4 saves
  7.4 to 9.6 s. A filter or a sort keeps its chunks (chapter 5).
- **`v-memo` and `encodeInto` save less than the spread of the measures**:
  P2 is faster than P1 in each round, by 1 to 11 %, and P5 than P4, by 2 to
  18 %, while the same build varies by a third from one round to the next.
- **With the five changes, the interface receives at the speed of a bare
  page** (10.4 s against 9.8 s in the same run), and its longest task stays
  under 0.3 s. What remains on the main thread: the work of the browser
  (39 %), the parsing of the messages (34 %) and the updates of Vue (11 %).
- **`done` comes 5 to 10 s after the last rows in every step**: the server
  saves the result before it ends the query (chapter 10).
- The tree of the navigator draws its lines with the same virtualizer
  (`TreeVirtualizer` of Reka UI): not measured here.

### 12.4 Consequences

- P1, P3 and P4 bring the large gains; P2 and P5, small ones. P1 removes
  `@tanstack/vue-virtual` from the dependencies of the interface (Reka UI
  keeps it for its own lists).
- The parsing of the messages leaves the main thread with the second stage
  of the single store, when the Worker owns the WebSocket (chapter 11).
- The save of the result before `done` is a lead of the server, apart.

The changes made are in section 12.5. The save of the result before `done`
stays open in `docs/ideas/QUESTIONS.md` (section 5, question 33).

### 12.5 Changes made

Decision of 2026-10-31: P1, P3 and P4 are made in the interface, then P5
on 2026-11-01. P2 is left out: its gain stays within the spread of the
measures, and `v-memo` would have to list every value a row shows, or leave
a row stale.

- The grid computes the rows to draw itself (`drawnRange` in
  `resultGrid.ts`): two divisions of the scroll position, at a cost that
  does not depend on the number of rows. `@tanstack/vue-virtual` leaves the
  direct dependencies of the interface; Reka UI keeps it for the tree of the
  navigator, whose count changes when a node opens.
- The view grows in place (`updateView`): the grid tells Vue of the change
  (`triggerRef`), and the frame of a download copies the view once
  (`viewFrame`), so that rows received during the download stay out of it.
- The progress bar of the tab grows by `transform: scaleX()`: it gets a
  composited layer of its own.
- Without a user filter nor a sort, the view takes all the new rows at once;
  with one of them, it keeps its chunks of 2,000 rows per frame (chapter 5).
- The bytes of each message are counted by `TextEncoder.encodeInto`, by
  pieces of a buffer of 64 kB (`utf8Length`), in place of a loop over its
  characters in JavaScript.

Each change carries its measure in a comment of the code, and a test that
fails if it is undone:

- `ResultTab.spec.ts`: the bar is scaled, its width untouched;
- `ResultGrid.component.spec.ts`: the whole view at once without a filter,
  by chunks with one; the length of the view follows the rows received into
  the same array;
- `querySession.spec.ts`: a long text measured by pieces, with a surrogate
  pair on each side of the end of a piece in turn;
- `resultGrid.spec.ts`: the view grown in place, a new one for a new array;
  a frame that keeps its rows while the view grows; `drawnRange` (margins,
  last row, view that shrank, a billion rows by two divisions).

A ticket for TanStack is drafted in
`docs/upstream/tanstack-virtual-count-growth.md`. Its script, without a
browser, grows a list by 5,000 items up to 1,000,000: the 200 updates take
1.7 to 3.5 s, the last one 27 to 38 ms (`@tanstack/virtual-core` 3.19.9,
three runs).

Last rows received, 1 million rows, `run.mjs --interface`, the order of the
builds reversed every other round (database alone 3.1 to 5.3 s):

| Build | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Interface before the changes | 37.8 s | 23.5 s | 36.1 s |
| Interface with the changes | 11.8 s | 13.5 s | 9.0 s |

| Measure | Before the changes | With the changes |
|---|---|---|
| `done` received | 28.2 to 47.3 s | 17.0 to 22.4 s |
| Main thread busy | 23.7 to 38.4 s | 9.1 to 12.3 s |
| Long tasks: number | 36 to 181 | 5 to 6 |
| Long tasks: total, longest | 2.6 to 13.3 s, 0.20 to 0.43 s | 0.5 to 0.7 s, 0.20 to 0.26 s |
| Memory of the page after the reception | 164 MB | 155 MB |

Profile with the changes, 1 million rows (last rows after 16.2 s, main
thread busy 16.2 s): work of the browser outside JavaScript 6.2 s (39 %),
`parseMessage` 4.6 s (28 %), updates of Vue 2.1 s (13 %), `utf8Length`
1.7 s (10 %), garbage collection 1.1 s (7 %), `updateView` 0.05 s;
`getMeasurements` is gone.

P5, measured on 2026-11-01 against the build with the other changes, three
rounds, the order of the builds reversed every other round (database alone
3.1 to 7.4 s):

| Build | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Last rows, other changes | 11.5 s | 9.8 s | 10.4 s |
| Last rows, with P5 too | 11.6 s | 10.5 s | 9.6 s |
| Scripts of the page, other changes | 5.27 s | 5.47 s | 5.46 s |
| Scripts of the page, with P5 too | 4.92 s | 4.77 s | 4.99 s |

The last rows stay within the spread of the measures (main thread busy 10.0
to 10.7 s without P5, 9.7 to 10.6 s with it); the scripts of the page run
0.35 to 0.70 s less in each round. Profile with P5, 1 million rows (last
rows after 14.7 s, main thread busy 13.9 s): work of the browser outside
JavaScript 5.6 s (40 %), `parseMessage` 4.6 s (33 %), updates of Vue 1.9 s
(14 %), garbage collection 0.7 s (5 %), `utf8Length` 0.7 s (5 %), of which
`encodeInto` 0.6 s, against 1.7 s for the loop. `parseMessage` is now the
first function of the page.

Checked in Chrome, at 1,400 by 900 pixels then 1,400 by 1,400: on a result
of 5,000 rows, at the top, in the middle, at the bottom, after the window
grew and after a fast scroll by the wheel, every visible row is drawn, with
33 to 65 rows in the page; during the reception of 1 million rows, the bar
of the tab is scaled to 10.7 % after 2.5 s.

Limit seen, the same before and after the changes: Chrome caps the height of
an element at 33,554,428 pixels. At 24 pixels per row (a row of `2rem`, the
root at 75 % of 16 pixels), the grid scrolls down to row 1,398,101 at most:
the rows beyond are received and counted, and cannot be reached by
scrolling.

### 12.6 Takeaways

- **Profile by function before guessing**: the trace of chapter 11 gave
  "updates of Vue" and "layers"; the profile named the virtualizer and the
  progress bar.
- **A dependency can be quadratic in a case it was not tried in**: a list
  that grows while it is shown.
- **An animation of a size draws at every frame**: animate a transform or an
  opacity.
- **On a laptop, compare builds in turns**: the same measure varies by a
  third from one run to the next.
- **A profile of a plain build needs its own styles**: the scoped styles of
  Vue are named after the source of their component, so the styles of
  another build leave a changed component without its styles.

### 12.7 Measuring again

The development servers started (`docker compose up --detach --wait`) and
the interface built (`npm run build` in `web/`), from the root of the
repository: `node bench/store/profile.mjs` for the profile (1 million rows),
`node bench/store/run.mjs --interface` for the reception by the interface
alone. To compare builds, each one copied aside once built, then
`PRISME_EXECUTABLE=<build> node bench/store/run.mjs --interface`, in turns.
The profile goes to `target/store-bench/profile-<rows>.cpuprofile`, which the
Performance panel of DevTools opens.

## 13. Parser of the Pivoteur: sqlparser compiled to WebAssembly

Benchmark of 2026-11-01, step 3 of `docs/roadmaps/PIVOTER.md`.

### 13.1 Question

The Worker of the Pivoteur parses the expressions of its virtual columns and
of its measures, written in its own dialect, in the engine compiled to
WebAssembly (chapter 9). Prisme already parses SQL with `sqlparser`
(`crates/dialects`, version pinned at 0.63.0). How much does `sqlparser` weigh
in a WebAssembly module, and how long does a parse take there?

### 13.2 Measurement

- `node bench/parser/run.mjs` (`docs/guides/DEVELOPER.md`, section "Parser of the
  Pivoteur"): a module holding `sqlparser` 0.63.0 alone, with the features of
  Prisme (`visitor`) and its generic dialect, target `wasm32-unknown-unknown`;
  it parses one expression, and refuses a text with tokens left after it.
- Two Cargo profiles: `release`, the profile of Prisme (Cargo's default), and
  `lto`, the same with `lto = true` and `codegen-units = 1`.
- Each module under Node 26.7.0 (V8), in a process of its own: the first
  `WebAssembly.compile`, the instantiation, the first parse (`SUM(montant)`),
  the first parse in a second module compiled from the same bytes, then each
  expression, best of 5 rounds of 1,000 parses after 1,000 parses of warm-up.
- Same machine as chapter 9: Intel Core Ultra 7 155H (22 logical cores),
  33.8 GB, Windows 11, Rust 1.99.1. Three runs: the sizes are the same in
  each, the times are given as the range of the three.

| Measure | `release` | `lto` |
|---|---|---|
| Module | 4,532.2 kB | 2,386.8 kB |
| gzip, level 9 | 1,100.9 kB | 586.6 kB |
| Brotli, quality 11 | 561.6 kB | 395.7 kB |
| Compilation | 10.1 to 12.6 ms | 6.8 to 8.2 ms |
| Instantiation | 0.5 to 0.6 ms | 0.2 to 0.3 ms |
| First parse | 11.4 to 12.5 ms | 13.4 to 14.7 ms |
| First parse in a module compiled again from the same bytes | 0.14 to 0.42 ms | 0.12 to 0.14 ms |
| Memory of the module after the parses | 3.6 MB | 3.5 MB |

Parse of each expression, in microseconds:

| Expression | Bytes | `release` | `lto` |
|---|---|---|---|
| `SUM(montant)` | 12 | 8.3 to 10.0 | 10.8 to 16.1 |
| `SUM(montant) / NULLIF(SUM(qte), 0)` | 34 | 18.7 to 21.7 | 13.3 to 18.0 |
| `CONCAT(EXTRACT(YEAR FROM d), '-T', QUARTER(d))` | 46 | 17.0 to 20.5 | 13.4 to 16.8 |
| `CASE WHEN qte >= 10 THEN 'gros' WHEN qte > 0 THEN 'petit' ELSE 'aucun' END` | 74 | 16.4 to 19.0 | 13.2 to 14.4 |
| `COUNT(*) FILTER (WHERE canal = 'web')` | 37 | 9.6 to 11.3 | 6.9 to 8.6 |
| `LISTAGG(produit, ', ') WITHIN GROUP (ORDER BY produit)` | 54 | 12.8 to 16.8 | 9.3 to 11.3 |
| `CAST(d AS DATE)` | 15 | 4.9 to 5.7 | 3.3 to 4.2 |
| `c1 + c2 + … + c200` | 1,289 | 265.7 to 595.2 | 264.9 to 283.9 |
| `SUM(montant`, refused | 11 | 4.0 to 13.7 | 4.2 to 6.1 |
| `SUM(montant) montant`, refused | 20 | 4.4 to 16.3 | 5.1 to 6.6 |

The generic dialect accepts every expression of the Pivoteur measured,
`FILTER` and `LISTAGG … WITHIN GROUP` included, and refuses the two wrong
texts.

### 13.3 Analysis

- **A parse takes tens of microseconds**, and grows with the text: 0.27 to
  0.6 ms for a sum of 200 columns. Parsing at each key typed stays far below
  a frame (16.7 ms).
- **The first parse costs 11 to 15 ms**: V8 compiles the functions of a
  module on their first call (`--wasm-lazy-compilation`, on by default). A
  module compiled again from the same bytes in the same process reuses them
  (`--wasm-native-module-cache`, on by default): its first parse takes 0.1 to
  0.4 ms.
- **The optimizations across crates halve the module**: 4.5 MB to 2.4 MB,
  and 1.1 MB to 0.59 MB in gzip, with a compilation shorter by a third. The
  parses differ less between the two profiles than from one run to the next.
- The module reaches the page from the executable of Prisme, on the same
  machine (section 9.4): its size weighs on the executable and on the loading
  of the Worker.

### 13.4 Consequences

- `sqlparser` parses the dialect of the Pivoteur in the Worker, as the
  specification states since step 3.
- The profile of the module of the engine, `lto` or the one of Prisme, is
  chosen with lot 1, once the engine and its parser form one module.

### 13.5 Takeaways

- **The first call of a WebAssembly function pays its compilation**: it is
  measured apart from the others.
- **V8 reuses a module compiled in the same process**: each module is
  measured in a process of its own, for its first parse to start cold.

### 13.6 Measuring again

From the root of the repository: `node bench/parser/run.mjs` (a few minutes
for the first build). The command adds the WebAssembly target of the
toolchain when missing, builds the module in both profiles, checks that each
one accepts the expressions of the Pivoteur and refuses the wrong texts,
prints the table and writes the results to `target/parser-bench/results.json`.

## 14. References of a table: foreign keys of every database

Measure of 2026-11-03, ticket [#29](https://github.com/sfaut/prisme/issues/29).

### 14.1 Question

The folder "Références" of a table in the navigator lists the foreign keys of
every database that point to it. `information_schema.KEY_COLUMN_USAGE` gives
them with a filter on the referenced table
(`REFERENCED_TABLE_SCHEMA = ? AND REFERENCED_TABLE_NAME = ?`), where the
catalog reads the foreign keys of a database with a filter on their own
database (`TABLE_SCHEMA = ?`). Does the read of the references cost the same,
and can it go with the catalog?

### 14.2 Measurement

- The six development servers of `compose.yaml`, warm, with the databases of
  the tests: 300 to 342 tables in 5 or 6 databases.
- `EXPLAIN` of both reads, then the time of each one, 5 runs in a row, given
  by the client (`mysql` or `mariadb -vvv`): to the millisecond, to the
  hundredth of a second for the client of MySQL 8.0.11.

| Server | Tables | References of a table | Foreign keys of a database |
|---|---|---|---|
| MySQL 8.0.11 | 300 | 20 to 50 ms | 20 to 30 ms |
| MySQL 9.7.4 | 342 | 7 to 12 ms | 2 to 9 ms |
| MySQL 26.10.0 | 342 | 9 to 16 ms | 2 to 8 ms |
| MariaDB 10.6.3 | 300 | 9 to 66 ms | 1 to 4 ms |
| MariaDB 12.3.3 | 309 | 6 to 32 ms | 1 ms |
| MariaDB 13.0.2 | 309 | 8 to 66 ms | 1 ms |

The `EXPLAIN` of MariaDB gives "Open_full_table; Scanned all databases" for
the references, "Open_full_table; Scanned 1 database" for the foreign keys of
a database. That of MySQL reads its data dictionary through its indexes in
both cases.

### 14.3 Analysis

- **MariaDB opens every table of the server to find the references of a
  single one**: the read takes 6 to 66 ms, against 1 ms for the foreign keys
  of a database, and grows with the tables of all the databases. The first
  run is the slowest.
- **MySQL stays in the same range for both reads**, its data dictionary
  being indexed.
- With 2,000 tables, opening every table costs MariaDB seconds when they are
  cold (`docs/ideas/VIZ.md`, the estimates of the counts of rows); a server
  of that size was not measured for this read.

### 14.4 Consequences

- The references of a table cost no read of their own. The catalog reads the
  foreign keys of each database, each one with the table it references
  (`REFERENCED_TABLE_SCHEMA`, `REFERENCED_TABLE_NAME`): the page turns them
  around (`referencesByTable`, `web/src/components/navigator/navigatorNodes.ts`). The
  folder "Références" fills as the databases arrive, like the other folders.
- The catalog keeps its reads filtered on a database.

### 14.5 Takeaways

- **MariaDB narrows its scan of `KEY_COLUMN_USAGE` by the database and the
  table of the key**: "Scanned 1 database" with `TABLE_SCHEMA`, "Scanned 0
  databases" with `TABLE_NAME` as well. A filter on the referenced table
  leaves "Scanned all databases".
- **The data already received comes first**: the foreign keys read database
  by database name their target, and give the references of every table
  without a query.

### 14.6 Measuring again

On each server of `compose.yaml` (`mysql` or `mariadb` in its container,
`docker exec`), the `EXPLAIN` of both reads, then each read 5 times with
`-vvv`, which prints its time:

```sql
SELECT TABLE_SCHEMA, TABLE_NAME, CONSTRAINT_NAME, COLUMN_NAME, REFERENCED_COLUMN_NAME
  FROM information_schema.KEY_COLUMN_USAGE
 WHERE REFERENCED_TABLE_SCHEMA = 'shop' AND REFERENCED_TABLE_NAME = 'customer';

SELECT TABLE_NAME, CONSTRAINT_NAME, COLUMN_NAME
  FROM information_schema.KEY_COLUMN_USAGE
 WHERE TABLE_SCHEMA = 'shop' AND REFERENCED_TABLE_NAME IS NOT NULL;
```

## 15. Default widths of the Pivoteur: the lengths of the texts of the columns

Benchmark of 2026-11-03, step "Widths of the columns" of
`docs/roadmaps/PIVOTER.md`.

### 15.1 Question

A column of values of the Pivoteur takes by default the width of its
longest text, among its values on every line and its header, as the result
grid estimates its own columns. Every group shown is therefore read once per
table, out of sight included, so that the width stays the same while the
table scrolls. What does this reading add to the computation of the table,
and to a new layout of it (order, subtotals, form), which computes nothing
again?

### 15.2 Measurement

- `cargo run --release --manifest-path bench/widths/Cargo.toml --target-dir
  target/widths-bench -- [rows]` (`docs/guides/DEVELOPER.md`, section "Widths of the
  Pivoteur"): the engine of Prisme (`prisme-pivot`), native, on one thread.
  The WebAssembly module of the Worker runs as fast as native on one thread
  (chapter 9).
- Intel Core Ultra 7 155H (22 logical cores), 33.8 GB, Windows 11, Rust
  1.99.1.
- The rows and the pivots of chapter 9: columns `YEAR(d)`, `MONTH(d)` (42
  nodes, 504 columns of values), rows on 4 levels, "high" (51,061 lines) and
  "low" (5,061 lines), 12 measures among which 1 float (`AVG(remise)`) and 6
  `MIN` or `MAX` of texts, every subtotal and total. Best of 3 passes.

A first version read each group shown, measure by measure, through the
length of its value, and wrote each float into a string. At 1 million rows:

| Pivot | Table | Reading of the lengths |
|---|---|---|
| "high" | 784 ms | 2,090 ms (267 %) |
| "low" | 321 ms | 746 ms (233 %) |

Measure by measure, alone in the table "high": 620 ms for the float, 49 to
107 ms for each `MIN` or `MAX` of texts, 19 to 39 ms for each count or exact
number. Three changes, measured one after the other:

1. Each state read on its own, its counts and exact numbers by their
   extremes, its floats measured without being written: 826 ms for "high"
   (107 %), 269 ms for "low" (62 %); the float drops to 173 ms, the texts stay
   at 76 to 135 ms each.
2. The texts bounded by the longest text of their level: 168 to 253 ms for
   "high" (20 to 29 %), 41 to 94 ms for "low" (15 to 25 %); each `MIN` or
   `MAX` of texts takes 10 to 22 ms, the float 184 to 302 ms alone.
3. Then a new layout: 6.8 to 11 ms for "high", 0.5 to 1 ms for "low"; the
   reading again after it cost as much as the first one, 20 times the
   layout. The lengths are now read once per table, by node of the columns
   and depth of the rows, and each layout combines those of what it shows.

Final version, over 3 runs at 1 million rows and 2 at 10 million rows (the
timings vary up to twice from one run to the next on this laptop):

| Rows | Pivot | Groups | Table | First reading | Layout | Next reading |
|---|---|---|---|---|---|---|
| 1,000,000 | "high" | 768,617 | 620 to 718 ms | 183 to 224 ms (26 to 36 %) | 6.8 to 7.9 ms | 8 µs |
| 1,000,000 | "low" | 147,274 | 236 to 265 ms | 41 to 48 ms (15 to 20 %) | 0.46 to 0.5 ms | 8 µs |
| 10,000,000 | "high" | 1,828,988 | 4.6 to 10.7 s | 481 to 641 ms (6 to 11 %) | 6.7 to 9.7 ms | 9 µs |
| 10,000,000 | "low" | 151,956 | 1.9 to 2.6 s | 73 to 90 ms (3 to 4 %) | 0.5 to 0.86 ms | 16 µs |

Groups: the finest ones; the reading takes the groups of every set, the
subtotals and totals included.

### 15.3 Causes

- **Each float is written**, into a counter: the length of its shortest
  form does not follow its magnitude. The float takes most of the first
  reading that remains.
- **A text of a `MIN` or `MAX` is a read at a random place** of the text of
  its column. The longest text of the level bounds those of its groups: once
  a column of the table reaches it, its other cells are not read.
- **The text of a count or of an exact number grows with its magnitude**:
  the smallest and the largest value of a column give its longest text.
- **A layout takes a few milliseconds**: any pass over the groups after it
  would make it 20 times slower.

### 15.4 Decision

- The engine reads the lengths once per table, after its computation, in the
  Worker, and keeps them with the table, by node of the columns and depth of
  the rows (`Table::text_lengths`): a layout combines them in a few
  microseconds.
- The first reading costs at most a third of the computation at 1 million
  rows, less at 10 million rows, where the computation grows faster than the
  reading. The width fits every line, out of sight included, as decided.

### 15.5 Takeaways

- **What a layout reads must not depend on the layout**: the lines it shows
  are those of some depths, so that the work keyed by depth is done once.
- **An upper bound saves the reads that cannot change a maximum**: the
  longest text of a level, read once, stops the reading of a column.
- **A machine this noisy compares within one run**: each change was measured
  against the table of the same run, by its share of it.

### 15.6 Measuring again

From the root of the repository, at 1 then 10 million rows, two runs each:

```
cargo run --release --manifest-path bench/widths/Cargo.toml --target-dir target/widths-bench
cargo run --release --manifest-path bench/widths/Cargo.toml --target-dir target/widths-bench -- 10000000
```

## 16. Batches of rows: a reception that follows the arrival of the rows

Study of 2026-11-04, on the real server and in Chrome.

### 16.1 Symptom

The server sent the rows of a result by batches of a fixed number of rows:
50 for the first one, 500 for the next ones, each leaving only once full, or
at the end of the result. A result that arrives slowly stayed out of sight
while its rows were already received: a batch waited for its 500th row. Heavy
rows made heavy messages: 500 rows of 100 KB, 50 MB parsed at once by the
page.

### 16.2 Measurement

- `node bench/batches/run.mjs [--interface]` (`docs/guides/DEVELOPER.md`, section
  "Batches of rows"): Prisme built in release, without `--verbose`, on a
  throwaway data folder; MariaDB 12.3.3 of the development servers; a client
  under Node 26.7.0, and the interface in Chrome 156 without a window. Five
  scenarios: `fast` (1 million rows of the query of chapter 10), `slow` (600
  rows of 1 KB, one every 5 ms), `slow-small` (600 rows of a few bytes, one
  every 5 ms), `rare` (2,000 rows of 200 bytes along a scan of 50 million
  rows), `heavy` (2,000 rows of 100 KB).
- Prototypes: the cutting of the batches set by environment variables (a
  fixed number of rows; or by weight, by the wait of the first row of the
  batch, and on a pause of the source), each build copied aside and named by
  `PRISME_EXECUTABLE`. The interface runs in rounds, the builds in turns,
  three rounds; the tables give the median, and the spread when it matters.
- Parsing of a `rows` message by its size: `JSON.parse` in Node 26.7.0 (the
  V8 of Chrome), median of 15 runs.
- Same machine as chapter 9. Its speed changes from one run to the next: the
  `fast` scenario ends between 8.7 and 14.3 s for the same build.

First pass, client under Node, one run each:

| Batches | `fast`: messages, end | `slow`: first message, longest silence | `rare`: longest silence | `heavy`: largest message, longest silence |
|---|---|---|---|---|
| 50, then 500 rows | 2,001, 9.3 s | 379 ms, 2,634 ms | 1,029 ms | 50 MB, 3,311 ms |
| On a pause, 50 ms, 1 MB | 511, 9.4 s | 130 ms, 90 ms | 73 ms | 1 MB, 203 ms |
| 50 ms, 1 MB, without the pause | 140, 10.4 s | 175 ms, 107 ms | 155 ms | 1 MB, 398 ms |
| 50 rows | 20,000, 9.0 s | | | |
| 500 rows | 2,000, 7.9 s | | | |
| 5,000 rows | 200, 11.1 s | | | |

In `slow-small`, every build receives the 600 rows in a single message,
after 3.1 s: MariaDB keeps them in its network buffer (16 KB) until the end
of the result.

Parsing of a message:

| Message | Size | Median | Speed |
|---|---|---|---|
| 500 short rows | 0.05 MB | 0.43 ms | 122 MB/s |
| 10,000 short rows | 1.0 MB | 7.8 ms | 134 MB/s |
| 40,000 short rows | 4.2 MB | 40 ms | 104 MB/s |
| 10 rows of 100 KB | 1.0 MB | 0.77 ms | 1,305 MB/s |
| 500 rows of 100 KB | 50 MB | 151 ms | 331 MB/s |

Interface, prototypes, first row drawn / longest silence between two
messages / end, median of three rounds (H: 50 then 500 rows; A: on a pause,
1 MB, 100 ms; B: A with a page that applies at once the first message after
a silence; C: B with a first batch of 20 ms at most):

| Scenario | H | A | B | C |
|---|---|---|---|---|
| `fast` | 205 / 402 / 11.2 s | 338 / 836 / 16.1 s | 353 / 440 / 10.7 s | 180 / 663 / 13.2 s |
| `slow` | 484 / 2,659 / 3.2 s | 184 / 125 / 3.2 s | 181 / 114 / 3.2 s | 142 / 144 / 3.2 s |
| `rare` | 169 / 861 / 3.3 s | 292 / 135 / 2.9 s | 256 / 132 / 2.8 s | 178 / 466 / 3.5 s |
| `heavy` | 325 / 3,096 / 9.4 s | 146 / 548 / 9.7 s | 176 / 607 / 11.0 s | 188 / 598 / 10.4 s |

Times in milliseconds, ends in seconds. B and C differ only by their first
batch: their ends of `fast` (10.7 and 13.2 s) give the size of the noise.

The build kept (section 16.4) against the batches of 50 then 500 rows
(commit a319080), interface, median of three rounds:

| Scenario | Measure | 50, then 500 rows | Kept |
|---|---|---|---|
| `fast` | messages | 2,001 | 726 |
| | first row drawn | 198 ms | 183 ms |
| | longest silence | 318 ms | 317 ms |
| | end | 10.4 s | 10.9 s |
| | main thread | 8.8 s | 8.5 s |
| `slow` | first row drawn | 464 ms | 156 ms |
| | longest silence | 2,625 ms | 92 ms |
| `rare` | first row drawn | 269 ms | 150 ms |
| | longest silence | 822 ms | 155 ms |
| `heavy` | largest message | 50 MB | 1 MB |
| | first row drawn | 369 ms | 161 ms |
| | longest silence | 2,495 ms | 488 ms |
| | longest task | 754 ms | 486 ms |
| | main thread | 4.1 s | 6.0 s |
| | end | 8.2 s | 7.5 s |

Under Node, the first message of `fast` leaves at 97 ms against 35 ms with
the batches of 50 then 500 rows, without an explanation found; in the
interface, at 46 ms against 50 ms.

### 16.3 Analysis

- **A fixed number of rows holds back the rows received**: in `slow`, the
  first 50 rows show after 0.46 s, then nothing for 2.6 s, while MariaDB
  sends a packet of 16 rows every 80 ms.
- **Sending on a pause of the source shows the rows as they arrive**: a
  batch leaves as soon as the next row has not arrived yet. The silences of
  `slow` and `rare` fall to the rhythm of the packets of MariaDB (90 to
  155 ms). A wait of the first row alone (50 ms, without the pause) delays
  the first rows of `slow` by 45 ms more, and the silences of `rare` double.
- **The number of messages does not set the speed**: 20,000 messages of 50
  rows end as fast as 2,000 of 500 or 200 of 5,000, within the noise; the
  server works per row, the page per update (chapters 11 and 12).
- **A weight bounds the messages**: 1 MB of short cells parses in 7.8 ms,
  within a frame; 50 MB of long cells, in 151 ms. In `heavy`, the longest
  silence falls from 2.5 s to 0.5 s, and the end comes sooner.
- **The first batch needs a short wait**: a result that never pauses sends
  its first batch only once its first row has waited. At 100 ms (A, B), the
  first row of `fast` shows after 338 to 353 ms; at 20 ms (C), after 180 ms.
- **The application at once of the first message after a silence** (B
  against A) shows no gain beyond the noise: the first drawing of the grid
  takes about 70 ms by itself, and the message of the columns usually opens
  the window of 100 ms.
- **Showing the rows as they arrive costs updates**: in `heavy`, the page
  applies its messages every 100 ms, where the batches of 500 rows updated
  it five times; its main thread works 6.0 s instead of 4.1 s.
- **Rows kept by MariaDB stay out of reach**: the small rows of `slow-small`
  reach Prisme only at the end of the result.

### 16.4 Decision

The server cuts the batches of a result by the arrival of its rows
(`RowBatches`, `crates/server/src/query_session/execution.rs`), without a
number of rows. A batch leaves at the first of these moments:

- the source pauses: the next row has not arrived yet. The read of this row
  stays the same future, polled once then awaited: interrupting it would cut
  a packet of the protocol of MariaDB;
- it weighs 1 MB, counted on the text of its cells in JSON; a heavier row
  leaves alone;
- its first row has waited 20 ms for the first batch of the result, 100 ms
  for the next ones.

The number of rows of a message thus follows the result: a packet of MariaDB
for a slow one; more rows when the page reads slowly, since the rows then
wait in the network buffer and the source no longer pauses; few rows when
they are heavy. The page keeps its application of the messages every
100 ms.

### 16.5 Takeaways

- **Cut by time and weight, not by count**: the number of rows says nothing
  of the wait of a row, nor of the weight of a message.
- **The pause of the source is the signal of a slow result**: no delay to
  choose, and none added.
- **A read must not be cancelled to make room for a timer**: it is polled,
  then awaited, without ever being dropped.

### 16.6 Measuring again

The development servers started (`docker compose up --detach --wait`) and
the interface built (`npm run build` in `web/`), from the root of the
repository: `node bench/batches/run.mjs --interface` (a few minutes). To
compare two builds, name each one by `PRISME_EXECUTABLE` with its own
`--label`, in turns, over several rounds. The results go to
`target/batch-bench/<label>.json`.

## 17. Streaming of the rows to the Pivoteur: incremental aggregates

Benchmark of 2026-11-15, step "Measures" of section 5 of
`docs/roadmaps/PIVOTER.md`, on the local branch `pivot-streaming`; the engine
streamed, 2026-11-16 (section 17.6).

### 17.1 Question

The Pivoteur waits for the end of the query (F-07), then copies the rows into
its Worker, then computes. To work on it during the reception, its table must
follow the rows as they arrive. What does it cost to keep a table up to date
slice by slice:

- by computing it again from all the rows received, as the engine of Prisme
  does today;
- by incremental aggregates, which add each slice to the states of the
  groups kept from the slices before;

and what does it cost the main thread of the page to send the rows to the
Worker as they arrive?

### 17.2 Measurement

- `node bench/streaming/run.mjs [rows] [slice] [passes]` (`docs/guides/DEVELOPER.md`,
  section "Streaming of the rows to the Pivoteur"). It runs natively and in
  WebAssembly under Node (V8), on one thread.
- Intel Core Ultra 7 155H (22 logical cores), 33.8 GB, Windows 11, Node
  26.7.0, Rust 1.99.1. A `prisme.exe` was running beside it.
- The rows and the tables are those of chapter 15:
  - rows on 4 levels, "high" or "low";
  - columns by year and month of `d`;
  - 12 decomposable measures;
  - every subtotal and total, 15 grouping sets.
- The rows arrive by slices of 100,000 into a store (`prisme-store`).
- **Full computation**: the engine of Prisme, at a tenth, at half and at the
  end of the reception. It is measured twice:
  - a new engine on all the rows received, whose first table builds the
    caches of its columns;
  - a second table on the same engine, its caches kept.
- **Incremental aggregates**: a prototype in the shape of the engine. Each
  slice is read column by column and aggregated into states of its own, then
  merged into the states kept, each grouping set from its source in the chain
  of merges (`Incremental` in `bench/streaming/src/lib.rs`). It checks itself:
  - the states kept up to date equal those of one pass on all the rows;
  - it finds as many finest groups as the engine.
- In WebAssembly at 10 million rows, the second table of that pass does not
  fit beside the first one in the 4 GB of a module: only the finest groups
  are compared there.
- 1 million rows: fastest of 3 runs. 10 million rows: one run.

Full computation against one incremental update, "high" (the same costs,
"low"), native / WebAssembly:

| Rows received | New engine: caches and table | Table, caches kept | Update by one slice of 100,000 rows |
|---|---|---|---|
| 1,000,000 | 3.9 / 5.0 s (0.30 / 0.36 s) | 0.72 / 0.75 s (0.24 / 0.30 s) | 0.36 / 0.41 s (0.16 / 0.22 s) |
| 5,000,000 (10M run) | 22.3 / 38.5 s (1.0 / 1.6 s) | 2.4 / 3.8 s (0.63 / 1.1 s) | 0.39 / 0.44 s (0.20 / 0.19 s) |
| 10,000,000 | 58.8 / 85.3 s (2.5 / 3.0 s) | 5.2 / 6.5 s (2.0 / 2.3 s) | 0.31 / 0.35 s (0.16 / 0.19 s) |

The whole reception, native / WebAssembly:

| Rows | Profile | All the updates | Longest update | Reading / groups / states / merge |
|---|---|---|---|---|
| 1,000,000 | "high" | 4.2 / 3.5 s | 0.49 / 0.45 s | 0.59 / 1.98 / 0.03 / 1.59 s (native) |
| 1,000,000 | "low" | 2.1 / 2.0 s | 0.25 / 0.26 s | 0.61 / 0.68 / 0.06 / 0.72 s (native) |
| 10,000,000 | "high" | 33.4 / 46.9 s | 0.49 / 1.08 s | 5.0 / 8.5 / 0.3 / 19.2 s (native) |
| 10,000,000 | "low" | 15.8 / 24.3 s | 0.29 / 0.56 s | 5.0 / 3.6 / 0.6 / 6.3 s (native) |

Groups of every set, "high" / "low": 1,012,738 / 207,598 at 1 million rows,
2,073,550 / 212,518 at 10 million rows. These runs grouped by the ISO year,
as "Année" did then. With the year of the calendar, there are 1,009,005 /
202,290 groups at 1 million rows, and the updates of the whole reception
take the same time (4.4 s for "high", 2.1 s for "low", natively).

Other measures:

- **Appending the slices to the store**: 0.24 s per million rows (natively and
  in WebAssembly). The copy of the cells from JavaScript into the module adds
  0.63 s at 1 million rows, 11.3 s at 10 million rows, in the Worker
  (chapter 9).
- **Sending the rows to a Worker**, on the main thread (structured clone,
  between `worker_threads`, best of 3):

| Rows | Blocks of 10,000 rows | Blocks of 20,000 rows |
|---|---|---|
| 1,000,000 | 0.66 s | 0.87 s |
| 10,000,000 | 7.7 s | 7.5 s |

- **Memory**: the module of the benchmark reached 4.12 GB at 10 million rows.
  It holds the store, the two tables, the engine and the rows generated again
  for its checkpoints.

### 17.3 Analysis

- **Building the caches again is ruled out.** A new engine on 10 million rows
  takes 59 to 85 s for "high": the dictionary of `d` holds one value per
  second of three years. Whatever the way, the caches must grow with the rows.
- **A full table, caches kept, grows with the rows**: 0.7 s at 1 million rows,
  5 to 6.5 s at 10 million rows ("high"). With a pace of 1 s, the table of a
  large result would only follow every 5 to 6 s.
- **An incremental update stays about the same, whatever the rows received**:
  0.2 to 0.6 s per slice of 100,000 rows. It depends on the slice, and on the
  groups the slice touches.
  - At 1 million rows, it costs half a full table for "high", and two
    thirds of one for "low".
  - At 10 million rows, it costs 15 to 20 times less for "high", 12 times
    less for "low".
- **The end of the query becomes immediate.** Today, after `done`, a result
  of 10 million rows takes:
  - its copy into the Worker, 11 s (chapter 9);
  - its caches and its table, 59 to 85 s here for "high".

  With incremental aggregates, the table is already up to date when `done`
  arrives: only the last slice remains.
- **The merge and the groups take most of an update.** They cost 80 % of the
  updates of "high" at 10 million rows. Every finest group touched merges into
  its states, and every new group is created in the 15 sets. The states of the
  slice take 1 %.
- **The reading of the slice** parses the dates and the numbers again in each
  table. In the engine, the caches would parse them once for every table and
  every measure.
- **Over the whole reception**, the updates take 3.5 to 4.2 s per million rows
  for "high" (2 s for "low"). A reception of 1 million rows lasts 9 to 14 s
  (chapter 12), so the Worker computes a third of the time at most. With a
  pace of 1 s, a slice holds the rows of a second. An update costs by the
  groups the slice touches more than by its rows, so it costs less per row
  than here.
- **The main thread pays 0.7 to 0.8 s per million rows** to send them to the
  Worker, about 5 to 8 % of a reception. The Worker owning the WebSocket
  (step 2 of the single store, `docs/ideas/QUESTIONS.md`, section 2) would remove
  this cost.
- **Memory follows the groups.** The kept state of a table (its index of 15
  sets, its states, its parents) is to be measured alone, at 2 million groups,
  before the engine holds it.

### 17.4 Consequences for the design

- The caches of the engine grow with the rows:
  - the dictionaries keep their codes and give new ones;
  - the numbers and the date levels read only the new rows.
- A table keeps its state, and each update adds the new rows to it, by the
  chain of merges.
- The kept states also remove the computation that follows `done`.
- A full table remains for a new request, a new grid filter, and the measures
  that need all the rows.

### 17.5 Takeaways

- **What grows with the result must not be redone at each update**: caches,
  groups, states.
- **Merge by the chain of the grouping sets**: merging every touched group
  into the 15 sets cost up to twice as much as the chain.
- **Check a prototype against the engine**: comparing the finest groups
  showed that "Année" was then the ISO year, which the engine has since
  replaced by the year of the calendar, and that "Mois" is a period of a
  year.

### 17.6 The engine streamed

Benchmark of 2026-11-16, step "Engine" of section 5 of `docs/roadmaps/PIVOTER.md`.

**Measurement.** The engine of Prisme follows the reception itself
(`bench/streaming/src/engine.rs`, `docs/guides/DEVELOPER.md`, section "Streaming of
the rows to the Pivoteur"):

- each slice of 100,000 rows is appended to its store;
- `Engine::grow` takes it in, extending the caches of the columns;
- `Engine::update` adds it to the state of the last table.

The two calls are timed apart. At the end, the table updated slice by slice
equals, cell by cell, the table of all the rows, natively and in
WebAssembly. The rows and the tables are those of section 17.2: about 766,769
finest groups for "high" at 1 million rows, almost one row per group, and
144,000 for "low", saturated. Same machine; 1 million rows: fastest of 3 runs.

The memory is measured natively by `streaming-memory`, an allocator that
counts the bytes held and their peak. The structures take the same bytes in
WebAssembly, but for their pointers and lengths.

**Speed at 1 million rows**, native / WebAssembly, by successive versions of
the engine:

| Version | Profile | All the `grow` | All the `update` | Longest slice | Table of all the rows, caches kept |
|---|---|---|---|---|---|
| First (0869cb3) | "high" | 3.0 / 3.8 s | 2.8 / 2.9 s | 0.99 / 1.35 s | 0.47 / 0.52 s |
| First (0869cb3) | "low" | 2.8 / 3.6 s | 0.95 / 0.97 s | 0.76 / 1.00 s | 0.16 / 0.20 s |
| Hashes kept, rankings by keys (75aa105, 0b40559) | "high" | 2.05 / 2.31 s | 2.92 / 3.13 s | 0.70 / 0.83 s | 0.54 / 0.61 s |
| Hashes kept, rankings by keys (75aa105, 0b40559) | "low" | 1.70 / 1.99 s | 0.85 / 0.92 s | 0.35 / 0.46 s | 0.19 / 0.18 s |
| Narrow types (240a7a1, 7dcaf8e) | "high" | 2.03 / 2.12 s | 3.09 / 2.94 s | 0.73 / 0.81 s | 0.55 / 0.58 s |
| Narrow types (240a7a1, 7dcaf8e) | "low" | 1.86 / 1.88 s | 0.91 / 0.92 s | 0.40 / 0.41 s | 0.19 / 0.20 s |

Where `grow` goes at 1 million rows ("low", native), first version then
hashes kept and rankings by keys:

- dictionary of `d`: 0.19 s, then 0.04 to 0.06 s. Each doubling of its index
  read every text again to hash it; the hash of each value is now kept.
- ranks of the texts of `d`: 0.24 s (sort 0.087 s, merge 0.18 s), then 0.10
  to 0.14 s. The new codes are sorted, then merged into the keys kept in their
  order by a galloping search.
- dictionary of the amount: 0.10 s, then 0.03 to 0.04 s; its ranks 0.09 s,
  then 0.03 to 0.05 s.

Comparing the values themselves in the merge, without keys kept, was tried:
`update` went to 1.34 s for "low". It was dropped.

**Memory at 2 million rows**, native, in MB:

| Version | Store alone | "high": held / peak of `update` | "low": held / peak of `update` |
|---|---|---|---|
| Arrays grown by doubling | 276 | 916 / 1,221 | 696 / 739 |
| Arrays grown by a quarter (905a4d4) | 266 | 799 / 1,110 | 615 / 663 |
| Narrow types (240a7a1, 7dcaf8e) | 266 | 725 / 1,036 | 538 / 586 |

Of the 631 MB of caches and state of "high", before the growth by a quarter:

- codes of the dictionaries, 91 MB (13 MB per column, part of it room never
  used);
- numbers, 128 MB;
- `d`, 120 MB: index and hashes 38 MB, ranking 32 MB, levels by year and month
  42 MB, first rows 8 MB;
- amount, 57 MB;
- state of the table, 231 MB: partial states 199 MB, index of the finest
  groups 32 MB. It is 22 MB for "low".

Sealed at the end of the reception (`Engine::seal`, 2d58468), its table
dropped, the engine gives back the room of the arrays and the structures that
only serve new rows (index of the dictionaries, keys of the rankings, state
of the table): 427 MB at 2 million rows, for both profiles. At 4 million rows,
the store alone holding 528 MB, the sealed engine holds 850 MB, then 718 MB
("high") and 714 MB ("low") with narrow types.

**10 million rows**, one run each, native / WebAssembly:

| Version | Profile | `grow` / `update` of the last slice | All the `grow` | All the `update` | Longest slice | Peak of the module |
|---|---|---|---|---|---|---|
| Grown by a quarter, sealed | "high" | 0.66 / 0.85 s, 1.32 / 2.36 s | 49.4 / 65.9 s | 89.6 / 123.7 s | 2.06 / 3.20 s | 4.16 GB |
| Grown by a quarter, sealed | "low" | 1.04 / 0.83 s, 0.17 / 0.17 s | 53.6 / 64.2 s | 12.6 / 16.5 s | 2.73 / 1.19 s | |
| Narrow types | "high" | 0.94 / 0.74 s, 1.68 / 1.51 s | 57.0 / 64.7 s | 99.0 / 131.5 s | 5.23 / 3.29 s | 3.67 GB |
| Narrow types | "low" | 0.80 / 0.82 s, 0.23 / 0.19 s | 63.8 / 66.5 s | 15.5 / 18.0 s | 1.39 / 1.81 s | |

The peak of the module holds the store, the engine of each profile in turn,
and the rows generated again for the checkpoints. Before the growth by a
quarter and the seal, the engine of "high" alone was estimated at 4.6 GB at
10 million rows, beyond the 4 GB of a module, and the run failed for lack of
memory. The differences between the two runs at 10 million rows, one run
each, are within their noise: the narrow types do not change the speed.

**Analysis.**

- **The engine now holds 10 million rows in a module.** The growth by a
  quarter, the seal and the narrow types take the peak of the benchmark from
  beyond 4 GB to 3.67 GB.
- **The sealed engine weighs 1.35 times its store**: what follows the rows
  (codes, numbers, ranks) stays, what only serves new rows goes.
- **An update of "high" grows with its finest groups**: 0.46 to 0.71 s at
  767,000 groups, 1.3 to 2.4 s at 1.8 million. The prototype of section 17.2,
  which keeps the states of every grouping set, takes 0.26 to 0.34 s at 10
  million rows. The engine keeps the states of the finest groups only, and
  merges all of them into the coarser sets at each update.
- **`grow` grows with the rows**: 0.3 to 0.6 s per slice at 1 million rows, 0.7 to
  1 s at 10 million, 49 to 66 s over the whole reception. Its breakdown at 10
  million rows is to be measured.
- **The adaptive pace bounds both costs**: an update starts once the previous
  one is done, so the slices grow with the time an update takes.

### 17.7 A real reception, the Pivoteur open

Measure of 2026-11-16, steps "Client and Worker" and "Panel" of section 5 of
`docs/roadmaps/PIVOTER.md`: the effect of sending the rows to the Worker during
the reception, announced in section 17.2.

**Measurement.** Prisme in development (`cargo run`, Vite), Chrome, the latest
MariaDB LTS of the development servers (`compose.yaml`), same machine. The
query `SELECT CONCAT('G', seq % 7) AS g, seq % 100 AS h, seq AS n FROM
shop.seq_1_to_1000000 LIMIT 1000000` gives 1 million rows, 20.8 MB. Its
duration is the "transfert" of the status bar of the result, the panel of the
Pivoteur open (a table by `g`, `COUNT(*)`, computed again at most once per
second during the reception) or folded (no Worker). Two runs each.

| Panel | Transfer of 1 million rows |
|---|---|
| Open, the table following the reception | 13.9 s, 14.0 s |
| Folded | 14.1 s, 14.4 s |

**Analysis.** No effect can be seen: the difference stays within the spread of
the runs. The reception is bound by the server and the network (1.5 MB/s
here); the main thread sends a block of 20,000 rows to the Worker between two
messages of rows, 0.7 to 0.8 s per million rows (section 17.2), spread over
the 14 s of the reception. The table of 7 groups is computed in 3 to 11 ms per
update, and ends with the reception: 1,000,000 rows, 5 to 10 ms after `done`.

### 17.8 Measuring again

From the root of the repository: `node bench/streaming/run.mjs` (1 million
rows, 3 passes, a few minutes), then `node bench/streaming/run.mjs 10000000
100000 1` (a quarter of an hour). The results go to
`target/streaming-bench/results-<rows>.json`.

## 18. Counting the rows of a SQLite write: cost of the update hook

Measure made on 2026-11-23, to choose how the SQLite connector counts the
rows of a write.

### 18.1 Question

`changes()` gives one count per statement: an upsert counts its rows
inserted and updated together. The update hook of SQLite
(`sqlite3_update_hook`), a function the library calls for each row written,
would tell them apart. What does it cost?

### 18.2 Measurement

`bench/sqlite`, section 15 (`cargo run --release --manifest-path
bench/sqlite/Cargo.toml --target-dir target/sqlite-measures`): one million
rows inserted by one `INSERT ... SELECT` from a recursive CTE into a table
in memory, best of 5 runs, without a hook and with a hook that counts the
rows under a mutex; SQLite 3.54.1 of `rusqlite` 0.41.1, release build, on
the development machine.

| Hook | Best of 5 |
|---|---|
| absent | 331 ms |
| set | 415 ms |

A first run in a throwaway project gave 425 ms and 466 ms: between +10 % and
+25 % on a write of many rows.

### 18.3 Decision

The connector does not use the hook. Its cost is not the reason: the hook
reports nothing for a `WITHOUT ROWID` table nor for a `DELETE` without
`WHERE`, and mixes the rows of the triggers with those of the statement
(`docs/reference/SQL-COMPARISON.md`, section 6), so the counts it would give could be
false without telling it. The connector reports what `changes()` tells.


## 19. Builds and tests: DuckDB compiled once

Measures made on 2026-12-06, to shorten the builds and the tests of the
backend, which the C++ of DuckDB weighs down.

### 19.1 Question

DuckDB (`libduckdb-sys`, the feature `duckdb` on by default) compiles its
C++ in the build script of the crate: about half an hour in release. In
development it seemed compiled again "every time", and `target/` held
16 GB. Why, and what keeps it compiled once?

### 19.2 Measurement

On the development machine (22 threads, Windows, MSVC), in a target folder
of its own (`--target-dir target/claude`), each measure with the timings
report of Cargo (`--timings`):

- cold build of every test binary: `cargo test --workspace --no-run`;
- incremental build after a change of one file of `crates/connectors`
  (`touch crates/connectors/src/api.rs`), then of `crates/server`, each
  twice;
- run of the tests without the development servers: `cargo test
  --workspace`, twice, the second one counted;
- sizes in the target folder.

Reference, Cargo without any `[profile]` section:

| Measure | Value |
|---|---|
| Cold build of the test binaries | 439 s, of which 312 s for the build script of `libduckdb-sys` |
| `liblibduckdb_sys-*.rlib` | 3.15 GB |
| Objects of DuckDB (`debug/build/libduckdb-sys-*/out`) | 5.8 GB |
| Target folder | 18 GB (`deps` 9.7 GB, `build` 6.0 GB, `incremental` 2.0 GB) |
| PDB of each of the five binaries that link DuckDB | 0.73 to 0.95 GB |
| Incremental build, change in `connectors` | 64 s |
| Incremental build, change in `server` | 32 to 43 s |
| Tests | 68 s: `server` 49.5 s, `connectors` 9.3 s, contract suite 5.7 s |

### 19.3 Causes

1. **DuckDB compiled as debug code.** The build script compiles the C++
   with the settings of the profile of its package (`opt-level`, `debug`),
   which the crate reads through Cargo (`build_bundled_cc.rs` of
   `libduckdb-sys`): in the dev and test profiles, without optimization,
   with debug information, and with DuckDB's own `DEBUG` macro, which turns
   on its assertions. The library weighs 3 GB, which each of the five
   binaries that link it reads again at each link (unit tests of
   `connectors` and `server`, `tests/contract`, `tests/cte`,
   `tests/mysql`), and DuckDB runs slowly in the tests.
2. **A second variant according to the packages selected.** The build
   script depends on `sha2`, `cc`, `tar`, `flate2`... compiled for the
   host. Cargo compiles a build dependency without debug information, but
   a crate that is also a normal dependency of the packages selected is
   compiled once for both, with the debug information of the profile
   (`crypto-common`, `block-buffer`... in some selections). The
   fingerprint of the build script then changes with the packages
   selected: `cargo test --workspace` and `cargo test -p
   prisme-connectors` each compile all of DuckDB (measured: 9 minutes for
   the second one, after the first). The unit graph of Cargo shows it
   (`RUSTC_BOOTSTRAP=1 cargo test -p prisme-connectors -Z unstable-options
   --unit-graph`): the units of the build script differ by the
   `debuginfo` of these crates.
3. **One build per target folder.** A `--target-dir` of its own (a second
   build beside the running Prisme, a benchmark) compiles DuckDB again,
   and so does a target folder deleted to free the disk.

### 19.4 DuckDB compiled as in release

`[profile.dev.package.libduckdb-sys]` with `opt-level = 3` and `debug =
false` (root `Cargo.toml`): the C++ is compiled optimized, without debug
information nor the `DEBUG` macro, in every profile.

| Measure | Reference | DuckDB as in release |
|---|---|---|
| Build script of `libduckdb-sys` (once) | 312 s | 554 s |
| `liblibduckdb_sys-*.rlib` | 3.15 GB | 1.08 GB |
| Objects of DuckDB | 5.8 GB | 1.9 GB |
| Link of a test binary of `connectors` | 35 s | 16 to 18 s |
| Incremental build, change in `connectors` | 64 s | 28 s |
| Incremental build, change in `server` | 32 to 43 s | 17 s |
| Tests of `connectors` | 9.3 s | 3.2 s |
| Contract suite | 5.7 s | 3.4 s |

The first build is longer, once; every build after it is about twice as
fast. Optimized, DuckDB runs the query of the tests of the progress of a
statement in 155 ms instead of seconds: the tests that need a statement
long enough to be followed count to 400,000,000 (`crates/server`) and
100,000,000 (`crates/connectors`), about 2.4 s and 0.6 s.

### 19.5 SQLite without its memory statistics

The tests of the server took 50 s, the longest suite, though each test,
alone, takes 0.1 to 2.3 s. The same tests by number of threads of the test
harness (`--test-threads`), process measured from outside:

| Threads | Duration | Processor time | Of which in the kernel |
|---|---|---|---|
| 1 | 24 s | 16 s | 3 s |
| 4 | 12 s | 36 s | 5 s |
| 22 (default) | 56 s | 699 s | 457 s |

The threads waited for one another. Even the tests of the internal
database alone, an SQLite database in memory and its migrations, slowed
down in parallel (`connections::`: 1.2 s in series, 5.1 s in parallel).
SQLite keeps statistics of its memory by default (`SQLITE_DEFAULT_MEMSTATUS
= 1`), under a global mutex taken on each of its allocations: its
"Recommended Compile-time Options" turn them off, as "this helps the
sqlite3_malloc() routines run much faster"
([compile.html](https://www.sqlite.org/compile.html), section 2). Prisme
reads none of them, and the heap limits that need them
([hard_heap_limit64](https://www.sqlite.org/c3ref/hard_heap_limit64.html))
are only read, never set (`crates/dialects/src/sqlite/pragmas.rs`).

`LIBSQLITE3_FLAGS = "-DSQLITE_DEFAULT_MEMSTATUS=0"` in `.cargo/config.toml`,
read by the build script of `libsqlite3-sys`:

| Measure | With the statistics | Without |
|---|---|---|
| Tests of `connections::`, in parallel | 5.1 s | 0.38 s |
| Tests of `store::`, in parallel | 5.6 s | 0.33 s |
| Tests of `api::`, in parallel | 8.2 s | 2.3 s |
| Every test of the server | 49.6 s | 4.5 s |

The SQLite of the sources and of the internal database allocates faster in
Prisme too, where several connections run at once.

### 19.6 Debug information: line tables, none for the dependencies

`[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"]
debug = false` (root `Cargo.toml`): the crates of the workspace keep the
files and lines of a backtrace, the dependencies have no debug information.
A dependency then builds the same as a build dependency, so that the build
script of DuckDB has one fingerprint whatever the packages selected (cause
2 of section 19.3). Cold builds from an empty target folder, the settings
of sections 19.4 and 19.5 in both columns:

| Measure | Full debug information | Line tables, none for the dependencies |
|---|---|---|
| Cold build of the test binaries | 826 s (DuckDB 682 s) | 745 s (DuckDB 624 s) |
| Target folder | 9.4 GB (`deps` 5.3 GB, `incremental` 2.0 GB) | 6.3 GB (`deps` 3.3 GB, `incremental` 0.9 GB) |
| PDB of the five binaries that link DuckDB | 0.24 to 0.46 GB | 0.07 to 0.17 GB |
| Incremental build, change in `connectors` | 28 s | 19 to 21 s |
| Incremental build, change in `server` | 17 s | 13 to 15 s |
| Tests (`cargo test --workspace`, built) | 15 s | 14 s |

Then, one after the other on the same target folder, `cargo test -p
prisme-connectors --no-run`, `cargo test -p prisme-server --no-run`,
`cargo build`, `cargo clippy --all-targets`, `cargo check` and `cargo test
--workspace --no-run`: none compiled the C++ of DuckDB again, where the
first one compiled it before.

Another variable changes the fingerprints: `RUSTC_BOOTSTRAP`, which
`proc-macro2` reads in its build script. A command run once with it (to
reach an unstable option of Cargo, such as `--unit-graph`, or of the test
harness, such as `--report-time`) compiles the crates again, then again
without it: such a command goes to a target folder of its own.

### 19.7 Compiler cache

sccache 0.21.0 as the wrapper of `rustc` (`build.rustc-wrapper`), which the
`cc` crate of the build scripts also takes for the C and C++ of DuckDB,
SQLite and `aws-lc-sys`; local disk cache, the target folders stripped from
the paths before hashing (`basedirs`), settings of `docs/guides/DEVELOPER.md`,
"Build times". The settings of sections 19.4 to 19.6, cold builds of the
test binaries from an empty target folder:

| Build | Duration | Build script of DuckDB | Hits |
|---|---|---|---|
| Without sccache | 745 s | 624 s | |
| sccache, empty cache | 808 s | 693 s | 0 of 1,004 |
| sccache, full cache, same target folder | 155 s | 57 s | 1,003 of 1,004 |
| sccache, full cache, another target folder (`target/`) | 153 s | 57 s | 998 of 1,004, every C / C++ |
| `cargo build --release`, after the debug builds | 357 s | 152 s | DuckDB: all of it (411 of its 412 objects) |

The objects of DuckDB are the same in every profile (section 19.4): a
release reuses those of the debug builds. Those of `aws-lc-sys`, compiled
with the settings of each profile, are compiled again. The cache holds
498 MB after these builds. What remains of a hit is the reading of the
objects and their archive, and the link of the binaries: about 2.5 minutes
for a whole build, instead of 12 to 13.

### 19.8 One binary of integration tests

The three binaries of integration tests of `crates/connectors`
(`tests/contract/`, `tests/cte.rs`, `tests/mysql.rs`), each linking the
whole crate and DuckDB, became the modules of one binary
(`tests/integration/main.rs`). Incremental build after a change in
`crates/connectors`, three runs each: 18.9 to 21.3 s with three binaries,
17.4 to 20.4 s with one, a gain within the variation of the runs; two
executables and their PDB less in the target folder, about 0.4 GB. The
gain grows with each new subject of integration tests, which joins the
binary as a module instead of a binary of its own.

### 19.9 Continuous integration

The settings of sections 19.4 to 19.6 hold in the CI too. Two changes of
`.github/workflows/ci.yaml` follow from them:

- sccache in the backend job and in the builds of the executables, in the
  cache of GitHub Actions: a change of `Cargo.lock` that leaves DuckDB as
  it is reads its objects instead of compiling them, and the Linux build
  of a release reads those the backend job saved on master, the objects of
  DuckDB being the same in every profile;
- the macOS executable built per architecture, in two jobs in parallel,
  joined by `lipo` in a job of its own, instead of the two architectures
  one after the other in a single job.

To measure on the next runs: the duration of the backend job after a
change of `Cargo.lock`, and of a release from its publication to its
executables, against those of v0.17.0.

## 20. Protocol of the PostgreSQL connector: one round trip per statement

Measure made on 2026-12-13 to choose the protocol of the PostgreSQL
connector (`docs/roadmaps/POSTGRESQL.md`, decision 3), before it is written.

### 20.1 Options

- **(a)** `tokio-postgres` 0.7.19: `prepare` (extended protocol, `Parse`
  and `Describe`) for the types and origins of the columns, then the
  simple protocol for the text of the values, then
  `SELECT now() <> statement_timestamp()` for the transaction state, which
  the crate does not expose: three round trips per statement, the
  statement parsed twice by the server.
- **(c)** a client of Prisme over `postgres-protocol` 0.6.13: `Parse`,
  `Bind` (every result as text), `Describe` of the portal, `Execute` and
  `Sync` sent at once, the transaction state read from `ReadyForQuery`:
  one round trip.

### 20.2 Measurement

`cargo run --release --manifest-path bench/postgresql/Cargo.toml --target-dir target/postgresql-measures protocols`,
on the containers `prisme-probe-postgresql-<version>` (Docker Desktop on
Windows 11, the client on the same machine, `127.0.0.1`), the six versions
one after the other. A small statement, `SELECT a, b FROM measures_origin WHERE a = 1`
on an empty table, 1000 times; a large result,
`SELECT i, md5(i::text), now() + i * interval '1 second' FROM generate_series(1, 1000000) i`
(1,000,000 rows, 67 MB of text), read to its end, its bytes counted.

| Version | Simple protocol alone (µs) | (a) (µs) | (c) (µs) | Large result (a) (ms) | Large result (c) (ms) |
|---|---|---|---|---|---|
| 12.22 | 1017 | 2938 | 972 | 1862 | 2039 |
| 13.23 | 982 | 2412 | 967 | 1537 | 1977 |
| 14.25 | 973 | 2241 | 743 | 2624 | 2371 |
| 15.20 | 945 | 2544 | 759 | 2918 | 3142 |
| 18.7 | 1055 | 2260 | 760 | 2473 | 2460 |
| 19.0 | 978 | 2502 | 837 | 2922 | 3025 |

### 20.3 Reading

- A small statement costs about one round trip to the server: (c) takes
  the time of the simple protocol alone (743 to 972 µs), (a) two and a
  half to three times more (2241 to 2938 µs). On a server across a network,
  each round trip adds its latency: at 20 ms, about 20 ms a statement for
  (c), 60 ms for (a).
- A large result reads at the same rate both ways, within the spread of
  the runs (1.5 to 3.1 s for 1,000,000 rows): the rows dominate, not the
  round trips.

### 20.4 Decision

Proposed: (c), which also gives the transaction state without a query
(`docs/roadmaps/POSTGRESQL.md`, decision 3). Its cost is the code of the
connection that `tokio-postgres` would have given: authentication, TLS,
cancellation, to measure at the next boxes of step 0.

## 21. Translation of the interface: weight of `vue-i18n` and of a language

Measure made on 2026-12-20 for step 0 of `docs/roadmaps/I18N.md` (decision 11),
before `vue-i18n` is added to the interface. `bench/i18n/run.mjs` builds, with
Vite 8.4.4, two entries in a temporary folder: a Vue application alone
(Vue 3.5.48), and the same one with `vue-i18n` 11.5.2 and
`@intlify/unplugin-vue-i18n` 11.2.10 (messages precompiled, runtime only,
composition API only), a first language inlined and a second one loaded on
demand. The messages are 1,100 generated texts of two to nine words, one in
nine with a parameter, one in forty a plural: the order of magnitude of the
texts found in section 21.2.

### 21.1 Weight

| Chunk | Minified | Gzip |
|---|---|---|
| Application alone | 63.56 kB | 24.65 kB |
| Application with `vue-i18n` and the first language | 209.60 kB | 53.07 kB |
| One language loaded on demand | 96.67 kB | 7.96 kB |

- `vue-i18n` and the first language together add 146.04 kB (28.43 kB gzip).
- The library alone adds about 49 kB (20 kB gzip), once a language of the same
  size is taken away.
- A language of 1,100 texts weighs 97 kB (8 kB gzip) precompiled: about 88
  bytes a text. The weight of a language is that of its texts, so the five
  languages cost one load of 8 kB gzip each, the others never being fetched.
- The interface as built today (`npm run build`, JavaScript, CSS and
  WebAssembly) is 1,919 kB, 594 kB gzip: the library is 3.4 % of it, a language
  1.3 %.

### 21.2 Texts written in the components

`bench/i18n/inventory.cjs` reads the templates (text nodes, attributes `title`,
`aria-label`, `placeholder`, `label`, `alt`, `description`) and the string
literals of the scripts that read as prose (accents, or several words). It is
an estimate: a literal that is not a text of the interface (a fragment of SQL,
a name) is counted, a text built piece by piece is not.

| Area | Texts |
|---|---|
| `components/connections` | 198 |
| `components/pivot` | 163 |
| `components/top-bar` | 127 |
| `components/navigator` | 100 |
| `components/result` | 86 |
| `components/library` | 41 |
| `components/console`, `components/editor` | 39 each |
| `components/explorer` | 30 |
| `components/ui` | 14 |
| `components/panel`, `split`, `tab` | 12 |
| `api/` (`messages.ts` 122, `writeKinds.ts` 78, `querySession/` 34, others 25) | 259 |
| `stores/`, `utils/`, root | 19 |
| Total, 208 files | 1,127 |

### 21.3 Decision

`vue-i18n` is kept: 20 kB gzip for the library and about 8 kB gzip a language
loaded on demand are small beside the 594 kB of the interface. The extraction
of step 3 covers about 1,100 texts, cut by area as above.

## 22. Protocol of the ClickHouse connector: text over HTTP

Measure made on 2026-12-22 to choose the protocol of the ClickHouse
connector (`docs/roadmaps/CLICKHOUSE.md`, decisions 3 and 4), before it is
written.

### 22.1 Options

- **HTTP, text**: `TabSeparatedWithNamesAndTypes` read by `reqwest` as it
  arrives, each cell unescaped into a text.
- **HTTP, `RowBinary`**: the body read whole, then decoded with its types
  known beforehand, each value written as a text by Prisme.
- **Native TCP**: a prototype of the protocol
  (`bench/clickhouse/src/native.rs`), each value written as a text by Prisme.

None compresses. The two binary decoders are prototypes, not optimized. To
tell their cost from that of the format, both HTTP formats are also read
without being decoded ("transfer alone": the server and the network).

### 22.2 Measurement

`cargo run --release --manifest-path bench/clickhouse/Cargo.toml --target-dir target/clickhouse-measures protocols <version>`,
on the containers `prisme-probe-clickhouse-<version>` (Docker Desktop on
Windows 11, the client on the same machine, `127.0.0.1`), the oldest and the
most recent versions, one after the other, every other container stopped.
`SELECT 1`, 200 times. A result of 1,000,000 rows of 5 columns (`UInt64`,
`Float64`, `String`, `DateTime`, `Nullable(UInt64)`): one round to warm up,
then seven, the order of the ways turning from one round to the next. Median,
then the fastest and the slowest round:

| | 25.3.14.14 | 26.12.4.14 |
|---|---|---|
| `SELECT 1`, HTTP | 3.4 ms | 2.7 ms |
| `SELECT 1`, native | 2.8 ms | 2.2 ms |
| Text, transfer alone (56 MB) | 0.56 s (0.36 to 0.92) | 0.76 s (0.45 to 1.16) |
| Text, decoded | 1.68 s (0.98 to 1.73) | 1.62 s (1.35 to 1.93) |
| `RowBinary`, transfer alone (33 MB) | 0.48 s (0.28 to 0.52) | 0.52 s (0.44 to 0.60) |
| `RowBinary`, decoded | 2.72 s (2.47 to 3.04) | 2.92 s (2.46 to 3.52) |
| Native, decoded | 2.86 s (1.85 to 3.56) | 2.85 s (1.63 to 4.28) |

### 22.3 Reading

- A small statement costs about the same both ways: 0.5 ms apart.
- With these prototypes, the text is read about 1.7 times faster than either
  binary form.
- That gap comes from the client. `RowBinary` is 40% smaller and arrives a
  little sooner; the time goes into writing its values as texts, which the
  server has already done in the other format. A better decoder would narrow
  the gap, and nothing here says that it could not close it.
- `1 M` rows is far beyond a page of the grid: the default limit makes the
  difference invisible in ordinary use.

### 22.4 What the times do not tell

Measured by the other parts of `bench/clickhouse`
(`docs/reference/SQL-COMPARISON.md`, section 9):

| Subject | HTTP, text | Native TCP |
|---|---|---|
| Text of the values | written by ClickHouse, the same from 25.8 to 26.12; on 25.3, `JSON` differs | written by Prisme, type by type |
| New type of the server | shown at once, as its text | refused until Prisme decodes it: `DateTime('UTC')` of 26.12 stopped the prototype |
| Session | `session_id`, to keep alive | the connection |
| Cancellation | `KILL QUERY` by a second request, within 40 ms | a packet, about 100 ms |
| Error after the first rows | at the end of the body, to recognize | a packet of its own |
| Progress | `system.processes` by a second request | packets |
| Crates | `reqwest`, already in Prisme | a client to write and maintain |

### 22.5 Decision

**HTTP and the text format** (2026-12-22). The reason is the code to
maintain: Prisme shows texts, ClickHouse writes them, and a type unknown to
Prisme still shows. The native protocol is cleaner for the session, the errors
and the progress, but asks for a decoder and a writer of each type, wrappers
included, that follow each version of the server. The times only confirm that
the choice costs nothing.

To reconsider if reading large results becomes the bottleneck: `RowBinary`
over HTTP changes the format alone, and keeps the rest of the connector.

### 22.6 Compression

Measure made on 2026-12-22: the same kind of result of 1,000,000 rows, asked
with `enable_http_compression=1`, on the same machine. Size received, then
time on 25.3.14.14 and on 26.12.4.14:

| | Size | 25.3 | 26.12 |
|---|---|---|---|
| none | 34.7 MB | 0.21 s | 0.30 s |
| gzip | 5.2 MB | 0.20 s | 0.13 s |
| zstd | 1.7 MB | 0.12 s | 0.18 s |

**No compression.** A page of the grid is small, an account in `readonly=1`
refuses the setting, and the decoders would be two more crates. To
reconsider for large exports from a distant server: the measure, on one
machine, says nothing of a slow network.

## 23. Small writes: DuckDB against SQLite

Measure made on 2026-12-25 for `docs/ideas/INTERNAL-DATABASE.md`: does DuckDB
hold the small and frequent writes of the internal database?

### 23.1 Method

One row updated by its primary key with a text of about 720 characters, as an
editor saves its text, each update committed on its own, in a file on the
same disk. DuckDB 2.0.1 through `@duckdb/node-api` 2.0.1-r.1, SQLite through
`node:sqlite` of Node.js 26.7.0 in WAL mode, with their default settings.
Three rounds of 300 updates, one engine then the other in turn.

### 23.2 Numbers

| Round | DuckDB, median | DuckDB, 95th percentile | SQLite, median | SQLite, 95th percentile |
|---|---|---|---|---|
| 1 | 2.47 ms | 2.95 ms | 1.89 ms | 2.07 ms |
| 2 | 2.47 ms | 2.95 ms | 1.91 ms | 2.22 ms |
| 3 | 2.44 ms | 3.09 ms | 1.81 ms | 2.40 ms |

### 23.3 Decision

The speed of small writes does not stand against DuckDB as the internal
database: about 0.6 ms more per write, invisible in use. The times come from
the drivers of Node.js, to measure again through `duckdb-neo` and `rusqlite`.

## 24. Results stored in DuckDB, or in SQLite read by DuckDB

Measure made on 2026-12-25 for `docs/ideas/INTERNAL-DATABASE.md`: where to
store the results that the cells of a notebook query?

### 24.1 Method

One table of 1,000,000 rows (`BIGINT`, `INTEGER`, `DECIMAL(12,2)`, `DATE`, a
short text) and one of 50,000, without an index, written by DuckDB in its own
file, and in a SQLite file through its extension `sqlite`, the types declared
in SQLite. DuckDB 2.0.1 through `@duckdb/node-api` 2.0.1-r.1, SQLite 3.53.4
through `node:sqlite`, on an Intel Core Ultra 7 155H. Median of 5 runs, the
engines in turn.

### 24.2 Numbers

| | DuckDB | DuckDB over SQLite | SQLite alone |
|---|---|---|---|
| Write of 1,000,000 rows (one run) | 278 ms | 1,036 ms | |
| File | 8.9 MB | 47.0 MB | 47.0 MB |
| Sum by date | 3 ms | 53 ms | 394 ms |
| Join, then sum | 7 ms | 56 ms | 655 ms |
| `row_number()` by client | 40 ms | 86 ms | 795 ms |
| 100 rows after the first 900,000 | 3 ms | 195 ms | 31 ms |

### 24.3 Decision

**The results go into DuckDB's own file.** It is the fastest on every query
and five times smaller, and it alone keeps the exact decimals.

## 25. Charting libraries: size of four kinds of charts

Measure made on 2026-12-25 for `docs/ideas/CHARTS.md`: what does each library
weigh, limited to lines, bars, pie and histogram? One entry per library,
importing only what these kinds need, bundled and minified by esbuild, then
compressed by `gzip -9`.

| Library | Minified | gzip |
|---|---|---|
| D3 (`d3-scale`, `d3-shape`, `d3-array`) | 70.7 KB | 22.9 KB |
| Chart.js 4.6.4 | 198.2 KB | 68.9 KB |
| Unovis 1.9.0, components for Vue (without Vue) | 218.6 KB | 69.7 KB |
| Observable Plot 0.6.19 (without a pie) | 317.6 KB | 107.4 KB |
| ECharts 6.1.0, SVG | 602.7 KB | 209.4 KB |
| Vega-Lite 6.5.0, through `vega-embed` | 902.2 KB | 315.1 KB |
| Plotly basic 4.4.0 (its own bundle, without the histogram) | 1,206.3 KB | 404.5 KB |

No decision from the sizes alone: the page is served from the same machine,
and a chart is loaded when it is shown.

## 26. Charting libraries: eight kinds of charts, up to 1 million points

Measure made on 2026-12-25 for `docs/ideas/CHARTS.md`, with eight libraries
and eight kinds of charts (chapter 25 measured the size for the first four).

**Size**: the code of the eight charts and its library, bundled and minified by
esbuild, then compressed by `gzip -9`. Plotly and ApexCharts are taken whole,
the others by the parts they need.

| Library | gzip |
|---|---|
| Chart.js 4.6.4, with chartjs-chart-sankey 0.25.2 | 81.7 KB |
| Unovis 1.9.0 | 94.2 KB |
| Carbon Charts 1.27.28, seven kinds, style sheet included | 154.2 KB |
| ECharts 6.1.0 | 219.2 KB |
| Vega-Lite 6.5.0, seven kinds | 293.4 KB |
| ApexCharts 8.10.1, six kinds | 305.2 KB |
| AntV G2 5.4.9 | 428.3 KB |
| Plotly 4.4.0 | 1,436.2 KB |

**Time to draw**: from the call to the second frame that follows, in
milliseconds, in headless Chrome, a new page for each measure, one run (Chart.js
and ECharts in canvas, run twice, moved by 12 ms on 1 million points at most for
the first and 78 ms for the second). The reduction of the points offered by the library is on
when it has one (ECharts `minmax`, Chart.js `min-max`, G2 `lttb`).

| Library | scatter, 10,000 | line, 100,000 | line, 1 million |
|---|---|---|---|
| Chart.js | 63 | 20 | 44 |
| ECharts, canvas | 76 | 85 | 695 |
| Vega-Lite, canvas | 117 | 242 | 5,000 |
| Plotly, WebGL | 219 | 404 | 1,102 |
| Vega-Lite, SVG | 229 | 677 | 5,529 |
| ECharts, SVG | 261 | 107 | 861 |
| ApexCharts | 369 | 137 | 1,775 |
| Plotly, SVG | 378 | 90 | 356 |
| Unovis | 388 | 409 | 3,955 |
| Carbon Charts | 811 | 779 | 6,494 |
| AntV G2 | 1,770 | 330 | 1,413 |

The lines of 1 million points of Chart.js, ECharts (canvas) and ApexCharts were
checked on a capture. Carbon Charts was drawn without its style sheet.

**Fifteen kinds and a trial of our own**, the same day: area, stacked lines, both
stacked kinds in %, box plot, violin plot and heatmap are added, with a trial
written over `d3-scale`, `d3-shape`, `d3-sankey` and `d3-array`. Sizes by the same method,
in KB (1,000 bytes), each for the kinds it draws:

| Library | gzip |
|---|---|
| Trial of our own | 24.6 KB |
| Chart.js, with its three plugins | 91.4 KB |
| Unovis | 101.1 KB |
| Carbon Charts, style sheet included | 161.3 KB |
| ECharts | 232.5 KB |
| Vega-Lite | 294.3 KB |
| ApexCharts | 320.7 KB |
| AntV G2 | 429.1 KB |
| Plotly | 1,436.9 KB |

Times to draw of a second series, two runs, lowest and highest. The machine was
slower than for the table above (ECharts in SVG went from 261 to 429 ms at
least): the two series are not to be mixed.

| Library | scatter, 10,000 | line, 100,000 | line, 1 million |
|---|---|---|---|
| Trial of our own, SVG | 51 to 132 | 28 | 28 to 69 |
| Chart.js | 76 to 141 | 34 to 36 | 38 to 49 |
| ECharts, canvas | 56 to 92 | 124 to 188 | 1,294 to 1,312 |
| ECharts, SVG | 429 to 488 | 177 to 215 | 1,313 to 1,567 |
| Unovis | 398 to 517 | 507 to 593 | 2,950 to 3,282 |

The trial keeps the lowest and the highest point of each of 800 columns before it
draws a line, and draws bare circles, without tooltips.

**Decision**: a library of our own over the modules of D3, for reasons told in `docs/ideas/CHARTS.md`.

**Data in columns or in rows**, the form in which a source answers the
library, on 2026-12-25: three columns (hour, country, amount), Node.js 26.7.0,
median of 9 runs, reading by `JSON.parse`.

| Points | Size, columns | Size, rows | Reading, columns | Reading, rows |
|---|---|---|---|---|
| 36 | 1.2 KB | 2.0 KB | under 0.01 ms | 0.01 ms |
| 10,000 | 309 KB | 563 KB | 0.8 ms | 1.9 ms |
| 100,000 | 3,093 KB | 5,632 KB | 8.3 ms | 18.6 ms |

(KB of 1,024 bytes.) A chart rarely has more than a few thousand points: the
speed does not decide.

**Decision**: columns between the source and the library, as they carry their
type and allow two columns of the same name; rows or columns, as one prefers, for
who gives the data (`docs/ideas/CHART-LIBRARY.md`, section 4).

## 27. Results of a notebook, written and read again by its file

The store of the results of the notebooks (`crates/connectors/src/duckdb/results.rs`,
`docs/roadmaps/NOTEBOOK.md`, section 6), on 2026-12-26, DuckDB 2.0.1, Windows 11.

### 27.1 A million rows

Six columns (`INT`, two `VARCHAR`, `DECIMAL(10,2)`, `DATETIME(6)`, `DOUBLE`) received as
texts, in chunks of 10,000 rows; each value is converted, then read again to prove that
nothing is lost, in the statement that writes it. Test `measures_a_million_rows`
(`--ignored --nocapture`), development build: Prisme without optimisation, DuckDB with.

| Operation | Time |
|---|---|
| Write 1,000,000 rows | 4.1 to 4.5 s |
| Put the result in the place of the former one | 7 ms |
| Read 1,000 rows from the row 900,000 | 12 ms |
| Read every row, by chunks of 10,000 | 5.0 s |

The file takes 18 MB. Reading every row took 9.7 to 10.3 s while each value went through
the general reader of the connector; the texts are now read by vectors.

### 27.2 Process killed

A process replaces the result of a cell again and again, 6,000 rows a run in three
chunks, and tells each run once in place. Killed 60 times, 150 to 350 ms after its start
(test `keeps_a_whole_result_when_killed`): 288 runs told, none lost; the result was always
whole, of a single run, with its number. 48 of the kills left the table of the run being
filled, which the next opening cleans.

## 28. Large results in the page: reading of the messages, memory

A notebook shows the grids of its cells together (`docs/roadmaps/NOTEBOOK.md`,
decisions 22 and 23): five results of 1 million rows were the measure to pass.
On 2026-12-26, Windows 11, Chromium without a window driven by
`design/capture/devtools.mjs`, release build of Prisme, MariaDB 11.8 in Docker;
one measure of each case.

### 28.1 Reading of the rows

**Problem**: a million rows of an integer, a text and a decimal kept the main
thread busy 15.3 s out of 17.1 s, in `JSON.parse`, and five of them did not end
in 140 s. The cost grew with the rows already read: the profile of 100,000 rows
showed 0.3 s.

`JSON.parse` alone, in the page, over 1,000 messages of 1,000 rows (time of the
first 250, 500, 750 and 1,000 messages):

| Columns | Time (ms) |
|---|---|
| an integer | 136, 259, 508, 702 |
| a text of 20 characters | 76, 136, 184, 231 |
| both, and a decimal | 4,584, 7,380, 12,519, 22,123 |

The last case, measured again in another page, took 10.8 s. The slowness needs the
mix of the columns: short texts that are numbers beside other short texts.

**Fix**: `web/src/api/rowsText.ts` reads the rows of the messages, and those of
the answers that give back a saved result: the form of the server is known, each
text is cut from the message, and `JSON.parse` keeps the texts with an escape and
every other message.

| Rows | `JSON.parse` | `readRows` |
|---|---|---|
| 1 million, integer, text, decimal | 10,807 ms | 566 ms |
| 1 million, two texts of 20 and 107 characters | 163 ms | 318 ms |

The second case is slower by 0.15 s for a million rows. The first one is that of
most tables.

**Memory**: the texts cut from a message keep it in memory (28.2).

### 28.2 Memory of a result

Heap of the page after a collection, and private memory of its process, for
1 million rows each, received one after the other in the same page:

| Columns | Text received | Heap | Process | Estimate |
|---|---|---|---|---|
| an integer | 12.0 MB | 58.3 MB | 74.0 MB | 76.0 MB |
| a text of 20 characters | 24.9 MB | 58.4 MB | 90.8 MB | 88.9 MB |
| an integer, a decimal, a text | 48.0 MB | 109.8 MB | 167.9 MB | 168.0 MB |
| two long texts | 101.8 MB | 82.2 MB | 191.0 MB | 193.8 MB |

The messages kept are outside the heap, inside the process.

**Decision**: the estimate shown beside the volume received is this volume, plus
36 bytes a row and 28 bytes a cell (`memoryEstimate`, `selectors.ts`): within 3 % of
the process on these four cases.

### 28.3 Five cells of 1 million rows

An integer, a text and a decimal per row, 237 MB of text in all, the five cells on
one connection, one after the other:

| | Time | Heap |
|---|---|---|
| Reception | 24.5 s | 550 MB |
| Opening of the notebook, first grid | 1.0 s | |
| Opening of the notebook, last row | 24.3 s | 549 MB |

During the reception, a timer of 50 ms was never late by more than 245 ms: the page
stays usable.

**Decision**: the page holds them, so every unfolded grid is loaded whole; loading
only the grids on screen is not needed.

## 29. Files of the compiled interface

**Problem**: with the notebooks, two files passed the 500 KB from which Vite
warns: `codemirror` (652 KB), with the Markdown, HTML, CSS and JavaScript
languages of the text cells, and `index` (526 KB), the code of Prisme.

**Fix**, on 2026-12-26 (Vite 8.4.5): the view of a notebook is loaded with the first
one shown (`App.vue`), and what only its text cells use has a file of its own
(`vite.config.ts`).

| File | Before | After | Loaded |
|---|---|---|---|
| `index` | 526 KB | 481 KB | at once |
| `codemirror` | 652 KB | 468 KB | at once |
| `vendor` | 296 KB | 161 KB | at once |
| `notebook-text`, `notebook-view` | | 367 KB | with the first notebook |

With the syntax of GitHub in the Markdown cells (2026-12-26), `notebook-text` and
`notebook-view` take 431 KB together, still read with the first notebook.

The page loads 364 KB less when no notebook is open. (KB of 1,000 bytes, minified.)

## 30. Lines of Abscisse, up to 1 million points

**Measure**, on 2026-12-27, in headless Chrome: 1 million rows in columns, already in
the page, drawn by the core of Abscisse in a frame of 1,000 by 300 pixels. Median of
three runs, the drawing from `createChart` to the state `drawn`, then again after a
change of width.

| X | Drawing, first version | Drawing | Drawn again | SVG |
|---|---|---|---|---|
| numbers | 0.9 s | 0.6 s | 0.1 s | 43 KB |
| dates, to the second | 5.3 s | 2.1 s | 0.2 s | 46 KB |
| dates, 8 stacked series | 2.2 s | 1.1 s | 0.2 s | 1.1 MB |

**Problem**: the dates were read twice, once for the time they cover and once for their
place, each time through several forms and a `Date`.

**Fix**: a date written in digits is recognised at once, and its day checked by
arithmetic; the time covered no longer groups the values first.

**Decision**: beyond four points per pixel of width, the first, the last, the lowest and
the highest points of each column of pixels are kept: the line covers the same pixels, no
peak is lost, and the chart says that it is reduced. The computation stays in the page:
Prisme groups large results in the Pivoteur, in its Worker, before they reach a chart.

## 31. Bars of Abscisse, up to 1 million rows

**Measure**, on 2026-12-27, as in section 30: headless Chrome, a frame of 1,000 by 300
pixels, median of three runs.

| Rows | Drawing | Drawn again | SVG |
|---|---|---|---|
| 100,000 names, one bar each | 0.07 s | 0.02 s | 81 KB |
| 100,000 dates, 8 stacked series | 0.24 s | 0.08 s | 686 KB |
| 1,000,000 dates grouped by day, 8 stacked series | 0.37 s | 0.03 s | 82 KB |

**Decision**: the bars of a series make one path, in place of one element per bar. When
each bar has less than a pixel, the highest and the lowest of each column of pixels are
kept, and the chart says that it is reduced.

## 32. Tooltip of Abscisse, up to 1 million points

**Measure**, on 2026-12-27, in headless Chrome, a frame of 1,000 by 320 pixels: 200
moves of the pointer across the chart. The time goes from the event to the page laid out
again, tooltip and guides included, without the painting.

| Chart | Median | 95% of the moves under | Longest |
|---|---|---|---|
| line of 1,000,000 points | 0.4 ms | 0.7 ms | 7.4 ms |
| 24 lines of 500 points | 1.0 ms | 1.5 ms | 2.6 ms |
| 10,000 bars | 0.3 ms | 0.5 ms | 2.1 ms |
| 4 lines of 24 points | 0.3 ms | 0.4 ms | 0.7 ms |

**Decision**: the tooltip is computed at each move, without a delay nor an index of the
points: a frame lasts 16 ms at 60 images per second. In a chart that is reduced, only the
points drawn are read, which keep the peaks.

## 33. Periods of the Pivoteur and figures of the charts, 1 million rows

**Measure of the periods**, on 2026-12-27, `bench/periods` (engine native, one thread,
fastest of three passes): `SUM` of an amount by period in the rows and by channel, of
which there are four, in the columns. The first table reads the dates.

| Precision | Periods | First table | Table | With the periods without a row | Periods added |
|---|---|---|---|---|---|
| month | 36 | 246.1 ms | 8.8 ms | 9.2 ms | 0 |
| day | 1,096 | 63.4 ms | 10.7 ms | 12.0 ms | 0 |
| 5 months | 8 | 74.5 ms | 10.6 ms | 10.5 ms | 0 |
| hour | 26,304 | 105.3 ms | 24.7 ms | 26.0 ms | 0 |
| 30 minutes | 52,364 | 114.9 ms | 41.0 ms | 42.3 ms | 244 |
| 20 minutes | 77,764 | 174.5 ms | 51.4 ms | 62.7 ms | 1,148 |
| 10 minutes | 141,555 | 216.6 ms | 90.2 ms | 94.5 ms | too many: none |
| day of the week | 7 | 55.0 ms | 7.7 ms | 7.6 ms | 0 |

The free slices and the periods without a row leave the other tables as fast: the profiles
of `bench/widths` take 368 and 375 ms ("high"), 128 and 133 ms ("low") in two runs,
against 500 and 363 ms, 134 and 131 ms before them (commit `33e5c7bd`).

**Measure of the sources of a chart**, on 2026-12-27, in Node.js, without a Worker: the
first answer to a question, on 1,000,000 instants spread over 3 years.

| Question | `pivotSource`, engine in WebAssembly | `dataSource`, in the page |
|---|---|---|
| `SUM` by month | 905 ms, the reading of the dates and of the amounts included | 2,320 ms |
| `SUM` by day and by country | 137 ms | 1,494 ms |
| `SUM` by 20 minutes | 437 ms | 1,843 ms |

**Decision**: the periods without a row are added by the engine, up to 100,000, and the
charts of Prisme take their figures from it: they come faster, and in the Worker the page
stays free. `dataSource` serves the pages that use Abscisse without Prisme.

## 34. Pie of Abscisse, up to 125,000 slices

**Measure** on 2026-12-27, in Node.js, median of seven passes, 900 × 400 pixels: the tree
of the slices, prepared once per answer, then the layout, computed again at each drawing.
"Autres" is at its defaults (under 2%, beyond 8 slices), then off.

| Slices of the data | Tree | Layout | Shapes | Layout, "Autres" off | Shapes |
|---|---|---|---|---|---|
| 20, one level | under 0.1 ms | 0.3 ms | 27 | 0.3 ms | 60 |
| 100,000, one level | 70 ms | 102 ms | 27 | 116 ms | 75 |
| 1,000, three levels | 0.5 ms | 5.5 ms | 759 | 6.9 ms | 1,222 |
| 125,000, three levels | 60 ms | 11 ms | 722 | 60 ms | 7,570 |

**Decision**: a parent never shows more slices than there are colors, the smallest ones
gathered, and what a slice thinner than half a pixel holds is not drawn: the number of
shapes stays bounded whatever the data. 100,000 slices on one level are sorted at each
drawing, which is slow but rare, and tells nothing that a pie can show.

## 35. Classes of numbers

**Measure** on 2026-12-27, in Node.js, without a Worker: the first answer to a question,
`COUNT` on 1,000,000 decimals between 0 and 1,000, in this order.

| Question | `pivotSource`, engine in WebAssembly | `dataSource`, in the page |
|---|---|---|
| 20 classes | 474 ms, the reading of the numbers included | 997 ms |
| 20 classes, by 4 series | 89 ms | 996 ms |
| Width of 0.1, 10,001 classes | 169 ms | 1,046 ms |

**Decision**: the classes are numbered as the periods of dates are, by one computation on
exact decimals, without a path of their own for floats: they cost no more than a period.

## 36. Sankey of Abscisse, up to 12,500 flows

**Measure** on 2026-12-27, in Node.js, median of five passes, 900 × 400 pixels: the graph,
prepared once per answer with its search for a loop, then the layout, computed again at each
drawing.

| Nodes | Flows | Graph | Layout |
|---|---|---|---|
| 16 | 48 | 0.1 ms | 6 ms |
| 110 | 1,000 | 1.0 ms | 43 ms |
| 410 | 4,000 | 3.6 ms | 289 ms |
| 525 | 12,500 | 11 ms | 1,298 ms |

**Decision**: beyond 5,000 flows the chart is refused by a message. The page would freeze at
each change of size, for a drawing where no flow can be told from another.

## 37. Abscisse in Prisme: size, charts of a notebook

**Size** on 2026-12-27, bundled and minified by esbuild, D3 included, then compressed by
`gzip -9`, as in section 25. The libraries there were limited to four kinds, where Abscisse has
its six, its settings and its tooltip.

| File | Minified | gzip |
|---|---|---|
| Core and `dataSource`, in one file | 178.0 KB | 66.6 KB |
| `abscisse/vue`, of `npm run build`, without the core | 1.4 KB | 0.6 KB |
| `abscisse/element`, likewise | 1.8 KB | 0.8 KB |
| `abscisse/palette`, likewise, without the color of a text over another | 6.6 KB | 3.0 KB |
| Chunk of the interface of Prisme, loaded with the first chart | 174.1 KB | 64.1 KB |

**Charts of a notebook** on 2026-12-27, in Chrome: a SQL cell of 100,000 rows, and ten chart
cells of its result, bars by month. The notebook is scrolled from one chart to the next.

| | |
|---|---|
| Workers alive at the same time | 3 at most |
| From the scroll to the chart drawn, two charts that were not yet in view | 212 and 247 ms |

**Decision**: a chart starts its Worker when it comes on screen and stops it when it leaves
(`utils/onScreen.ts`), its last drawing kept. Ten Workers would each hold a copy of the
100,000 rows.

## 38. Units and heatmap of Abscisse, up to 10,000 cells

**Measure**, on 2026-12-27, in headless Chrome: a frame of 1,000 by 400 pixels, median of five
drawings, from `createChart` to the page laid out again. Then 200 moves of the pointer across each
chart, the page laid out again too, without the painting.

| Chart | Drawing | Move, median | 95% of the moves under | SVG |
|---|---|---|---|---|
| 400 discs in a half circle | 4 ms | 0.8 ms | 1.3 ms | 27 KB |
| 5,000 discs in a grid | 20 ms | 1.9 ms | 2.3 ms | 260 KB |
| 5,000 discs in a half circle | 41 ms | 2.3 ms | 4.6 ms | 310 KB |
| 5,000 discs in groups | 38 ms | 0.6 ms | 4.7 ms | 300 KB |
| 5,000 discs in a heart | 91 ms | 0.4 ms | 5.6 ms | 309 KB |
| 5,000 people in columns | 124 ms | 9.9 ms | 34.7 ms | 1,141 KB |
| 5,000 images | 201 ms | 1.0 ms | 1.6 ms | 1,241 KB |
| heatmap of 168 cells | 7 ms | 0.8 ms | 1.4 ms | 23 KB |
| heatmap of 10,000 squares | 72 ms | 1.1 ms | 1.7 ms | 1,461 KB |
| heatmap of 10,000 hexagons | 53 ms | 1.0 ms | 1.5 ms | 701 KB |
| calendar of 10 years | 88 ms | 0.2 ms | 0.3 ms | 538 KB |

**Decision**: units go up to 5,000 marks (`MOST_MARKS`), and are refused beyond by a message; 400
at most are drawn unless asked, each one then standing for more. The heatmap has no limit of its
own. At 5,000 outlines, one move in twenty misses an image or two of the screen, which is accepted
at the very end of the range.

**Chunk of the interface of Prisme**, loaded with the first chart, with the three kinds: 225.7 KB
minified and 83.6 KB with `gzip -9`, against 174.1 KB and 64.1 KB before (section 37).

## 39. Files of the interface: only what is on screen is loaded at once

**Problem**, on 2026-12-27 (Vite 8.4.5): with the charts, `index` came back above the 500 KB from
which Vite warns (572 KB). Reading what the page loads showed worse, behind the warning: it loaded
the five languages and the whole of Abscisse as soon as it opened.

- The name and the flag of every language, read at once by the choice of the language, were in the
  file of its messages: reading them loaded the messages.
- The palettes of Abscisse, read by the preferences, were in the file of the charts.
- The windows (preferences, connections, library, profile), the Pivoteur and the data explorer
  were in `index`, whether opened or not.

**Fix**: one rule for the whole interface (`vite.config.ts`, `utils/onceTrue.ts`).

- At once: the page as it opens, and what it is made of (`index`, `ui`, the libraries).
- One file per language, for its messages alone.
- One file per screen opened on demand (window, panel, chart, notebook), loaded with its first
  opening; the component then stays in the page, with what the user left in it.
- One file per family of libraries; those of one screen alone are loaded with it.

| Loaded at once, interface in French | Before | After |
|---|---|---|
| Prisme (`index`, `ui`) | 572 KB | 323 KB |
| Languages | 742 KB (five) | 293 KB (French, and English, the fallback) |
| Abscisse | 226 KB | 5 KB (palettes) |
| Libraries (`codemirror`, `reka-ui`, `vendor`, `vue`) | 1,039 KB | 1,039 KB |
| **Total** | **2,579 KB** | **1,661 KB** |

| Loaded with its first opening | Size |
|---|---|
| Pivoteur | 72 KB |
| Preferences, with the preview of the charts | 94 KB, and Abscisse, 220 KB |
| Connections | 43 KB |
| Library | 25 KB |
| Data explorer | 19 KB |
| Profile | 3 KB |
| First chart | 83 KB, and Abscisse, 220 KB |
| First notebook | 438 KB |

KB of 1,000 bytes, minified. The files requested were read in headless Chrome, screen by screen:
each is requested once, at the first opening.

**Decision**: a new window or panel that is not on screen when the page opens follows the rule
(`defineAsyncComponent`, with `onceTrue` when it stays in the page). The largest file is
`codemirror` (468 KB), under the warning, whose limit stays as it is.

## 40. Data of a chart watched by Vue

**Question**, on 2026-12-27: `<AbscisseChart>` draws again when its data change in place, a value
included (`docs/roadmaps/ABSCISSE-OPENING.md`, decision 8). What does Vue take to watch them?

Data made by `reactive`, 4 columns, watched on two levels (`deep: 2`: the rows, then their values).
Median of 7, Vue 3.5.48, Node 26.7. "Change": one value changed, until the chart is told.

| Rows | Form | First watch | Change |
|---|---|---|---|
| 1,000 | rows | 7 ms | 9 ms |
| 1,000 | columns | 0.3 ms | 0.2 ms |
| 10,000 | rows | 75 ms | 61 ms |
| 10,000 | columns | 0.9 ms | 0.9 ms |
| 100,000 | rows | 879 ms | 774 ms |
| 100,000 | columns | 14 ms | 15 ms |

Each row is an object of its own, which Vue follows value by value; a column is one list.

**Decision**: everything reactive is watched, as the size of most charts asks nothing better. Data
that are not reactive (`shallowRef`) and sources (`dataSource(rows)`) are not walked through at all:
the README gives them for more than some 10,000 rows, and says that columns cost less. Prisme gives
its charts a source.

## 41. Size of Abscisse in one file

**Question**, on 2026-12-27: what does a page download when it loads Abscisse from a CDN, D3 and
`<abscisse-chart>` included (`docs/roadmaps/ABSCISSE-OPENING.md`, decision 11)?

`packages/abscisse/dist/abscisse.js`, built by Vite 8.4.6 for ES2023.

| File | Plain | gzip -9 | Brotli |
|---|---|---|---|
| Names shortened, spaces kept (what Vite does for a module) | 318 kB | 99 kB | 84 kB |
| Spaces removed too | 229 kB | 85 kB | 74 kB |

The whole package weighs 235 kB to download and 743 kB once installed, declarations included.

**Decision**: the spaces go (`output.minify` in `vite.single.config.ts`), as nobody builds this file
again. The modules of the npm package keep them: the application that takes them has a build of its
own.
