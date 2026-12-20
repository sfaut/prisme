/**
 * Reading of the files of the languages (`src/locales/`) for the tests: the YAML as written by the
 * contributors, not the compiled messages the page loads.
 */
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parse } from 'yaml'

import { flattenArea, type FlatCatalog } from '../catalog'
import type { LanguageMeta } from '../languages'

/**
 * Folder of the languages.
 */
export const LOCALES_FOLDER = fileURLToPath(new URL('../../locales', import.meta.url))

/**
 * Codes of the languages: the folders of `src/locales/`.
 */
export function languageFolders(): string[] {
  return readdirSync(LOCALES_FOLDER, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort()
}

/**
 * `meta.json` of a language.
 *
 * @param code Code of the language.
 */
export function readMeta(code: string): LanguageMeta {
  return JSON.parse(readFileSync(join(LOCALES_FOLDER, code, 'meta.json'), 'utf8')) as LanguageMeta
}

/**
 * Messages of a language, flattened, from every `<area>.yaml` of its folder.
 *
 * @param code Code of the language.
 */
export function readCatalog(code: string): FlatCatalog {
  const catalog = new Map<string, string>()
  const folder = join(LOCALES_FOLDER, code)
  for (const file of readdirSync(folder).filter((name) => name.endsWith('.yaml'))) {
    const messages: unknown = parse(readFileSync(join(folder, file), 'utf8')) ?? {}
    flattenArea(file.replace(/\.yaml$/, ''), messages, catalog)
  }
  return catalog
}

/**
 * Source files of the interface that can write a key: the `.vue` and `.ts` files of `src/`,
 * without the tests, the languages and the module of the translation itself.
 *
 * @param folder Folder to read, `src/` by default.
 */
export function sourceFiles(folder: string = join(LOCALES_FOLDER, '..')): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) {
      return ['__tests__', 'generated', 'locales', 'i18n'].includes(entry.name)
        ? []
        : sourceFiles(path)
    }
    return /\.(vue|ts)$/.test(entry.name) && !entry.name.endsWith('.d.ts') ? [path] : []
  })
}
