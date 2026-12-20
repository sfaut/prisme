/**
 * Translation of the interface: the `vue-i18n` instance of the page, and the loading of the
 * languages.
 *
 * The messages of a language are the files of its folder, `src/locales/<language>/<area>.yaml`,
 * precompiled by the Vite plugin; the name of a file is the first part of the keys it holds
 * (`console.yaml` holds `console.run.label`). English is always loaded, as the language every
 * other falls back on; the language shown is loaded when chosen (`setLanguage`), one request each.
 * The code uses the instance through `useI18n()` in the components, and through `i18n.global.t`
 * elsewhere. The keys written in the code are checked against the English files by a test
 * (`__tests__/keys.spec.ts`).
 */
import { createI18n } from 'vue-i18n'

import { FALLBACK_LANGUAGE, LANGUAGES, resolveLanguage } from './languages'

export { FALLBACK_LANGUAGE, FLAGS, LANGUAGES, resolveLanguage } from './languages'
export type { LanguageMeta } from './languages'

const areaModules = import.meta.glob<Record<string, unknown>>('../locales/*/*.yaml', {
  import: 'default',
})

/**
 * Instance of `vue-i18n` of the page.
 */
export const i18n = createI18n({
  legacy: false,
  locale: FALLBACK_LANGUAGE,
  fallbackLocale: FALLBACK_LANGUAGE,
})

/**
 * Loading of the messages of each language, by code, started once: `availableLocales` also lists
 * the language the instance starts with, before any message.
 */
const loading = new Map<string, Promise<void>>()

/**
 * Loads the messages of a language, every area, unless already loaded or loading.
 *
 * @param code Code of the language.
 */
function loadMessages(code: string): Promise<void> {
  let promise = loading.get(code)
  if (promise === undefined) {
    promise = readMessages(code)
    loading.set(code, promise)
  }
  return promise
}

/**
 * Reads the areas of a language and gives them to the instance.
 *
 * @param code Code of the language.
 */
async function readMessages(code: string): Promise<void> {
  const prefix = `../locales/${code}/`
  const messages: Record<string, unknown> = {}
  await Promise.all(
    Object.entries(areaModules)
      .filter(([path]) => path.startsWith(prefix))
      .map(async ([path, load]) => {
        messages[path.slice(prefix.length).replace(/\.yaml$/, '')] = await load()
      }),
  )
  i18n.global.setLocaleMessage(code, messages)
}

/**
 * Shows the interface in a language: loads it (and English, the fallback), then makes it the
 * language of the page (`<html lang>` and `dir`).
 *
 * @param code Code of one of the `LANGUAGES`.
 */
export async function setLanguage(code: string): Promise<void> {
  await Promise.all([loadMessages(FALLBACK_LANGUAGE), loadMessages(code)])
  i18n.global.locale.value = code
  const meta = LANGUAGES.find((language) => language.code === code)
  document.documentElement.lang = code
  document.documentElement.dir = meta?.direction ?? 'ltr'
}

/**
 * Shows the interface in the language that fits the choice of the user and the browser
 * (`resolveLanguage`).
 *
 * @param chosen Language chosen in the preferences, `null` when none.
 */
export function setupLanguage(chosen: string | null): Promise<void> {
  const code = resolveLanguage(
    chosen,
    navigator.languages,
    LANGUAGES.map((language) => language.code),
  )
  return setLanguage(code)
}
