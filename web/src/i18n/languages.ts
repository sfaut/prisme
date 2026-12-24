/**
 * Languages of the interface and choice of the one that is shown.
 *
 * A language is a folder of `src/locales/` with its `meta.json`: it registers itself, nothing in
 * the code names it (`docs/roadmaps/I18N.md`, decision 14). The language shown is the choice of
 * the user if Prisme has it, otherwise the first language of the browser that Prisme has (a
 * region is dropped: `fr-CA` gives `fr`), otherwise English, the language the missing messages of
 * any other fall back on.
 */

/**
 * `meta.json` of a language.
 */
export interface LanguageMeta {
  /**
   * Code of the language (BCP 47, without region): the name of its folder.
   */
  code: string
  /**
   * Name of the language, written in the language itself.
   */
  name: string
  /**
   * Direction of the writing.
   */
  direction: 'ltr' | 'rtl'
  /**
   * `complete`: every message is translated, and a missing one fails the tests; `partial`: the
   * messages missing fall back to English.
   */
  status: 'complete' | 'partial'
}

/**
 * Flag of each language, by code: the `flag.svg` of its folder, the picture the language selector
 * shows beside its name.
 */
export const FLAGS: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>('../locales/*/flag.svg', {
      eager: true,
      import: 'default',
      query: '?url',
    }),
  ).map(([path, url]) => [path.split('/')[2] as string, url]),
)

/**
 * Language of the messages that every other falls back on.
 */
export const FALLBACK_LANGUAGE = 'en'

/**
 * Languages of Prisme, by code.
 */
export const LANGUAGES: readonly LanguageMeta[] = Object.values(
  import.meta.glob<LanguageMeta>('../locales/*/meta.json', { eager: true, import: 'default' }),
).sort((a, b) => a.code.localeCompare(b.code))

/**
 * Language shown for a choice and the languages of the browser.
 *
 * @param chosen
 *     Language the user chose in the preferences, `null` when none.
 * @param browser
 *     Languages of the browser, by order of preference (`navigator.languages`).
 * @param supported
 *     Codes of the languages Prisme has.
 */
export function resolveLanguage(
  chosen: string | null,
  browser: readonly string[],
  supported: readonly string[],
): string {
  if (chosen !== null && supported.includes(chosen)) return chosen
  for (const tag of browser) {
    const code = tag.toLowerCase().split('-')[0] as string
    if (supported.includes(code)) return code
  }
  return FALLBACK_LANGUAGE
}
