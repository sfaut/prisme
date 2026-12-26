# Update: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-20 | 2026-12-20 | 2026-12-23 | — | v0.21.0 (2026-12-22), step 6 in v0.22.0 (2026-12-23) |

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on the update of Prisme from the interface: warn when a new version exists, offer to download and install it, show the history of the versions. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done). The work is done on the local branch `app-update`: a session that resumes it switches to that branch, reads this file and starts again from its first box ⬜. The state of the work lives in the repository only (boxes, dated decisions, one commit per reason), never in a conversation.

Prisme is a single executable. The CI attaches to each release `prisme-vX.Y.Z-windows-x86_64.exe`, `prisme-vX.Y.Z-linux-x86_64` and `prisme-vX.Y.Z-macos-universal` (`.github/workflows/ci.yaml`, job `release`). `GET /api/version` gives the current version; `reqwest` (rustls) is already a dependency of `connectors`.

## Decisions

Decided on 2026-12-20.

1. **Source of the versions**: the GitHub API of `sfaut/prisme`, without a token (60 requests per hour and per IP address, far above one check per day).
2. **Mode of installation**, a setting of the user with three values: warn only, download and offer the installation (default), install automatically.
3. **Option `--no-update-check`**: it wins over the settings; no request is sent.
4. **Integrity**: the job `release` of the CI attaches a file `SHA256SUMS`; an executable whose digest differs is refused.
5. **Where the installation is disabled**: under Docker and in an installation managed by a package, only the warning stays (detection to settle: `/.dockerenv`, executable that cannot be written).
6. **Safety**: before installing, a copy of the internal database (WAL flushed) and the old executable kept as `prisme.old`; the installation waits until no query, transaction or export runs; a rollback puts both back, at the request of the user or when the new version does not start; an internal database newer than the executable is restored from its copy, else Prisme refuses to start with a clear message.
7. **Release notes** stay in English (content of the repository); only the titles and buttons of the interface are translated. The popover of an update shows the note of the release only, which reproduces the section of `docs/CHANGELOG.md` of its version; the section "Versions" of the preferences shows the changelog as a vertical timeline.
8. **Breaking changes**: the list of the releases is read in one call; the popover shows a block "Breaking changes" built from the lines `Breaking:` of the intermediate versions not installed, if any. The user can always refuse ("Later", "Ignore this version").
9. **Markdown**: no library exists in the project. The crate `markdown` (markdown-rs, CommonMark, raw HTML and `javascript:` links refused by default) renders on the server the body of a release and the embedded changelog; the interface receives HTML. A single `v-html`, isolated in the component `ReleaseNotes.vue`; the options by default are checked in the documentation of the crate when it is added.
10. **Several tabs**: during the installation the other tabs show that Prisme restarts, then reconnect by themselves. The new executable restarts with the same arguments.
11. **Offline installation** from an executable already downloaded: set aside (`docs/ideas/QUESTIONS.md`).

## Steps

### 1. Documents

- ✅ This file, listed in `CLAUDE.md`.
- ✅ Entry in `docs/ideas/QUESTIONS.md`: installation from an executable already downloaded.

### 2. Releases and versions (server)

- ✅ Module `updater`: reads the releases of GitHub, compares the versions (semver), chooses the asset of the platform.
- ✅ Crate `markdown`: rendering of the notes, tests (a `<script>` and a `javascript:` link come out inert), entry in `docs/reference/DEPENDENCIES.md`.
- ✅ Settings in the internal database: check enabled, mode of installation, version ignored, last version whose notes were seen.
- ✅ Check at the start then once a day while Prisme runs (again within the hour after a failure), never blocking, silent when offline; option `--no-update-check`.
- ✅ Routes `GET /api/update` (available version, notes, size, breaking changes, date of the last check) and the settings.
- ✅ Changelog embedded in the executable, served rendered.

### 3. Download and installation (server)

- ✅ `SHA256SUMS` attached by the job `release` of the CI.
- ✅ Download as a stream into a temporary file of the data folder, with a progress reported like the exports; check of the digest.
- ✅ Detection of Docker and of a managed installation.
- ✅ Copy of the internal database and of the executable before the installation.
- ✅ Waiting for the end of the queries, transactions and exports; list and confirmation when the user installs.
- ✅ Replacement of the executable and restart with the same arguments.
- ✅ Rollback; restoration of the database at the start when it is newer than the executable.
- ✅ Test of a database of the oldest published version raised to the current schema.

### 4. Interface

- ✅ Pill of the top bar, then popover (notes, breaking changes, size, progress, buttons); the page reads `GET /api/update` again as soon as its browser tab becomes visible again (the server answers from its memory: no request to GitHub), and every 10 s while visible.
- ✅ Entry "Check for updates" of the account menu.
- ✅ Section "Updates" of the preferences (check, mode, ignored version, last check, rollback).
- ✅ Section "Versions" of the preferences: installed version and platform with a copy button, vertical timeline of the versions.
- ✅ Preferences opened once on the section "Versions" after an update.
- ✅ Other tabs: restart message, automatic reconnection.
- ✅ Texts in the five languages (tested for parity), light and dark modes checked, the popover also at an emulated scale of 150 % (CSS zoom: the real device scale could not be set from the browser tool).

### 5. Close

- ✅ `docs/guides/DEVELOPER.md` and `README.md` up to date (`docs/CHANGELOG.md` gets its entry when the version is published); checks of the repository (`cargo fmt`, `cargo clippy` with and without `--all-targets`, `cargo test`, `npm run format`, `lint`, `type-check`, `test:unit`).

### 6. A release announced only once complete (next version)

Asked on 2026-12-22, at the publication of v0.21.0. A release is published before the CI attaches its files (about 25 minutes, longer or never when a job fails). Meanwhile Prisme announces the version, without its size nor **Download**, gives no reason, and keeps that state until its next check, 24 hours later. The version must not be announced before it is complete: the three executables and `SHA256SUMS`.

Decided on 2026-12-23: the end of the pre-release, which only the CI brings, tells that a release is complete; the presence of `SHA256SUMS`, attached last, is the safety net. Prisme does not check the list of the executables: such a list, fixed in the versions installed, would block all their updates the day a platform is dropped.

- ✅ Prisme ignores a release without `SHA256SUMS`, in the pill, the popover, the automatic mode and the history of the versions, on every platform and in the installations that only warn.
- ✅ Publication as a pre-release, turned into a release by the CI once the files are attached. Prisme already ignores pre-releases, so this also covers v0.21.0, which the step above cannot change. GitHub documents that `published` covers the pre-releases, and that a change made with the token of a run starts no other run.
    - ✅ Job `release` of the CI: the executables, then `SHA256SUMS`, then the end of the pre-release.
    - ✅ Plugin `github-release`: optional setting `ci.prerelease`, published in its version 0.4.0.
    - ✅ `.claude/github-release.yaml`: `prerelease: true`, and `SHA256SUMS` among the files expected (plugin 0.4.0 or later: the schema of the older ones refuses the key).
    - ✅ Whole sequence checked at the publication of v0.22.0 (2026-12-23): while two attempts of the CI failed for lack of a macOS runner at GitHub, the version stayed a pre-release without files and v0.21.0 stayed the latest release; the third attempt attached the files, ended the pre-release and started no other run.

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-20 | Roadmap created; work started the same night, with the server |
| 2026-12-21 | Interface, checks: steps 1 to 5 done, merged into `master` |
| 2026-12-22 | Released in v0.21.0; this publication showed that a version was announced before its files were attached: step 6 planned |
| 2026-12-23 | Step 6 done, released in v0.22.0 and checked at its publication. Finished |

**Delivered**: the six steps, every box ticked: Prisme tells when a new version exists, downloads it, installs it and shows the history of the versions.

**Changed on the way**: step 6 was not in the plan. A version is now published as a pre-release, and announced once the CI has attached its files.

**Left**: nothing.
