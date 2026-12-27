# Abscisse in public: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | 🚧 Under way | 2026-12-27 | 2026-12-27 | — | 2026-12-27 | — |
>
> **Left**: the trial of the charts in Prisme by the maintainer, then steps 3 to 6.

The course of the work and its outcome are in the [conclusion](#conclusion).

Abscisse, the charting library of `packages/abscisse/`, goes public: a package on npm, a repository of its own, a site. It follows `docs/roadmaps/ABSCISSE.md` and `docs/roadmaps/ABSCISSE-KINDS.md`; what was said of it before is in `docs/ideas/CHART-LIBRARY.md`, section 9. Steps are ticked as they are done (⬜ to do, ✅ done).

## Decisions

1. **For any developer.** Abscisse is announced once its documentation is whole and its site is online; until then, it is published without being announced.
2. **npm first, from this repository**, then the repository `sfaut/abscisse` when the work on the site starts. The API still changes, and one commit changes it here together with its use in Prisme. The site asks for the repository: its address, `sfaut.github.io/abscisse`, is that of a [repository named `abscisse`](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages).
3. **Name**: `abscisse`, free on npm on 2026-12-27. npm may refuse a name [close to another one](https://docs.npmjs.com/package-name-guidelines), and `abscissa` exists: only the publication tells. Fallback: `@sfaut/abscisse`, under the account of the maintainer.
4. **Versions of its own**, from v0.1.0. In v0.x, a minor version may change the API, and its notes say how to follow. v1.0.0 comes once the API has held for others than Prisme.
5. **The maintainer publishes the first version** by hand, with two factors. A version cannot be used again once published, and a package is only [freely withdrawn within 72 hours](https://docs.npmjs.com/policies/unpublish). The CI of the new repository publishes the next ones, by [trusted publishing](https://docs.npmjs.com/trusted-publishers): no secret is kept.
6. **No tag and no GitHub release of Abscisse in this repository**: any release starts the CI of Prisme (`.github/workflows/ci.yaml`), which refuses a version other than its own.
7. **One property, `data`**, in the three forms of the library, `createChart`, `<AbscisseChart>` and `<abscisse-chart>`: rows, columns, or a source that reads the figures, as that of the Pivoteur. The word "provider" leaves the library and Prisme.
8. **`data` is live in Vue**: a row added or taken away, or a value changed, draws again, once for all the changes of a task. Before, a `push` into the array changed nothing on the screen (tried on 2026-12-27). Watching every value takes 9 ms for 1,000 rows of 4 columns, 61 ms for 10,000 and 774 ms for 100,000, fifty times less in columns (`docs/reference/PERFORMANCES.md`, section 40): data that are not reactive, or a source made from the rows, spare it.
9. **Global consistency is the first rule of the names**, public and internal: one name per notion, one notion per name, one form per role (`docs/ideas/ABSCISSE-NAMES.md`).
10. **Modern JavaScript only**: ES modules and ES2023, without CommonJS nor a global script. The README names the oldest browsers and version of Node.
11. **A single file**, D3 and `<abscisse-chart>` included, an ES module too, which jsDelivr and unpkg serve by default: a page uses Abscisse without installing anything.
12. **Usable by an AI**: a JSON Schema of the settings, drawn from the types; a check without drawing, which gives every error at once (path, value given, values expected); a short guide in the package; `llms.txt` and the pages in Markdown on the site. An MCP server waits for a real need.
13. **Site in English, whole from its first version**: quick start, one page per kind, playground. Technical and modern style, with day and night modes: that of the system, and a button.
14. **The documentation is read, the playground is handled.** Beside each chart of the documentation, its data (read-only) and its code; a button opens it in the playground, in a new tab, with its data and its settings to change. The playground has no server; its link holds the data, which the page says, and never runs code.

## Steps

### 1. Names and API

- ✅ Lexicon and proposal of names, `docs/ideas/ABSCISSE-NAMES.md`, validated by the maintainer.
- ✅ Public names, then internal ones, in Abscisse and in Prisme together. The saved charts of Prisme keep their meaning, which a test checks.
- ✅ `data` in the three forms, under one suite of tests, and live in Vue; its measure in `docs/reference/PERFORMANCES.md`.
- ✅ JSON Schema (`packages/abscisse/schema.json`), written from the types and from the rules that check the settings, and `checkChart`, which gives every error at once; a test compares both, key by key.

### 2. Package

- ✅ Single file (decision 11), `dist/abscisse.js`: 229 kB, 85 kB once compressed (`docs/reference/PERFORMANCES.md`, section 41). The licenses of D3 go with it.
- ✅ `package.json`: publication allowed, repository, page, keywords. README on its own, without a link that only works in this repository. Changelog. Guide for an AI, `GUIDE.md`, whose examples are run by the tests.
- ✅ Trial of the packed file, outside this repository, on 2026-12-27: modules, Vue, element, types (as Node and as a bundler resolve them), single file in Chrome, import in Node 20, 22 and 26. The declarations lacked the extensions that Node asks for: the build adds them.
- ✅ Trial by an AI, with the guide and the schema alone, on 2026-12-27: 22 charts asked in plain words, in French and in English, all accepted by `checkChart` at the first try. Its hesitations completed the guide and the descriptions of the settings. One drawing was wrong, by the library: the name under a large needle gauge was cut.

### 3. v0.1.0 on npm

- ⬜ `master` pushed, with the agreement of the maintainer, so that the link to the code works.
- ⬜ Content of the package submitted to the maintainer, then published by them (decision 5), or under the fallback name (decision 3).
- ⬜ Installation from npm tried in an empty project, and the single file from both CDNs.

### 4. Repository `sfaut/abscisse`

- ⬜ Creation by the maintainer; history of the folder taken out by `git subtree split`.
- ⬜ CI: format, lint, types, tests, build, publication on a tag. Trusted publisher declared on npm by the maintainer.
- ⬜ Prisme takes Abscisse from npm, with a local setting to try a copy of the repository; `packages/abscisse/` leaves this repository, with its job of the CI and its lines of the documents.

### 5. Site

- ⬜ Three proposals made with `frontend-design`, with real charts, by day and by night; one chosen by the maintainer.
- ⬜ Tool of the site chosen on its current versions.
- ⬜ Quick start: a whole page to copy, from a CDN, with its chart; then the same chart by npm, Vue and the element; first changes. Every example is run by the tests.
- ⬜ One page per kind: data in rows or in columns, without and with a computation, by day and by night side by side, in a frame to resize.
- ⬜ Every option shown, one small chart per value on the same data; the options shared by the kinds on pages of their own. A test checks that none is forgotten.
- ⬜ Playground: chart received from a page, or data pasted (CSV, JSON); code to copy, SVG, link to share.
- ⬜ From the playground to JSFiddle, CodePen or StackBlitz, sent by the browser at the click alone; each service tried first.
- ⬜ Check on a phone, by keyboard, by day and by night.

### 6. Announcement

- ⬜ Trial of the whole by the maintainer, then the announcement.

## After

The kind `alluvial`, right after v0.1.0 (`docs/ideas/ABSCISSE-NAMES.md`): one column per axis, without preparing the flows. Other wrappers (React, Alpine, then on demand), maps, kinds to come: `docs/ideas/CHART-LIBRARY.md`.

## Conclusion

Written on 2026-12-27; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-27 | Roadmap created, plan validated, work started |
| 2026-12-27 | Steps 1 and 2 done: names and API, package |
| not yet | Finished |

**Left**: steps 3 to 6.
