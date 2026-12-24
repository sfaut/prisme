# Translating Prisme

Guide for correcting a text or adding a language of the interface. For the mechanics (keys, plurals, tests), see `docs/guides/DEVELOPER.md`, section "Translation of the interface"; for the plan and its decisions, `docs/roadmaps/I18N.md`.

## Where the texts are

`web/src/locales/<language>/<area>.yaml`: one folder per language (`fr`, `en`, `es`, `de`, `it`), one file per area (`console.yaml`, `result.yaml`…). The name of the file is the first part of the keys it holds. English is the reference: every key exists there, and a text a language lacks shows in English.

## Correcting a text

1. Find the text in the folder of your language (a search for its words finds the file).
2. Change the value, never the key.
3. Keep the `{parameters}` as they are (`{count}`, `{name}`): the tests refuse a message whose parameters differ from English.
4. Open a pull request.

## Adding a language

1. Copy `web/src/locales/en/` to `web/src/locales/<code>/`.
2. Translate the values of every `.yaml` file.
3. Edit `meta.json` (code, name of the language in itself, `ltr` or `rtl`, `status`) and replace `flag.svg` with the flag of its main country (a circle in a square viewBox).
4. Run `npm run test:unit -- --run` in `web/`: the tests check that every key of English is present.

The language appears in the preferences once merged: nothing in the code names it.

## Writing rules

- An action is named by an infinitive or a noun (`Run`, `Utiliser ce schéma`); the polite form (`vous`, `you`, `Sie`, `usted`, `Lei`) appears only when a sentence needs an address. The same tone holds in every language.
- A term that names a thing (a feature, an object, a state) is chosen once per language and reused everywhere.
- "Prisme" is the only proper name left untranslated; the names of features are translated.
- No regional variants: one language, one folder.
- In a message, `@`, `|`, `{`, `}` and `$` are special: write them `{'@'}`, `{'|'}`, `{'{'}`, `{'}'}`, `{'$'}`. A plural lists its forms after `|`.
- The values of the result grids, of the explorer and of the exports are never translated: they stay as the database holds them. Messages of the database engines keep their own language.
