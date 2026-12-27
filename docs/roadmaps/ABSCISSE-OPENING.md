# Abscisse in public: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | 📝 Planned | 2026-12-27 | — | — | 2026-12-27 | — |
>
> **Left**: everything; the plan is to be validated.

The course of the work and its outcome are in the [conclusion](#conclusion).

Abscisse, the charting library of `packages/abscisse/`, goes public: a package on npm, a repository of its own, a site. It follows `docs/roadmaps/ABSCISSE.md` and `docs/roadmaps/ABSCISSE-KINDS.md`; what was said of it before is in `docs/ideas/CHART-LIBRARY.md`, section 9. Steps are ticked as they are done (⬜ to do, ✅ done).

## Decisions

1. **For any developer.** Abscisse is announced once its documentation is whole and its site is online; until then, it is published without being announced.
2. **npm first, from this repository**, then the repository `sfaut/abscisse` when the work on the site starts. The API still changes, and one commit changes it here together with its use in Prisme. The site asks for the repository: its address, `sfaut.github.io/abscisse`, is that of a [repository named `abscisse`](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages).
3. **Name**: `abscisse`, free on npm on 2026-12-27. npm may refuse a name [close to another one](https://docs.npmjs.com/package-name-guidelines), and `abscissa` exists: only the publication tells. Fallback: `@sfaut/abscisse`, under the account of the maintainer.
4. **Versions of its own**, from v0.1.0. In v0.x, a minor version may change the API, and its notes say how to follow. v1.0.0 comes once the API has held for others than Prisme.
5. **The maintainer publishes the first version** by hand, with two factors. A version cannot be used again once published, and a package is only [freely withdrawn within 72 hours](https://docs.npmjs.com/policies/unpublish). The CI of the new repository publishes the next ones, by [trusted publishing](https://docs.npmjs.com/trusted-publishers): no secret is kept.
6. **No tag and no GitHub release of Abscisse in this repository**: any release starts the CI of Prisme (`.github/workflows/ci.yaml`), which refuses a version other than its own.
7. **`data` beside `provider`**, in the three forms of the library: `createChart`, `<Abscisse>` and `<abscisse-chart>`. It takes rows or columns, as `dataProvider` does, which it spares. `provider` stays for the other sources; both at once are refused with a message.
8. **`data` is live in Vue**: a row added or taken away, or a value changed, draws again, once for all the changes of a task. Today, only another `provider` does: a `push` into the array changes nothing on the screen (tried on 2026-12-27). Watching every value takes 4 ms for 1,000 rows of 4 columns, 46 ms for 10,000 and 580 ms for 100,000: beyond, the documentation advises a `provider` made from a new array.
9. **A single file**, D3 included, for a page without a build: a classic script that gives `Abscisse` and defines `<abscisse-chart>`.
10. **Site in English, whole from its first version**: presentation, documentation, playground. The playground has no server; its link holds the data, which the page says, and never runs code.

## Steps

### 1. API, read as a newcomer

- ⬜ `data` in `createChart`, `<Abscisse>` and `<abscisse-chart>`, with its tests (decisions 7 and 8), and its measure in `docs/reference/PERFORMANCES.md`.
- ⬜ Review of every public name, default and message. Already seen: the groups of options do not always bear the name of their kind (`line` for `lines`, `heat` for `heatmap`), and `area`, `areaOpacity` and `absent` stand outside `line`.
- ⬜ List of the changes proposed, submitted to the maintainer, then made in Abscisse and in Prisme. The saved settings of the charts of Prisme keep their meaning.

### 2. Package

- ⬜ Single file (decision 9), with its size in `docs/reference/PERFORMANCES.md`.
- ⬜ `package.json`: publication allowed, repository, page, keywords. README on its own, without a link that only works in this repository.
- ⬜ Trial of the packed file, outside this repository: modules, Vue, element, types, single file, import on a server.
- ⬜ Changelog of Abscisse.

### 3. v0.1.0 on npm

- ⬜ Content of the package submitted to the maintainer.
- ⬜ Publication by the maintainer (decision 5), or under the fallback name (decision 3).
- ⬜ Installation from npm tried in an empty project.

### 4. Repository `sfaut/abscisse`

- ⬜ Creation by the maintainer; history of the folder taken out by `git subtree split`.
- ⬜ CI: format, lint, types, tests, build, publication on a tag. Trusted publisher declared on npm by the maintainer.
- ⬜ Prisme takes Abscisse from npm, with a local setting to try a copy of the repository; `packages/abscisse/` leaves this repository, with its job of the CI and its lines of the documents.

### 5. Site

- ⬜ Three proposals of style, one chosen by the maintainer.
- ⬜ Tool of the site chosen on its current versions.
- ⬜ Presentation, with charts to handle.
- ⬜ Documentation: start, one page per kind, data and providers, wrappers, options drawn from the types.
- ⬜ Playground: data (examples, CSV or JSON pasted) and options on one side, chart on the other; code to copy, SVG, link to share.
- ⬜ Check on a phone, by keyboard, in light and dark.

### 6. Announcement

- ⬜ Trial of the whole by the maintainer, then the announcement.

## After

Other wrappers (React, Alpine, then on demand), maps, kinds to come: `docs/ideas/CHART-LIBRARY.md`.

## Conclusion

Written on 2026-12-27; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-27 | Roadmap created |
| not yet | Work started |
| not yet | Finished |

**Left**: everything.
