# I18n: progress

Steps of the translation of the interface into five languages: French, English, Spanish, German and Italian. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts.

## Decisions

Functional:

1. Five languages, each one complete from the day it ships: `fr`, `en`, `es`, `de`, `it`. Every text added to Prisme arrives in the five languages, in the same commit. A test fails on any key missing from one of them (rule 12 of `CLAUDE.md`, written with step 1).
2. The texts in `es`, `de` and `it` are written by Claude Code at each addition; the users correct them by pull request.
3. Language of the interface: the choice of the user in the **Préférences** (Preferences), otherwise the first language of the browser that Prisme supports (`fr-CA` gives `fr`), otherwise English. The choice is saved in the internal database; `<html lang>` follows it.
4. The names of the features (Pivoteur, Enjoliver, Mes éditeurs) are translated into each language; "Prisme" is the only proper name.
5. Wording: an action is named by an infinitive or a noun; the polite form is used only when a sentence needs an address; the same term names the same thing everywhere (directive of `CLAUDE.md`, section "Languages").
6. The dates, numbers and durations written by the interface follow the chosen language. The values of the grids, of the data explorer and of the exports are never localized: they stay as the database writes them.
7. One version of the texts per language, without regional variants. A variant is one more language.
8. A language added by a contributor is `partial`: its missing keys fall back to English. The five languages shipped are `complete`.
9. The engines (Pivoteur, server) write no text: they send codes, and the page writes the message. The answer of a target engine keeps its original language.
10. Right-to-left languages are out of scope: only the logical CSS properties are kept. No external translation service: corrections go through GitHub.

Technical:

11. `vue-i18n` and `@intlify/unplugin-vue-i18n` (precompiled messages, no `eval`).
12. Files `web/src/locales/<language>/<area>.yaml`, one area per folder of `components/`, plus `errors.yaml`, and `meta.json` (code, native name, direction, `status`), plain data that needs no compilation, and `flag.svg`.
13. Semantic keys (`console.run.label`), always literal in the calls `t('…')`, so that a search in the code finds each message. `vue-i18n` accepts any text as a key, so a test reads the code: a key that English lacks, a key that is not a literal and a message of English that nothing uses fail it.
14. A language registers through `import.meta.glob`: copying a folder is enough.
15. ESLint rule `no-raw-text`: any text written in a template or an attribute is refused, in the files whose texts are extracted (the list grows with step 3).
16. The language selector of the **Préférences** shows, beside the name of each language, the flag of its main country: the `flag.svg` of its folder, a circle, which a contributor adds with the rest of the language. The setting is saved in the `language` column of `users` (empty: the language of the browser) and applied when the settings are read, at the start of the page, and when they are saved.

## Contracts

- Format of a language file, fields of `meta.yaml`, chain of fallback, rule of completeness, typing of the keys.
- Column of the language in the internal database (migration, explicit default value).

## 0. Measures

- ✅ Weight of the bundle with `vue-i18n`, cost of loading each language on demand (`docs/PERFORMANCES.md`, section 21: library 20 kB gzip, a language 8 kB gzip)
- ✅ Inventory: number of texts written in the components, by area, to cut the extraction into steps (about 1,100, `docs/PERFORMANCES.md`, section 21.2)

## 1. Infrastructure

- ✅ `vue-i18n`, Vite plugin, loading of the languages, verification of the keys
- ✅ ESLint rule (list of files empty until step 3), tests of completeness, of parameters and of the keys of the code
- ✅ Rule 12 of `CLAUDE.md`, `docs/DEPENDENCIES.md`

## 2. Setting of the language

- ✅ Column and migration (`0067_users_language.sql`), setting `language`, detection from the browser
- ✅ Selector in the **Préférences**, with the flag of the main country of each language
- ✅ `<html lang>` and `dir` follow the language (done at step 1, `setLanguage`)

## 3. Extraction, area by area (`fr` and `en`, then `es`, `de`, `it`)

- ✅ `api/`: errors and labels of the fields (`messages.ts`), results (`querySession/labels.ts`), write kinds, levels of namespaces, failures of the page; keys `errors.*`, `results.*`, `levels.*`, `write-kinds.*`
- ✅ `components/ui`, `panel`, `split`, `tab`
- ✅ `components/console`
- ✅ `components/editor`
- ✅ `components/explorer`
- ✅ `components/library`
- ✅ `components/result`
- ✅ `components/navigator`
- ✅ `components/top-bar`
- ✅ `components/pivot`
- ✅ `components/connections`
- ✅ `App.vue` and the stores
- ✅ Intl formats (step 4)
- ✅ Every file of `web/src` is covered by the rule `no-raw-text` (`EXTRACTED_FILES` is `src/**/*.vue`)

## 4. Formats and third-party components

- ✅ Dates, numbers, durations, plurals
- ✅ Phrases of CodeMirror (`editorPhrases`); the Reka UI components in use carry no text of their own

## 5. Documentation

- ✅ `docs/TRANSLATING.md`, `docs/DEVELOPER.md`, `docs/DEPENDENCIES.md`, `docs/QUESTIONS.md`, `CLAUDE.md`
- ✅ `README`: languages supported, with their badge

## Open points, settled at their step

- Exact number of texts to extract: about 1,100 by the estimate of step 0, final at the extraction of each area.
- Terms of the vocabulary of each language, set area by area at step 3.
- Flag of English: the United Kingdom, confirmed by the maintainer on 2026-12-20; the flag of any language that several countries share is the choice of its contributor.
